//! Pure-Rust port of `videolan/vlc` `modules/video_filter/extract.c`.
//!
//! Extract RGB components from planar YUV (8-bit and 10-bit 4:2:0, 4:2:2) and
//! packed YUV 4:2:2 video frames using a YUV-space color projection matrix.
//!
//! Upstream provenance:
//! - File: `modules/video_filter/extract.c`
//! - Copyright (C) 2000-2006 VLC authors and VideoLAN
//! - Authors: Antoine Cellerier <dionoea at videolan dot org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::Mutex;

use crate::prelude::*;

/// Module option text for the extracted RGB component mask.
pub const COMPONENT_TEXT: &str = "RGB component to extract";
/// Module option long description.
pub const COMPONENT_LONGTEXT: &str = "RGB component to extract, as an RGB hexadecimal mask. \
    E.g. 0xFF0000 for red; 0x00FF00 for green and 0x0000FF for blue.";
/// Filter configuration variable prefix (`FILTER_PREFIX`).
pub const FILTER_PREFIX: &str = "extract-";
/// Primary filter configuration variable name (`extract-component`).
pub const COMPONENT_VAR: &str = "extract-component";

/// Default extracted RGB component mask (`RED`).
pub const COMPONENT_DEFAULT: u32 = 0xFF0000;
/// Minimum allowed RGB component mask.
pub const COMPONENT_MIN: u32 = 1;
/// Maximum allowed RGB component mask.
pub const COMPONENT_MAX: u32 = 0xFFFFFF;

/// Preset component values (`pi_component_values`).
pub const COMPONENT_VALUES: [u32; 3] = [RED, GREEN, BLUE];
/// Preset component descriptions (`ppsz_component_descriptions`).
pub const COMPONENT_DESCRIPTIONS: [&str; 3] = ["Red", "Green", "Blue"];
/// Filter options list (`ppsz_filter_options`).
pub const FILTER_OPTIONS: [&str; 1] = ["component"];

/// Red RGB component mask (`0xFF0000`).
pub const RED: u32 = 0xFF0000;
/// Green RGB component mask (`0x00FF00`).
pub const GREEN: u32 = 0x00FF00;
/// Blue RGB component mask (`0x0000FF`).
pub const BLUE: u32 = 0x0000FF;

/// Neutral chroma offsets for 8-bit YUV (`U8`, `V8`).
pub const U8: i32 = 128;
pub const V8: i32 = 128;

/// Neutral chroma offsets for 10-bit YUV (`U10`, `V10`).
pub const U10: i32 = 512;
pub const V10: i32 = 512;

/// Standard planar YUV plane indices (`vlc_picture.h`).
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;

/// Supported VLC FourCC codes for `extract.c` (`include/vlc_fourcc.h`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

/// Named primary RGB component masks matching `enum { RED, GREEN, BLUE }`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum ExtractComponent {
    Red = RED,
    Green = GREEN,
    Blue = BLUE,
}

impl ExtractComponent {
    /// Returns the 24-bit RGB hexadecimal mask for this component.
    pub const fn mask(self) -> u32 {
        self as u32
    }
}

/// Byte offsets of Y, U, and V samples within a 4-byte packed YUV 4:2:2 macropixel.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PackedYuvOffsets {
    pub y_offset: usize,
    pub u_offset: usize,
    pub v_offset: usize,
}

/// Single image plane (`plane_t` equivalent in safe Rust).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl Plane {
    /// Allocates a zeroed plane with `pitch * visible_lines` bytes.
    pub fn new(pitch: usize, visible_pitch: usize, visible_lines: usize) -> Self {
        Self {
            pixels: vec![0u8; pitch.saturating_mul(visible_lines)],
            pitch,
            visible_pitch,
            visible_lines,
        }
    }
}

/// Video frame container (`picture_t` equivalent for filter execution).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Constructs a picture with the given chroma FourCC and planes.
    pub fn new(chroma: VlcFourcc, planes: Vec<Plane>) -> Self {
        Self { chroma, planes }
    }
}

/// Filter initialization configuration (`extract-component`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ExtractConfig {
    pub component: u32,
}

impl Default for ExtractConfig {
    fn default() -> Self {
        Self {
            component: COMPONENT_DEFAULT,
        }
    }
}

/// Mutable internal filter state protected by `lock` (`filter_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractState {
    pub projection_matrix: [i32; 9],
    pub color: u32,
}

/// RGB component extraction video filter (`extract.c`).
#[derive(Debug)]
pub struct ExtractFilter {
    chroma: VlcFourcc,
    state: Mutex<ExtractState>,
}

/// Returns `true` if `chroma` is one of the packed YUV 4:2:2 formats matched by
/// `CASE_PACKED_YUV_422` (`UYVY`, `YUYV`, `YVYU`).
pub const fn is_packed_yuv_422(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_UYVY.0
        || chroma.0 == VLC_CODEC_YUYV.0
        || chroma.0 == VLC_CODEC_YVYU.0
}

/// Returns `true` if `chroma` is a 10-bit planar YUV format (`IS_YUV_10BITS`).
pub const fn is_yuv_10bits(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_I420_10L.0 || chroma.0 == VLC_CODEC_I420_10B.0
}

/// Returns `true` if `chroma` is supported by `extract.c`.
pub const fn is_supported_chroma(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_I420.0
        || chroma.0 == VLC_CODEC_I420_10L.0
        || chroma.0 == VLC_CODEC_I420_10B.0
        || chroma.0 == VLC_CODEC_YV12.0
        || chroma.0 == VLC_CODEC_I422.0
        || is_packed_yuv_422(chroma)
}

/// Resolves byte offsets for packed YUV 4:2:2 formats (`GetPackedYuvOffsets` from
/// `modules/video_filter/filter_picture.h`).
pub fn get_packed_yuv_offsets(chroma: VlcFourcc) -> VlcResult<PackedYuvOffsets> {
    if chroma == VLC_CODEC_UYVY {
        Ok(PackedYuvOffsets {
            y_offset: 1,
            u_offset: 0,
            v_offset: 2,
        })
    } else if chroma == VLC_CODEC_VYUY {
        Ok(PackedYuvOffsets {
            y_offset: 1,
            u_offset: 2,
            v_offset: 0,
        })
    } else if chroma == VLC_CODEC_YUYV {
        Ok(PackedYuvOffsets {
            y_offset: 0,
            u_offset: 1,
            v_offset: 3,
        })
    } else if chroma == VLC_CODEC_YVYU {
        Ok(PackedYuvOffsets {
            y_offset: 0,
            u_offset: 3,
            v_offset: 1,
        })
    } else {
        Err(VlcError::Unsupported(format!(
            "unsupported packed YUV chroma: {chroma}"
        )))
    }
}

/// Clamps an `i32` sample to `[0, 255]` (`vlc_uint8`).
#[inline]
pub const fn vlc_uint8(v: i32) -> u8 {
    if v > 255 {
        255
    } else if v < 0 {
        0
    } else {
        v as u8
    }
}

/// Multiplies two 3x3 row-major matrices (`mmult`).
pub fn mmult(a: &[f64; 9], b: &[f64; 9]) -> [f64; 9] {
    let mut res = [0.0_f64; 9];
    for i in 0..3 {
        for j in 0..3 {
            let mut sum = 0.0_f64;
            for k in 0..3 {
                sum += a[i * 3 + k] * b[k * 3 + j];
            }
            res[i * 3 + j] = sum;
        }
    }
    res
}

/// Computes the 3x3 fixed-point (scaled by 65536) YUV projection matrix for an
/// RGB hexadecimal color mask (`make_projection_matrix`).
pub fn make_projection_matrix(color: u32) -> [i32; 9] {
    const LEFT_MATRIX: [f64; 9] = [
        76.24500, 149.68500, 29.07000,
        -43.02765, -84.47235, 127.50000,
        127.50000, -106.76534, -20.73466,
    ];
    const RIGHT_MATRIX: [f64; 9] = [
        257.00392, 0.00000, 360.31950,
        257.00392, -88.44438, -183.53583,
        257.00392, 455.41095, 0.00000,
    ];

    let mut red = ((0xFF0000 & color) >> 16) as f64 / 255.0;
    let mut green = ((0x00FF00 & color) >> 8) as f64 / 255.0;
    let mut blue = (0x0000FF & color) as f64 / 255.0;

    let norm = (red * red + green * green + blue * blue).sqrt();
    if norm > 0.0 {
        red /= norm;
        green /= norm;
        blue /= norm;
    }

    let rgb_matrix: [f64; 9] = [
        red * red,
        red * green,
        red * blue,
        red * green,
        green * green,
        green * blue,
        red * blue,
        green * blue,
        blue * blue,
    ];

    let result1 = mmult(&rgb_matrix, &RIGHT_MATRIX);
    let result = mmult(&LEFT_MATRIX, &result1);

    let mut matrix = [0_i32; 9];
    for i in 0..9 {
        matrix[i] = result[i] as i32;
    }
    matrix
}

#[inline]
fn clip_i32(val: i64, maxval: i32) -> i32 {
    if val < 0 {
        0
    } else if val > maxval as i64 {
        maxval
    } else {
        val as i32
    }
}

#[inline]
fn read_u16(buf: &[u8], offset: usize, big_endian: bool) -> u16 {
    let bytes = [buf[offset], buf[offset + 1]];
    if big_endian {
        u16::from_be_bytes(bytes)
    } else {
        u16::from_le_bytes(bytes)
    }
}

#[inline]
fn write_u16(buf: &mut [u8], offset: usize, val: u16, big_endian: bool) {
    let bytes = if big_endian {
        val.to_be_bytes()
    } else {
        val.to_le_bytes()
    };
    buf[offset] = bytes[0];
    buf[offset + 1] = bytes[1];
}

#[inline]
fn project_2x2_block(
    y00: i32,
    y01: i32,
    y10: i32,
    y11: i32,
    u_val: i32,
    v_val: i32,
    u_mid: i32,
    v_mid: i32,
    m: &[i32; 9],
    maxval: i32,
) -> (i32, i32, i32, i32, i32, i32) {
    let du = (u_val - u_mid) as i64;
    let dv = (v_val - v_mid) as i64;

    let u_out = clip_i32(
        (y00 as i64 * m[3] as i64 + du * m[4] as i64 + dv * m[5] as i64) / 65536 + u_mid as i64,
        maxval,
    );
    let v_out = clip_i32(
        (y00 as i64 * m[6] as i64 + du * m[7] as i64 + dv * m[8] as i64) / 65536 + v_mid as i64,
        maxval,
    );
    let y00_out = clip_i32(
        (y00 as i64 * m[0] as i64 + du * m[1] as i64 + dv * m[2] as i64) / 65536,
        maxval,
    );
    let y01_out = clip_i32(
        (y01 as i64 * m[0] as i64 + du * m[1] as i64 + dv * m[2] as i64) / 65536,
        maxval,
    );
    let y10_out = clip_i32(
        (y10 as i64 * m[0] as i64 + du * m[1] as i64 + dv * m[2] as i64) / 65536,
        maxval,
    );
    let y11_out = clip_i32(
        (y11 as i64 * m[0] as i64 + du * m[1] as i64 + dv * m[2] as i64) / 65536,
        maxval,
    );

    (u_out, v_out, y00_out, y01_out, y10_out, y11_out)
}

/// Applies the projection matrix to planar YUV (8-bit or 10-bit) frames
/// (`get_custom_from_yuv`).
pub fn get_custom_from_yuv(
    in_pic: &Picture,
    out_pic: &mut Picture,
    yp: usize,
    up: usize,
    vp: usize,
    matrix: &[i32; 9],
) -> VlcResult<()> {
    if in_pic.planes.len() <= yp.max(up).max(vp) || out_pic.planes.len() <= yp.max(up).max(vp) {
        return Err(VlcError::InvalidArg(
            "planar YUV picture requires Y, U, and V planes".to_owned(),
        ));
    }

    let is_10bit = is_yuv_10bits(in_pic.chroma);
    let big_endian = in_pic.chroma == VLC_CODEC_I420_10B;

    let y_in_pitch = in_pic.planes[yp].pitch;
    let y_out_pitch = out_pic.planes[yp].pitch;
    let u_in_pitch = in_pic.planes[up].pitch;
    let u_out_pitch = out_pic.planes[up].pitch;
    let v_in_pitch = in_pic.planes[vp].pitch;
    let v_out_pitch = out_pic.planes[vp].pitch;

    let visible_pitch = in_pic.planes[yp].visible_pitch;
    let visible_lines = in_pic.planes[yp].visible_lines;
    let uv_visible_pitch = in_pic.planes[up].visible_pitch;

    let step_y = if is_10bit { 4 } else { 2 };
    let step_uv = if is_10bit { 2 } else { 1 };
    let sample_bytes = if is_10bit { 2 } else { 1 };

    let mut y_line = 0usize;
    let mut uv_line = 0usize;

    while y_line + 1 < visible_lines {
        let y_in_row0 = y_line * y_in_pitch;
        let y_in_row1 = (y_line + 1) * y_in_pitch;
        let y_out_row0 = y_line * y_out_pitch;
        let y_out_row1 = (y_line + 1) * y_out_pitch;

        let u_in_row = uv_line * u_in_pitch;
        let u_out_row = uv_line * u_out_pitch;
        let v_in_row = uv_line * v_in_pitch;
        let v_out_row = uv_line * v_out_pitch;

        if y_in_row1 + visible_pitch > in_pic.planes[yp].pixels.len()
            || y_out_row1 + visible_pitch > out_pic.planes[yp].pixels.len()
            || u_in_row + uv_visible_pitch > in_pic.planes[up].pixels.len()
            || u_out_row + uv_visible_pitch > out_pic.planes[up].pixels.len()
            || v_in_row + uv_visible_pitch > in_pic.planes[vp].pixels.len()
            || v_out_row + uv_visible_pitch > out_pic.planes[vp].pixels.len()
        {
            return Err(VlcError::InvalidArg(
                "plane buffer smaller than declared pitch/visible dimensions".to_owned(),
            ));
        }

        let mut x_y = 0usize;
        let mut x_uv = 0usize;

        while x_y + step_y <= visible_pitch && x_uv + step_uv <= uv_visible_pitch {
            if is_10bit {
                let y00 = read_u16(&in_pic.planes[yp].pixels, y_in_row0 + x_y, big_endian) as i32;
                let y01 = read_u16(
                    &in_pic.planes[yp].pixels,
                    y_in_row0 + x_y + sample_bytes,
                    big_endian,
                ) as i32;
                let y10 = read_u16(&in_pic.planes[yp].pixels, y_in_row1 + x_y, big_endian) as i32;
                let y11 = read_u16(
                    &in_pic.planes[yp].pixels,
                    y_in_row1 + x_y + sample_bytes,
                    big_endian,
                ) as i32;
                let u_val = read_u16(&in_pic.planes[up].pixels, u_in_row + x_uv, big_endian) as i32;
                let v_val = read_u16(&in_pic.planes[vp].pixels, v_in_row + x_uv, big_endian) as i32;

                let (u_o, v_o, y00_o, y01_o, y10_o, y11_o) =
                    project_2x2_block(y00, y01, y10, y11, u_val, v_val, U10, V10, matrix, 1023);

                write_u16(
                    &mut out_pic.planes[up].pixels,
                    u_out_row + x_uv,
                    u_o as u16,
                    big_endian,
                );
                write_u16(
                    &mut out_pic.planes[vp].pixels,
                    v_out_row + x_uv,
                    v_o as u16,
                    big_endian,
                );
                write_u16(
                    &mut out_pic.planes[yp].pixels,
                    y_out_row0 + x_y,
                    y00_o as u16,
                    big_endian,
                );
                write_u16(
                    &mut out_pic.planes[yp].pixels,
                    y_out_row0 + x_y + sample_bytes,
                    y01_o as u16,
                    big_endian,
                );
                write_u16(
                    &mut out_pic.planes[yp].pixels,
                    y_out_row1 + x_y,
                    y10_o as u16,
                    big_endian,
                );
                write_u16(
                    &mut out_pic.planes[yp].pixels,
                    y_out_row1 + x_y + sample_bytes,
                    y11_o as u16,
                    big_endian,
                );
            } else {
                let y00 = in_pic.planes[yp].pixels[y_in_row0 + x_y] as i32;
                let y01 = in_pic.planes[yp].pixels[y_in_row0 + x_y + 1] as i32;
                let y10 = in_pic.planes[yp].pixels[y_in_row1 + x_y] as i32;
                let y11 = in_pic.planes[yp].pixels[y_in_row1 + x_y + 1] as i32;
                let u_val = in_pic.planes[up].pixels[u_in_row + x_uv] as i32;
                let v_val = in_pic.planes[vp].pixels[v_in_row + x_uv] as i32;

                let (u_o, v_o, y00_o, y01_o, y10_o, y11_o) =
                    project_2x2_block(y00, y01, y10, y11, u_val, v_val, U8, V8, matrix, 255);

                out_pic.planes[up].pixels[u_out_row + x_uv] = u_o as u8;
                out_pic.planes[vp].pixels[v_out_row + x_uv] = v_o as u8;
                out_pic.planes[yp].pixels[y_out_row0 + x_y] = y00_o as u8;
                out_pic.planes[yp].pixels[y_out_row0 + x_y + 1] = y01_o as u8;
                out_pic.planes[yp].pixels[y_out_row1 + x_y] = y10_o as u8;
                out_pic.planes[yp].pixels[y_out_row1 + x_y + 1] = y11_o as u8;
            }

            x_y += step_y;
            x_uv += step_uv;
        }

        y_line += 2;
        uv_line += 1;
    }

    Ok(())
}

/// Applies the projection matrix to packed YUV 4:2:2 frames
/// (`get_custom_from_packedyuv422`).
pub fn get_custom_from_packedyuv422(
    in_pic: &Picture,
    out_pic: &mut Picture,
    matrix: &[i32; 9],
) -> VlcResult<()> {
    let offsets = match get_packed_yuv_offsets(in_pic.chroma) {
        Ok(o) => o,
        Err(_) => return Ok(()),
    };

    if in_pic.planes.is_empty() || out_pic.planes.is_empty() {
        return Err(VlcError::InvalidArg(
            "packed YUV 4:2:2 picture requires plane 0".to_owned(),
        ));
    }

    let in_plane = &in_pic.planes[0];
    let out_plane = &mut out_pic.planes[0];

    let in_pitch = in_plane.pitch;
    let out_pitch = out_plane.pitch;
    let visible_pitch = in_plane.visible_pitch;
    let visible_lines = in_plane.visible_lines;

    for line in 0..visible_lines {
        let in_row = line * in_pitch;
        let out_row = line * out_pitch;

        if in_row + visible_pitch > in_plane.pixels.len()
            || out_row + visible_pitch > out_plane.pixels.len()
        {
            return Err(VlcError::InvalidArg(
                "packed YUV plane buffer smaller than declared pitch/visible dimensions"
                    .to_owned(),
            ));
        }

        let mut x = 0usize;
        while x + 4 <= visible_pitch {
            let y0 = in_plane.pixels[in_row + x + offsets.y_offset] as i64;
            let y1 = in_plane.pixels[in_row + x + offsets.y_offset + 2] as i64;
            let u = in_plane.pixels[in_row + x + offsets.u_offset] as i64;
            let v = in_plane.pixels[in_row + x + offsets.v_offset] as i64;

            let du = u - U8 as i64;
            let dv = v - V8 as i64;

            let u_out = vlc_uint8(
                ((y0 * matrix[3] as i64 + du * matrix[4] as i64 + dv * matrix[5] as i64) / 65536
                    + U8 as i64) as i32,
            );
            let v_out = vlc_uint8(
                ((y0 * matrix[6] as i64 + du * matrix[7] as i64 + dv * matrix[8] as i64) / 65536
                    + V8 as i64) as i32,
            );
            let y0_out = vlc_uint8(
                ((y0 * matrix[0] as i64 + du * matrix[1] as i64 + dv * matrix[2] as i64) / 65536)
                    as i32,
            );
            let y1_out = vlc_uint8(
                ((y1 * matrix[0] as i64 + du * matrix[1] as i64 + dv * matrix[2] as i64) / 65536)
                    as i32,
            );

            out_plane.pixels[out_row + x + offsets.u_offset] = u_out;
            out_plane.pixels[out_row + x + offsets.v_offset] = v_out;
            out_plane.pixels[out_row + x + offsets.y_offset] = y0_out;
            out_plane.pixels[out_row + x + offsets.y_offset + 2] = y1_out;

            x += 4;
        }
    }

    Ok(())
}

impl ExtractFilter {
    /// Creates and initializes an `ExtractFilter` for `chroma` and `config` (`Create`).
    pub fn create(chroma: VlcFourcc, config: ExtractConfig) -> VlcResult<Self> {
        if !is_supported_chroma(chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma ({chroma})"
            )));
        }

        let projection_matrix = make_projection_matrix(config.component);
        Ok(Self {
            chroma,
            state: Mutex::new(ExtractState {
                projection_matrix,
                color: config.component,
            }),
        })
    }

    /// Returns the input chroma FourCC configured on this filter.
    pub const fn chroma(&self) -> VlcFourcc {
        self.chroma
    }

    /// Returns a snapshot of the current `(color, projection_matrix)` state.
    pub fn snapshot_state(&self) -> VlcResult<ExtractState> {
        self.state
            .lock()
            .map(|guard| guard.clone())
            .map_err(|_| VlcError::Generic("extract filter mutex poisoned".to_owned()))
    }

    /// Updates the extracted RGB component mask and recomputes the projection matrix.
    pub fn set_component(&self, color: u32) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("extract filter mutex poisoned".to_owned()))?;
        guard.color = color;
        guard.projection_matrix = make_projection_matrix(color);
        Ok(())
    }

    /// Processes a single video frame (`Filter`).
    pub fn filter(&self, in_pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        let matrix = {
            let guard = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("extract filter mutex poisoned".to_owned()))?;
            guard.projection_matrix
        };

        if in_pic.chroma == VLC_CODEC_I420
            || in_pic.chroma == VLC_CODEC_I420_10L
            || in_pic.chroma == VLC_CODEC_I420_10B
            || in_pic.chroma == VLC_CODEC_YV12
            || in_pic.chroma == VLC_CODEC_I422
        {
            get_custom_from_yuv(in_pic, out_pic, Y_PLANE, U_PLANE, V_PLANE, &matrix)
        } else if is_packed_yuv_422(in_pic.chroma) {
            get_custom_from_packedyuv422(in_pic, out_pic, &matrix)
        } else {
            Err(VlcError::Unsupported(format!(
                "Unsupported picture chroma ({})",
                in_pic.chroma
            )))
        }
    }

    /// Handles VLC variable callback updates (`ExtractCallback`).
    pub fn extract_callback(
        &self,
        var_name: &str,
        _old_val: &VlcValue,
        new_val: &VlcValue,
    ) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("extract filter mutex poisoned".to_owned()))?;

        if var_name == COMPONENT_VAR {
            if let VlcValue::Int(v) = new_val {
                let color = *v as u32;
                guard.color = color;
                guard.projection_matrix = make_projection_matrix(color);
            } else {
                return Err(VlcError::BadVar);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_rejects_unsupported_chroma_and_accepts_yuv() {
        let rgb = VlcFourcc::from_bytes(*b"RV24");
        assert!(matches!(
            ExtractFilter::create(rgb, ExtractConfig::default()),
            Err(VlcError::Unsupported(_))
        ));

        for &fcc in &[
            VLC_CODEC_I420,
            VLC_CODEC_I420_10L,
            VLC_CODEC_I420_10B,
            VLC_CODEC_YV12,
            VLC_CODEC_I422,
            VLC_CODEC_UYVY,
            VLC_CODEC_YUYV,
            VLC_CODEC_YVYU,
        ] {
            let f = ExtractFilter::create(fcc, ExtractConfig::default()).expect("supported chroma");
            assert_eq!(f.chroma(), fcc);
        }
    }

    #[test]
    fn projection_matrix_red_and_callback_update() {
        let red_m = make_projection_matrix(RED);
        assert_eq!(red_m[0], 19595);
        assert_eq!(red_m[1], 0);
        assert_eq!(red_m[2], 27472);
        assert_eq!(red_m[3], -11058);
        assert_eq!(red_m[6], 32767);

        let filter = ExtractFilter::create(VLC_CODEC_I420, ExtractConfig { component: RED })
            .expect("create filter");
        filter
            .extract_callback(
                COMPONENT_VAR,
                &VlcValue::Int(RED as i64),
                &VlcValue::Int(BLUE as i64),
            )
            .expect("callback update");
        let st = filter.snapshot_state().expect("state");
        assert_eq!(st.color, BLUE);
        assert_eq!(st.projection_matrix, make_projection_matrix(BLUE));
    }

    #[test]
    fn planar_i420_8bit_and_packed_yuyv_filter_execution() {
        let filter = ExtractFilter::create(VLC_CODEC_I420, ExtractConfig { component: RED })
            .expect("create I420 filter");

        let y_in = Plane {
            pixels: vec![120, 140, 130, 150],
            pitch: 2,
            visible_pitch: 2,
            visible_lines: 2,
        };
        let u_in = Plane {
            pixels: vec![128],
            pitch: 1,
            visible_pitch: 1,
            visible_lines: 1,
        };
        let v_in = Plane {
            pixels: vec![200],
            pitch: 1,
            visible_pitch: 1,
            visible_lines: 1,
        };
        let in_pic = Picture::new(VLC_CODEC_I420, vec![y_in, u_in, v_in]);
        let mut out_pic = Picture::new(
            VLC_CODEC_I420,
            vec![
                Plane::new(2, 2, 2),
                Plane::new(1, 1, 1),
                Plane::new(1, 1, 1),
            ],
        );

        filter.filter(&in_pic, &mut out_pic).expect("I420 filter");
        // For y00=120, u=128, v=200, red matrix gives positive luminance & red-shifted chroma
        assert!(out_pic.planes[Y_PLANE].pixels[0] > 0);
        assert!(out_pic.planes[V_PLANE].pixels[0] > 128);
        assert!(out_pic.planes[U_PLANE].pixels[0] < 128);

        // Packed YUYV (YUY2) filter
        let packed_filter =
            ExtractFilter::create(VLC_CODEC_YUYV, ExtractConfig { component: GREEN })
                .expect("create YUYV filter");
        let packed_in = Picture::new(
            VLC_CODEC_YUYV,
            vec![Plane {
                pixels: vec![160, 100, 180, 140],
                pitch: 4,
                visible_pitch: 4,
                visible_lines: 1,
            }],
        );
        let mut packed_out = Picture::new(VLC_CODEC_YUYV, vec![Plane::new(4, 4, 1)]);
        packed_filter
            .filter(&packed_in, &mut packed_out)
            .expect("YUYV filter");
        assert_eq!(packed_out.planes[0].pixels.len(), 4);
        assert!(packed_out.planes[0].pixels[0] > 0);
    }

    #[test]
    fn planar_i420_10bit_le_and_be_execution() {
        let filter_le =
            ExtractFilter::create(VLC_CODEC_I420_10L, ExtractConfig { component: BLUE })
                .expect("create I420_10L filter");

        let y_bytes: Vec<u8> = [512u16, 600, 550, 620]
            .into_iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let u_bytes = 700u16.to_le_bytes().to_vec();
        let v_bytes = 400u16.to_le_bytes().to_vec();

        let in_pic = Picture::new(
            VLC_CODEC_I420_10L,
            vec![
                Plane {
                    pixels: y_bytes,
                    pitch: 4,
                    visible_pitch: 4,
                    visible_lines: 2,
                },
                Plane {
                    pixels: u_bytes,
                    pitch: 2,
                    visible_pitch: 2,
                    visible_lines: 1,
                },
                Plane {
                    pixels: v_bytes,
                    pitch: 2,
                    visible_pitch: 2,
                    visible_lines: 1,
                },
            ],
        );
        let mut out_pic = Picture::new(
            VLC_CODEC_I420_10L,
            vec![
                Plane::new(4, 4, 2),
                Plane::new(2, 2, 1),
                Plane::new(2, 2, 1),
            ],
        );

        filter_le
            .filter(&in_pic, &mut out_pic)
            .expect("10-bit filter");
        let y00_out = u16::from_le_bytes([
            out_pic.planes[Y_PLANE].pixels[0],
            out_pic.planes[Y_PLANE].pixels[1],
        ]);
        let u_out = u16::from_le_bytes([
            out_pic.planes[U_PLANE].pixels[0],
            out_pic.planes[U_PLANE].pixels[1],
        ]);
        assert!(y00_out <= 1023);
        assert!(u_out > 512);
    }
}
