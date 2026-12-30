//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/i420_rgb16_x86.c`
//! (including the YUV-to-RGB fixed-point math and line-scaling logic from
//! `modules/video_chroma/i420_rgb.h` and `modules/video_chroma/i420_rgb_sse2.h`).
//!
//! Upstream copyright & license:
//! - Copyright (C) 2000-2012 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar <sam@zoy.org>, Damien Fouilleul <damienf@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// FourCC constants for I420 input and packed RGB output formats.
pub const FOURCC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const FOURCC_RV15: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const FOURCC_RV16: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const FOURCC_RGB32: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const FOURCC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const FOURCC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const FOURCC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const FOURCC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");

/// Plane indices for planar YUV420 (`I420`) pictures.
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;

/// Fixed-point YUV->RGB conversion coefficients matching `i420_rgb_sse2.h` (`pmulhw` constants).
const COEFF_CB_GREEN: i32 = -3203; // 0xf37d as i16
const COEFF_CR_GREEN: i32 = -6660; // 0xe5fc as i16
const COEFF_CB_BLUE: i32 = 16531; // 0x4093 as i16
const COEFF_CR_RED: i32 = 13074; // 0x3312 as i16
const COEFF_Y_SCALE: i32 = 9535; // 0x253f as i16

/// Vertical scaling mode determined by [`set_offset`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VerticalScale {
    /// Source height equals destination height (`0`).
    #[default]
    None,
    /// Destination height is greater than source height (`1`).
    Expand,
    /// Destination height is smaller than source height (`-1`).
    Reduce,
}

impl VerticalScale {
    /// Returns the integer indicator matching upstream `i_vscale` (`0`, `1`, or `-1`).
    pub const fn as_i32(self) -> i32 {
        match self {
            Self::None => 0,
            Self::Expand => 1,
            Self::Reduce => -1,
        }
    }
}

/// Supported packed RGB destination formats from `i420_rgb16_x86.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RgbOutputFormat {
    /// 15-bit RGB (`0rrrrrgggggbbbbb`, little-endian `u16`).
    R5G5B5,
    /// 16-bit RGB (`rrrrrggggggbbbbb`, little-endian `u16`).
    R5G6B5,
    /// 32-bit `A8R8G8B8` (little-endian `[B, G, R, A]`, `A = 0`).
    A8R8G8B8,
    /// 32-bit `R8G8B8A8` (little-endian `[A, B, G, R]`, `A = 0`).
    R8G8B8A8,
    /// 32-bit `B8G8R8A8` (little-endian `[A, R, G, B]`, `A = 0`).
    B8G8R8A8,
    /// 32-bit `A8B8G8R8` (little-endian `[R, G, B, A]`, `A = 0`).
    A8B8G8R8,
}

impl RgbOutputFormat {
    /// Bytes per pixel for this output format.
    pub const fn bytes_per_pixel(self) -> u8 {
        match self {
            Self::R5G5B5 | Self::R5G6B5 => 2,
            Self::A8R8G8B8 | Self::R8G8B8A8 | Self::B8G8R8A8 | Self::A8B8G8R8 => 4,
        }
    }

    /// Packs a single `(r, g, b)` pixel into `dst` (must be at least `bytes_per_pixel()` bytes).
    #[inline]
    pub fn pack_pixel(self, r: u8, g: u8, b: u8, dst: &mut [u8]) {
        match self {
            Self::R5G5B5 => {
                let px: u16 =
                    (((r as u16) >> 3) << 10) | (((g as u16) >> 3) << 5) | ((b as u16) >> 3);
                dst[..2].copy_from_slice(&px.to_le_bytes());
            }
            Self::R5G6B5 => {
                let px: u16 =
                    (((r as u16) >> 3) << 11) | (((g as u16) >> 2) << 5) | ((b as u16) >> 3);
                dst[..2].copy_from_slice(&px.to_le_bytes());
            }
            Self::A8R8G8B8 => {
                // SSE2_UNPACK_32_ARGB: [B, G, R, 0]
                dst[0] = b;
                dst[1] = g;
                dst[2] = r;
                dst[3] = 0;
            }
            Self::R8G8B8A8 => {
                // SSE2_UNPACK_32_RGBA: [0, B, G, R]
                dst[0] = 0;
                dst[1] = b;
                dst[2] = g;
                dst[3] = r;
            }
            Self::B8G8R8A8 => {
                // SSE2_UNPACK_32_BGRA: [0, R, G, B]
                dst[0] = 0;
                dst[1] = r;
                dst[2] = g;
                dst[3] = b;
            }
            Self::A8B8G8R8 => {
                // SSE2_UNPACK_32_ABGR: [R, G, B, 0]
                dst[0] = r;
                dst[1] = g;
                dst[2] = b;
                dst[3] = 0;
            }
        }
    }
}

/// Video format geometry (`video_format_t` subset used by chroma filters).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_x_offset: usize,
    pub i_y_offset: usize,
    pub i_visible_width: usize,
    pub i_visible_height: usize,
}

impl VideoFormat {
    /// Creates a `VideoFormat` with zero offsets.
    pub const fn new(chroma: VlcFourcc, width: usize, height: usize) -> Self {
        Self {
            i_chroma: chroma,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: width,
            i_visible_height: height,
        }
    }

    /// Effective span width (`i_x_offset + i_visible_width`).
    pub const fn effective_width(self) -> usize {
        self.i_x_offset + self.i_visible_width
    }

    /// Effective span height (`i_y_offset + i_visible_height`).
    pub const fn effective_height(self) -> usize {
        self.i_y_offset + self.i_visible_height
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub i_pitch: usize,
    pub i_visible_pitch: usize,
    pub i_lines: usize,
    pub i_visible_lines: usize,
}

impl Plane {
    /// Allocates a tightly packed plane of `pitch * lines` bytes initialized to zero.
    pub fn new(pitch: usize, visible_pitch: usize, lines: usize) -> Self {
        Self {
            pixels: vec![0u8; pitch.saturating_mul(lines)],
            i_pitch: pitch,
            i_visible_pitch: visible_pitch,
            i_lines: lines,
            i_visible_lines: lines,
        }
    }
}

/// Video picture container (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Allocates an I420 planar picture (`Y`, `U`, `V` planes) for the given dimensions.
    pub fn new_i420(width: usize, height: usize) -> Self {
        let cw = width.div_ceil(2);
        let ch = height.div_ceil(2);
        Self {
            format: VideoFormat::new(FOURCC_I420, width, height),
            planes: vec![
                Plane::new(width, width, height),
                Plane::new(cw, cw, ch),
                Plane::new(cw, cw, ch),
            ],
        }
    }

    /// Allocates a packed RGB destination picture for the given format and dimensions.
    pub fn new_rgb(chroma: VlcFourcc, width: usize, height: usize, bytespp: u8) -> Self {
        let pitch = width.saturating_mul(bytespp as usize);
        Self {
            format: VideoFormat::new(chroma, width, height),
            planes: vec![Plane::new(pitch, pitch, height)],
        }
    }
}

/// Chroma filter private state (`filter_sys_t` from `i420_rgb.h`).
#[derive(Debug, Clone, Default)]
pub struct FilterSys {
    pub p_buffer: Vec<u8>,
    pub i_bytespp: u8,
    pub p_offset: Vec<i32>,
}

impl FilterSys {
    /// Creates a new filter state configured for `bytespp` bytes per pixel.
    pub fn new(bytespp: u8) -> Self {
        Self {
            p_buffer: Vec::new(),
            i_bytespp: bytespp,
            p_offset: Vec::new(),
        }
    }

    /// Ports `AllocateOrGrow` from `i420_rgb.h`, growing `p_buffer` to hold `width * bytespp`.
    pub fn allocate_or_grow(&mut self, width: usize, bytespp: u8) -> VlcResult<()> {
        let bpp = bytespp as usize;
        if bpp == 0 {
            return Err(VlcError::InvalidArg("bytes per pixel must be non-zero".into()));
        }
        let needed = width.checked_mul(bpp).ok_or(VlcError::NoMem)?;
        if self.p_buffer.len() < needed {
            self.p_buffer.resize(needed, 0);
        }
        Ok(())
    }
}

/// Chroma conversion filter (`filter_t`).
#[derive(Debug, Clone)]
pub struct Filter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub p_sys: FilterSys,
}

impl Filter {
    /// Creates a filter instance from input and output video formats.
    pub fn new(fmt_in: VideoFormat, fmt_out: VideoFormat, bytespp: u8) -> Self {
        Self {
            fmt_in,
            fmt_out,
            p_sys: FilterSys::new(bytespp),
        }
    }
}

/// Ports `SetOffset` from `modules/video_chroma/i420_rgb16_x86.c`.
///
/// Builds the horizontal scaling step offset array in `offset` and returns
/// `(b_hscale, i_vscale)`.
pub fn set_offset(
    width: usize,
    height: usize,
    pic_width: usize,
    pic_height: usize,
    offset: &mut Vec<i32>,
) -> (bool, VerticalScale) {
    offset.clear();

    let hscale = if pic_width == width {
        // No horizontal scaling: conversion writes directly to the picture.
        false
    } else if pic_width > width {
        if width == 0 {
            false
        } else {
            // Prepare scaling array for horizontal extension.
            let mut scale_count = pic_width as i32;
            let w = width as i32;
            let pw = pic_width as i32;
            offset.reserve(pic_width);
            for _ in 0..width {
                loop {
                    scale_count -= w;
                    if scale_count <= 0 {
                        break;
                    }
                    offset.push(0);
                }
                offset.push(1);
                scale_count += pw;
            }
            true
        }
    } else if pic_width == 0 {
        false
    } else {
        // Prepare scaling array for horizontal reduction.
        let mut scale_count = pic_width as i32;
        let w = width as i32;
        let pw = pic_width as i32;
        offset.reserve(pic_width);
        for _ in 0..pic_width {
            let mut step = 1i32;
            loop {
                scale_count -= pw;
                if scale_count <= 0 {
                    break;
                }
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

/// Converts a single `(Y, U, V)` sample triple to `(R, G, B)` using the exact
/// 16-bit fixed-point `pmulhw` arithmetic from `i420_rgb_sse2.h`.
#[inline]
pub fn yuv_to_rgb_pixel(y: u8, u: u8, v: u8) -> (u8, u8, u8) {
    let cb = (u as i16 - 128) << 3;
    let cr = (v as i16 - 128) << 3;

    let cb_green = ((cb as i32 * COEFF_CB_GREEN) >> 16) as i16;
    let cr_green = ((cr as i32 * COEFF_CR_GREEN) >> 16) as i16;
    let c_blue = ((cb as i32 * COEFF_CB_BLUE) >> 16) as i16;
    let c_red = ((cr as i32 * COEFF_CR_RED) >> 16) as i16;
    let c_green = cb_green.saturating_add(cr_green);

    let y_sub = y.saturating_sub(16);
    let y_scaled = ((((y_sub as i16) << 3) as i32 * COEFF_Y_SCALE) >> 16) as i16;

    let r = y_scaled.saturating_add(c_red).clamp(0, 255) as u8;
    let g = y_scaled.saturating_add(c_green).clamp(0, 255) as u8;
    let b = y_scaled.saturating_add(c_blue).clamp(0, 255) as u8;
    (r, g, b)
}

/// Converts a single source YUV420 scanline into packed RGB pixels in `line_out`.
fn convert_scanline(
    y_row: &[u8],
    u_row: &[u8],
    v_row: &[u8],
    width: usize,
    format: RgbOutputFormat,
    line_out: &mut [u8],
) {
    let bytespp = format.bytes_per_pixel() as usize;
    for x in 0..width {
        let cx = x >> 1;
        let (r, g, b) = yuv_to_rgb_pixel(y_row[x], u_row[cx], v_row[cx]);
        let dst_off = x * bytespp;
        format.pack_pixel(r, g, b, &mut line_out[dst_off..dst_off + bytespp]);
    }
}

/// Scales a converted scanline horizontally using `offset` (`SCALE_WIDTH` macro).
fn scale_width_line(
    src_line: &[u8],
    dst_line: &mut [u8],
    out_width: usize,
    bytespp: usize,
    offset: &[i32],
) {
    let mut src_idx: usize = 0;
    for (out_x, &step) in offset.iter().take(out_width).enumerate() {
        let src_off = src_idx * bytespp;
        let dst_off = out_x * bytespp;
        dst_line[dst_off..dst_off + bytespp].copy_from_slice(&src_line[src_off..src_off + bytespp]);
        let next = src_idx as isize + step as isize;
        src_idx = if next < 0 { 0 } else { next as usize };
    }
}

/// Shared I420 -> packed RGB conversion & scaling engine implementing all six
/// entry points in `modules/video_chroma/i420_rgb16_x86.c`.
fn convert_i420_to_rgb(
    filter: &mut Filter,
    src: &Picture,
    dest: &mut Picture,
    format: RgbOutputFormat,
) -> VlcResult<()> {
    let bytespp = format.bytes_per_pixel();
    filter.p_sys.i_bytespp = bytespp;
    let bpp = bytespp as usize;

    let in_width = filter.fmt_in.effective_width();
    let in_height = filter.fmt_in.effective_height();
    let out_width = filter.fmt_out.effective_width();
    let out_height = filter.fmt_out.effective_height();

    if in_width == 0 || in_height == 0 || out_width == 0 || out_height == 0 {
        return Ok(());
    }

    if src.planes.len() < 3 {
        return Err(VlcError::InvalidArg("I420 source requires 3 planes (Y, U, V)".into()));
    }
    if dest.planes.is_empty() {
        return Err(VlcError::InvalidArg("destination requires at least 1 plane".into()));
    }

    let y_plane = &src.planes[Y_PLANE];
    let u_plane = &src.planes[U_PLANE];
    let v_plane = &src.planes[V_PLANE];

    let c_width = in_width.div_ceil(2);
    let c_height = in_height.div_ceil(2);

    if y_plane.i_pitch < in_width
        || y_plane.pixels.len() < (in_height - 1) * y_plane.i_pitch + in_width
    {
        return Err(VlcError::InvalidArg("source Y plane too small".into()));
    }
    if u_plane.i_pitch < c_width
        || u_plane.pixels.len() < (c_height - 1) * u_plane.i_pitch + c_width
        || v_plane.i_pitch < c_width
        || v_plane.pixels.len() < (c_height - 1) * v_plane.i_pitch + c_width
    {
        return Err(VlcError::InvalidArg("source U/V plane too small".into()));
    }

    let dest_plane = &mut dest.planes[0];
    let out_row_bytes = out_width.checked_mul(bpp).ok_or(VlcError::NoMem)?;
    if dest_plane.i_pitch < out_row_bytes
        || dest_plane.pixels.len() < (out_height - 1) * dest_plane.i_pitch + out_row_bytes
    {
        return Err(VlcError::InvalidArg("destination plane too small".into()));
    }

    let (b_hscale, vscale) =
        set_offset(in_width, in_height, out_width, out_height, &mut filter.p_sys.p_offset);

    if b_hscale {
        filter.p_sys.allocate_or_grow(in_width, bytespp)?;
    }

    let mut scale_count: i32 = match vscale {
        VerticalScale::Expand => out_height as i32,
        VerticalScale::None | VerticalScale::Reduce => in_height as i32,
    };

    let in_row_bytes = in_width * bpp;
    let dst_pitch = dest_plane.i_pitch;

    let mut i_y: usize = 0;
    let mut dst_y: usize = 0;

    while i_y < in_height && dst_y < out_height {
        let y_off = i_y * y_plane.i_pitch;
        let c_off_u = (i_y >> 1) * u_plane.i_pitch;
        let c_off_v = (i_y >> 1) * v_plane.i_pitch;

        let y_row = &y_plane.pixels[y_off..y_off + in_width];
        let u_row = &u_plane.pixels[c_off_u..c_off_u + c_width];
        let v_row = &v_plane.pixels[c_off_v..c_off_v + c_width];

        let dst_row_off = dst_y * dst_pitch;
        if b_hscale {
            let line_buf = &mut filter.p_sys.p_buffer[..in_row_bytes];
            convert_scanline(y_row, u_row, v_row, in_width, format, line_buf);
            let dst_line = &mut dest_plane.pixels[dst_row_off..dst_row_off + out_row_bytes];
            scale_width_line(
                line_buf,
                dst_line,
                out_width,
                bpp,
                &filter.p_sys.p_offset,
            );
        } else {
            let dst_line = &mut dest_plane.pixels[dst_row_off..dst_row_off + in_row_bytes];
            convert_scanline(y_row, u_row, v_row, in_width, format, dst_line);
        }

        let last_written_row_off = dst_row_off;
        dst_y += 1;

        // Ports SCALE_HEIGHT(420, bpp) vertical scaling loop.
        match vscale {
            VerticalScale::None => {}
            VerticalScale::Reduce => {
                loop {
                    scale_count -= out_height as i32;
                    if scale_count <= 0 {
                        break;
                    }
                    i_y += 1;
                }
                scale_count += in_height as i32;
            }
            VerticalScale::Expand => {
                loop {
                    scale_count -= in_height as i32;
                    if scale_count <= 0 || dst_y >= out_height {
                        break;
                    }
                    let dup_off = dst_y * dst_pitch;
                    dest_plane.pixels.copy_within(
                        last_written_row_off..last_written_row_off + out_row_bytes,
                        dup_off,
                    );
                    dst_y += 1;
                }
                scale_count += out_height as i32;
            }
        }

        i_y += 1;
    }

    Ok(())
}

/// Ports `I420_R5G5B5` from `modules/video_chroma/i420_rgb16_x86.c`.
pub fn i420_r5g5b5(filter: &mut Filter, src: &Picture, dest: &mut Picture) -> VlcResult<()> {
    convert_i420_to_rgb(filter, src, dest, RgbOutputFormat::R5G5B5)
}

/// Ports `I420_R5G6B5` from `modules/video_chroma/i420_rgb16_x86.c`.
pub fn i420_r5g6b5(filter: &mut Filter, src: &Picture, dest: &mut Picture) -> VlcResult<()> {
    convert_i420_to_rgb(filter, src, dest, RgbOutputFormat::R5G6B5)
}

/// Ports `I420_A8R8G8B8` from `modules/video_chroma/i420_rgb16_x86.c`.
pub fn i420_a8r8g8b8(filter: &mut Filter, src: &Picture, dest: &mut Picture) -> VlcResult<()> {
    convert_i420_to_rgb(filter, src, dest, RgbOutputFormat::A8R8G8B8)
}

/// Ports `I420_R8G8B8A8` from `modules/video_chroma/i420_rgb16_x86.c`.
pub fn i420_r8g8b8a8(filter: &mut Filter, src: &Picture, dest: &mut Picture) -> VlcResult<()> {
    convert_i420_to_rgb(filter, src, dest, RgbOutputFormat::R8G8B8A8)
}

/// Ports `I420_B8G8R8A8` from `modules/video_chroma/i420_rgb16_x86.c`.
pub fn i420_b8g8r8a8(filter: &mut Filter, src: &Picture, dest: &mut Picture) -> VlcResult<()> {
    convert_i420_to_rgb(filter, src, dest, RgbOutputFormat::B8G8R8A8)
}

/// Ports `I420_A8B8G8R8` from `modules/video_chroma/i420_rgb16_x86.c`.
pub fn i420_a8b8g8r8(filter: &mut Filter, src: &Picture, dest: &mut Picture) -> VlcResult<()> {
    convert_i420_to_rgb(filter, src, dest, RgbOutputFormat::A8B8G8R8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_offset_identity_expand_and_reduce() {
        let mut offset = Vec::new();

        // Identity (no scaling)
        let (hscale, vscale) = set_offset(16, 16, 16, 16, &mut offset);
        assert!(!hscale);
        assert_eq!(vscale, VerticalScale::None);
        assert!(offset.is_empty());

        // Horizontal and vertical expansion: 2 -> 5
        let (hscale, vscale) = set_offset(2, 2, 5, 5, &mut offset);
        assert!(hscale);
        assert_eq!(vscale, VerticalScale::Expand);
        assert_eq!(offset, vec![0, 0, 1, 0, 1]);
        assert_eq!(offset.iter().sum::<i32>(), 2);

        // Horizontal and vertical reduction: 5 -> 2
        let (hscale, vscale) = set_offset(5, 5, 2, 2, &mut offset);
        assert!(hscale);
        assert_eq!(vscale, VerticalScale::Reduce);
        assert_eq!(offset, vec![1, 3]);
        assert_eq!(offset.iter().sum::<i32>(), 4);
    }

    #[test]
    fn yuv_to_rgb_matches_sse2_fixed_point_constants() {
        // Black (studio swing Y=16, U=128, V=128) -> (0, 0, 0)
        assert_eq!(yuv_to_rgb_pixel(16, 128, 128), (0, 0, 0));
        // Neutral gray (Y=128, U=128, V=128) -> equal R=G=B
        let (r, g, b) = yuv_to_rgb_pixel(128, 128, 128);
        assert_eq!(r, g);
        assert_eq!(g, b);
        assert_eq!(r, 130);
        // Saturated red chroma -> high R, zero G/B
        assert_eq!(yuv_to_rgb_pixel(81, 90, 240), (253, 0, 0));
    }

    #[test]
    fn i420_16bit_r5g5b5_and_r5g6b5_packing() {
        let mut src = Picture::new_i420(4, 2);
        src.planes[Y_PLANE].pixels.fill(81);
        src.planes[U_PLANE].pixels.fill(90);
        src.planes[V_PLANE].pixels.fill(240);

        let fmt_in = VideoFormat::new(FOURCC_I420, 4, 2);
        let fmt_out_15 = VideoFormat::new(FOURCC_RV15, 4, 2);
        let mut filter_15 = Filter::new(fmt_in, fmt_out_15, 2);
        let mut dest_15 = Picture::new_rgb(FOURCC_RV15, 4, 2, 2);
        i420_r5g5b5(&mut filter_15, &src, &mut dest_15).unwrap();
        let px15 = u16::from_le_bytes([dest_15.planes[0].pixels[0], dest_15.planes[0].pixels[1]]);
        assert_eq!(px15, (253u16 >> 3) << 10);

        let fmt_out_16 = VideoFormat::new(FOURCC_RV16, 4, 2);
        let mut filter_16 = Filter::new(fmt_in, fmt_out_16, 2);
        let mut dest_16 = Picture::new_rgb(FOURCC_RV16, 4, 2, 2);
        i420_r5g6b5(&mut filter_16, &src, &mut dest_16).unwrap();
        let px16 = u16::from_le_bytes([dest_16.planes[0].pixels[0], dest_16.planes[0].pixels[1]]);
        assert_eq!(px16, (253u16 >> 3) << 11);
    }

    #[test]
    fn i420_32bit_layouts_and_scaling() {
        // 2x2 source scaled up to 4x4 destination across all four 32-bit layouts
        let mut src = Picture::new_i420(2, 2);
        // Row 0: Y=81, Row 1: Y=235; U=90, V=240
        src.planes[Y_PLANE].pixels[0..2].copy_from_slice(&[81, 81]);
        src.planes[Y_PLANE].pixels[2..4].copy_from_slice(&[235, 235]);
        src.planes[U_PLANE].pixels[0] = 90;
        src.planes[V_PLANE].pixels[0] = 240;

        let (r0, g0, b0) = yuv_to_rgb_pixel(81, 90, 240);
        let (r1, g1, b1) = yuv_to_rgb_pixel(235, 90, 240);

        let fmt_in = VideoFormat::new(FOURCC_I420, 2, 2);

        // A8R8G8B8 -> [B, G, R, 0]
        let mut f_argb = Filter::new(fmt_in, VideoFormat::new(FOURCC_ARGB, 4, 4), 4);
        let mut d_argb = Picture::new_rgb(FOURCC_ARGB, 4, 4, 4);
        i420_a8r8g8b8(&mut f_argb, &src, &mut d_argb).unwrap();
        assert_eq!(&d_argb.planes[0].pixels[0..4], &[b0, g0, r0, 0]);
        assert_eq!(&d_argb.planes[0].pixels[16..20], &[b0, g0, r0, 0]); // duplicated row 1
        assert_eq!(&d_argb.planes[0].pixels[32..36], &[b1, g1, r1, 0]); // row 2

        // R8G8B8A8 -> [0, B, G, R]
        let mut f_rgba = Filter::new(fmt_in, VideoFormat::new(FOURCC_RGBA, 4, 4), 4);
        let mut d_rgba = Picture::new_rgb(FOURCC_RGBA, 4, 4, 4);
        i420_r8g8b8a8(&mut f_rgba, &src, &mut d_rgba).unwrap();
        assert_eq!(&d_rgba.planes[0].pixels[0..4], &[0, b0, g0, r0]);

        // B8G8R8A8 -> [0, R, G, B]
        let mut f_bgra = Filter::new(fmt_in, VideoFormat::new(FOURCC_BGRA, 4, 4), 4);
        let mut d_bgra = Picture::new_rgb(FOURCC_BGRA, 4, 4, 4);
        i420_b8g8r8a8(&mut f_bgra, &src, &mut d_bgra).unwrap();
        assert_eq!(&d_bgra.planes[0].pixels[0..4], &[0, r0, g0, b0]);

        // A8B8G8R8 -> [R, G, B, 0]
        let mut f_abgr = Filter::new(fmt_in, VideoFormat::new(FOURCC_ABGR, 4, 4), 4);
        let mut d_abgr = Picture::new_rgb(FOURCC_ABGR, 4, 4, 4);
        i420_a8b8g8r8(&mut f_abgr, &src, &mut d_abgr).unwrap();
        assert_eq!(&d_abgr.planes[0].pixels[0..4], &[r0, g0, b0, 0]);
    }
}
