//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/blend/rgb.h`.
//!
//! Copyright (C) 2002 - 2020 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation, Inc.,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;

/// Channel byte offsets within a 4-byte packed RGB+Alpha pixel.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct RgbChannelLayout {
    /// Byte offset of the alpha channel (`APOS`).
    pub a: usize,
    /// Byte offset of the red channel (`XPOS`).
    pub x: usize,
    /// Byte offset of the green channel (`YPOS`).
    pub y: usize,
    /// Byte offset of the blue channel (`ZPOS`).
    pub z: usize,
}

impl RgbChannelLayout {
    /// Packed `RGBA` layout (`R=0, G=1, B=2, A=3`).
    pub const RGBA: Self = Self { a: 3, x: 0, y: 1, z: 2 };
    /// Packed `ARGB` layout (`A=0, R=1, G=2, B=3`).
    pub const ARGB: Self = Self { a: 0, x: 1, y: 2, z: 3 };
}

/// Supported 32-bit RGB pixel formats for FreeType glyph blending.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RgbPixelFormat {
    Rgba,
    Argb,
}

impl RgbPixelFormat {
    /// Returns the byte channel offsets for this pixel format.
    pub const fn layout(self) -> RgbChannelLayout {
        match self {
            Self::Rgba => RgbChannelLayout::RGBA,
            Self::Argb => RgbChannelLayout::ARGB,
        }
    }
}

/// A single planar image buffer (`plane_t` equivalent for packed 32-bit RGB).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
}

impl PicturePlane {
    /// Creates a zero-initialized plane buffer for `height` rows of `pitch` bytes.
    pub fn new(pitch: usize, height: usize) -> VlcResult<Self> {
        let len = pitch
            .checked_mul(height)
            .ok_or_else(|| VlcError::InvalidArg("plane byte size overflow".into()))?;
        Ok(Self {
            pixels: vec![0u8; len],
            pitch,
        })
    }
}

/// Picture container holding one or more planes (`picture_t` equivalent).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub planes: Vec<PicturePlane>,
}

impl Picture {
    /// Allocates a single-plane 32-bit (`width * 4` stride) picture initialized to zero.
    pub fn new_packed_rgba(width: usize, height: usize) -> VlcResult<Self> {
        let pitch = width
            .checked_mul(4)
            .ok_or_else(|| VlcError::InvalidArg("picture width overflow".into()))?;
        Ok(Self {
            planes: vec![PicturePlane::new(pitch, height)?],
        })
    }

    /// Wraps an existing plane buffer and row pitch as a single-plane picture.
    pub fn from_plane(pixels: Vec<u8>, pitch: usize) -> Self {
        Self {
            planes: vec![PicturePlane { pixels, pitch }],
        }
    }
}

/// Grayscale 8-bit glyph bitmap (`FT_BitmapGlyph` bitmap view).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct BitmapGlyph<'a> {
    pub buffer: &'a [u8],
    pub pitch: usize,
    pub rows: usize,
    pub width: usize,
}

impl<'a> BitmapGlyph<'a> {
    /// Creates a validated glyph bitmap view.
    pub fn new(buffer: &'a [u8], width: usize, rows: usize, pitch: usize) -> VlcResult<Self> {
        if rows > 0 && width > 0 {
            if pitch < width {
                return Err(VlcError::InvalidArg(
                    "glyph bitmap pitch must be at least width".into(),
                ));
            }
            let required = (rows - 1)
                .checked_mul(pitch)
                .and_then(|v| v.checked_add(width))
                .ok_or_else(|| VlcError::InvalidArg("glyph bitmap size overflow".into()))?;
            if buffer.len() < required {
                return Err(VlcError::InvalidArg(
                    "glyph bitmap buffer smaller than rows * pitch".into(),
                ));
            }
        }
        Ok(Self {
            buffer,
            pitch,
            rows,
            width,
        })
    }
}

/// Extracts `(r, g, b)` components from a packed `0xAARRGGBB` / `0x00RRGGBB` value.
///
/// Mirrors `RGBFromXRGB` in `modules/text_renderer/freetype/blend/rgb.h`.
#[inline]
pub const fn rgb_from_xrgb(argb: u32) -> (u8, u8, u8) {
    let r = ((argb & 0x00ff_0000) >> 16) as u8;
    let g = ((argb & 0x0000_ff00) >> 8) as u8;
    let b = (argb & 0x0000_00ff) as u8;
    (r, g, b)
}

/// Blends a single pixel with standard Porter-Duff over compositing (`DECL_PIXEL_BLENDER`).
#[inline]
pub fn blend_pixel_with_layout(
    dst: &mut [u8; 4],
    layout: RgbChannelLayout,
    a: i32,
    x: i32,
    y: i32,
    z: i32,
    glyph_a: i32,
) {
    if glyph_a == 0 {
        return;
    }

    let i_an = a * glyph_a / 255;
    let i_ao = dst[layout.a] as i32;

    if i_ao == 0 {
        dst[layout.x] = x as u8;
        dst[layout.y] = y as u8;
        dst[layout.z] = z as u8;
        dst[layout.a] = i_an as u8;
    } else {
        let i_ani = 255 - i_an;
        let new_a = (255 - (255 - i_ao) * i_ani / 255) as u8;
        dst[layout.a] = new_a;
        let dst_a = new_a as i32;
        if dst_a != 0 {
            let i_aoni = i_ao * i_ani / 255;
            dst[layout.x] = ((dst[layout.x] as i32 * i_aoni + x * i_an) / dst_a) as u8;
            dst[layout.y] = ((dst[layout.y] as i32 * i_aoni + y * i_an) / dst_a) as u8;
            dst[layout.z] = ((dst[layout.z] as i32 * i_aoni + z * i_an) / dst_a) as u8;
        }
    }
}

/// Blends a single pixel using knockout interpolation (`DECL_PIXEL_BLENDER_KNOCKOUT`).
#[inline]
pub fn blend_pixel_knockout_with_layout(
    dst: &mut [u8; 4],
    layout: RgbChannelLayout,
    a: i32,
    x: i32,
    y: i32,
    z: i32,
    glyph_a: i32,
) {
    if glyph_a == 0 {
        return;
    }

    let i_ao = dst[layout.a] as i32;
    let i_an = (i_ao * (255 - glyph_a) + a * glyph_a) / 255;
    dst[layout.a] = i_an as u8;

    if i_an > 0 {
        let inv_glyph = 255 - glyph_a;
        dst[layout.x] = ((dst[layout.x] as i32 * inv_glyph + x * glyph_a) / 255) as u8;
        dst[layout.y] = ((dst[layout.y] as i32 * inv_glyph + y * glyph_a) / 255) as u8;
        dst[layout.z] = ((dst[layout.z] as i32 * inv_glyph + z * glyph_a) / 255) as u8;
    }
}

/// Blends a single `RGBA` pixel (`BlendRGBAPixel`).
#[inline]
pub fn blend_rgba_pixel(dst: &mut [u8; 4], a: i32, r: i32, g: i32, b: i32, glyph_a: i32) {
    blend_pixel_with_layout(dst, RgbChannelLayout::RGBA, a, r, g, b, glyph_a);
}

/// Blends a single `ARGB` pixel (`BlendARGBPixel`).
#[inline]
pub fn blend_argb_pixel(dst: &mut [u8; 4], a: i32, r: i32, g: i32, b: i32, glyph_a: i32) {
    blend_pixel_with_layout(dst, RgbChannelLayout::ARGB, a, r, g, b, glyph_a);
}

/// Blends a single `RGBA` pixel in knockout mode (`BlendRGBAPixelKnockout`).
#[inline]
pub fn blend_rgba_pixel_knockout(dst: &mut [u8; 4], a: i32, r: i32, g: i32, b: i32, glyph_a: i32) {
    blend_pixel_knockout_with_layout(dst, RgbChannelLayout::RGBA, a, r, g, b, glyph_a);
}

/// Blends a single `ARGB` pixel in knockout mode (`BlendARGBPixelKnockout`).
#[inline]
pub fn blend_argb_pixel_knockout(dst: &mut [u8; 4], a: i32, r: i32, g: i32, b: i32, glyph_a: i32) {
    blend_pixel_knockout_with_layout(dst, RgbChannelLayout::ARGB, a, r, g, b, glyph_a);
}

/// Fills a rectangular region `(x, y, w, h)` in plane 0 with `(a, r, g, b)`.
pub fn fill_picture_with_layout(
    picture: &mut Picture,
    layout: RgbChannelLayout,
    a: i32,
    r: i32,
    g: i32,
    b: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> VlcResult<()> {
    if w <= 0 || h <= 0 {
        return Ok(());
    }
    if x < 0 || y < 0 {
        return Err(VlcError::InvalidArg(
            "fill coordinates must be non-negative".into(),
        ));
    }

    let plane = picture
        .planes
        .first_mut()
        .ok_or_else(|| VlcError::InvalidArg("picture has no plane 0".into()))?;

    let x_u = x as usize;
    let y_u = y as usize;
    let w_u = w as usize;
    let h_u = h as usize;
    let row_bytes = w_u
        .checked_mul(4)
        .ok_or_else(|| VlcError::InvalidArg("fill width byte overflow".into()))?;
    let x_bytes = x_u
        .checked_mul(4)
        .ok_or_else(|| VlcError::InvalidArg("fill x byte overflow".into()))?;
    let start_offset = y_u
        .checked_mul(plane.pitch)
        .and_then(|v| v.checked_add(x_bytes))
        .ok_or_else(|| VlcError::InvalidArg("fill start offset overflow".into()))?;
    let last_row_end = (y_u + h_u - 1)
        .checked_mul(plane.pitch)
        .and_then(|v| v.checked_add(x_bytes))
        .and_then(|v| v.checked_add(row_bytes))
        .ok_or_else(|| VlcError::InvalidArg("fill end offset overflow".into()))?;

    if last_row_end > plane.pixels.len() {
        return Err(VlcError::InvalidArg(
            "fill rectangle exceeds plane 0 buffer bounds".into(),
        ));
    }

    // Fast path matching `unlikely(a == 0 || (a == r && b == g && r == g))` in rgb.h.
    if a == 0 || (a == r && b == g && r == g) {
        let fill_byte = a as u8;
        if x_u == 0 && row_bytes == plane.pitch {
            plane.pixels[start_offset..start_offset + h_u * plane.pitch].fill(fill_byte);
        } else {
            for dy in 0..h_u {
                let row_start = start_offset + dy * plane.pitch;
                plane.pixels[row_start..row_start + row_bytes].fill(fill_byte);
            }
        }
        return Ok(());
    }

    let a_u8 = a as u8;
    let r_u8 = r as u8;
    let g_u8 = g as u8;
    let b_u8 = b as u8;

    for dy in 0..h_u {
        let row_start = start_offset + dy * plane.pitch;
        let row = &mut plane.pixels[row_start..row_start + row_bytes];
        for px in row.chunks_exact_mut(4) {
            px[layout.x] = r_u8;
            px[layout.y] = g_u8;
            px[layout.z] = b_u8;
            px[layout.a] = a_u8;
        }
    }

    Ok(())
}

/// Fills a rectangular region of an `RGBA` picture (`FillRGBAPicture`).
pub fn fill_rgba_picture(
    picture: &mut Picture,
    a: i32,
    r: i32,
    g: i32,
    b: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> VlcResult<()> {
    fill_picture_with_layout(picture, RgbChannelLayout::RGBA, a, r, g, b, x, y, w, h)
}

/// Fills a rectangular region of an `ARGB` picture (`FillARGBPicture`).
pub fn fill_argb_picture(
    picture: &mut Picture,
    a: i32,
    r: i32,
    g: i32,
    b: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> VlcResult<()> {
    fill_picture_with_layout(picture, RgbChannelLayout::ARGB, a, r, g, b, x, y, w, h)
}

/// Blends an 8-bit glyph bitmap onto plane 0 of `picture` at `(picture_x, picture_y)`.
fn blend_glyph_with_layout<F>(
    picture: &mut Picture,
    picture_x: i32,
    picture_y: i32,
    a: i32,
    x: i32,
    y: i32,
    z: i32,
    glyph: &BitmapGlyph<'_>,
    layout: RgbChannelLayout,
    blend_pixel: F,
) -> VlcResult<()>
where
    F: Fn(&mut [u8; 4], RgbChannelLayout, i32, i32, i32, i32, i32),
{
    if glyph.rows == 0 || glyph.width == 0 {
        return Ok(());
    }
    if picture_x < 0 || picture_y < 0 {
        return Err(VlcError::InvalidArg(
            "destination glyph coordinates must be non-negative".into(),
        ));
    }
    if glyph.pitch < glyph.width {
        return Err(VlcError::InvalidArg(
            "glyph bitmap pitch must be at least width".into(),
        ));
    }
    let src_required = (glyph.rows - 1)
        .checked_mul(glyph.pitch)
        .and_then(|v| v.checked_add(glyph.width))
        .ok_or_else(|| VlcError::InvalidArg("glyph buffer size overflow".into()))?;
    if glyph.buffer.len() < src_required {
        return Err(VlcError::InvalidArg(
            "glyph bitmap buffer smaller than rows * pitch".into(),
        ));
    }

    let plane = picture
        .planes
        .first_mut()
        .ok_or_else(|| VlcError::InvalidArg("picture has no plane 0".into()))?;

    let px_u = picture_x as usize;
    let py_u = picture_y as usize;
    let row_bytes = glyph
        .width
        .checked_mul(4)
        .ok_or_else(|| VlcError::InvalidArg("glyph width byte overflow".into()))?;
    let x_bytes = px_u
        .checked_mul(4)
        .ok_or_else(|| VlcError::InvalidArg("picture x byte overflow".into()))?;
    let dst_start = py_u
        .checked_mul(plane.pitch)
        .and_then(|v| v.checked_add(x_bytes))
        .ok_or_else(|| VlcError::InvalidArg("destination start offset overflow".into()))?;
    let dst_end = (py_u + glyph.rows - 1)
        .checked_mul(plane.pitch)
        .and_then(|v| v.checked_add(x_bytes))
        .and_then(|v| v.checked_add(row_bytes))
        .ok_or_else(|| VlcError::InvalidArg("destination end offset overflow".into()))?;

    if dst_end > plane.pixels.len() {
        return Err(VlcError::InvalidArg(
            "blended glyph exceeds plane 0 buffer bounds".into(),
        ));
    }

    for dy in 0..glyph.rows {
        let src_start = dy * glyph.pitch;
        let src_row = &glyph.buffer[src_start..src_start + glyph.width];
        let dst_row_start = dst_start + dy * plane.pitch;
        let dst_row = &mut plane.pixels[dst_row_start..dst_row_start + row_bytes];

        for (dst_chunk, &glyph_a) in dst_row.chunks_exact_mut(4).zip(src_row.iter()) {
            let dst_px: &mut [u8; 4] = dst_chunk
                .try_into()
                .map_err(|_| VlcError::Generic("invalid 4-byte pixel chunk".into()))?;
            blend_pixel(dst_px, layout, a, x, y, z, glyph_a as i32);
        }
    }

    Ok(())
}

/// Blends an 8-bit glyph bitmap onto an `RGBA` picture (`BlendGlyphToRGBA`).
pub fn blend_glyph_to_rgba(
    picture: &mut Picture,
    picture_x: i32,
    picture_y: i32,
    a: i32,
    r: i32,
    g: i32,
    b: i32,
    glyph: &BitmapGlyph<'_>,
) -> VlcResult<()> {
    blend_glyph_with_layout(
        picture,
        picture_x,
        picture_y,
        a,
        r,
        g,
        b,
        glyph,
        RgbChannelLayout::RGBA,
        blend_pixel_with_layout,
    )
}

/// Blends an 8-bit glyph bitmap onto an `ARGB` picture (`BlendGlyphToARGB`).
pub fn blend_glyph_to_argb(
    picture: &mut Picture,
    picture_x: i32,
    picture_y: i32,
    a: i32,
    r: i32,
    g: i32,
    b: i32,
    glyph: &BitmapGlyph<'_>,
) -> VlcResult<()> {
    blend_glyph_with_layout(
        picture,
        picture_x,
        picture_y,
        a,
        r,
        g,
        b,
        glyph,
        RgbChannelLayout::ARGB,
        blend_pixel_with_layout,
    )
}

/// Blends an 8-bit glyph bitmap onto an `RGBA` picture in knockout mode (`BlendGlyphToRGBAKnockout`).
pub fn blend_glyph_to_rgba_knockout(
    picture: &mut Picture,
    picture_x: i32,
    picture_y: i32,
    a: i32,
    r: i32,
    g: i32,
    b: i32,
    glyph: &BitmapGlyph<'_>,
) -> VlcResult<()> {
    blend_glyph_with_layout(
        picture,
        picture_x,
        picture_y,
        a,
        r,
        g,
        b,
        glyph,
        RgbChannelLayout::RGBA,
        blend_pixel_knockout_with_layout,
    )
}

/// Blends an 8-bit glyph bitmap onto an `ARGB` picture in knockout mode (`BlendGlyphToARGBKnockout`).
pub fn blend_glyph_to_argb_knockout(
    picture: &mut Picture,
    picture_x: i32,
    picture_y: i32,
    a: i32,
    r: i32,
    g: i32,
    b: i32,
    glyph: &BitmapGlyph<'_>,
) -> VlcResult<()> {
    blend_glyph_with_layout(
        picture,
        picture_x,
        picture_y,
        a,
        r,
        g,
        b,
        glyph,
        RgbChannelLayout::ARGB,
        blend_pixel_knockout_with_layout,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_rgb_from_xrgb() {
        assert_eq!(rgb_from_xrgb(0xFF12_3456), (0x12, 0x34, 0x56));
        assert_eq!(rgb_from_xrgb(0x00AB_CDEF), (0xAB, 0xCD, 0xEF));
        assert_eq!(rgb_from_xrgb(0x0000_0000), (0, 0, 0));
        assert_eq!(rgb_from_xrgb(0xFFFF_FFFF), (255, 255, 255));
    }

    #[test]
    fn fills_rgba_and_argb_rectangles_and_fast_paths() {
        let mut rgba = Picture::new_packed_rgba(4, 3).unwrap();
        fill_rgba_picture(&mut rgba, 200, 10, 20, 30, 1, 1, 2, 1).unwrap();
        // Pixel (0, 1) untouched; (1, 1) and (2, 1) filled; (3, 1) untouched.
        assert_eq!(&rgba.planes[0].pixels[16..20], &[0, 0, 0, 0]);
        assert_eq!(&rgba.planes[0].pixels[20..28], &[10, 20, 30, 200, 10, 20, 30, 200]);
        assert_eq!(&rgba.planes[0].pixels[28..32], &[0, 0, 0, 0]);

        // Fast path: uniform value (a == r == g == b) across full rows.
        fill_rgba_picture(&mut rgba, 0x77, 0x77, 0x77, 0x77, 0, 0, 4, 3).unwrap();
        assert!(rgba.planes[0].pixels.iter().all(|&b| b == 0x77));

        // Fast path: zero alpha clear.
        fill_argb_picture(&mut rgba, 0, 10, 20, 30, 0, 0, 4, 3).unwrap();
        assert!(rgba.planes[0].pixels.iter().all(|&b| b == 0));

        // ARGB channel order.
        let mut argb = Picture::new_packed_rgba(2, 1).unwrap();
        fill_argb_picture(&mut argb, 255, 11, 22, 33, 0, 0, 2, 1).unwrap();
        assert_eq!(&argb.planes[0].pixels, &[255, 11, 22, 33, 255, 11, 22, 33]);
    }

    #[test]
    fn blends_pixels_standard_and_knockout() {
        // Blend onto transparent background (i_ao == 0).
        let mut px = [0u8; 4];
        blend_rgba_pixel(&mut px, 255, 100, 150, 200, 0);
        assert_eq!(px, [0, 0, 0, 0]);

        blend_rgba_pixel(&mut px, 255, 100, 150, 200, 128);
        assert_eq!(px, [100, 150, 200, 128]);

        // Blend onto opaque pixel in ARGB.
        let mut argb_px = [255, 0, 0, 255];
        blend_argb_pixel(&mut argb_px, 255, 255, 0, 0, 255);
        assert_eq!(argb_px, [255, 255, 0, 0]);

        // Knockout interpolation: halfway between dst(a=100, r=200) and src(a=200, r=0) at glyph_a=128.
        let mut ko = [200, 0, 0, 100];
        blend_rgba_pixel_knockout(&mut ko, 200, 0, 0, 0, 128);
        let expected_a = ((100 * 127 + 200 * 128) / 255) as u8;
        let expected_r = ((200 * 127) / 255) as u8;
        assert_eq!(ko, [expected_r, 0, 0, expected_a]);
    }

    #[test]
    fn blends_glyph_bitmaps_with_pitch_and_offset() {
        // 3x2 glyph stored with pitch = 4 (1 byte padding per row).
        let glyph_buf = [
            0u8, 255, 128, 99, // row 0 (last byte is padding)
            255, 0, 64, 99, // row 1
        ];
        let glyph = BitmapGlyph::new(&glyph_buf, 3, 2, 4).unwrap();

        let mut pic = Picture::new_packed_rgba(5, 4).unwrap();
        blend_glyph_to_rgba(&mut pic, 1, 1, 255, 40, 80, 120, &glyph).unwrap();

        // Check row 1 of picture at x = 1, 2, 3.
        let pitch = pic.planes[0].pitch;
        let r1 = &pic.planes[0].pixels[pitch + 4..pitch + 16];
        assert_eq!(&r1[0..4], &[0, 0, 0, 0]);
        assert_eq!(&r1[4..8], &[40, 80, 120, 255]);
        assert_eq!(&r1[8..12], &[40, 80, 120, 128]);

        // Knockout mode onto filled ARGB surface.
        let mut argb_pic = Picture::new_packed_rgba(4, 3).unwrap();
        fill_argb_picture(&mut argb_pic, 255, 200, 200, 200, 0, 0, 4, 3).unwrap();
        blend_glyph_to_argb_knockout(&mut argb_pic, 0, 0, 0, 0, 0, 0, &glyph).unwrap();
        // Top-left (glyph_a = 0) stays opaque white; (1, 0) (glyph_a = 255) is knocked out to alpha 0.
        assert_eq!(&argb_pic.planes[0].pixels[0..4], &[255, 200, 200, 200]);
        assert_eq!(argb_pic.planes[0].pixels[4], 0);
    }

    #[test]
    fn rejects_out_of_bounds_inputs_safely() {
        let mut pic = Picture::new_packed_rgba(2, 2).unwrap();
        assert!(matches!(
            fill_rgba_picture(&mut pic, 255, 1, 2, 3, -1, 0, 1, 1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            fill_rgba_picture(&mut pic, 255, 1, 2, 3, 1, 1, 2, 1),
            Err(VlcError::InvalidArg(_))
        ));
        let buf = [255u8; 4];
        let glyph = BitmapGlyph::new(&buf, 2, 2, 2).unwrap();
        assert!(matches!(
            blend_glyph_to_rgba(&mut pic, 1, 1, 255, 10, 20, 30, &glyph),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
