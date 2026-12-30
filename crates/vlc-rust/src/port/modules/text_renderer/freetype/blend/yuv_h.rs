//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/blend/yuv.h`.
//!
//! Upstream provenance:
//! - Source: `modules/text_renderer/freetype/blend/yuv.h` (and `DECL_PIXEL_BLENDER*` /
//!   `DECL_BLEND_GLYPH_TO_YUVA` macros from `blend.h` / `yuv.h`)
//! - Copyright (C) 2002 - 2020 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GPL-2.0-or-later compatible as distributed by VideoLAN.

use crate::prelude::*;

/// Y (luma) plane index in a VLC YUVA `picture_t`.
pub const Y_PLANE: usize = 0;
/// U (Cb chroma) plane index in a VLC YUVA `picture_t`.
pub const U_PLANE: usize = 1;
/// V (Cr chroma) plane index in a VLC YUVA `picture_t`.
pub const V_PLANE: usize = 2;
/// Alpha plane index in a VLC YUVA `picture_t`.
pub const A_PLANE: usize = 3;

/// FourCC identifying 8-bit planar YUVA (`VLC_CODEC_YUVA`).
pub const CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

/// Single image plane (`plane_t`) used by [`Picture`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    /// Raw pixel storage (`p_pixels`).
    pub pixels: Vec<u8>,
    /// Byte stride between consecutive rows (`i_pitch`).
    pub pitch: usize,
    /// Byte stride between consecutive pixels in a row (`i_pixel_pitch`).
    pub pixel_pitch: usize,
}

impl Plane {
    /// Allocates a zero-initialized plane with the given dimensions and pixel stride.
    pub fn new(width: usize, height: usize, pixel_pitch: usize) -> VlcResult<Self> {
        if pixel_pitch == 0 {
            return Err(VlcError::InvalidArg("pixel_pitch must be non-zero".into()));
        }
        let pitch = width
            .checked_mul(pixel_pitch)
            .ok_or_else(|| VlcError::InvalidArg("plane pitch overflow".into()))?;
        let total = pitch
            .checked_mul(height)
            .ok_or_else(|| VlcError::InvalidArg("plane size overflow".into()))?;
        Ok(Self {
            pixels: vec![0u8; total],
            pitch,
            pixel_pitch,
        })
    }

    #[inline]
    fn byte_offset(&self, x: usize, y: usize) -> Option<usize> {
        let row = y.checked_mul(self.pitch)?;
        let col = x.checked_mul(self.pixel_pitch)?;
        let idx = row.checked_add(col)?;
        if idx < self.pixels.len() {
            Some(idx)
        } else {
            None
        }
    }
}

/// 4-plane YUVA picture (`picture_t`) targeted by the FreeType YUVA blenders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Planes ordered as `[Y_PLANE, U_PLANE, V_PLANE, A_PLANE]`.
    pub planes: [Plane; 4],
    /// Picture chroma FourCC.
    pub chroma: VlcFourcc,
}

impl Picture {
    /// Allocates a zero-initialized 4-plane planar YUVA picture (`pixel_pitch = 1`).
    pub fn new_yuva(width: usize, height: usize) -> VlcResult<Self> {
        Ok(Self {
            planes: [
                Plane::new(width, height, 1)?,
                Plane::new(width, height, 1)?,
                Plane::new(width, height, 1)?,
                Plane::new(width, height, 1)?,
            ],
            chroma: CODEC_YUVA,
        })
    }
}

/// Monochrome glyph bitmap (`FT_Bitmap`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlyphBitmap {
    /// Number of bitmap rows (`rows`).
    pub rows: u32,
    /// Number of pixels per row (`width`).
    pub width: u32,
    /// Byte stride between rows (`pitch`; may be negative in FreeType).
    pub pitch: i32,
    /// 8-bit grayscale coverage buffer (`buffer`).
    pub buffer: Vec<u8>,
}

/// Positioned glyph bitmap (`FT_BitmapGlyph`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapGlyph {
    /// Left-side bearing in pixels (`left`).
    pub left: i32,
    /// Top-side bearing in pixels (`top`).
    pub top: i32,
    /// Rasterized coverage bitmap (`bitmap`).
    pub bitmap: GlyphBitmap,
}

/// Converts a packed `0x00RRGGBB` (XRGB/ARGB) color into studio-range `(Y, U, V)`.
///
/// Mirrors `YUVFromXRGB` using the exact 18.13 fixed-point BT.601 coefficients:
/// - `Y  =  (0.257 * R) + (0.504 * G) + (0.098 * B) + 16`, clamped to `<= 235`
/// - `Cb = -(0.148 * R) - (0.291 * G) + (0.439 * B) + 128`, clamped to `<= 240`
/// - `Cr =  (0.439 * R) - (0.368 * G) - (0.071 * B) + 128`, clamped to `<= 240`
pub fn yuv_from_xrgb(argb: u32) -> (u8, u8, u8) {
    let red = ((argb & 0x00ff_0000) >> 16) as i32;
    let green = ((argb & 0x0000_ff00) >> 8) as i32;
    let blue = (argb & 0x0000_00ff) as i32;

    let y = (((2104 * red + 4130 * green + 802 * blue + 4096 + 131_072).abs() >> 13) as u8)
        .min(235);
    let u = (((-1214 * red + -2384 * green + 3598 * blue + 4096 + 1_048_576).abs() >> 13) as u8)
        .min(240);
    let v = (((3598 * red + -3013 * green + -585 * blue + 4096 + 1_048_576).abs() >> 13) as u8)
        .min(240);
    (y, u, v)
}

/// Fills a rectangular region `(x, y_pos, w, h)` of a YUVA [`Picture`] with `(a, y, u, v)`.
///
/// Mirrors `FillYUVAPicture` while clamping out-of-bounds coordinates safely.
#[allow(clippy::too_many_arguments)]
pub fn fill_yuva_picture(
    picture: &mut Picture,
    a: u8,
    y: u8,
    u: u8,
    v: u8,
    x: i32,
    y_pos: i32,
    w: i32,
    h: i32,
) {
    if w <= 0 || h <= 0 {
        return;
    }

    let start_x = x.max(0) as usize;
    let end_x = match x.checked_add(w) {
        Some(end) if end > 0 => end as usize,
        _ => return,
    };
    if end_x <= start_x {
        return;
    }
    let fill_cols = end_x - start_x;

    let values = [y, u, v, a];
    for (plane, &val) in picture.planes.iter_mut().zip(values.iter()) {
        let Some(fill_bytes) = fill_cols.checked_mul(plane.pixel_pitch) else {
            continue;
        };
        let Some(col_offset) = start_x.checked_mul(plane.pixel_pitch) else {
            continue;
        };

        for dy in 0..h {
            let Some(row_y) = y_pos.checked_add(dy) else {
                continue;
            };
            if row_y < 0 {
                continue;
            }
            let Some(row_start) = (row_y as usize).checked_mul(plane.pitch) else {
                break;
            };
            let Some(start) = row_start.checked_add(col_offset) else {
                continue;
            };
            if start >= plane.pixels.len() {
                break;
            }
            let end = start.saturating_add(fill_bytes).min(plane.pixels.len());
            plane.pixels[start..end].fill(val);
        }
    }
}

/// Blends a single YUVA pixel using Porter-Duff `over` compositing (`BlendYUVAPixel`).
///
/// `dst` is ordered as `[Y_PLANE, U_PLANE, V_PLANE, A_PLANE]`.
pub fn blend_yuva_pixel(dst: &mut [u8; 4], a: u8, y: u8, u: u8, v: u8, glyph_a: u8) {
    if glyph_a == 0 {
        return;
    }

    let i_an = (a as i32 * glyph_a as i32) / 255;
    let i_ao = dst[A_PLANE] as i32;

    if i_ao == 0 {
        dst[Y_PLANE] = y;
        dst[U_PLANE] = u;
        dst[V_PLANE] = v;
        dst[A_PLANE] = i_an as u8;
    } else {
        let i_ani = 255 - i_an;
        let new_a = 255 - (255 - i_ao) * i_ani / 255;
        dst[A_PLANE] = new_a as u8;
        if new_a != 0 {
            let i_aoni = i_ao * i_ani / 255;
            dst[Y_PLANE] = ((dst[Y_PLANE] as i32 * i_aoni + y as i32 * i_an) / new_a) as u8;
            dst[U_PLANE] = ((dst[U_PLANE] as i32 * i_aoni + u as i32 * i_an) / new_a) as u8;
            dst[V_PLANE] = ((dst[V_PLANE] as i32 * i_aoni + v as i32 * i_an) / new_a) as u8;
        }
    }
}

/// Blends a single YUVA pixel in knockout mode (`BlendYUVAPixelKnockout`).
///
/// Linearly interpolates destination and source `[Y, U, V, A]` by `glyph_a / 255`:
/// `Result = (Dest * (255 - Glyph) + Src * Glyph) / 255`.
pub fn blend_yuva_pixel_knockout(dst: &mut [u8; 4], a: u8, y: u8, u: u8, v: u8, glyph_a: u8) {
    if glyph_a == 0 {
        return;
    }

    let ga = glyph_a as i32;
    let inv_ga = 255 - ga;
    let i_ao = dst[A_PLANE] as i32;
    let i_an = (i_ao * inv_ga + a as i32 * ga) / 255;
    dst[A_PLANE] = i_an as u8;

    if i_an > 0 {
        dst[Y_PLANE] = ((dst[Y_PLANE] as i32 * inv_ga + y as i32 * ga) / 255) as u8;
        dst[U_PLANE] = ((dst[U_PLANE] as i32 * inv_ga + u as i32 * ga) / 255) as u8;
        dst[V_PLANE] = ((dst[V_PLANE] as i32 * inv_ga + v as i32 * ga) / 255) as u8;
    }
}

#[allow(clippy::too_many_arguments)]
fn blend_glyph_to_yuva_with<F>(
    picture: &mut Picture,
    picture_x: i32,
    picture_y: i32,
    a: u8,
    y: u8,
    u: u8,
    v: u8,
    glyph: &BitmapGlyph,
    blend_pixel: F,
) where
    F: Fn(&mut [u8; 4], u8, u8, u8, u8, u8),
{
    let pitch_src = glyph.bitmap.pitch as isize;

    for dy in 0..glyph.bitmap.rows {
        let Some(pic_y) = picture_y.checked_add(dy as i32) else {
            continue;
        };
        if pic_y < 0 {
            continue;
        }
        let src_row_offset = (dy as isize) * pitch_src;
        if src_row_offset < 0 {
            continue;
        }
        let src_row = src_row_offset as usize;
        if src_row >= glyph.bitmap.buffer.len() {
            continue;
        }

        for dx in 0..glyph.bitmap.width {
            let Some(pic_x) = picture_x.checked_add(dx as i32) else {
                continue;
            };
            if pic_x < 0 {
                continue;
            }
            let Some(&glyph_a) = glyph.bitmap.buffer.get(src_row + dx as usize) else {
                break;
            };
            if glyph_a == 0 {
                continue;
            }

            let px = pic_x as usize;
            let py = pic_y as usize;
            let (Some(o0), Some(o1), Some(o2), Some(o3)) = (
                picture.planes[0].byte_offset(px, py),
                picture.planes[1].byte_offset(px, py),
                picture.planes[2].byte_offset(px, py),
                picture.planes[3].byte_offset(px, py),
            ) else {
                continue;
            };

            let mut pixel = [
                picture.planes[0].pixels[o0],
                picture.planes[1].pixels[o1],
                picture.planes[2].pixels[o2],
                picture.planes[3].pixels[o3],
            ];
            blend_pixel(&mut pixel, a, y, u, v, glyph_a);
            picture.planes[0].pixels[o0] = pixel[0];
            picture.planes[1].pixels[o1] = pixel[1];
            picture.planes[2].pixels[o2] = pixel[2];
            picture.planes[3].pixels[o3] = pixel[3];
        }
    }
}

/// Blends `glyph` into `picture` at `(picture_x, picture_y)` using Porter-Duff compositing.
///
/// Mirrors `BlendGlyphToYUVA`.
#[allow(clippy::too_many_arguments)]
pub fn blend_glyph_to_yuva(
    picture: &mut Picture,
    picture_x: i32,
    picture_y: i32,
    a: u8,
    y: u8,
    u: u8,
    v: u8,
    glyph: &BitmapGlyph,
) {
    blend_glyph_to_yuva_with(
        picture,
        picture_x,
        picture_y,
        a,
        y,
        u,
        v,
        glyph,
        blend_yuva_pixel,
    );
}

/// Blends `glyph` into `picture` at `(picture_x, picture_y)` using knockout compositing.
///
/// Mirrors `BlendGlyphToYUVAKnockout`.
#[allow(clippy::too_many_arguments)]
pub fn blend_glyph_to_yuva_knockout(
    picture: &mut Picture,
    picture_x: i32,
    picture_y: i32,
    a: u8,
    y: u8,
    u: u8,
    v: u8,
    glyph: &BitmapGlyph,
) {
    blend_glyph_to_yuva_with(
        picture,
        picture_x,
        picture_y,
        a,
        y,
        u,
        v,
        glyph,
        blend_yuva_pixel_knockout,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_yuv_from_xrgb_primaries_and_alpha_mask() {
        assert_eq!(yuv_from_xrgb(0x0000_0000), (16, 128, 128));
        assert_eq!(yuv_from_xrgb(0xff00_0000), (16, 128, 128));
        assert_eq!(yuv_from_xrgb(0x00ff_ffff), (235, 128, 128));
        assert_eq!(yuv_from_xrgb(0x00ff_0000), (81, 90, 240));
        assert_eq!(yuv_from_xrgb(0x0000_00ff), (41, 240, 110));
    }

    #[test]
    fn test_fill_yuva_picture_rect_and_clipping() {
        let mut pic = Picture::new_yuva(4, 4).expect("4x4 YUVA allocation");
        fill_yuva_picture(&mut pic, 200, 120, 80, 160, 1, 1, 2, 2);

        let pixel_at = |pic: &Picture, x: usize, y: usize| -> [u8; 4] {
            let idx = y * 4 + x;
            [
                pic.planes[Y_PLANE].pixels[idx],
                pic.planes[U_PLANE].pixels[idx],
                pic.planes[V_PLANE].pixels[idx],
                pic.planes[A_PLANE].pixels[idx],
            ]
        };

        assert_eq!(pixel_at(&pic, 0, 0), [0, 0, 0, 0]);
        assert_eq!(pixel_at(&pic, 1, 1), [120, 80, 160, 200]);
        assert_eq!(pixel_at(&pic, 2, 2), [120, 80, 160, 200]);
        assert_eq!(pixel_at(&pic, 3, 3), [0, 0, 0, 0]);

        // Negative / empty sizes should not panic.
        fill_yuva_picture(&mut pic, 255, 235, 128, 128, -2, -2, 0, 3);
        assert_eq!(pixel_at(&pic, 0, 0), [0, 0, 0, 0]);
    }

    #[test]
    fn test_blend_yuva_pixel_and_knockout() {
        // Zero glyph alpha is a no-op.
        let mut dst = [50, 100, 150, 200];
        blend_yuva_pixel(&mut dst, 255, 200, 50, 60, 0);
        assert_eq!(dst, [50, 100, 150, 200]);

        // Transparent destination adopts source color and scaled alpha.
        let mut empty = [0, 0, 0, 0];
        blend_yuva_pixel(&mut empty, 255, 210, 90, 140, 128);
        assert_eq!(empty, [210, 90, 140, 128]);

        // Semi-transparent Porter-Duff over compositing.
        let mut over = [100, 128, 128, 128];
        blend_yuva_pixel(&mut over, 255, 200, 128, 128, 255);
        assert_eq!(over, [200, 128, 128, 255]);

        // Knockout mode with full glyph alpha replaces destination alpha & color.
        let mut ko = [50, 100, 150, 255];
        blend_yuva_pixel_knockout(&mut ko, 0, 200, 80, 90, 255);
        assert_eq!(ko[A_PLANE], 0);
        assert_eq!(ko[Y_PLANE], 50);

        let mut ko_mix = [100, 120, 140, 200];
        blend_yuva_pixel_knockout(&mut ko_mix, 100, 200, 120, 140, 255);
        assert_eq!(ko_mix, [200, 120, 140, 100]);
    }

    #[test]
    fn test_blend_glyph_to_yuva_and_knockout() {
        let mut pic = Picture::new_yuva(4, 4).expect("4x4 YUVA allocation");
        fill_yuva_picture(&mut pic, 255, 50, 128, 128, 0, 0, 4, 4);

        let glyph = BitmapGlyph {
            left: 0,
            top: 0,
            bitmap: GlyphBitmap {
                rows: 2,
                width: 2,
                pitch: 2,
                buffer: vec![0, 255, 128, 255],
            },
        };

        blend_glyph_to_yuva(&mut pic, 1, 1, 255, 220, 100, 160, &glyph);
        // (1, 1) had coverage 0 -> untouched
        assert_eq!(pic.planes[Y_PLANE].pixels[1 * 4 + 1], 50);
        // (2, 1) had coverage 255 -> full foreground
        assert_eq!(pic.planes[Y_PLANE].pixels[1 * 4 + 2], 220);
        assert_eq!(pic.planes[U_PLANE].pixels[1 * 4 + 2], 100);
        assert_eq!(pic.planes[V_PLANE].pixels[1 * 4 + 2], 160);
        // (1, 2) had coverage 128 -> blended mid-value
        let blended_y = pic.planes[Y_PLANE].pixels[2 * 4 + 1];
        assert!(blended_y > 50 && blended_y < 220);

        // Knockout with alpha=0 clears destination alpha where coverage=255.
        blend_glyph_to_yuva_knockout(&mut pic, 1, 1, 0, 0, 128, 128, &glyph);
        assert_eq!(pic.planes[A_PLANE].pixels[1 * 4 + 2], 0);
        assert_eq!(pic.planes[A_PLANE].pixels[1 * 4 + 1], 255);
    }
}
