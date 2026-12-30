//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/generic_bitmap.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/src/generic_bitmap.hpp` (and companion `generic_bitmap.cpp`)
//! - Copyright (C) 2003-2004 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (VLC media player)

#[allow(unused_imports)]
use crate::prelude::*;
use std::sync::{Arc, OnceLock};

/// Number of bytes per pixel in skins2 bitmaps (`B, G, R, A` linear order).
pub const BGRA_BYTES_PER_PIXEL: usize = 4;

/// A single pixel stored in skins2 linear `B, G, R, A` byte order.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct BgraPixel {
    pub b: u8,
    pub g: u8,
    pub r: u8,
    pub a: u8,
}

impl BgraPixel {
    /// Construct a BGRA pixel from channel values.
    pub const fn new(b: u8, g: u8, r: u8, a: u8) -> Self {
        Self { b, g, r, a }
    }

    /// Decode a pixel from 4 consecutive BGRA bytes.
    pub const fn from_bytes(bytes: [u8; BGRA_BYTES_PER_PIXEL]) -> Self {
        Self {
            b: bytes[0],
            g: bytes[1],
            r: bytes[2],
            a: bytes[3],
        }
    }

    /// Encode this pixel into 4 consecutive BGRA bytes.
    pub const fn to_bytes(self) -> [u8; BGRA_BYTES_PER_PIXEL] {
        [self.b, self.g, self.r, self.a]
    }
}

/// Interface for rectangular objects (`Box` in `modules/gui/skins2/utils/position.hpp`).
pub trait SkinBox {
    /// Width of the rectangular box in pixels.
    fn width(&self) -> i32;

    /// Height of the rectangular box in pixels.
    fn height(&self) -> i32;
}

/// Self-contained offscreen graphics surface mirroring `OSGraphics` cached by `GenericBitmap`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsGraphics {
    width: i32,
    height: i32,
    data: Vec<u8>,
}

impl OsGraphics {
    /// Allocate a cleared graphics surface of `width x height` BGRA pixels.
    pub fn try_new(width: i32, height: i32) -> VlcResult<Self> {
        let byte_len = checked_bgra_byte_len(width, height)?;
        Ok(Self {
            width,
            height,
            data: vec![0u8; byte_len],
        })
    }

    /// Create an `OsGraphics` snapshot from a `GenericBitmap` when both dimensions are positive.
    pub fn from_bitmap(bitmap: &(impl GenericBitmap + ?Sized)) -> Option<Self> {
        let width = bitmap.width();
        let height = bitmap.height();
        if width <= 0 || height <= 0 {
            return None;
        }
        let expected_len = checked_bgra_byte_len(width, height).ok()?;
        let src = bitmap.data();
        if src.len() < expected_len {
            return None;
        }
        Some(Self {
            width,
            height,
            data: src[..expected_len].to_vec(),
        })
    }

    /// Return the raw BGRA pixel buffer.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Clear the graphics buffer to transparent black (`0x00000000`).
    pub fn clear(&mut self) {
        self.data.fill(0);
    }

    /// Tell whether the pixel at `(x, y)` has non-zero alpha.
    pub fn hit(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * BGRA_BYTES_PER_PIXEL;
        self.data.get(idx + 3).copied().unwrap_or(0) > 0
    }
}

impl SkinBox for OsGraphics {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }
}

/// Shared base state for `GenericBitmap` implementations.
///
/// Mirrors the protected fields of C++ `GenericBitmap` (`m_nbFrames`, `m_frameRate`,
/// `m_nbLoops`, and lazy `mutable OSGraphics* m_pGraphics`).
#[derive(Debug)]
pub struct GenericBitmapBase {
    nb_frames: i32,
    frame_rate: i32,
    nb_loops: i32,
    graphics: OnceLock<OsGraphics>,
}

impl GenericBitmapBase {
    /// Create base metadata with animation parameters (`nb_frames`, `fps`, `nb_loops`).
    pub fn new(nb_frames: i32, fps: i32, nb_loops: i32) -> Self {
        Self {
            nb_frames,
            frame_rate: fps,
            nb_loops,
            graphics: OnceLock::new(),
        }
    }

    /// Number of animation frames in the bitmap.
    pub fn nb_frames(&self) -> i32 {
        self.nb_frames
    }

    /// Number of frames per second for animated bitmaps.
    pub fn frame_rate(&self) -> i32 {
        self.frame_rate
    }

    /// Number of animation loops (`0` for infinite or non-animated).
    pub fn nb_loops(&self) -> i32 {
        self.nb_loops
    }

    /// Lazily build and cache an `OsGraphics` copy of `bitmap` if dimensions are positive.
    pub fn get_or_init_graphics(&self, bitmap: &(impl GenericBitmap + ?Sized)) -> Option<&OsGraphics> {
        if let Some(cached) = self.graphics.get() {
            return Some(cached);
        }
        let created = OsGraphics::from_bitmap(bitmap)?;
        let _ = self.graphics.set(created);
        self.graphics.get()
    }

    /// Invalidate any cached `OsGraphics` copy after pixel buffer mutation.
    pub fn invalidate_graphics(&mut self) {
        self.graphics.take();
    }
}

impl Default for GenericBitmapBase {
    fn default() -> Self {
        Self::new(1, 0, 0)
    }
}

impl Clone for GenericBitmapBase {
    fn clone(&self) -> Self {
        Self {
            nb_frames: self.nb_frames,
            frame_rate: self.frame_rate,
            nb_loops: self.nb_loops,
            graphics: OnceLock::new(),
        }
    }
}

/// Generic interface for bitmaps (`class GenericBitmap : public SkinObject, public Box`).
pub trait GenericBitmap: SkinBox + Send + Sync {
    /// Get a linear buffer containing the image data.
    /// Each pixel is stored in 4 bytes in the order `B, G, R, A`.
    fn data(&self) -> &[u8];

    /// Get the bitmap as a cached graphics surface, if dimensions are valid (`> 0`).
    fn graphics(&self) -> Option<&OsGraphics>;

    /// Get the number of frames in the bitmap.
    fn nb_frames(&self) -> i32;

    /// Get the number of frames per second (for animated bitmaps).
    fn frame_rate(&self) -> i32;

    /// Get the number of loops (for animated bitmaps).
    fn nb_loops(&self) -> i32;
}

/// Reference-counted pointer to a `GenericBitmap` (`typedef CountedPtr<GenericBitmap> GenericBitmapPtr`).
pub type GenericBitmapPtr = Arc<dyn GenericBitmap>;

/// Basic bitmap implementation (`class BitmapImpl : public GenericBitmap`).
#[derive(Debug, Clone)]
pub struct BitmapImpl {
    base: GenericBitmapBase,
    width: i32,
    height: i32,
    data: Vec<u8>,
}

impl BitmapImpl {
    /// Create a zero-initialized non-animated bitmap (`nb_frames = 1, fps = 0, nb_loops = 0`).
    pub fn new(width: i32, height: i32) -> VlcResult<Self> {
        Self::try_new(width, height, 1, 0, 0)
    }

    /// Create an empty zero-initialized bitmap of the given size and animation parameters.
    ///
    /// Mirrors `BitmapImpl::BitmapImpl(pIntf, width, height, nbFrames, fps, nbLoops)` with
    /// overflow-checked BGRA buffer allocation.
    pub fn try_new(
        width: i32,
        height: i32,
        nb_frames: i32,
        fps: i32,
        nb_loops: i32,
    ) -> VlcResult<Self> {
        let byte_len = checked_bgra_byte_len(width, height)?;
        Ok(Self {
            base: GenericBitmapBase::new(nb_frames, fps, nb_loops),
            width,
            height,
            data: vec![0u8; byte_len],
        })
    }

    /// Get the width of the bitmap.
    pub fn get_width(&self) -> i32 {
        self.width
    }

    /// Get the height of the bitmap.
    pub fn get_height(&self) -> i32 {
        self.height
    }

    /// Get a linear slice containing the image data in `B, G, R, A` byte order.
    pub fn get_data(&self) -> &[u8] {
        &self.data
    }

    /// Get a mutable linear slice containing the image data in `B, G, R, A` byte order.
    ///
    /// Invalidates any cached `OsGraphics` surface.
    pub fn get_data_mut(&mut self) -> &mut [u8] {
        self.base.invalidate_graphics();
        &mut self.data
    }

    /// Read the BGRA pixel at `(x, y)`, or `None` if out of bounds.
    pub fn pixel_at(&self, x: i32, y: i32) -> Option<BgraPixel> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * BGRA_BYTES_PER_PIXEL;
        let bytes: [u8; BGRA_BYTES_PER_PIXEL] =
            self.data.get(idx..idx + BGRA_BYTES_PER_PIXEL)?.try_into().ok()?;
        Some(BgraPixel::from_bytes(bytes))
    }

    /// Write a BGRA pixel at `(x, y)`, returning `false` if out of bounds.
    pub fn set_pixel(&mut self, x: i32, y: i32, pixel: BgraPixel) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        self.base.invalidate_graphics();
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * BGRA_BYTES_PER_PIXEL;
        if let Some(dst) = self.data.get_mut(idx..idx + BGRA_BYTES_PER_PIXEL) {
            dst.copy_from_slice(&pixel.to_bytes());
            true
        } else {
            false
        }
    }

    /// Copy a rectangular region from `source` onto this bitmap.
    ///
    /// Returns `false` if `width`/`height` are negative or either the source or destination
    /// rectangle lies outside its respective bitmap bounds.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_bitmap(
        &mut self,
        source: &(impl GenericBitmap + ?Sized),
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) -> bool {
        if width < 0 || height < 0 {
            return false;
        }

        let src_width = source.width();
        let src_height = source.height();
        if src_width < 0 || src_height < 0 {
            return false;
        }

        if x_src < 0
            || y_src < 0
            || x_src.checked_add(width).map_or(true, |r| r > src_width)
            || y_src.checked_add(height).map_or(true, |b| b > src_height)
        {
            return false;
        }

        if x_dest < 0
            || y_dest < 0
            || x_dest.checked_add(width).map_or(true, |r| r > self.width)
            || y_dest.checked_add(height).map_or(true, |b| b > self.height)
        {
            return false;
        }

        let src_data = source.data();
        let Ok(required_src_bytes) = checked_bgra_byte_len(src_width, src_height) else {
            return false;
        };
        if src_data.len() < required_src_bytes {
            return false;
        }

        self.base.invalidate_graphics();

        if width == 0 || height == 0 {
            return true;
        }

        let row_bytes = (width as usize) * BGRA_BYTES_PER_PIXEL;
        let src_stride = (src_width as usize) * BGRA_BYTES_PER_PIXEL;
        let dst_stride = (self.width as usize) * BGRA_BYTES_PER_PIXEL;
        let src_x_off = (x_src as usize) * BGRA_BYTES_PER_PIXEL;
        let dst_x_off = (x_dest as usize) * BGRA_BYTES_PER_PIXEL;

        for row in 0..(height as usize) {
            let src_start = ((y_src as usize) + row) * src_stride + src_x_off;
            let dst_start = ((y_dest as usize) + row) * dst_stride + dst_x_off;
            self.data[dst_start..dst_start + row_bytes]
                .copy_from_slice(&src_data[src_start..src_start + row_bytes]);
        }

        true
    }
}

impl SkinBox for BitmapImpl {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }
}

impl GenericBitmap for BitmapImpl {
    fn data(&self) -> &[u8] {
        &self.data
    }

    fn graphics(&self) -> Option<&OsGraphics> {
        self.base.get_or_init_graphics(self)
    }

    fn nb_frames(&self) -> i32 {
        self.base.nb_frames()
    }

    fn frame_rate(&self) -> i32 {
        self.base.frame_rate()
    }

    fn nb_loops(&self) -> i32 {
        self.base.nb_loops()
    }
}

fn checked_bgra_byte_len(width: i32, height: i32) -> VlcResult<usize> {
    if width < 0 || height < 0 {
        return Err(VlcError::InvalidArg(format!(
            "negative bitmap dimensions: {width}x{height}"
        )));
    }
    let pixels = (width as u32)
        .checked_mul(height as u32)
        .ok_or(VlcError::NoMem)?;
    let bytes_u32 = pixels
        .checked_mul(BGRA_BYTES_PER_PIXEL as u32)
        .ok_or(VlcError::NoMem)?;
    usize::try_from(bytes_u32).map_err(|_| VlcError::NoMem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitmap_impl_allocates_zeroed_bgra_buffer_and_metadata() {
        let bmp = BitmapImpl::try_new(4, 3, 2, 15, 1).expect("valid bitmap");
        assert_eq!(bmp.get_width(), 4);
        assert_eq!(bmp.get_height(), 3);
        assert_eq!(bmp.nb_frames(), 2);
        assert_eq!(bmp.frame_rate(), 15);
        assert_eq!(bmp.nb_loops(), 1);
        assert_eq!(bmp.get_data().len(), 4 * 3 * BGRA_BYTES_PER_PIXEL);
        assert!(bmp.get_data().iter().all(|&b| b == 0));

        let ptr: GenericBitmapPtr = Arc::new(bmp);
        assert_eq!(ptr.width(), 4);
        assert_eq!(ptr.height(), 3);
        assert_eq!(ptr.nb_frames(), 2);
    }

    #[test]
    fn bitmap_impl_rejects_invalid_and_overflowing_dimensions() {
        assert!(matches!(
            BitmapImpl::new(-1, 4),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            BitmapImpl::new(4, -2),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            BitmapImpl::try_new(i32::MAX, i32::MAX, 1, 0, 0),
            Err(VlcError::NoMem)
        ));

        let empty = BitmapImpl::new(0, 0).expect("0x0 bitmap is allowed");
        assert!(empty.graphics().is_none());
    }

    #[test]
    fn draw_bitmap_copies_subrect_and_refreshes_cached_graphics() {
        let mut src = BitmapImpl::new(4, 4).expect("source");
        let p1 = BgraPixel::new(10, 20, 30, 255);
        let p2 = BgraPixel::new(40, 50, 60, 128);
        let p3 = BgraPixel::new(70, 80, 90, 255);
        let p4 = BgraPixel::new(100, 110, 120, 200);
        assert!(src.set_pixel(1, 1, p1));
        assert!(src.set_pixel(2, 1, p2));
        assert!(src.set_pixel(1, 2, p3));
        assert!(src.set_pixel(2, 2, p4));

        let mut dst = BitmapImpl::new(4, 4).expect("dest");
        let initial_gfx = dst.graphics().expect("cached graphics before draw");
        assert!(!initial_gfx.hit(2, 1));

        assert!(dst.draw_bitmap(&src, 1, 1, 2, 1, 2, 2));

        assert_eq!(dst.pixel_at(2, 1), Some(p1));
        assert_eq!(dst.pixel_at(3, 1), Some(p2));
        assert_eq!(dst.pixel_at(2, 2), Some(p3));
        assert_eq!(dst.pixel_at(3, 2), Some(p4));
        assert_eq!(dst.pixel_at(0, 0), Some(BgraPixel::default()));

        let refreshed_gfx = dst.graphics().expect("refreshed graphics after draw");
        assert!(refreshed_gfx.hit(2, 1));
        assert!(!refreshed_gfx.hit(0, 0));
    }

    #[test]
    fn draw_bitmap_rejects_out_of_bounds_rects() {
        let mut src = BitmapImpl::new(3, 3).expect("source");
        assert!(src.set_pixel(0, 0, BgraPixel::new(1, 2, 3, 4)));

        let mut dst = BitmapImpl::new(3, 3).expect("dest");
        assert!(!dst.draw_bitmap(&src, -1, 0, 0, 0, 1, 1));
        assert!(!dst.draw_bitmap(&src, 2, 0, 0, 0, 2, 1));
        assert!(!dst.draw_bitmap(&src, 0, 0, 2, 0, 2, 1));
        assert!(!dst.draw_bitmap(&src, 0, 0, 0, 2, 1, 2));
        assert!(!dst.draw_bitmap(&src, 0, 0, 0, 0, -1, 1));
        assert!(dst.draw_bitmap(&src, 0, 0, 0, 0, 0, 0));
        assert_eq!(dst.pixel_at(0, 0), Some(BgraPixel::default()));
    }
}
