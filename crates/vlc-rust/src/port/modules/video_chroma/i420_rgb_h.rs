//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/i420_rgb.h`.
//!
//! Upstream provenance:
//! - Source file: `modules/video_chroma/i420_rgb.h`
//! - Copyright (C) 2000, 2004 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar <sam@zoy.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides the descriptor state, conversion buffer allocator,
//! YUV-to-RGB pixel conversion kernels (including 8 bpp ordered dithering),
//! horizontal scaling, and vertical scaling state machines used by VLC's
//! I420 -> RGB chroma converters.

use crate::prelude::*;

/// Number of entries in RGB palette/colormap (`CMAP_RGB2_SIZE`).
pub const CMAP_RGB2_SIZE: usize = 256;

/// Chroma subsampling layout supported by the `SCALE_HEIGHT` and
/// `SCALE_HEIGHT_DITHER` helpers (`420`, `422`, `444`, `400`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChromaSubsampling {
    /// 4:2:0 planar YUV (half horizontal and half vertical chroma resolution).
    Yuv420,
    /// 4:2:2 planar YUV (half horizontal and full vertical chroma resolution).
    Yuv422,
    /// 4:4:4 planar YUV (full chroma resolution).
    Yuv444,
    /// 4:0:0 grayscale (luma only).
    Yuv400,
}

impl ChromaSubsampling {
    /// Returns the numeric VLC chroma code (`420`, `422`, `444`, or `400`).
    pub const fn code(self) -> u16 {
        match self {
            Self::Yuv420 => 420,
            Self::Yuv422 => 422,
            Self::Yuv444 => 444,
            Self::Yuv400 => 400,
        }
    }

    /// Returns `true` if vertical chroma subsampling reuses rows on even lines.
    pub const fn reuses_chroma_on_even_line(self) -> bool {
        matches!(self, Self::Yuv420 | Self::Yuv422)
    }
}

/// Vertical scaling direction (`i_vscale` in `SCALE_HEIGHT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VerticalScaleDirection {
    /// Vertical scaling factor < 1 (`i_vscale == -1`): skips source lines.
    Downscale,
    /// No vertical scaling (`i_vscale == 0`).
    #[default]
    None,
    /// Vertical scaling factor > 1 (`i_vscale == 1`): duplicates output lines.
    Upscale,
}

impl VerticalScaleDirection {
    /// Creates a `VerticalScaleDirection` from VLC's integer `i_vscale` flag.
    pub const fn from_vscale_int(vscale: i32) -> Self {
        if vscale < 0 {
            Self::Downscale
        } else if vscale > 0 {
            Self::Upscale
        } else {
            Self::None
        }
    }

    /// Converts back to VLC's integer `i_vscale` representation (`-1`, `0`, or `1`).
    pub const fn as_vscale_int(self) -> i32 {
        match self {
            Self::Downscale => -1,
            Self::None => 0,
            Self::Upscale => 1,
        }
    }
}

/// Available I420 -> RGB chroma conversion entry points declared in `i420_rgb.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum I420RgbVariant {
    /// Plain C 8-bit palettized RGB (`I420_RGB8`).
    PlainRgb8,
    /// Plain C 16-bit RGB (`I420_RGB16`).
    PlainRgb16,
    /// Plain C 32-bit RGB (`I420_RGB32`).
    PlainRgb32,
    /// SSE2 15-bit R5G5B5 (`I420_R5G5B5`).
    Sse2R5G5B5,
    /// SSE2 16-bit R5G6B5 (`I420_R5G6B5`).
    Sse2R5G6B5,
    /// SSE2 32-bit A8R8G8B8 (`I420_A8R8G8B8`).
    Sse2A8R8G8B8,
    /// SSE2 32-bit R8G8B8A8 (`I420_R8G8B8A8`).
    Sse2R8G8B8A8,
    /// SSE2 32-bit B8G8R8A8 (`I420_B8G8R8A8`).
    Sse2B8G8R8A8,
    /// SSE2 32-bit A8B8G8R8 (`I420_A8B8G8R8`).
    Sse2A8B8G8R8,
}

impl I420RgbVariant {
    /// Returns the bytes per output pixel for this conversion variant.
    pub const fn bytes_per_pixel(self) -> u8 {
        match self {
            Self::PlainRgb8 => 1,
            Self::PlainRgb16 | Self::Sse2R5G5B5 | Self::Sse2R5G6B5 => 2,
            Self::PlainRgb32
            | Self::Sse2A8R8G8B8
            | Self::Sse2R8G8B8A8
            | Self::Sse2B8G8R8A8
            | Self::Sse2A8B8G8R8 => 4,
        }
    }

    /// Returns `true` if this variant belongs to the `PLUGIN_PLAIN` backend.
    pub const fn is_plain(self) -> bool {
        matches!(self, Self::PlainRgb8 | Self::PlainRgb16 | Self::PlainRgb32)
    }

    /// Returns the upstream C symbol name of the conversion function.
    pub const fn c_symbol_name(self) -> &'static str {
        match self {
            Self::PlainRgb8 => "I420_RGB8",
            Self::PlainRgb16 => "I420_RGB16",
            Self::PlainRgb32 => "I420_RGB32",
            Self::Sse2R5G5B5 => "I420_R5G5B5",
            Self::Sse2R5G6B5 => "I420_R5G6B5",
            Self::Sse2A8R8G8B8 => "I420_A8R8G8B8",
            Self::Sse2R8G8B8A8 => "I420_R8G8B8A8",
            Self::Sse2B8G8R8A8 => "I420_B8G8R8A8",
            Self::Sse2A8B8G8R8 => "I420_A8B8G8R8",
        }
    }
}

/// Video plane geometry subset used by `i420_rgb.h` scaling macros
/// (`fmt_in.video` / `fmt_out.video`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VideoScaleFormat {
    pub x_offset: usize,
    pub y_offset: usize,
    pub visible_width: usize,
    pub visible_height: usize,
}

impl VideoScaleFormat {
    /// Total horizontal span (`i_x_offset + i_visible_width`).
    pub const fn total_width(self) -> usize {
        self.x_offset.saturating_add(self.visible_width)
    }

    /// Total vertical span (`i_y_offset + i_visible_height`).
    pub const fn total_height(self) -> usize {
        self.y_offset.saturating_add(self.visible_height)
    }
}

/// Chroma method descriptor (`filter_sys_t` in `modules/video_chroma/i420_rgb.h`).
///
/// Describes the YUV-to-RGB conversion buffer, per-pixel offset array,
/// pre-calculated conversion lookup tables (`PLUGIN_PLAIN`), and 256-entry
/// 16-bit RGB colormap palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterSys {
    /// Intermediate horizontal conversion line buffer (`p_buffer` / `i_buffer_size`).
    pub buffer: Vec<u8>,
    /// Output bytes per pixel (`i_bytespp`).
    pub bytespp: u8,
    /// Horizontal scaling step offset table (`p_offset`).
    pub offset: Vec<i32>,
    /// RGB 8-bit pre-calculated conversion table (`p_rgb8`, `PLUGIN_PLAIN`).
    pub rgb8: Vec<u8>,
    /// RGB 16-bit pre-calculated conversion table (`p_rgb16`, `PLUGIN_PLAIN`).
    pub rgb16: Vec<u16>,
    /// RGB 32-bit pre-calculated conversion table (`p_rgb32`, `PLUGIN_PLAIN`).
    pub rgb32: Vec<u32>,
    /// Red values of 256-entry palette, 16 bits per component (`p_rgb_r`).
    pub rgb_r: [u16; CMAP_RGB2_SIZE],
    /// Green values of 256-entry palette, 16 bits per component (`p_rgb_g`).
    pub rgb_g: [u16; CMAP_RGB2_SIZE],
    /// Blue values of 256-entry palette, 16 bits per component (`p_rgb_b`).
    pub rgb_b: [u16; CMAP_RGB2_SIZE],
}

impl Default for FilterSys {
    fn default() -> Self {
        Self {
            buffer: Vec::new(),
            bytespp: 0,
            offset: Vec::new(),
            rgb8: Vec::new(),
            rgb16: Vec::new(),
            rgb32: Vec::new(),
            rgb_r: [0; CMAP_RGB2_SIZE],
            rgb_g: [0; CMAP_RGB2_SIZE],
            rgb_b: [0; CMAP_RGB2_SIZE],
        }
    }
}

impl FilterSys {
    /// Creates a new `FilterSys` configured for the given bytes-per-pixel.
    pub fn new(bytespp: u8) -> Self {
        Self {
            bytespp,
            ..Self::default()
        }
    }

    /// Grows `self.buffer` to hold at least `width * self.bytespp` bytes
    /// using [`allocate_or_grow`].
    pub fn ensure_buffer(&mut self, width: u32) -> VlcResult<()> {
        allocate_or_grow(&mut self.buffer, width, self.bytespp)
    }

    /// Returns a palette entry as `(r, g, b)` 16-bit components (`(p_rgb_r[i], p_rgb_g[i], p_rgb_b[i])`).
    /// For 8 bpp entries, callers shift right by 8 bits.
    pub fn palette_entry_16(&self, index: u8) -> (u16, u16, u16) {
        let i = index as usize;
        (self.rgb_r[i], self.rgb_g[i], self.rgb_b[i])
    }

    /// Returns a palette entry shifted right by 8 bits as `(r, g, b)` 8-bit components.
    pub fn palette_entry_8(&self, index: u8) -> (u8, u8, u8) {
        let (r, g, b) = self.palette_entry_16(index);
        ((r >> 8) as u8, (g >> 8) as u8, (b >> 8) as u8)
    }
}

/// Ensures `buffer` has length at least `width * bytespp` bytes
/// (`AllocateOrGrow` in `modules/video_chroma/i420_rgb.h`).
///
/// Replicates the `UINT_MAX / bytespp < i_width` overflow check and keeps
/// existing capacity/length unchanged when `buffer.len() >= width * bytespp`.
pub fn allocate_or_grow(buffer: &mut Vec<u8>, width: u32, bytespp: u8) -> VlcResult<()> {
    if bytespp == 0 {
        return Err(VlcError::InvalidArg(
            "AllocateOrGrow: bytespp must be non-zero".to_string(),
        ));
    }
    if u32::MAX / u32::from(bytespp) < width {
        return Err(VlcError::InvalidArg(
            "AllocateOrGrow: width * bytespp overflows u32".to_string(),
        ));
    }
    let required = (width as usize) * usize::from(bytespp);
    if buffer.len() >= required {
        return Ok(());
    }
    buffer.resize(required, 0);
    Ok(())
}

/// Fixed-point YUV-to-RGB table lookup parameters corresponding to the macro
/// constants used by `CONVERT_Y_PIXEL`, `CONVERT_YUV_PIXEL`,
/// `CONVERT_Y_PIXEL_DITHER`, and `CONVERT_YUV_PIXEL_DITHER`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct YuvLookupParams {
    pub shift: u32,
    pub v_red_coef: i32,
    pub u_green_coef: i32,
    pub v_green_coef: i32,
    pub u_blue_coef: i32,
    pub red_offset: isize,
    pub green_offset: isize,
    pub blue_offset: isize,
}

impl YuvLookupParams {
    #[inline]
    fn checked_lookup<T: Copy>(table: &[T], idx: isize) -> VlcResult<T> {
        let u_idx = usize::try_from(idx)
            .map_err(|_| VlcError::InvalidArg(format!("negative YUV lookup index: {idx}")))?;
        table.get(u_idx).copied().ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "YUV lookup index {u_idx} out of bounds for table len {}",
                table.len()
            ))
        })
    }
}

/// Mutable Y, U, V plane read cursors used across line conversion and scaling.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct YuvPlaneCursors {
    pub y: isize,
    pub u: isize,
    pub v: isize,
}

/// Accumulated RGB chroma offsets computed by `CONVERT_YUV_PIXEL` /
/// `CONVERT_YUV_PIXEL_DITHER`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ChromaRgbOffsets {
    pub red: isize,
    pub green: isize,
    pub blue: isize,
}

/// Trait implemented by lookup-table pixel element types (`u8`, `u16`, `u32`).
pub trait LookupPixel: Copy {
    fn bit_or(self, rhs: Self) -> Self;
}

impl LookupPixel for u8 {
    #[inline]
    fn bit_or(self, rhs: Self) -> Self {
        self | rhs
    }
}

impl LookupPixel for u16 {
    #[inline]
    fn bit_or(self, rhs: Self) -> Self {
        self | rhs
    }
}

impl LookupPixel for u32 {
    #[inline]
    fn bit_or(self, rhs: Self) -> Self {
        self | rhs
    }
}

/// Safe port of `CONVERT_Y_PIXEL`: converts a single Y sample using precomputed
/// `ChromaRgbOffsets` and lookup table `yuv_table`, advancing `cursors.y`.
pub fn convert_y_pixel<T: LookupPixel>(
    y_plane: &[u8],
    cursors: &mut YuvPlaneCursors,
    yuv_table: &[T],
    params: &YuvLookupParams,
    chroma: ChromaRgbOffsets,
) -> VlcResult<T> {
    let y_idx = usize::try_from(cursors.y)
        .map_err(|_| VlcError::InvalidArg("negative Y plane cursor".to_string()))?;
    let y_val = *y_plane
        .get(y_idx)
        .ok_or_else(|| VlcError::InvalidArg("Y plane cursor out of bounds".to_string()))?;
    cursors.y += 1;

    let y_base = y_val as isize;
    let r_bias = ((params.v_red_coef * 128) >> params.shift) as isize;
    let g_bias = (((params.u_green_coef + params.v_green_coef) * 128) >> params.shift) as isize;
    let b_bias = ((params.u_blue_coef * 128) >> params.shift) as isize;

    let r = YuvLookupParams::checked_lookup(
        yuv_table,
        y_base + params.red_offset - r_bias + chroma.red,
    )?;
    let g = YuvLookupParams::checked_lookup(
        yuv_table,
        y_base + params.green_offset - g_bias + chroma.green,
    )?;
    let b = YuvLookupParams::checked_lookup(
        yuv_table,
        y_base + params.blue_offset - b_bias + chroma.blue,
    )?;

    Ok(r.bit_or(g).bit_or(b))
}

/// Safe port of `CONVERT_YUV_PIXEL`: reads U and V samples, computes chroma
/// offsets, updates `chroma_out`, and converts the Y pixel.
pub fn convert_yuv_pixel<T: LookupPixel>(
    y_plane: &[u8],
    u_plane: &[u8],
    v_plane: &[u8],
    cursors: &mut YuvPlaneCursors,
    yuv_table: &[T],
    params: &YuvLookupParams,
    chroma_out: &mut ChromaRgbOffsets,
) -> VlcResult<T> {
    let u_idx = usize::try_from(cursors.u)
        .map_err(|_| VlcError::InvalidArg("negative U plane cursor".to_string()))?;
    let v_idx = usize::try_from(cursors.v)
        .map_err(|_| VlcError::InvalidArg("negative V plane cursor".to_string()))?;
    let u_val = i32::from(
        *u_plane
            .get(u_idx)
            .ok_or_else(|| VlcError::InvalidArg("U plane cursor out of bounds".to_string()))?,
    );
    let v_val = i32::from(
        *v_plane
            .get(v_idx)
            .ok_or_else(|| VlcError::InvalidArg("V plane cursor out of bounds".to_string()))?,
    );
    cursors.u += 1;
    cursors.v += 1;

    *chroma_out = ChromaRgbOffsets {
        red: ((params.v_red_coef * v_val) >> params.shift) as isize,
        green: ((params.u_green_coef * u_val + params.v_green_coef * v_val) >> params.shift)
            as isize,
        blue: ((params.u_blue_coef * u_val) >> params.shift) as isize,
    };

    convert_y_pixel(y_plane, cursors, yuv_table, params, *chroma_out)
}

/// Safe port of `CONVERT_Y_PIXEL_DITHER`: converts a single Y sample with
/// ordered dithering offset `dither_bias` (`p_dither[i_real_y]`).
pub fn convert_y_pixel_dither<T: LookupPixel>(
    y_plane: &[u8],
    cursors: &mut YuvPlaneCursors,
    yuv_table: &[T],
    params: &YuvLookupParams,
    chroma: ChromaRgbOffsets,
    dither_bias: i32,
) -> VlcResult<T> {
    let y_idx = usize::try_from(cursors.y)
        .map_err(|_| VlcError::InvalidArg("negative Y plane cursor".to_string()))?;
    let y_val = *y_plane
        .get(y_idx)
        .ok_or_else(|| VlcError::InvalidArg("Y plane cursor out of bounds".to_string()))?;
    cursors.y += 1;

    let y_base = y_val as isize;
    let r_bias = ((params.v_red_coef * 128 + dither_bias) >> params.shift) as isize;
    let g_bias =
        (((params.u_green_coef + params.v_green_coef) * 128 + dither_bias) >> params.shift) as isize;
    let b_bias = ((params.u_blue_coef * 128 + dither_bias) >> params.shift) as isize;

    let r = YuvLookupParams::checked_lookup(
        yuv_table,
        y_base + params.red_offset - r_bias + chroma.red,
    )?;
    let g = YuvLookupParams::checked_lookup(
        yuv_table,
        y_base + params.green_offset - g_bias + chroma.green,
    )?;
    let b = YuvLookupParams::checked_lookup(
        yuv_table,
        y_base + params.blue_offset - b_bias + chroma.blue,
    )?;

    Ok(r.bit_or(g).bit_or(b))
}

/// Safe port of `CONVERT_YUV_PIXEL_DITHER`.
pub fn convert_yuv_pixel_dither<T: LookupPixel>(
    y_plane: &[u8],
    u_plane: &[u8],
    v_plane: &[u8],
    cursors: &mut YuvPlaneCursors,
    yuv_table: &[T],
    params: &YuvLookupParams,
    chroma_out: &mut ChromaRgbOffsets,
    dither_bias: i32,
) -> VlcResult<T> {
    let u_idx = usize::try_from(cursors.u)
        .map_err(|_| VlcError::InvalidArg("negative U plane cursor".to_string()))?;
    let v_idx = usize::try_from(cursors.v)
        .map_err(|_| VlcError::InvalidArg("negative V plane cursor".to_string()))?;
    let u_val = i32::from(
        *u_plane
            .get(u_idx)
            .ok_or_else(|| VlcError::InvalidArg("U plane cursor out of bounds".to_string()))?,
    );
    let v_val = i32::from(
        *v_plane
            .get(v_idx)
            .ok_or_else(|| VlcError::InvalidArg("V plane cursor out of bounds".to_string()))?,
    );
    cursors.u += 1;
    cursors.v += 1;

    *chroma_out = ChromaRgbOffsets {
        red: ((params.v_red_coef * v_val) >> params.shift) as isize,
        green: ((params.u_green_coef * u_val + params.v_green_coef * v_val) >> params.shift)
            as isize,
        blue: ((params.u_blue_coef * u_val) >> params.shift) as isize,
    };

    convert_y_pixel_dither(y_plane, cursors, yuv_table, params, *chroma_out, dither_bias)
}

/// Ordered 4x4 dithering matrices for 8 bpp YUV420/422 palette conversion
/// (`dither10..13` for luma, `dither20..23` for chroma).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DitherMatrices {
    /// Luma dither offsets for pixel positions 0..4 across 4 vertical phases (`real_y & 3`).
    pub dither1: [[i32; 4]; 4],
    /// Chroma dither offsets for pixel positions 0..4 across 4 vertical phases (`real_y & 3`).
    pub dither2: [[i32; 4]; 4],
}

impl DitherMatrices {
    #[inline]
    fn lookup_index(&self, y: u8, u: u8, v: u8, phase_x: usize, real_y: usize) -> isize {
        let ry = real_y & 0x3;
        let d1 = self.dither1[phase_x][ry];
        let d2 = self.dither2[phase_x][ry];
        let yi = ((i32::from(y) + d1) >> 4) << 7;
        let ui = ((i32::from(u) + d2) >> 5) * 9;
        let vi = (i32::from(v) + d2) >> 5;
        (yi + ui + vi) as isize
    }
}

#[inline]
fn read_plane_at(plane: &[u8], pos: isize, name: &str) -> VlcResult<u8> {
    let idx = usize::try_from(pos)
        .map_err(|_| VlcError::InvalidArg(format!("negative {name} cursor: {pos}")))?;
    plane
        .get(idx)
        .copied()
        .ok_or_else(|| VlcError::InvalidArg(format!("{name} cursor {idx} out of bounds")))
}

/// Safe port of `CONVERT_4YUV_PIXEL`: converts 4 unscaled YUV pixels to 8 bpp
/// palette indices using ordered dithering and writes them into `pic[pic_pos..pic_pos+4]`.
pub fn convert_4yuv_pixel(
    y_plane: &[u8],
    u_plane: &[u8],
    v_plane: &[u8],
    cursors: &mut YuvPlaneCursors,
    pic: &mut [u8],
    pic_pos: &mut usize,
    lookup: &[u8],
    dither: &DitherMatrices,
    real_y: usize,
) -> VlcResult<()> {
    for k in 0..4 {
        let y = read_plane_at(y_plane, cursors.y, "Y")?;
        let u = read_plane_at(u_plane, cursors.u, "U")?;
        let v = read_plane_at(v_plane, cursors.v, "V")?;
        cursors.y += 1;
        if k == 1 || k == 3 {
            cursors.u += 1;
            cursors.v += 1;
        }

        let l_idx = dither.lookup_index(y, u, v, k, real_y);
        let pixel = YuvLookupParams::checked_lookup(lookup, l_idx)?;
        let out_slot = pic
            .get_mut(*pic_pos)
            .ok_or_else(|| VlcError::InvalidArg("output picture cursor out of bounds".to_string()))?;
        *out_slot = pixel;
        *pic_pos += 1;
    }
    Ok(())
}

/// Safe port of `CONVERT_4YUV_PIXEL_SCALE`: converts 4 horizontally scaled YUV
/// pixels to 8 bpp palette indices using `offsets` (`p_offset`) and ordered dithering.
pub fn convert_4yuv_pixel_scale(
    y_plane: &[u8],
    u_plane: &[u8],
    v_plane: &[u8],
    cursors: &mut YuvPlaneCursors,
    pic: &mut [u8],
    pic_pos: &mut usize,
    offsets: &[i32],
    offset_pos: &mut usize,
    lookup: &[u8],
    dither: &DitherMatrices,
    real_y: usize,
) -> VlcResult<()> {
    for k in 0..4 {
        let y = read_plane_at(y_plane, cursors.y, "Y")?;
        let u = read_plane_at(u_plane, cursors.u, "U")?;
        let v = read_plane_at(v_plane, cursors.v, "V")?;

        let l_idx = dither.lookup_index(y, u, v, k, real_y);
        let pixel = YuvLookupParams::checked_lookup(lookup, l_idx)?;
        let out_slot = pic
            .get_mut(*pic_pos)
            .ok_or_else(|| VlcError::InvalidArg("output picture cursor out of bounds".to_string()))?;
        *out_slot = pixel;
        *pic_pos += 1;

        let y_step = *offsets
            .get(*offset_pos)
            .ok_or_else(|| VlcError::InvalidArg("offset cursor out of bounds for Y".to_string()))?;
        *offset_pos += 1;
        let uv_step = *offsets
            .get(*offset_pos)
            .ok_or_else(|| VlcError::InvalidArg("offset cursor out of bounds for UV".to_string()))?;
        *offset_pos += 1;

        cursors.y += y_step as isize;
        cursors.u += uv_step as isize;
        cursors.v += uv_step as isize;
    }
    Ok(())
}

/// Safe port of `SCALE_WIDTH`: scales a converted scanline horizontally from
/// `buffer` into `pic` for 1, 2, or 4 bytes per pixel when `hscale` is `true`,
/// or advances `pic_pos` by `dest_pitch` when `hscale` is `false`.
pub fn scale_width(
    hscale: bool,
    buffer: &[u8],
    offsets: &[i32],
    pic: &mut [u8],
    pic_pos: &mut usize,
    fmt_out: VideoScaleFormat,
    bytespp: u8,
    right_margin: usize,
    dest_pitch: usize,
) -> VlcResult<()> {
    let bpp = usize::from(bytespp);
    if !matches!(bpp, 1 | 2 | 4) {
        return Err(VlcError::InvalidArg(format!(
            "SCALE_WIDTH supports 1, 2, or 4 bpp, got {bytespp}"
        )));
    }

    if hscale {
        let total_out_width = fmt_out.total_width();
        let mut buf_px_idx: isize = 0;
        let mut off_idx: usize = 0;
        let mut out_pos = *pic_pos;

        for _ in 0..total_out_width {
            let src_px = usize::try_from(buf_px_idx).map_err(|_| {
                VlcError::InvalidArg(format!("negative buffer pixel index: {buf_px_idx}"))
            })?;
            let src_byte = src_px
                .checked_mul(bpp)
                .ok_or_else(|| VlcError::InvalidArg("buffer byte index overflow".to_string()))?;
            let src_end = src_byte + bpp;
            let dst_end = out_pos + bpp;

            let src_slice = buffer.get(src_byte..src_end).ok_or_else(|| {
                VlcError::InvalidArg("SCALE_WIDTH source buffer out of bounds".to_string())
            })?;
            let dst_slice = pic.get_mut(out_pos..dst_end).ok_or_else(|| {
                VlcError::InvalidArg("SCALE_WIDTH destination picture out of bounds".to_string())
            })?;
            dst_slice.copy_from_slice(src_slice);
            out_pos = dst_end;

            let step = *offsets
                .get(off_idx)
                .ok_or_else(|| VlcError::InvalidArg("SCALE_WIDTH offset out of bounds".to_string()))?;
            off_idx += 1;
            buf_px_idx += step as isize;
        }

        *pic_pos = out_pos + right_margin;
    } else {
        *pic_pos += dest_pitch;
    }

    Ok(())
}

/// Safe port of `SCALE_WIDTH_DITHER`: converts and optionally scales one 8 bpp
/// dithered scanline (in 16-pixel macro-blocks) and updates `real_y = (real_y + 1) & 3`.
#[allow(clippy::too_many_arguments)]
pub fn scale_width_dither(
    hscale: bool,
    y_plane: &[u8],
    u_plane: &[u8],
    v_plane: &[u8],
    cursors: &mut YuvPlaneCursors,
    pic: &mut [u8],
    pic_pos: &mut usize,
    offsets: &[i32],
    fmt_in: VideoScaleFormat,
    fmt_out: VideoScaleFormat,
    lookup: &[u8],
    dither: &DitherMatrices,
    right_margin: usize,
    real_y: &mut usize,
) -> VlcResult<()> {
    if hscale {
        let blocks = fmt_out.total_width() / 16;
        let mut offset_pos = 0usize;
        for _ in 0..blocks {
            for _ in 0..4 {
                convert_4yuv_pixel_scale(
                    y_plane,
                    u_plane,
                    v_plane,
                    cursors,
                    pic,
                    pic_pos,
                    offsets,
                    &mut offset_pos,
                    lookup,
                    dither,
                    *real_y,
                )?;
            }
        }
    } else {
        let blocks = fmt_in.total_width() / 16;
        for _ in 0..blocks {
            for _ in 0..4 {
                convert_4yuv_pixel(
                    y_plane,
                    u_plane,
                    v_plane,
                    cursors,
                    pic,
                    pic_pos,
                    lookup,
                    dither,
                    *real_y,
                )?;
            }
        }
    }

    *pic_pos += right_margin;
    *real_y = (*real_y + 1) & 0x3;
    Ok(())
}

/// Vertical scaling tracking state passed between scanlines in `SCALE_HEIGHT`
/// and `SCALE_HEIGHT_DITHER`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VerticalScaleState {
    /// Current source line index (`i_y`).
    pub y_line: usize,
    /// Bresenham-like vertical scale accumulator (`i_scale_count`).
    pub scale_count: i32,
    /// Vertical scale mode (`i_vscale`: `-1`, `0`, `1`).
    pub vscale: VerticalScaleDirection,
    /// Current dither matrix row modulo 4 (`i_real_y`, used by `SCALE_HEIGHT_DITHER`).
    pub real_y: usize,
}

/// Safe port of `SCALE_HEIGHT`: handles chroma row rewind on even lines for
/// 4:2:0 / 4:2:2 and skips source lines (downscale) or duplicates output
/// lines (upscale) for 1, 2, 3, or 4 bytes per pixel.
#[allow(clippy::too_many_arguments)]
pub fn scale_height(
    chroma: ChromaSubsampling,
    bytespp: u8,
    cursors: &mut YuvPlaneCursors,
    chroma_width: isize,
    fmt_in: VideoScaleFormat,
    fmt_out: VideoScaleFormat,
    state: &mut VerticalScaleState,
    pic: &mut [u8],
    pic_pos: &mut usize,
    pic_start: usize,
    dest_pitch: usize,
) -> VlcResult<()> {
    let bpp = usize::from(bytespp);
    if !matches!(bpp, 1 | 2 | 3 | 4) {
        return Err(VlcError::InvalidArg(format!(
            "SCALE_HEIGHT supports 1, 2, 3, or 4 bpp, got {bytespp}"
        )));
    }

    if chroma.reuses_chroma_on_even_line() && (state.y_line & 0x1) == 0 {
        cursors.u -= chroma_width;
        cursors.v -= chroma_width;
    }

    let in_w = fmt_in.total_width() as isize;
    let in_h = fmt_in.total_height() as i32;
    let out_w = fmt_out.total_width();
    let out_h = fmt_out.total_height() as i32;

    match state.vscale {
        VerticalScaleDirection::Downscale => {
            loop {
                state.scale_count -= out_h;
                if state.scale_count <= 0 {
                    break;
                }
                cursors.y += in_w;
                state.y_line += 1;
                if chroma.reuses_chroma_on_even_line() {
                    if (state.y_line & 0x1) != 0 {
                        cursors.u += chroma_width;
                        cursors.v += chroma_width;
                    }
                } else if chroma == ChromaSubsampling::Yuv444 {
                    cursors.u += in_w;
                    cursors.v += in_w;
                }
            }
            state.scale_count += in_h;
        }
        VerticalScaleDirection::Upscale => {
            let line_bytes = out_w
                .checked_mul(bpp)
                .ok_or_else(|| VlcError::InvalidArg("line byte count overflow".to_string()))?;
            loop {
                state.scale_count -= in_h;
                if state.scale_count <= 0 {
                    break;
                }
                let src_end = pic_start.checked_add(line_bytes).ok_or_else(|| {
                    VlcError::InvalidArg("SCALE_HEIGHT source range overflow".to_string())
                })?;
                let dst_end = pic_pos.checked_add(line_bytes).ok_or_else(|| {
                    VlcError::InvalidArg("SCALE_HEIGHT destination range overflow".to_string())
                })?;
                if src_end > pic.len() || dst_end > pic.len() {
                    return Err(VlcError::InvalidArg(
                        "SCALE_HEIGHT line copy out of bounds".to_string(),
                    ));
                }
                pic.copy_within(pic_start..src_end, *pic_pos);
                *pic_pos += dest_pitch;
            }
            state.scale_count += out_h;
        }
        VerticalScaleDirection::None => {}
    }

    Ok(())
}

/// Safe port of `SCALE_HEIGHT_DITHER`: handles vertical scaling for dithered
/// 8 bpp output, re-dithering repeated source rows on vertical upscaling.
#[allow(clippy::too_many_arguments)]
pub fn scale_height_dither(
    chroma: ChromaSubsampling,
    hscale: bool,
    y_plane: &[u8],
    u_plane: &[u8],
    v_plane: &[u8],
    cursors: &mut YuvPlaneCursors,
    chroma_width: isize,
    offsets: &[i32],
    fmt_in: VideoScaleFormat,
    fmt_out: VideoScaleFormat,
    state: &mut VerticalScaleState,
    pic: &mut [u8],
    pic_pos: &mut usize,
    lookup: &[u8],
    dither: &DitherMatrices,
    right_margin: usize,
) -> VlcResult<()> {
    if chroma.reuses_chroma_on_even_line() && (state.y_line & 0x1) == 0 {
        cursors.u -= chroma_width;
        cursors.v -= chroma_width;
    }

    let in_w = fmt_in.total_width() as isize;
    let in_h = fmt_in.total_height() as i32;
    let out_h = fmt_out.total_height() as i32;

    match state.vscale {
        VerticalScaleDirection::Downscale => {
            loop {
                state.scale_count -= out_h;
                if state.scale_count <= 0 {
                    break;
                }
                cursors.y += in_w;
                state.y_line += 1;
                if chroma.reuses_chroma_on_even_line() {
                    if (state.y_line & 0x1) != 0 {
                        cursors.u += chroma_width;
                        cursors.v += chroma_width;
                    }
                } else if chroma == ChromaSubsampling::Yuv444 {
                    cursors.u += in_w;
                    cursors.v += in_w;
                }
            }
            state.scale_count += in_h;
        }
        VerticalScaleDirection::Upscale => {
            loop {
                state.scale_count -= in_h;
                if state.scale_count <= 0 {
                    break;
                }
                cursors.y -= in_w;
                cursors.u -= chroma_width;
                cursors.v -= chroma_width;
                scale_width_dither(
                    hscale,
                    y_plane,
                    u_plane,
                    v_plane,
                    cursors,
                    pic,
                    pic_pos,
                    offsets,
                    fmt_in,
                    fmt_out,
                    lookup,
                    dither,
                    right_margin,
                    &mut state.real_y,
                )?;
            }
            state.scale_count += out_h;
        }
        VerticalScaleDirection::None => {}
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocate_or_grow_and_overflow_guard() {
        let mut sys = FilterSys::new(4);
        assert_eq!(CMAP_RGB2_SIZE, 256);

        sys.ensure_buffer(16).expect("16 * 4 = 64 bytes");
        assert_eq!(sys.buffer.len(), 64);

        // Smaller request keeps existing buffer size
        sys.buffer[0] = 0xAB;
        sys.ensure_buffer(8).expect("shrink request is a no-op");
        assert_eq!(sys.buffer.len(), 64);
        assert_eq!(sys.buffer[0], 0xAB);

        // Overflow guard: UINT_MAX / bytespp < width
        let err = allocate_or_grow(&mut sys.buffer, u32::MAX / 2, 4).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let zero_err = allocate_or_grow(&mut sys.buffer, 10, 0).unwrap_err();
        assert!(matches!(zero_err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn convert_yuv_and_y_pixel_table_lookup() {
        let mut table = vec![0u32; 512];
        // Build a small deterministic table around offset 100, 200, 300
        let params = YuvLookupParams {
            shift: 8,
            v_red_coef: 359,
            u_green_coef: -88,
            v_green_coef: -183,
            u_blue_coef: 454,
            red_offset: 120,
            green_offset: 220,
            blue_offset: 320,
        };

        let y_plane = [100u8, 110u8];
        let u_plane = [128u8];
        let v_plane = [128u8];

        // When u = 128, v = 128, (coef * 128) >> 8 cancels bias!
        // Red index = 100 + 120 = 220; Green = 100 + 220 = 320; Blue = 100 + 320 = 420.
        table[220] = 0x00FF_0000;
        table[320] = 0x0000_FF00;
        table[420] = 0x0000_00FF;
        // Second Y=110 reuses chroma
        table[230] = 0x00AA_0000;
        table[330] = 0x0000_BB00;
        table[430] = 0x0000_00CC;

        let mut cursors = YuvPlaneCursors::default();
        let mut chroma = ChromaRgbOffsets::default();
        let px0 = convert_yuv_pixel(
            &y_plane,
            &u_plane,
            &v_plane,
            &mut cursors,
            &table,
            &params,
            &mut chroma,
        )
        .unwrap();
        assert_eq!(px0, 0x00FF_FFFE | 0x0000_0001); // 0x00FF_FFFF
        assert_eq!(px0, 0x00FF_FFFF);

        let px1 = convert_y_pixel(&y_plane, &mut cursors, &table, &params, chroma).unwrap();
        assert_eq!(px1, 0x00AA_BBCC);
        assert_eq!(cursors, YuvPlaneCursors { y: 2, u: 1, v: 1 });
    }

    #[test]
    fn scale_width_copies_scaled_2bpp_pixels() {
        // 4 source pixels (2 bytes each) scaled to 3 output pixels via offsets [2, 1, 0]
        let buffer = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let offsets = [2i32, 1, 0];
        let mut pic = [0u8; 10];
        let mut pic_pos = 0usize;
        let fmt_out = VideoScaleFormat {
            x_offset: 0,
            y_offset: 0,
            visible_width: 3,
            visible_height: 1,
        };

        scale_width(
            true,
            &buffer,
            &offsets,
            &mut pic,
            &mut pic_pos,
            fmt_out,
            2,
            2,
            8,
        )
        .unwrap();

        // Pixel 0 (idx 0): [1,2], step +2 -> Pixel 1 (idx 2): [5,6], step +1 -> Pixel 2 (idx 3): [7,8]
        assert_eq!(&pic[0..6], &[1, 2, 5, 6, 7, 8]);
        assert_eq!(pic_pos, 8); // 6 bytes + 2 right_margin
    }

    #[test]
    fn scale_height_420_upscale_and_downscale() {
        // Test upscale: 2 lines -> 4 lines
        let fmt_in = VideoScaleFormat {
            x_offset: 0,
            y_offset: 0,
            visible_width: 4,
            visible_height: 2,
        };
        let fmt_out = VideoScaleFormat {
            x_offset: 0,
            y_offset: 0,
            visible_width: 4,
            visible_height: 4,
        };
        let mut pic = [0u8; 16];
        pic[0..4].copy_from_slice(&[10, 20, 30, 40]);

        let mut cursors = YuvPlaneCursors { y: 4, u: 2, v: 2 };
        let mut state = VerticalScaleState {
            y_line: 0, // even line -> rewinds 4:2:0 u/v by chroma_width
            scale_count: 4,
            vscale: VerticalScaleDirection::Upscale,
            real_y: 0,
        };
        let mut pic_pos = 4usize;

        scale_height(
            ChromaSubsampling::Yuv420,
            1,
            &mut cursors,
            2,
            fmt_in,
            fmt_out,
            &mut state,
            &mut pic,
            &mut pic_pos,
            0,
            4,
        )
        .unwrap();

        // U and V rewound because y_line == 0 (even)
        assert_eq!(cursors.u, 0);
        assert_eq!(cursors.v, 0);
        // Line 0 duplicated to line 1
        assert_eq!(&pic[4..8], &[10, 20, 30, 40]);
        assert_eq!(pic_pos, 8);
        // scale_count: 4 - 2 = 2 (>0, copy), 2 - 2 = 0 (break), + 4 = 4
        assert_eq!(state.scale_count, 4);

        // Test downscale: 4 lines -> 2 lines skips 1 source line
        let mut ds_cursors = YuvPlaneCursors { y: 4, u: 2, v: 2 };
        let mut ds_state = VerticalScaleState {
            y_line: 1, // odd line -> no initial rewind
            scale_count: 4,
            vscale: VerticalScaleDirection::Downscale,
            real_y: 0,
        };
        let mut dummy_pic = [0u8; 8];
        let mut dummy_pos = 0usize;
        scale_height(
            ChromaSubsampling::Yuv420,
            1,
            &mut ds_cursors,
            2,
            fmt_out, // in=4
            fmt_in,  // out=2
            &mut ds_state,
            &mut dummy_pic,
            &mut dummy_pos,
            0,
            4,
        )
        .unwrap();

        assert_eq!(ds_state.y_line, 2);
        assert_eq!(ds_cursors.y, 8);
        assert_eq!(ds_cursors.u, 2);
        assert_eq!(ds_state.scale_count, 4);
    }

    #[test]
    fn convert_4yuv_pixel_and_variant_metadata() {
        assert_eq!(I420RgbVariant::PlainRgb8.bytes_per_pixel(), 1);
        assert_eq!(I420RgbVariant::Sse2R5G6B5.bytes_per_pixel(), 2);
        assert_eq!(I420RgbVariant::Sse2B8G8R8A8.bytes_per_pixel(), 4);
        assert_eq!(I420RgbVariant::Sse2A8R8G8B8.c_symbol_name(), "I420_A8R8G8B8");

        let lookup: Vec<u8> = (0..4096).map(|i| (i & 0xFF) as u8).collect();
        let dither = DitherMatrices::default();
        let y_plane = [16u8, 32, 48, 64];
        let u_plane = [32u8, 64];
        let v_plane = [32u8, 64];
        let mut cursors = YuvPlaneCursors::default();
        let mut pic = [0u8; 4];
        let mut pic_pos = 0usize;

        convert_4yuv_pixel(
            &y_plane,
            &u_plane,
            &v_plane,
            &mut cursors,
            &mut pic,
            &mut pic_pos,
            &lookup,
            &dither,
            0,
        )
        .unwrap();

        assert_eq!(cursors, YuvPlaneCursors { y: 4, u: 2, v: 2 });
        assert_eq!(pic_pos, 4);
        // Pixel 0: (1<<7) + 1*9 + 1 = 138
        assert_eq!(pic[0], 138);
        // Pixel 1: (2<<7) + 1*9 + 1 = 266 -> 10
        assert_eq!(pic[1], 10);
    }
}
