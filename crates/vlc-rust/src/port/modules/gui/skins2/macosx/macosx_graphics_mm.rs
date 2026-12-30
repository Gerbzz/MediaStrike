//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_graphics.mm`
//! (and its companion interface `modules/gui/skins2/macosx/macosx_graphics.hpp`).
//!
//! Original C++/Objective-C++ copyright:
//! Copyright (C) 2026 the VideoLAN team
//! Authors: Fletcher Holt, Felix Paul Kühne
//! License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! Provides a BGRA software raster surface (`MacOSXGraphics`) with Porter-Duff
//! source-over alpha blending, rectangle fill/outline primitives, boundary-clamped
//! bitmap/graphics blitting, alpha-based hit-testing, window mask application,
//! and CoreGraphics-compatible image descriptor export.

#[allow(unused_imports)]
use crate::prelude::*;

/// Bitmap pixel format constants matching CoreGraphics `CGImageCreate` settings
/// (`kCGImageAlphaFirst | kCGBitmapByteOrder32Little`, representing 32-bit BGRA).
pub const CG_IMAGE_ALPHA_FIRST: u32 = 4;
pub const CG_BITMAP_BYTE_ORDER_32_LITTLE: u32 = 2 << 12;
pub const MACOSX_GRAPHICS_BITMAP_INFO: u32 =
    CG_IMAGE_ALPHA_FIRST | CG_BITMAP_BYTE_ORDER_32_LITTLE;
pub const MACOSX_GRAPHICS_BITS_PER_COMPONENT: u32 = 8;
pub const MACOSX_GRAPHICS_BITS_PER_PIXEL: u32 = 32;

/// Color space kind mirroring `CGColorSpaceCreateDeviceRGB`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpaceKind {
    #[default]
    DeviceRgb,
}

/// Rendering intent mirroring `CGColorRenderingIntent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CgRenderingIntent {
    #[default]
    Default,
}

/// Snapshot descriptor mirroring `CGImageRef` produced by `MacOSXGraphics::getImage()`
/// and sub-image cropping in `MacOSXGraphics::copyToWindow()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CgImageDescriptor {
    pub width: i32,
    pub height: i32,
    pub bits_per_component: u32,
    pub bits_per_pixel: u32,
    pub bytes_per_row: i32,
    pub color_space: ColorSpaceKind,
    pub bitmap_info: u32,
    pub should_interpolate: bool,
    pub rendering_intent: CgRenderingIntent,
    /// BGRA pixel data (`B, G, R, A` byte order, non-premultiplied alpha).
    pub data: Vec<u8>,
}

/// Read-only bitmap abstraction mirroring `GenericBitmap` from `generic_bitmap.hpp`.
pub trait GenericBitmapSource {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    /// Linear BGRA buffer (`4 * width * height` bytes), or `None` if unallocated.
    fn data(&self) -> Option<&[u8]>;
}

/// Concrete in-memory BGRA bitmap buffer implementing [`GenericBitmapSource`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BitmapBuffer {
    width: i32,
    height: i32,
    data: Vec<u8>,
}

impl BitmapBuffer {
    /// Creates a zeroed BGRA bitmap buffer.
    pub fn new(width: i32, height: i32) -> Self {
        let w = width.max(0);
        let h = height.max(0);
        let len = (w as usize).saturating_mul(h as usize).saturating_mul(4);
        Self {
            width: w,
            height: h,
            data: vec![0u8; len],
        }
    }

    /// Creates a bitmap buffer from existing BGRA pixel bytes.
    pub fn from_bgra(width: i32, height: i32, data: Vec<u8>) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "bitmap dimensions must be non-negative".to_owned(),
            ));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(VlcError::NoMem)?;
        if data.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected} BGRA bytes, got {}",
                data.len()
            )));
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }

    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }
}

impl GenericBitmapSource for BitmapBuffer {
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

/// Hit-test mask snapshot stored by an `OSWindow` implementing `VLCHitTestGraphics`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HitTestMask {
    pub width: i32,
    pub height: i32,
    pub bytes_per_row: i32,
    pub data: Vec<u8>,
}

impl HitTestMask {
    /// Returns `true` if `(x, y)` is inside bounds and has non-zero alpha.
    pub fn hit(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        let Some(offset) = pixel_offset(y, x, self.bytes_per_row) else {
            return false;
        };
        self.data.get(offset + 3).copied().unwrap_or(0) > 0
    }
}

/// Window target abstraction mirroring `OSWindow` / `MacOSXWindow` operations
/// invoked by `MacOSXGraphics::applyMaskToWindow` and `MacOSXGraphics::copyToWindow`.
pub trait MacOsWindowTarget {
    /// Equivalent to `[nsWindow setHitTestGraphics:this]`.
    fn set_hit_test_mask(&mut self, mask: HitTestMask);

    /// Equivalent to updating `NSImageView` content on `nsWindow`.
    fn present_image(
        &mut self,
        image: CgImageDescriptor,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    );
}

/// Pure-Rust representation of a macOS skins2 window surface (`MacOSXWindow`).
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct MacOsWindowSurface {
    pub has_ns_window: bool,
    pub has_image_view: bool,
    pub hit_test_mask: Option<HitTestMask>,
    pub presented_image: Option<CgImageDescriptor>,
    pub last_dest_rect: Option<(i32, i32, i32, i32)>,
}

impl MacOsWindowSurface {
    pub fn new(has_ns_window: bool, has_image_view: bool) -> Self {
        Self {
            has_ns_window,
            has_image_view,
            hit_test_mask: None,
            presented_image: None,
            last_dest_rect: None,
        }
    }

    pub fn hit(&self, x: i32, y: i32) -> bool {
        self.hit_test_mask.as_ref().is_some_and(|m| m.hit(x, y))
    }
}

impl MacOsWindowTarget for MacOsWindowSurface {
    fn set_hit_test_mask(&mut self, mask: HitTestMask) {
        if self.has_ns_window {
            self.hit_test_mask = Some(mask);
        }
    }

    fn present_image(
        &mut self,
        image: CgImageDescriptor,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        if !self.has_ns_window || !self.has_image_view {
            return;
        }
        self.presented_image = Some(image);
        self.last_dest_rect = Some((x_dest, y_dest, width, height));
    }
}

/// macOS CoreGraphics-backed software graphics surface (`MacOSXGraphics`).
///
/// Stores a 32-bit non-premultiplied BGRA pixel buffer (`B, G, R, A` byte order).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MacOSXGraphics {
    width: i32,
    height: i32,
    bytes_per_row: i32,
    data: Vec<u8>,
    color_space: ColorSpaceKind,
}

impl MacOSXGraphics {
    /// Allocates a transparent BGRA pixel buffer of `width x height` pixels.
    /// Non-positive dimensions produce an empty `0`-byte buffer.
    pub fn new(width: i32, height: i32) -> Self {
        let w = width.max(0);
        let h = height.max(0);
        let bytes_per_row = w.saturating_mul(4);
        let total_bytes = (bytes_per_row as usize).saturating_mul(h as usize);
        Self {
            width: w,
            height: h,
            bytes_per_row,
            data: vec![0u8; total_bytes],
            color_space: ColorSpaceKind::DeviceRgb,
        }
    }

    /// Checked constructor returning [`VlcError`] on negative or overflowing dimensions.
    pub fn try_new(width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "graphics dimensions must be non-negative".to_owned(),
            ));
        }
        let bytes_per_row = width.checked_mul(4).ok_or(VlcError::NoMem)?;
        let total_bytes = (bytes_per_row as usize)
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            width,
            height,
            bytes_per_row,
            data: vec![0u8; total_bytes],
            color_space: ColorSpaceKind::DeviceRgb,
        })
    }

    /// Returns surface width in pixels.
    pub fn width(&self) -> i32 {
        self.width
    }

    /// Returns surface height in pixels.
    pub fn height(&self) -> i32 {
        self.height
    }

    /// Returns row stride in bytes (`width * 4`).
    pub fn bytes_per_row(&self) -> i32 {
        self.bytes_per_row
    }

    /// Returns the cached CoreGraphics color space kind.
    pub fn color_space(&self) -> ColorSpaceKind {
        self.color_space
    }

    /// Returns raw BGRA pixel data (`B, G, R, A`).
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Returns mutable raw BGRA pixel data (`B, G, R, A`).
    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// Clears the entire graphics surface to transparent (`0, 0, 0, 0`).
    pub fn clear_all(&mut self) {
        self.clear(0, 0, -1, -1);
    }

    /// Clears the specified rectangle to transparent BGRA (`0, 0, 0, 0`).
    /// Passing `width == -1` or `height == -1` uses the full surface width/height.
    pub fn clear(&mut self, mut x_dest: i32, mut y_dest: i32, mut width: i32, mut height: i32) {
        if width == -1 {
            width = self.width;
        }
        if height == -1 {
            height = self.height;
        }

        if x_dest < 0 {
            width = width.saturating_add(x_dest);
            x_dest = 0;
        }
        if y_dest < 0 {
            height = height.saturating_add(y_dest);
            y_dest = 0;
        }
        if x_dest.saturating_add(width) > self.width {
            width = self.width - x_dest;
        }
        if y_dest.saturating_add(height) > self.height {
            height = self.height - y_dest;
        }

        if width <= 0 || height <= 0 {
            return;
        }

        let row_bytes = (width as usize) * 4;
        for y in y_dest..(y_dest + height) {
            if let Some(start) = pixel_offset(y, x_dest, self.bytes_per_row) {
                let end = start + row_bytes;
                if end <= self.data.len() {
                    self.data[start..end].fill(0);
                }
            }
        }
    }

    /// Draws another [`MacOSXGraphics`] onto this surface using source-over alpha blending.
    /// Passing `width == -1` or `height == -1` uses the source surface width/height.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_graphics(
        &mut self,
        src: &MacOSXGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        let w = if width == -1 { src.width } else { width };
        let h = if height == -1 { src.height } else { height };
        self.blit_bgra(
            &src.data,
            src.bytes_per_row,
            src.width,
            src.height,
            x_src,
            y_src,
            x_dest,
            y_dest,
            w,
            h,
            true,
        );
    }

    /// Renders a [`GenericBitmapSource`] onto this surface, optionally with alpha blending.
    /// Passing `width == -1` or `height == -1` uses the bitmap width/height.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_bitmap(
        &mut self,
        bitmap: &dyn GenericBitmapSource,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    ) {
        let src_width = bitmap.width();
        let src_height = bitmap.height();
        let w = if width == -1 { src_width } else { width };
        let h = if height == -1 { src_height } else { height };

        let Some(bmp_data) = bitmap.data() else {
            return;
        };
        let bmp_bytes_per_row = src_width.saturating_mul(4);

        self.blit_bgra(
            bmp_data,
            bmp_bytes_per_row,
            src_width,
            src_height,
            x_src,
            y_src,
            x_dest,
            y_dest,
            w,
            h,
            blend,
        );
    }

    /// Draws an opaque filled rectangle on the surface (`color` is `#RRGGBB`).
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
        if left.saturating_add(width) > self.width {
            width = self.width - left;
        }
        if top.saturating_add(height) > self.height {
            height = self.height - top;
        }

        if width <= 0 || height <= 0 {
            return;
        }

        let [b, g, r, a] = rgb_to_opaque_bgra(color);

        for y in top..(top + height) {
            for x in left..(left + width) {
                if let Some(offset) = pixel_offset(y, x, self.bytes_per_row) {
                    if offset + 4 <= self.data.len() {
                        self.data[offset] = b;
                        self.data[offset + 1] = g;
                        self.data[offset + 2] = r;
                        self.data[offset + 3] = a;
                    }
                }
            }
        }
    }

    /// Draws a 1-pixel opaque rectangle outline on the surface (`color` is `#RRGGBB`).
    pub fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        if width <= 0 || height <= 0 {
            return;
        }

        let pixel = rgb_to_opaque_bgra(color);

        // Top and bottom edges
        let x_end = left.saturating_add(width).min(self.width);
        let bottom = top.saturating_add(height).saturating_sub(1);
        for x in left.max(0)..x_end {
            self.write_pixel(x, top, pixel);
            self.write_pixel(x, bottom, pixel);
        }

        // Left and right edges
        let y_end = top.saturating_add(height).min(self.height);
        let right = left.saturating_add(width).saturating_sub(1);
        for y in top.max(0)..y_end {
            self.write_pixel(left, y, pixel);
            self.write_pixel(right, y, pixel);
        }
    }

    /// Applies the alpha mask of this graphics surface to a target window.
    pub fn apply_mask_to_window(&self, window: &mut impl MacOsWindowTarget) {
        window.set_hit_test_mask(HitTestMask {
            width: self.width,
            height: self.height,
            bytes_per_row: self.bytes_per_row,
            data: self.data.clone(),
        });
    }

    /// Copies a sub-region of this graphics surface to a target window.
    pub fn copy_to_window(
        &self,
        window: &mut impl MacOsWindowTarget,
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
        let Some(base_image) = self.get_image() else {
            return;
        };

        let display_image = if x_src != 0
            || y_src != 0
            || width != self.width
            || height != self.height
        {
            match crop_cg_image(&base_image, x_src, y_src, width, height) {
                Some(sub) => sub,
                None => return,
            }
        } else {
            base_image
        };

        window.present_image(display_image, x_dest, y_dest, width, height);
    }

    /// Returns `true` if `(x, y)` is inside bounds and has non-zero alpha (`> 0`).
    pub fn hit(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        let Some(offset) = pixel_offset(y, x, self.bytes_per_row) else {
            return false;
        };
        self.data.get(offset + 3).copied().unwrap_or(0) > 0
    }

    /// Builds a CoreGraphics-compatible image descriptor from the current BGRA buffer.
    pub fn get_image(&self) -> Option<CgImageDescriptor> {
        if self.width <= 0 || self.height <= 0 || self.data.is_empty() {
            return None;
        }
        Some(CgImageDescriptor {
            width: self.width,
            height: self.height,
            bits_per_component: MACOSX_GRAPHICS_BITS_PER_COMPONENT,
            bits_per_pixel: MACOSX_GRAPHICS_BITS_PER_PIXEL,
            bytes_per_row: self.bytes_per_row,
            color_space: self.color_space,
            bitmap_info: MACOSX_GRAPHICS_BITMAP_INFO,
            should_interpolate: false,
            rendering_intent: CgRenderingIntent::Default,
            data: self.data.clone(),
        })
    }

    /// Checks and adjusts source and destination blit boundaries in-place.
    /// Returns `false` if the resulting blit region is empty or source coordinates are invalid.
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
        if *x_src < 0 || *y_src < 0 {
            return false;
        }

        if x_src.saturating_add(*w_target) > w_src {
            *w_target = w_src - *x_src;
        }
        if y_src.saturating_add(*h_target) > h_src {
            *h_target = h_src - *y_src;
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

        if x_target.saturating_add(*w_target) > self.width {
            *w_target = self.width - *x_target;
        }
        if y_target.saturating_add(*h_target) > self.height {
            *h_target = self.height - *y_target;
        }

        *w_target > 0 && *h_target > 0
    }

    #[allow(clippy::too_many_arguments)]
    fn blit_bgra(
        &mut self,
        src_data: &[u8],
        src_bytes_per_row: i32,
        src_width: i32,
        src_height: i32,
        mut x_src: i32,
        mut y_src: i32,
        mut x_dest: i32,
        mut y_dest: i32,
        mut width: i32,
        mut height: i32,
        blend: bool,
    ) {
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

        for y in 0..height {
            for x in 0..width {
                let Some(src_off) = pixel_offset(y_src + y, x_src + x, src_bytes_per_row) else {
                    continue;
                };
                let Some(dst_off) = pixel_offset(y_dest + y, x_dest + x, self.bytes_per_row) else {
                    continue;
                };
                if src_off + 4 > src_data.len() || dst_off + 4 > self.data.len() {
                    continue;
                }

                let src_px = [
                    src_data[src_off],
                    src_data[src_off + 1],
                    src_data[src_off + 2],
                    src_data[src_off + 3],
                ];
                let dst_slice = &mut self.data[dst_off..dst_off + 4];
                blend_bgra_pixel(dst_slice, src_px, blend);
            }
        }
    }

    fn write_pixel(&mut self, x: i32, y: i32, bgra: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        if let Some(offset) = pixel_offset(y, x, self.bytes_per_row) {
            if offset + 4 <= self.data.len() {
                self.data[offset..offset + 4].copy_from_slice(&bgra);
            }
        }
    }
}

#[inline]
fn rgb_to_opaque_bgra(color: u32) -> [u8; 4] {
    let r = ((color >> 16) & 0xFF) as u8;
    let g = ((color >> 8) & 0xFF) as u8;
    let b = (color & 0xFF) as u8;
    [b, g, r, 255]
}

#[inline]
fn pixel_offset(y: i32, x: i32, bytes_per_row: i32) -> Option<usize> {
    if y < 0 || x < 0 || bytes_per_row < 0 {
        return None;
    }
    let row = (y as usize).checked_mul(bytes_per_row as usize)?;
    let col = (x as usize).checked_mul(4)?;
    row.checked_add(col)
}

#[inline]
fn blend_bgra_pixel(dst: &mut [u8], src: [u8; 4], blend: bool) {
    let src_alpha = src[3];
    if !blend || src_alpha == 255 {
        dst.copy_from_slice(&src);
    } else if src_alpha > 0 {
        let sa = src_alpha as u32;
        let da = dst[3] as u32;
        let inv_sa = 255 - sa;
        let out_alpha = sa + (da * inv_sa) / 255;

        if out_alpha > 0 {
            for c in 0..3 {
                let s = src[c] as u32;
                let d = dst[c] as u32;
                dst[c] = ((s * sa + d * da * inv_sa / 255) / out_alpha) as u8;
            }
            dst[3] = out_alpha as u8;
        }
    }
}

fn crop_cg_image(
    base: &CgImageDescriptor,
    x_src: i32,
    y_src: i32,
    width: i32,
    height: i32,
) -> Option<CgImageDescriptor> {
    if width <= 0 || height <= 0 {
        return None;
    }
    let x0 = x_src.max(0);
    let y0 = y_src.max(0);
    let x1 = x_src.saturating_add(width).min(base.width);
    let y1 = y_src.saturating_add(height).min(base.height);
    let crop_w = x1 - x0;
    let crop_h = y1 - y0;
    if crop_w <= 0 || crop_h <= 0 {
        return None;
    }

    let crop_bytes_per_row = crop_w.saturating_mul(4);
    let mut cropped = vec![0u8; (crop_bytes_per_row as usize) * (crop_h as usize)];
    let row_len = crop_bytes_per_row as usize;

    for row in 0..crop_h {
        let src_off = pixel_offset(y0 + row, x0, base.bytes_per_row)?;
        let dst_off = (row as usize) * row_len;
        if src_off + row_len <= base.data.len() && dst_off + row_len <= cropped.len() {
            cropped[dst_off..dst_off + row_len]
                .copy_from_slice(&base.data[src_off..src_off + row_len]);
        }
    }

    Some(CgImageDescriptor {
        width: crop_w,
        height: crop_h,
        bits_per_component: base.bits_per_component,
        bits_per_pixel: base.bits_per_pixel,
        bytes_per_row: crop_bytes_per_row,
        color_space: base.color_space,
        bitmap_info: base.bitmap_info,
        should_interpolate: base.should_interpolate,
        rendering_intent: base.rendering_intent,
        data: cropped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_draw_clear_and_hit_behave_like_bgra_surface() {
        let mut gfx = MacOSXGraphics::try_new(8, 6).expect("valid dimensions");
        assert_eq!(gfx.width(), 8);
        assert_eq!(gfx.height(), 6);
        assert_eq!(gfx.bytes_per_row(), 32);
        assert!(!gfx.hit(0, 0));

        // Fill 0x112233 -> BGRA [0x33, 0x22, 0x11, 0xFF]
        gfx.fill_rect(-1, 1, 4, 3, 0x112233);
        assert!(!gfx.hit(0, 0));
        assert!(gfx.hit(0, 1));
        assert!(gfx.hit(2, 3));
        assert!(!gfx.hit(3, 1));
        assert_eq!(&gfx.data()[32..36], &[0x33, 0x22, 0x11, 0xFF]);

        // Outline rect on bottom-right
        gfx.draw_rect(4, 2, 4, 4, 0xAABBCC);
        assert!(gfx.hit(4, 2));
        assert!(gfx.hit(7, 5));
        assert!(!gfx.hit(5, 3));

        // Partial clear with negative origin clamping
        gfx.clear(-1, 1, 2, 2);
        assert!(!gfx.hit(0, 1));
        assert!(gfx.hit(1, 1));
        assert!(gfx.hit(0, 3));

        gfx.clear_all();
        assert!(gfx.data().iter().all(|&b| b == 0));
    }

    #[test]
    fn draw_bitmap_and_graphics_alpha_blend_and_clip_boundaries() {
        let mut dst = MacOSXGraphics::new(4, 4);
        dst.fill_rect(0, 0, 4, 4, 0x0000FF); // blue opaque background: BGRA [255, 0, 0, 255]

        // 2x2 bitmap: semi-transparent red over blue
        let bmp = BitmapBuffer::from_bgra(
            2,
            2,
            vec![
                0, 0, 255, 128, 0, 255, 0, 0, // (0,0)=red@128, (1,0)=transparent
                0, 0, 255, 255, 10, 20, 30, 100, // (0,1)=opaque red, (1,1)=mixed
            ],
        )
        .expect("valid bitmap");

        // Blit with blend=true at (-1, 0) so column 0 is clipped off and column 1 lands at x=0
        dst.draw_bitmap(&bmp, 0, 0, -1, 0, -1, -1, true);
        // (0,0) received (1,0) which has alpha=0, so destination stays pure blue
        assert_eq!(&dst.data()[0..4], &[255, 0, 0, 255]);

        // Blit at (1, 1) so (0,0) blends red@128 over blue@255
        dst.draw_bitmap(&bmp, 0, 0, 1, 1, 1, 1, true);
        let off = (1 * 4 + 1) * 4;
        let px = &dst.data()[off..off + 4];
        // out_alpha = 128 + 255 * 127 / 255 = 255
        // B = (0*128 + 255*255*127/255) / 255 = 127, R = (255*128) / 255 = 128
        assert_eq!(px, &[127, 0, 128, 255]);

        // Now test draw_graphics with blend=false vs draw_graphics blending
        let mut src_gfx = MacOSXGraphics::new(2, 2);
        src_gfx.fill_rect(0, 0, 2, 2, 0x00FF00);
        let mut target = MacOSXGraphics::new(2, 2);
        target.draw_graphics(&src_gfx, 0, 0, 0, 0, -1, -1);
        assert_eq!(&target.data()[0..4], &[0, 255, 0, 255]);
    }

    #[test]
    fn window_mask_and_copy_to_window_produce_cg_image_subrect() {
        let mut gfx = MacOSXGraphics::new(4, 4);
        gfx.fill_rect(1, 1, 2, 2, 0xFF8040);

        let mut win = MacOsWindowSurface::new(true, true);
        gfx.apply_mask_to_window(&mut win);
        assert!(!win.hit(0, 0));
        assert!(win.hit(1, 1));
        assert!(win.hit(2, 2));
        assert!(!win.hit(3, 3));

        gfx.copy_to_window(&mut win, 1, 1, 2, 2, 10, 20);
        let img = win.presented_image.expect("sub-image presented");
        assert_eq!(img.width, 2);
        assert_eq!(img.height, 2);
        assert_eq!(img.bytes_per_row, 8);
        assert_eq!(img.bitmap_info, MACOSX_GRAPHICS_BITMAP_INFO);
        assert_eq!(win.last_dest_rect, Some((10, 20, 2, 2)));
        assert_eq!(&img.data[0..4], &[0x40, 0x80, 0xFF, 0xFF]);
    }
}
