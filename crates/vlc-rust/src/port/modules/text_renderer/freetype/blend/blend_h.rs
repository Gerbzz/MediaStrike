//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/blend/blend.h`.
//!
//! Copyright (C) 2002 - 2020 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).
//!
//! Provides pixel blending primitives (Porter-Duff over and knockout modes),
//! drawing function dispatch types, and underline/strikeout line blending for
//! the FreeType text renderer.

use crate::prelude::*;

/// Bitmap backing a rendered FreeType glyph (`FT_Bitmap`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GlyphBitmap {
    /// Width of the bitmap in pixels.
    pub width: i32,
    /// Number of bitmap rows.
    pub rows: i32,
    /// Row stride in bytes.
    pub pitch: i32,
    /// Raw grayscale or RGBA glyph pixels.
    pub buffer: Vec<u8>,
}

/// Positioned rasterized glyph (`FT_BitmapGlyph`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FtBitmapGlyph {
    /// Horizontal bearing offset from pen position in pixels.
    pub left: i32,
    /// Vertical bearing offset from baseline in pixels.
    pub top: i32,
    /// Glyph pixel bitmap.
    pub bitmap: GlyphBitmap,
}

/// Positioned character with underline/strikethrough metrics (`line_character_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineCharacter {
    /// Rendered bitmap glyph for this character.
    pub glyph: FtBitmapGlyph,
    /// Vertical offset of the decoration line relative to the picture origin.
    pub line_offset: i32,
    /// Thickness of the decoration line in pixels.
    pub line_thickness: i32,
}

/// Single picture plane buffer (`plane_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlaneBuffer {
    /// Pixel data for this plane.
    pub pixels: Vec<u8>,
    /// Bytes per row (`i_pitch`).
    pub pitch: usize,
    /// Number of rows (`i_lines`).
    pub lines: usize,
}

impl PlaneBuffer {
    /// Creates a zero-initialized plane buffer with `pitch * lines` bytes.
    pub fn new(pitch: usize, lines: usize) -> Self {
        Self {
            pixels: vec![0; pitch.saturating_mul(lines)],
            pitch,
            lines,
        }
    }
}

/// Picture surface passed to FreeType blend and fill callbacks (`picture_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlendPicture {
    /// Pixel chroma fourcc (`format.i_chroma`).
    pub format: VlcFourcc,
    /// Image planes (`p[PICTURE_PLANE_MAX]`).
    pub planes: Vec<PlaneBuffer>,
}

impl BlendPicture {
    /// Creates a new `BlendPicture` with the given chroma format and planes.
    pub fn new(format: VlcFourcc, planes: Vec<PlaneBuffer>) -> Self {
        Self { format, planes }
    }
}

/// Callback that blends a single `FtBitmapGlyph` onto a `BlendPicture` (`ft_glyph_blender`).
pub type FtGlyphBlender =
    fn(picture: &mut BlendPicture, x: i32, y: i32, a: i32, c1: i32, c2: i32, c3: i32, glyph: &FtBitmapGlyph);

/// Callback that fills an axis-aligned rectangle on a `BlendPicture` (`ft_surface_filler`).
pub type FtSurfaceFiller =
    fn(picture: &mut BlendPicture, a: i32, c1: i32, c2: i32, c3: i32, x: i32, y: i32, width: i32, height: i32);

/// Callback that extracts 3 color components from a packed 32-bit color (`ft_components_extractor`).
pub type FtComponentsExtractor = fn(color: u32, c1: &mut u8, c2: &mut u8, c3: &mut u8);

/// Chroma-specific FreeType drawing dispatch table (`ft_drawing_functions`).
#[derive(Copy, Clone)]
pub struct FtDrawingFunctions {
    /// Extracts three color components (`RGB` or `YUV`) from a packed `0xRRGGBB` value.
    pub extract: FtComponentsExtractor,
    /// Fills a solid/alpha-blended rectangle on the target picture.
    pub fill: FtSurfaceFiller,
    /// Blends a rasterized glyph onto the target picture.
    pub blend: FtGlyphBlender,
}

/// Plane and byte-offset coordinates for an `AXYZ` pixel (mirrors the macro parameters
/// `APOS, XPOS, YPOS, ZPOS, APLANE, XPLANE, YPLANE, ZPLANE` in `DECL_PIXEL_BLENDER`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PixelPlaneLayout {
    pub a_plane: usize,
    pub a_pos: usize,
    pub x_plane: usize,
    pub x_pos: usize,
    pub y_plane: usize,
    pub y_pos: usize,
    pub z_plane: usize,
    pub z_pos: usize,
}

impl PixelPlaneLayout {
    /// Creates an explicit `PixelPlaneLayout` for arbitrary planar or packed layouts.
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        a_plane: usize,
        a_pos: usize,
        x_plane: usize,
        x_pos: usize,
        y_plane: usize,
        y_pos: usize,
        z_plane: usize,
        z_pos: usize,
    ) -> Self {
        Self {
            a_plane,
            a_pos,
            x_plane,
            x_pos,
            y_plane,
            y_pos,
            z_plane,
            z_pos,
        }
    }

    /// Creates a planar layout where each component resides at offset `0` of its own plane.
    pub const fn planar(a_plane: usize, x_plane: usize, y_plane: usize, z_plane: usize) -> Self {
        Self::new(a_plane, 0, x_plane, 0, y_plane, 0, z_plane, 0)
    }

    /// Creates a packed single-plane layout with per-component byte offsets.
    pub const fn packed(plane: usize, a_pos: usize, x_pos: usize, y_pos: usize, z_pos: usize) -> Self {
        Self::new(plane, a_pos, plane, x_pos, plane, y_pos, plane, z_pos)
    }
}

#[inline]
fn validate_layout(dst: &[&mut [u8]], layout: &PixelPlaneLayout) -> VlcResult<()> {
    let coords = [
        (layout.a_plane, layout.a_pos),
        (layout.x_plane, layout.x_pos),
        (layout.y_plane, layout.y_pos),
        (layout.z_plane, layout.z_pos),
    ];
    for (plane, pos) in coords {
        let slice = dst.get(plane).ok_or_else(|| {
            VlcError::InvalidArg(format!("pixel plane index {plane} out of bounds (len {})", dst.len()))
        })?;
        if pos >= slice.len() {
            return Err(VlcError::InvalidArg(format!(
                "pixel offset {pos} out of bounds for plane {plane} (len {})",
                slice.len()
            )));
        }
    }
    Ok(())
}

/// Blends a single pixel in standard alpha-over mode (`DECL_PIXEL_BLENDER` / `Blend<name>Pixel`).
///
/// Each element of `dst` corresponds to a plane slice positioned at the target pixel.
#[inline]
pub fn blend_pixel(
    dst: &mut [&mut [u8]],
    layout: &PixelPlaneLayout,
    a: i32,
    x: i32,
    y: i32,
    z: i32,
    glyph_a: i32,
) -> VlcResult<()> {
    if glyph_a == 0 {
        return Ok(());
    }
    validate_layout(dst, layout)?;

    let i_an = a * glyph_a / 255;
    let i_ao = i32::from(dst[layout.a_plane][layout.a_pos]);

    if i_ao == 0 {
        dst[layout.x_plane][layout.x_pos] = x.clamp(0, 255) as u8;
        dst[layout.y_plane][layout.y_pos] = y.clamp(0, 255) as u8;
        dst[layout.z_plane][layout.z_pos] = z.clamp(0, 255) as u8;
        dst[layout.a_plane][layout.a_pos] = i_an.clamp(0, 255) as u8;
    } else {
        let i_ani = 255 - i_an;
        let new_a = (255 - (255 - i_ao) * i_ani / 255).clamp(0, 255) as u8;
        dst[layout.a_plane][layout.a_pos] = new_a;

        let dst_a = i32::from(new_a);
        if dst_a != 0 {
            let i_aoni = i_ao * i_ani / 255;
            let blend_chan = |old: u8, src: i32| -> u8 {
                ((i32::from(old) * i_aoni + src * i_an) / dst_a).clamp(0, 255) as u8
            };
            dst[layout.x_plane][layout.x_pos] = blend_chan(dst[layout.x_plane][layout.x_pos], x);
            dst[layout.y_plane][layout.y_pos] = blend_chan(dst[layout.y_plane][layout.y_pos], y);
            dst[layout.z_plane][layout.z_pos] = blend_chan(dst[layout.z_plane][layout.z_pos], z);
        }
    }

    Ok(())
}

/// Blends a single pixel in knockout mode (`DECL_PIXEL_BLENDER_KNOCKOUT` /
/// `Blend<name>PixelKnockout`), interpolating destination and source by `glyph_a`.
#[inline]
pub fn blend_pixel_knockout(
    dst: &mut [&mut [u8]],
    layout: &PixelPlaneLayout,
    a: i32,
    x: i32,
    y: i32,
    z: i32,
    glyph_a: i32,
) -> VlcResult<()> {
    if glyph_a == 0 {
        return Ok(());
    }
    validate_layout(dst, layout)?;

    let i_ao = i32::from(dst[layout.a_plane][layout.a_pos]);
    // Knockout Mode: Interpolate between Source and Dest based on glyph shape
    // Result = (Dest * (255 - Glyph) + Src * Glyph) / 255
    let i_an = (i_ao * (255 - glyph_a) + a * glyph_a) / 255;
    dst[layout.a_plane][layout.a_pos] = i_an.clamp(0, 255) as u8;

    if i_an > 0 {
        let inv_glyph = 255 - glyph_a;
        let interp_chan = |old: u8, src: i32| -> u8 {
            ((i32::from(old) * inv_glyph + src * glyph_a) / 255).clamp(0, 255) as u8
        };
        dst[layout.x_plane][layout.x_pos] = interp_chan(dst[layout.x_plane][layout.x_pos], x);
        dst[layout.y_plane][layout.y_pos] = interp_chan(dst[layout.y_plane][layout.y_pos], y);
        dst[layout.z_plane][layout.z_pos] = interp_chan(dst[layout.z_plane][layout.z_pos], z);
    }

    Ok(())
}

/// Declares a specialized pixel blender function matching C `DECL_PIXEL_BLENDER`.
#[macro_export]
macro_rules! decl_pixel_blender {
    (
        $fn_name:ident,
        $apos:expr,
        $xpos:expr,
        $ypos:expr,
        $zpos:expr,
        $aplane:expr,
        $xplane:expr,
        $yplane:expr,
        $zplane:expr
    ) => {
        #[inline]
        pub fn $fn_name(
            dst: &mut [&mut [u8]],
            a: i32,
            x: i32,
            y: i32,
            z: i32,
            glyph_a: i32,
        ) -> $crate::prelude::VlcResult<()> {
            const LAYOUT: $crate::port::modules::text_renderer::freetype::blend::blend_h::PixelPlaneLayout =
                $crate::port::modules::text_renderer::freetype::blend::blend_h::PixelPlaneLayout::new(
                    $aplane, $apos, $xplane, $xpos, $yplane, $ypos, $zplane, $zpos,
                );
            $crate::port::modules::text_renderer::freetype::blend::blend_h::blend_pixel(
                dst, &LAYOUT, a, x, y, z, glyph_a,
            )
        }
    };
}

/// Declares a specialized knockout pixel blender function matching C `DECL_PIXEL_BLENDER_KNOCKOUT`.
#[macro_export]
macro_rules! decl_pixel_blender_knockout {
    (
        $fn_name:ident,
        $apos:expr,
        $xpos:expr,
        $ypos:expr,
        $zpos:expr,
        $aplane:expr,
        $xplane:expr,
        $yplane:expr,
        $zplane:expr
    ) => {
        #[inline]
        pub fn $fn_name(
            dst: &mut [&mut [u8]],
            a: i32,
            x: i32,
            y: i32,
            z: i32,
            glyph_a: i32,
        ) -> $crate::prelude::VlcResult<()> {
            const LAYOUT: $crate::port::modules::text_renderer::freetype::blend::blend_h::PixelPlaneLayout =
                $crate::port::modules::text_renderer::freetype::blend::blend_h::PixelPlaneLayout::new(
                    $aplane, $apos, $xplane, $xpos, $yplane, $ypos, $zplane, $zpos,
                );
            $crate::port::modules::text_renderer::freetype::blend::blend_h::blend_pixel_knockout(
                dst, &LAYOUT, a, x, y, z, glyph_a,
            )
        }
    };
}

/// Renders an underline or strikethrough segment spanning from `current` to `next`
/// (`BlendAXYZLine`).
#[allow(clippy::too_many_arguments)]
pub fn blend_axyz_line(
    picture: &mut BlendPicture,
    picture_x: i32,
    picture_y: i32,
    a: i32,
    x: i32,
    y: i32,
    z: i32,
    current: &LineCharacter,
    next: Option<&LineCharacter>,
    draw: &FtDrawingFunctions,
) {
    let line_width = match next {
        Some(next_char) => next_char.glyph.left - current.glyph.left,
        None => current.glyph.bitmap.width,
    };

    (draw.fill)(
        picture,
        a,
        x,
        y,
        z,
        picture_x,
        picture_y + current.line_offset,
        line_width,
        current.line_thickness,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_pixel_noop_and_transparent_dst() {
        let layout = PixelPlaneLayout::packed(0, 3, 0, 1, 2);
        let mut buf = [10_u8, 20, 30, 0];

        // glyph_a == 0 leaves destination untouched
        blend_pixel(&mut [&mut buf[..]], &layout, 255, 200, 100, 50, 0).unwrap();
        assert_eq!(buf, [10, 20, 30, 0]);

        // i_ao == 0 copies color directly and scales alpha by glyph_a / 255
        blend_pixel(&mut [&mut buf[..]], &layout, 255, 200, 100, 50, 128).unwrap();
        assert_eq!(buf, [200, 100, 50, 128]);
    }

    #[test]
    fn blend_pixel_over_existing_alpha_planar() {
        // Planar layout: Y=0, U=1, V=2, A=3
        let layout = PixelPlaneLayout::planar(3, 0, 1, 2);
        let mut p0 = [100_u8];
        let mut p1 = [128_u8];
        let mut p2 = [128_u8];
        let mut p3 = [128_u8];

        blend_pixel(
            &mut [&mut p0[..], &mut p1[..], &mut p2[..], &mut p3[..]],
            &layout,
            255,
            200,
            64,
            192,
            255,
        )
        .unwrap();

        // With i_an = 255, i_ani = 0 -> new_a = 255, i_aoni = 0 -> exact source color
        assert_eq!(p3[0], 255);
        assert_eq!(p0[0], 200);
        assert_eq!(p1[0], 64);
        assert_eq!(p2[0], 192);

        // Partial over-blend on existing alpha
        let mut y = [50_u8];
        let mut u = [100_u8];
        let mut v = [150_u8];
        let mut a = [100_u8];
        blend_pixel(
            &mut [&mut y[..], &mut u[..], &mut v[..], &mut a[..]],
            &layout,
            255,
            200,
            200,
            200,
            128,
        )
        .unwrap();

        // i_an = 128, i_ani = 127, new_a = 255 - (155 * 127 / 255) = 255 - 77 = 178
        // i_aoni = 100 * 127 / 255 = 49
        // y = (50 * 49 + 200 * 128) / 178 = 28050 / 178 = 157
        assert_eq!(a[0], 178);
        assert_eq!(y[0], 157);
    }

    #[test]
    fn blend_pixel_knockout_interpolates_and_checks_bounds() {
        let layout = PixelPlaneLayout::packed(0, 0, 1, 2, 3);
        let mut buf = [200_u8, 100, 50, 0];

        blend_pixel_knockout(&mut [&mut buf[..]], &layout, 100, 200, 150, 255, 128).unwrap();
        // i_an = (200 * 127 + 100 * 128) / 255 = 38200 / 255 = 149
        // x = (100 * 127 + 200 * 128) / 255 = 38300 / 255 = 150
        assert_eq!(buf[0], 149);
        assert_eq!(buf[1], 150);

        // Out-of-bounds plane returns InvalidArg error
        let mut short_buf = [0_u8; 2];
        let err = blend_pixel_knockout(&mut [&mut short_buf[..]], &layout, 255, 1, 2, 3, 255);
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn blend_axyz_line_computes_width_and_offset() {
        fn dummy_extract(_: u32, _: &mut u8, _: &mut u8, _: &mut u8) {}
        fn dummy_blend(_: &mut BlendPicture, _: i32, _: i32, _: i32, _: i32, _: i32, _: i32, _: &FtBitmapGlyph) {}
        fn record_fill(
            pic: &mut BlendPicture,
            a: i32,
            c1: i32,
            c2: i32,
            c3: i32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
        ) {
            let vals = [a, c1, c2, c3, x, y, width, height];
            pic.planes[0].pixels = vals.into_iter().flat_map(|v| v.to_le_bytes()).collect();
        }

        let draw = FtDrawingFunctions {
            extract: dummy_extract,
            fill: record_fill,
            blend: dummy_blend,
        };
        let mut pic = BlendPicture::new(
            VlcFourcc::from_bytes(*b"RGBA"),
            vec![PlaneBuffer::new(32, 1)],
        );

        let cur = LineCharacter {
            glyph: FtBitmapGlyph {
                left: 12,
                top: 20,
                bitmap: GlyphBitmap {
                    width: 9,
                    rows: 14,
                    pitch: 9,
                    buffer: Vec::new(),
                },
            },
            line_offset: 5,
            line_thickness: 2,
        };
        let next = LineCharacter {
            glyph: FtBitmapGlyph {
                left: 27,
                top: 20,
                bitmap: GlyphBitmap::default(),
            },
            line_offset: 5,
            line_thickness: 2,
        };

        let decode = |p: &BlendPicture| -> Vec<i32> {
            p.planes[0]
                .pixels
                .chunks_exact(4)
                .map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect()
        };

        // With `next`, width = next.glyph.left - cur.glyph.left = 15
        blend_axyz_line(&mut pic, 40, 60, 255, 10, 20, 30, &cur, Some(&next), &draw);
        assert_eq!(decode(&pic), vec![255, 10, 20, 30, 40, 65, 15, 2]);

        // Without `next`, width = cur.glyph.bitmap.width = 9
        blend_axyz_line(&mut pic, 40, 60, 255, 10, 20, 30, &cur, None, &draw);
        assert_eq!(decode(&pic), vec![255, 10, 20, 30, 40, 65, 9, 2]);
    }
}
