//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/i420_rgb16.c`
//! (and its shared pixel-conversion / scaling helpers from `i420_rgb.h` and `i420_rgb_c.h`).
//!
//! Upstream provenance:
//! - File: `modules/video_chroma/i420_rgb16.c`
//! - Copyright (C) 2000 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar <sam@zoy.org>, Damien Fouilleul <damienf@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides plain (non-SIMD) YUV 4:2:0 (I420 / YV12) to packed 16-bpp (`I420_RGB16`)
//! and 32-bpp (`I420_RGB32`) RGB conversion with optional nearest-neighbor horizontal
//! and vertical scaling.

use crate::prelude::*;

/// Margin outside `[0, 255]` for clamped red lookup entries (`RED_MARGIN`).
pub const RED_MARGIN: usize = 178;
/// Margin outside `[0, 255]` for clamped green lookup entries (`GREEN_MARGIN`).
pub const GREEN_MARGIN: usize = 135;
/// Margin outside `[0, 255]` for clamped blue lookup entries (`BLUE_MARGIN`).
pub const BLUE_MARGIN: usize = 224;

/// Start index of the 256-entry red ramp inside the RGB lookup table (`RED_OFFSET`).
pub const RED_OFFSET: usize = 1501;
/// Start index of the 256-entry green ramp inside the RGB lookup table (`GREEN_OFFSET`).
pub const GREEN_OFFSET: usize = 135;
/// Start index of the 256-entry blue ramp inside the RGB lookup table (`BLUE_OFFSET`).
pub const BLUE_OFFSET: usize = 818;

/// Total entries in `p_rgb16` / `p_rgb32` lookup tables (`RGB_TABLE_SIZE`).
pub const RGB_TABLE_SIZE: usize = 1935;

/// Fixed-point fractional shift used for YUV-to-RGB coefficients (`SHIFT`).
pub const SHIFT: u32 = 20;

/// Fixed-point coefficient for U contribution to Green (`U_GREEN_COEF`).
pub const U_GREEN_COEF: i32 = ((-0.391_f64 * ((1_i64 << SHIFT) as f64)) / 1.164_f64) as i32;
/// Fixed-point coefficient for U contribution to Blue (`U_BLUE_COEF`).
pub const U_BLUE_COEF: i32 = ((2.018_f64 * ((1_i64 << SHIFT) as f64)) / 1.164_f64) as i32;
/// Fixed-point coefficient for V contribution to Red (`V_RED_COEF`).
pub const V_RED_COEF: i32 = ((1.596_f64 * ((1_i64 << SHIFT) as f64)) / 1.164_f64) as i32;
/// Fixed-point coefficient for V contribution to Green (`V_GREEN_COEF`).
pub const V_GREEN_COEF: i32 = ((-0.813_f64 * ((1_i64 << SHIFT) as f64)) / 1.164_f64) as i32;

const RED_BIAS: isize = (RED_OFFSET as isize) - (((V_RED_COEF * 128) >> SHIFT) as isize);
const GREEN_BIAS: isize =
    (GREEN_OFFSET as isize) - ((((U_GREEN_COEF + V_GREEN_COEF) * 128) >> SHIFT) as isize);
const BLUE_BIAS: isize = (BLUE_OFFSET as isize) - (((U_BLUE_COEF * 128) >> SHIFT) as isize);

/// Minimal video format descriptor mirroring fields of `video_format_t` used by `i420_rgb16.c`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VideoFormat {
    pub x_offset: usize,
    pub y_offset: usize,
    pub visible_width: usize,
    pub visible_height: usize,
    pub chroma: VlcFourcc,
}

impl VideoFormat {
    pub const fn new(visible_width: usize, visible_height: usize, chroma: VlcFourcc) -> Self {
        Self {
            x_offset: 0,
            y_offset: 0,
            visible_width,
            visible_height,
            chroma,
        }
    }

    pub const fn total_width(&self) -> usize {
        self.x_offset + self.visible_width
    }

    pub const fn total_height(&self) -> usize {
        self.y_offset + self.visible_height
    }
}

/// Elementary stream format wrapper (`es_format_t` subset).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EsFormat {
    pub video: VideoFormat,
}

impl EsFormat {
    pub const fn from_video(video: VideoFormat) -> Self {
        Self { video }
    }
}

/// Single picture plane (`plane_t` subset).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub lines: usize,
}

impl Plane {
    pub fn new(pitch: usize, visible_pitch: usize, lines: usize) -> Self {
        Self {
            pixels: vec![0u8; pitch.saturating_mul(lines)],
            pitch,
            visible_pitch,
            lines,
        }
    }
}

/// Multi-plane picture buffer (`picture_t` subset).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picture {
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Creates a packed single-plane destination picture.
    pub fn new_packed(width: usize, height: usize, bytes_per_pixel: usize, pitch: Option<usize>) -> Self {
        let visible_pitch = width.saturating_mul(bytes_per_pixel);
        let pitch = pitch.unwrap_or(visible_pitch).max(visible_pitch);
        Self {
            planes: vec![Plane::new(pitch, visible_pitch, height)],
        }
    }

    /// Creates a planar I420 (4:2:0) picture with Y, U, and V planes.
    pub fn new_i420(width: usize, height: usize) -> Self {
        let cw = width / 2;
        let ch = height / 2;
        Self {
            planes: vec![
                Plane::new(width, width, height),
                Plane::new(cw, cw, ch),
                Plane::new(cw, cw, ch),
            ],
        }
    }
}

/// Vertical scaling mode determined by `set_offset`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum VerticalScale {
    /// No vertical scaling (`pic_height == height`).
    None = 0,
    /// Vertical expansion (`pic_height > height`).
    Expand = 1,
    /// Vertical reduction (`pic_height < height`).
    Reduce = -1,
}

/// Bit-shift specification for packing `(r, g, b)` components into a 16-bpp or 32-bpp pixel.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PixelLayout {
    pub r_lshift: u32,
    pub g_lshift: u32,
    pub b_lshift: u32,
    pub r_rshift: u32,
    pub g_rshift: u32,
    pub b_rshift: u32,
}

impl PixelLayout {
    /// Standard little-endian RGB565 layout (5-6-5).
    pub const fn rgb565() -> Self {
        Self {
            r_lshift: 11,
            g_lshift: 5,
            b_lshift: 0,
            r_rshift: 3,
            g_rshift: 2,
            b_rshift: 3,
        }
    }

    /// Standard 15-bpp RGB555 layout (5-5-5).
    pub const fn rgb555() -> Self {
        Self {
            r_lshift: 10,
            g_lshift: 5,
            b_lshift: 0,
            r_rshift: 3,
            g_rshift: 3,
            b_rshift: 3,
        }
    }

    /// Standard 32-bpp XRGB8888 layout (`0x00RRGGBB`).
    pub const fn xrgb8888() -> Self {
        Self {
            r_lshift: 16,
            g_lshift: 8,
            b_lshift: 0,
            r_rshift: 0,
            g_rshift: 0,
            b_rshift: 0,
        }
    }

    /// Packs 8-bit `(r, g, b)` components according to `RGB2PIXEL`.
    #[inline]
    pub const fn pack(&self, r: u32, g: u32, b: u32) -> u32 {
        ((r >> self.r_rshift) << self.r_lshift)
            | ((g >> self.g_rshift) << self.g_lshift)
            | ((b >> self.b_rshift) << self.b_lshift)
    }
}

/// Filter private state (`filter_sys_t` for plain 16/32-bpp conversions).
#[derive(Debug, Clone, Default)]
pub struct FilterSys {
    /// Temporary conversion line buffer used when horizontal scaling is active.
    pub buffer: Vec<u8>,
    /// Bytes per destination pixel (`2` for RGB16, `4` for RGB32).
    pub bytespp: u8,
    /// Horizontal scaling step offsets (`p_offset`).
    pub offset: Vec<i32>,
    /// Pre-calculated 16-bpp YUV->RGB lookup table (`p_rgb16`, length `RGB_TABLE_SIZE`).
    pub rgb16: Vec<u16>,
    /// Pre-calculated 32-bpp YUV->RGB lookup table (`p_rgb32`, length `RGB_TABLE_SIZE`).
    pub rgb32: Vec<u32>,
}

impl FilterSys {
    /// Builds a `FilterSys` populated with a 16-bpp lookup table (`bytespp = 2`).
    pub fn new_rgb16(layout: PixelLayout) -> Self {
        Self {
            buffer: Vec::new(),
            bytespp: 2,
            offset: Vec::new(),
            rgb16: build_rgb16_table(layout),
            rgb32: Vec::new(),
        }
    }

    /// Builds a `FilterSys` populated with a 32-bpp lookup table (`bytespp = 4`).
    pub fn new_rgb32(layout: PixelLayout) -> Self {
        Self {
            buffer: Vec::new(),
            bytespp: 4,
            offset: Vec::new(),
            rgb16: Vec::new(),
            rgb32: build_rgb32_table(layout),
        }
    }
}

/// Filter descriptor (`filter_t` subset).
#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub sys: FilterSys,
}

impl Filter {
    pub fn new(fmt_in: VideoFormat, fmt_out: VideoFormat, sys: FilterSys) -> Self {
        Self {
            fmt_in: EsFormat::from_video(fmt_in),
            fmt_out: EsFormat::from_video(fmt_out),
            sys,
        }
    }
}

/// Builds a `RGB_TABLE_SIZE`-entry 16-bpp lookup table matching VLC's `SetYUV`.
pub fn build_rgb16_table(layout: PixelLayout) -> Vec<u16> {
    build_rgb_table_u32(layout)
        .into_iter()
        .map(|v| v as u16)
        .collect()
}

/// Builds a `RGB_TABLE_SIZE`-entry 32-bpp lookup table matching VLC's `SetYUV`.
pub fn build_rgb32_table(layout: PixelLayout) -> Vec<u32> {
    build_rgb_table_u32(layout)
}

fn build_rgb_table_u32(layout: PixelLayout) -> Vec<u32> {
    let mut table = vec![0u32; RGB_TABLE_SIZE];
    let r_max = layout.pack(255, 0, 0);
    let g_max = layout.pack(0, 255, 0);
    let b_max = layout.pack(0, 0, 255);

    for i in 0..RED_MARGIN {
        table[RED_OFFSET - RED_MARGIN + i] = 0;
        table[RED_OFFSET + 256 + i] = r_max;
    }
    for i in 0..GREEN_MARGIN {
        table[GREEN_OFFSET - GREEN_MARGIN + i] = 0;
        table[GREEN_OFFSET + 256 + i] = g_max;
    }
    for i in 0..BLUE_MARGIN {
        table[BLUE_OFFSET - BLUE_MARGIN + i] = 0;
        table[BLUE_OFFSET + 256 + i] = b_max;
    }
    for i in 0..256 {
        let c = i as u32;
        table[RED_OFFSET + i] = layout.pack(c, 0, 0);
        table[GREEN_OFFSET + i] = layout.pack(0, c, 0);
        table[BLUE_OFFSET + i] = layout.pack(0, 0, c);
    }
    table
}

/// Build horizontal offset array and scaling indicators (`SetOffset` in `i420_rgb16.c`).
///
/// Populates `offset` with `pic_width` step values whenever `pic_width != width`,
/// and returns `(hscale, vscale)`.
pub fn set_offset(
    width: usize,
    height: usize,
    pic_width: usize,
    pic_height: usize,
    offset: &mut Vec<i32>,
) -> (bool, VerticalScale) {
    let hscale = if pic_width == width {
        false
    } else if pic_width > width {
        offset.clear();
        offset.reserve(pic_width);
        let mut scale_count = pic_width as isize;
        let w = width as isize;
        let pw = pic_width as isize;
        for _ in 0..width {
            while {
                scale_count -= w;
                scale_count > 0
            } {
                offset.push(0);
            }
            offset.push(1);
            scale_count += pw;
        }
        true
    } else {
        offset.clear();
        offset.reserve(pic_width);
        let mut scale_count = pic_width as isize;
        let w = width as isize;
        let pw = pic_width as isize;
        for _ in 0..pic_width {
            let mut step = 1;
            while {
                scale_count -= pw;
                scale_count > 0
            } {
                step += 1;
            }
            offset.push(step);
            scale_count += w;
        }
        true
    };

    let vscale = if pic_height == height {
        VerticalScale::None
    } else if pic_height > height {
        VerticalScale::Expand
    } else {
        VerticalScale::Reduce
    };

    (hscale, vscale)
}

/// Ensure `buffer` can hold at least `width * bytespp` bytes (`AllocateOrGrow` in `i420_rgb.h`).
pub fn allocate_or_grow(buffer: &mut Vec<u8>, width: usize, bytespp: u8) -> VlcResult<()> {
    if bytespp == 0 {
        return Err(VlcError::InvalidArg("bytespp must be non-zero".to_string()));
    }
    if (u32::MAX as usize) / (bytespp as usize) < width {
        return Err(VlcError::NoMem);
    }
    let needed = width
        .checked_mul(bytespp as usize)
        .ok_or(VlcError::NoMem)?;
    if buffer.len() < needed {
        buffer.resize(needed, 0);
    }
    Ok(())
}

/// Pixel abstraction unifying `I420_RGB16` (`u16`, 2 Bpp) and `I420_RGB32` (`u32`, 4 Bpp).
trait RgbPixel: Copy {
    const BYTES_PP: u8;
    fn bitor(self, rhs: Self) -> Self;
    fn read_ne(bytes: &[u8]) -> Self;
    fn write_ne(bytes: &mut [u8], val: Self);
}

impl RgbPixel for u16 {
    const BYTES_PP: u8 = 2;

    #[inline]
    fn bitor(self, rhs: Self) -> Self {
        self | rhs
    }

    #[inline]
    fn read_ne(bytes: &[u8]) -> Self {
        u16::from_ne_bytes([bytes[0], bytes[1]])
    }

    #[inline]
    fn write_ne(bytes: &mut [u8], val: Self) {
        bytes[..2].copy_from_slice(&val.to_ne_bytes());
    }
}

impl RgbPixel for u32 {
    const BYTES_PP: u8 = 4;

    #[inline]
    fn bitor(self, rhs: Self) -> Self {
        self | rhs
    }

    #[inline]
    fn read_ne(bytes: &[u8]) -> Self {
        u32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
    }

    #[inline]
    fn write_ne(bytes: &mut [u8], val: Self) {
        bytes[..4].copy_from_slice(&val.to_ne_bytes());
    }
}

#[inline]
fn read_byte(plane: &[u8], idx: isize) -> u8 {
    if idx < 0 {
        0
    } else {
        plane.get(idx as usize).copied().unwrap_or(0)
    }
}

#[inline]
fn convert_y_pixel<P: RgbPixel>(
    y_val: u8,
    red: i32,
    green: i32,
    blue: i32,
    table: &[P],
) -> P {
    let base = y_val as isize;
    let max_idx = (table.len() - 1) as isize;
    let r_idx = (base + RED_BIAS + red as isize).clamp(0, max_idx) as usize;
    let g_idx = (base + GREEN_BIAS + green as isize).clamp(0, max_idx) as usize;
    let b_idx = (base + BLUE_BIAS + blue as isize).clamp(0, max_idx) as usize;
    table[r_idx].bitor(table[g_idx]).bitor(table[b_idx])
}

#[inline]
fn chroma_deltas(u_val: u8, v_val: u8) -> (i32, i32, i32) {
    let u = u_val as i32;
    let v = v_val as i32;
    let red = (V_RED_COEF * v) >> SHIFT;
    let green = (U_GREEN_COEF * u + V_GREEN_COEF * v) >> SHIFT;
    let blue = (U_BLUE_COEF * u) >> SHIFT;
    (red, green, blue)
}

#[inline]
fn write_pixel_at<P: RgbPixel>(dst: &mut [u8], byte_pos: isize, px: P) {
    if byte_pos >= 0 {
        let start = byte_pos as usize;
        let bpp = P::BYTES_PP as usize;
        if let Some(end) = start.checked_add(bpp)
            && let Some(slot) = dst.get_mut(start..end)
        {
            P::write_ne(slot, px);
        }
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn convert_pair<P: RgbPixel>(
    y_plane: &[u8],
    u_plane: &[u8],
    v_plane: &[u8],
    y_pos: &mut isize,
    u_pos: &mut isize,
    v_pos: &mut isize,
    dst: &mut [u8],
    buf_byte_pos: &mut isize,
    table: &[P],
) {
    let bpp = P::BYTES_PP as isize;
    let u_val = read_byte(u_plane, *u_pos);
    let v_val = read_byte(v_plane, *v_pos);
    *u_pos += 1;
    *v_pos += 1;
    let (red, green, blue) = chroma_deltas(u_val, v_val);

    let y0 = read_byte(y_plane, *y_pos);
    *y_pos += 1;
    let p0 = convert_y_pixel(y0, red, green, blue, table);
    write_pixel_at(dst, *buf_byte_pos, p0);
    *buf_byte_pos += bpp;

    let y1 = read_byte(y_plane, *y_pos);
    *y_pos += 1;
    let p1 = convert_y_pixel(y1, red, green, blue, table);
    write_pixel_at(dst, *buf_byte_pos, p1);
    *buf_byte_pos += bpp;
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn convert_8pixels<P: RgbPixel>(
    y_plane: &[u8],
    u_plane: &[u8],
    v_plane: &[u8],
    y_pos: &mut isize,
    u_pos: &mut isize,
    v_pos: &mut isize,
    dst: &mut [u8],
    buf_byte_pos: &mut isize,
    table: &[P],
) {
    for _ in 0..4 {
        convert_pair(
            y_plane,
            u_plane,
            v_plane,
            y_pos,
            u_pos,
            v_pos,
            dst,
            buf_byte_pos,
            table,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn convert_i420_to_rgb<P: RgbPixel>(
    fmt_in: &VideoFormat,
    fmt_out: &VideoFormat,
    buffer: &mut Vec<u8>,
    sys_bytespp: u8,
    offset: &mut Vec<i32>,
    table: &[P],
    src: &Picture,
    dest: &mut Picture,
) -> VlcResult<()> {
    if src.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "source picture must contain Y, U, and V planes".to_string(),
        ));
    }
    if dest.planes.is_empty() {
        return Err(VlcError::InvalidArg(
            "destination picture must contain at least 1 plane".to_string(),
        ));
    }

    let in_width = fmt_in.total_width();
    let in_height = fmt_in.total_height();
    let out_width = fmt_out.total_width();
    let out_height = fmt_out.total_height();

    if in_width == 0 || in_height == 0 || out_width == 0 || out_height == 0 {
        return Ok(());
    }

    let bpp = P::BYTES_PP as usize;
    let bpp_isize = bpp as isize;
    let chroma_width = (in_width / 2) as isize;

    let (b_hscale, vscale) = set_offset(in_width, in_height, out_width, out_height, offset);

    if b_hscale {
        let bytespp = if sys_bytespp != 0 {
            sys_bytespp
        } else {
            P::BYTES_PP
        };
        allocate_or_grow(buffer, in_width, bytespp)?;
    }

    if table.len() < RGB_TABLE_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "RGB lookup table must have at least {RGB_TABLE_SIZE} entries, got {}",
            table.len()
        )));
    }

    let y_plane = &src.planes[0].pixels;
    let u_plane = &src.planes[1].pixels;
    let v_plane = &src.planes[2].pixels;

    let source_margin =
        src.planes[0].pitch as isize - src.planes[0].visible_pitch as isize - fmt_in.x_offset as isize;
    let source_margin_c = src.planes[1].pitch as isize
        - src.planes[1].visible_pitch as isize
        - (fmt_in.x_offset / 2) as isize;

    let dest_pitch = dest.planes[0].pitch as isize;
    let right_margin = dest_pitch - dest.planes[0].visible_pitch as isize;
    let dest_pixels = &mut dest.planes[0].pixels;

    let rewind = ((in_width as isize).wrapping_neg() & 7) as usize;

    let mut y_pos: isize = 0;
    let mut u_pos: isize = 0;
    let mut v_pos: isize = 0;
    let mut pic_byte_pos: isize = 0;

    let mut scale_count: isize = if vscale == VerticalScale::Expand {
        out_height as isize
    } else {
        in_height as isize
    };

    let mut i_y: usize = 0;
    while i_y < in_height {
        let pic_start = pic_byte_pos;

        {
            let (row_dst, mut buf_byte_pos): (&mut [u8], isize) = if b_hscale {
                (buffer.as_mut_slice(), 0)
            } else {
                (dest_pixels.as_mut_slice(), pic_byte_pos)
            };

            if in_width >= 8 {
                for _ in 0..(in_width / 8) {
                    convert_8pixels(
                        y_plane,
                        u_plane,
                        v_plane,
                        &mut y_pos,
                        &mut u_pos,
                        &mut v_pos,
                        row_dst,
                        &mut buf_byte_pos,
                        table,
                    );
                }

                if rewind != 0 {
                    y_pos -= rewind as isize;
                    u_pos -= (rewind >> 1) as isize;
                    v_pos -= (rewind >> 1) as isize;
                    buf_byte_pos -= (rewind as isize) * bpp_isize;

                    convert_8pixels(
                        y_plane,
                        u_plane,
                        v_plane,
                        &mut y_pos,
                        &mut u_pos,
                        &mut v_pos,
                        row_dst,
                        &mut buf_byte_pos,
                        table,
                    );
                }
            } else {
                // Safe fallback for sub-8px widths where rewinding 8 pixels back would
                // step before line 0's origin.
                for _ in 0..(in_width / 2) {
                    convert_pair(
                        y_plane,
                        u_plane,
                        v_plane,
                        &mut y_pos,
                        &mut u_pos,
                        &mut v_pos,
                        row_dst,
                        &mut buf_byte_pos,
                        table,
                    );
                }
                if (in_width & 1) != 0 {
                    let u_val = read_byte(u_plane, u_pos);
                    let v_val = read_byte(v_plane, v_pos);
                    u_pos += 1;
                    v_pos += 1;
                    let (red, green, blue) = chroma_deltas(u_val, v_val);
                    let y_val = read_byte(y_plane, y_pos);
                    y_pos += 1;
                    let px = convert_y_pixel(y_val, red, green, blue, table);
                    write_pixel_at(row_dst, buf_byte_pos, px);
                }
            }
        }

        // SCALE_WIDTH
        if b_hscale {
            let mut buf_pixel_idx: isize = 0;
            for &step in offset.iter().take(out_width) {
                let src_off = (buf_pixel_idx.max(0) as usize) * bpp;
                if let Some(src_slice) = buffer.get(src_off..src_off + bpp) {
                    let px = P::read_ne(src_slice);
                    write_pixel_at(dest_pixels, pic_byte_pos, px);
                }
                pic_byte_pos += bpp_isize;
                buf_pixel_idx += step as isize;
            }
            pic_byte_pos += right_margin;
        } else {
            pic_byte_pos += dest_pitch;
        }

        // SCALE_HEIGHT( 420, BPP )
        if (i_y & 1) == 0 {
            u_pos -= chroma_width;
            v_pos -= chroma_width;
        }

        match vscale {
            VerticalScale::Reduce => {
                while {
                    scale_count -= out_height as isize;
                    scale_count > 0
                } {
                    y_pos += in_width as isize;
                    i_y += 1;
                    if (i_y & 1) != 0 {
                        u_pos += chroma_width;
                        v_pos += chroma_width;
                    }
                }
                scale_count += in_height as isize;
            }
            VerticalScale::Expand => {
                let copy_bytes = out_width * bpp;
                while {
                    scale_count -= in_height as isize;
                    scale_count > 0
                } {
                    if pic_start >= 0 && pic_byte_pos >= 0 {
                        let s = pic_start as usize;
                        let d = pic_byte_pos as usize;
                        if s + copy_bytes <= dest_pixels.len()
                            && d + copy_bytes <= dest_pixels.len()
                        {
                            dest_pixels.copy_within(s..s + copy_bytes, d);
                        }
                    }
                    pic_byte_pos += dest_pitch;
                }
                scale_count += out_height as isize;
            }
            VerticalScale::None => {}
        }

        y_pos += source_margin;
        if (i_y % 2) != 0 {
            u_pos += source_margin_c;
            v_pos += source_margin_c;
        }

        i_y += 1;
    }

    Ok(())
}

/// Convert YUV 4:2:0 (`I420`/`YV12`) to packed RGB 16-bpp (`I420_RGB16` in `i420_rgb16.c`).
pub fn i420_rgb16(filter: &mut Filter, src: &Picture, dest: &mut Picture) -> VlcResult<()> {
    let sys = &mut filter.sys;
    convert_i420_to_rgb::<u16>(
        &filter.fmt_in.video,
        &filter.fmt_out.video,
        &mut sys.buffer,
        sys.bytespp,
        &mut sys.offset,
        &sys.rgb16,
        src,
        dest,
    )
}

/// Convert YUV 4:2:0 (`I420`/`YV12`) to packed RGB 32-bpp (`I420_RGB32` in `i420_rgb16.c`).
pub fn i420_rgb32(filter: &mut Filter, src: &Picture, dest: &mut Picture) -> VlcResult<()> {
    let sys = &mut filter.sys;
    convert_i420_to_rgb::<u32>(
        &filter.fmt_in.video,
        &filter.fmt_out.video,
        &mut sys.buffer,
        sys.bytespp,
        &mut sys.offset,
        &sys.rgb32,
        src,
        dest,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_u16_px(pic: &Picture, x: usize, y: usize) -> u16 {
        let p = &pic.planes[0];
        let off = y * p.pitch + x * 2;
        u16::from_ne_bytes([p.pixels[off], p.pixels[off + 1]])
    }

    fn read_u32_px(pic: &Picture, x: usize, y: usize) -> u32 {
        let p = &pic.planes[0];
        let off = y * p.pitch + x * 4;
        u32::from_ne_bytes([
            p.pixels[off],
            p.pixels[off + 1],
            p.pixels[off + 2],
            p.pixels[off + 3],
        ])
    }

    #[test]
    fn test_set_offset_identity_expand_reduce() {
        let mut offset = Vec::new();

        let (hscale, vscale) = set_offset(16, 16, 16, 16, &mut offset);
        assert!(!hscale);
        assert_eq!(vscale, VerticalScale::None);
        assert!(offset.is_empty());

        let (hscale, vscale) = set_offset(4, 2, 8, 4, &mut offset);
        assert!(hscale);
        assert_eq!(vscale, VerticalScale::Expand);
        assert_eq!(offset, vec![0, 1, 0, 1, 0, 1, 0, 1]);

        let (hscale, vscale) = set_offset(8, 4, 4, 2, &mut offset);
        assert!(hscale);
        assert_eq!(vscale, VerticalScale::Reduce);
        assert_eq!(offset, vec![1, 2, 2, 2]);
    }

    #[test]
    fn test_allocate_or_grow_and_overflow() {
        let mut buf = Vec::new();
        allocate_or_grow(&mut buf, 16, 2).expect("grow to 32 bytes");
        assert_eq!(buf.len(), 32);

        allocate_or_grow(&mut buf, 8, 2).expect("keep larger buffer");
        assert_eq!(buf.len(), 32);

        assert!(allocate_or_grow(&mut buf, 16, 0).is_err());
        assert!(allocate_or_grow(&mut buf, u32::MAX as usize, 2).is_err());
    }

    #[test]
    fn test_i420_rgb16_unscaled_and_rewind() {
        let layout = PixelLayout::rgb565();
        let fourcc_i420 = VlcFourcc::from_bytes(*b"I420");
        let fourcc_rv16 = VlcFourcc::from_bytes(*b"RV16");

        // 10x2 exercises both the 8-pixel main loop and the i_rewind=6 tail pass.
        let mut filter = Filter::new(
            VideoFormat::new(10, 2, fourcc_i420),
            VideoFormat::new(10, 2, fourcc_rv16),
            FilterSys::new_rgb16(layout),
        );

        let mut src = Picture::new_i420(10, 2);
        // Row 0: neutral gray Y=128, Row 1: black Y=0; U=128, V=128 everywhere.
        src.planes[0].pixels[0..10].fill(128);
        src.planes[0].pixels[10..20].fill(0);
        src.planes[1].pixels.fill(128);
        src.planes[2].pixels.fill(128);

        let mut dest = Picture::new_packed(10, 2, 2, None);
        i420_rgb16(&mut filter, &src, &mut dest).expect("i420_rgb16 succeeds");

        let expected_gray = layout.pack(128, 128, 128) as u16;
        let expected_black = layout.pack(0, 0, 0) as u16;
        for x in 0..10 {
            assert_eq!(read_u16_px(&dest, x, 0), expected_gray, "row 0 col {x}");
            assert_eq!(read_u16_px(&dest, x, 1), expected_black, "row 1 col {x}");
        }
    }

    #[test]
    fn test_i420_rgb32_scaled_expand_and_reduce() {
        let layout = PixelLayout::xrgb8888();
        let fourcc_i420 = VlcFourcc::from_bytes(*b"I420");
        let fourcc_rv32 = VlcFourcc::from_bytes(*b"RV32");

        // Expand 8x2 -> 16x4
        let mut filter_up = Filter::new(
            VideoFormat::new(8, 2, fourcc_i420),
            VideoFormat::new(16, 4, fourcc_rv32),
            FilterSys::new_rgb32(layout),
        );
        let mut src_up = Picture::new_i420(8, 2);
        src_up.planes[0].pixels[0..8].fill(64);
        src_up.planes[0].pixels[8..16].fill(200);
        src_up.planes[1].pixels.fill(128);
        src_up.planes[2].pixels.fill(128);

        let mut dest_up = Picture::new_packed(16, 4, 4, None);
        i420_rgb32(&mut filter_up, &src_up, &mut dest_up).expect("upscale succeeds");

        let px_64 = layout.pack(64, 64, 64);
        let px_200 = layout.pack(200, 200, 200);
        for x in 0..16 {
            assert_eq!(read_u32_px(&dest_up, x, 0), px_64);
            assert_eq!(read_u32_px(&dest_up, x, 1), px_64);
            assert_eq!(read_u32_px(&dest_up, x, 2), px_200);
            assert_eq!(read_u32_px(&dest_up, x, 3), px_200);
        }

        // Reduce 16x4 -> 8x2 (rows 0 and 2 selected; saturated V=255 on row 2 -> high red)
        let mut filter_down = Filter::new(
            VideoFormat::new(16, 4, fourcc_i420),
            VideoFormat::new(8, 2, fourcc_rv32),
            FilterSys::new_rgb32(layout),
        );
        let mut src_down = Picture::new_i420(16, 4);
        // Row 0: Y=50, Row 1: Y=100 (skipped), Row 2: Y=255, Row 3: Y=10 (skipped)
        src_down.planes[0].pixels[0..16].fill(50);
        src_down.planes[0].pixels[16..32].fill(100);
        src_down.planes[0].pixels[32..48].fill(255);
        src_down.planes[0].pixels[48..64].fill(10);
        src_down.planes[1].pixels.fill(128);
        // Chroma line 0 (rows 0..1): V=128; chroma line 1 (rows 2..3): V=255
        src_down.planes[2].pixels[0..8].fill(128);
        src_down.planes[2].pixels[8..16].fill(255);

        let mut dest_down = Picture::new_packed(8, 2, 4, None);
        i420_rgb32(&mut filter_down, &src_down, &mut dest_down).expect("downscale succeeds");

        let px_50 = layout.pack(50, 50, 50);
        for x in 0..8 {
            assert_eq!(read_u32_px(&dest_down, x, 0), px_50);
            let row1_px = read_u32_px(&dest_down, x, 1);
            let r = (row1_px >> 16) & 0xff;
            let g = (row1_px >> 8) & 0xff;
            assert_eq!(r, 255, "saturated red expected on row 1");
            assert!(g < 255, "green should be lower than red for V=255");
        }
    }
}
