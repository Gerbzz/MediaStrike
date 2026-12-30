//! Pure-Rust port of `videolan/vlc` header `modules/codec/omxil/qcom.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/codec/omxil/qcom.h` (declarations for `modules/codec/omxil/qcom.c`)
//! - Copyright (C) 2012 Rafaël Carré
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides the Qualcomm 64x32 tiled NV12 (`QOMX_COLOR_FormatYUV420PackedSemiPlanar64x32Tile2m8ka`)
//! pixel-format conversion contract (`qcom_convert`) and self-contained picture/plane types
//! corresponding to `picture_t` from `<vlc_picture.h>`.

use crate::prelude::*;

/// Tile width in pixels/bytes for Qualcomm 64x32 tiled NV12 frames.
pub const QCOM_TILE_WIDTH: usize = 64;

/// Tile height in lines for Qualcomm 64x32 tiled NV12 frames.
pub const QCOM_TILE_HEIGHT: usize = 32;

/// Number of bytes per luma or interleaved chroma tile (`64 * 32 = 2048`).
pub const QCOM_TILE_SIZE: usize = QCOM_TILE_WIDTH * QCOM_TILE_HEIGHT;

/// Alignment granularity of the luma plane in bytes (`4 * QCOM_TILE_SIZE = 8192`).
pub const QCOM_TILE_GROUP_SIZE: usize = 4 * QCOM_TILE_SIZE;

/// Standard VLC NV12 fourcc (`VLC_CODEC_NV12`).
pub const QCOM_NV12_FOURCC: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");

/// Video format description corresponding to `video_format_t` in `<vlc_es.h>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
}

impl VideoFormat {
    /// Creates a video format with visible dimensions equal to coded dimensions and 1:1 SAR.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            i_chroma: chroma,
            i_width: width,
            i_height: height,
            i_visible_width: width,
            i_visible_height: height,
            i_x_offset: 0,
            i_y_offset: 0,
            i_sar_num: 1,
            i_sar_den: 1,
        }
    }
}

/// C-style alias matching `<vlc_es.h>` `video_format_t`.
pub type video_format_t = VideoFormat;

/// Image plane buffer corresponding to `plane_t` in `<vlc_picture.h>`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plane {
    pub p_pixels: Vec<u8>,
    pub i_lines: usize,
    pub i_pitch: usize,
    pub i_pixel_pitch: usize,
    pub i_visible_lines: usize,
    pub i_visible_pitch: usize,
}

impl Plane {
    /// Allocates a zero-initialized plane buffer of `lines * pitch` bytes.
    pub fn new(lines: usize, pitch: usize) -> Self {
        Self {
            p_pixels: vec![0u8; lines.saturating_mul(pitch)],
            i_lines: lines,
            i_pitch: pitch,
            i_pixel_pitch: 1,
            i_visible_lines: lines,
            i_visible_pitch: pitch,
        }
    }
}

/// C-style alias matching `<vlc_picture.h>` `plane_t`.
pub type plane_t = Plane;

/// Video picture buffer corresponding to `picture_t` in `<vlc_picture.h>`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub p: Vec<Plane>,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u32,
}

impl Picture {
    /// Allocates a 2-plane NV12 picture with the given coded dimensions and row pitch.
    pub fn new_nv12(width: u32, height: u32, pitch: usize) -> VlcResult<Self> {
        let w = width as usize;
        let h = height as usize;
        if w == 0 || h < 2 {
            return Err(VlcError::InvalidArg(
                "NV12 picture dimensions must be at least 1x2".to_string(),
            ));
        }
        if pitch < w {
            return Err(VlcError::InvalidArg(format!(
                "plane pitch ({pitch}) must be >= picture width ({w})"
            )));
        }

        let y_plane = Plane::new(h, pitch);
        let uv_plane = Plane::new(h / 2, pitch);
        Ok(Self {
            format: VideoFormat::new(QCOM_NV12_FOURCC, width, height),
            p: vec![y_plane, uv_plane],
            date: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: true,
            b_top_field_first: false,
            i_nb_fields: 2,
        })
    }
}

/// C-style alias matching `<vlc_picture.h>` `picture_t`.
pub type picture_t = Picture;

/// Trait representing the header contract of `modules/codec/omxil/qcom.h`.
pub trait QcomConverter {
    /// Converts a Qualcomm 64x32 tiled NV12 buffer into a linear NV12 [`Picture`].
    fn convert(&self, src: &[u8], pic: &mut Picture) -> VlcResult<()>;
}

/// Stateless Qualcomm 64x32 tiled NV12 converter implementing [`QcomConverter`].
#[derive(Debug, Clone, Copy, Default)]
pub struct QcomTileConverter;

impl QcomConverter for QcomTileConverter {
    fn convert(&self, src: &[u8], pic: &mut Picture) -> VlcResult<()> {
        qcom_convert(src, pic)
    }
}

/// Computes the linear tile index for tile coordinates `(x, y)` in a tile grid of size `w x h`.
#[inline]
pub const fn qcom_tile_pos(x: usize, y: usize, w: usize, h: usize) -> usize {
    let mut flim = x + (y & !1) * w;

    if (y & 1) != 0 {
        flim += (x & !3) + 2;
    } else if (h & 1) == 0 || y != (h - 1) {
        flim += (x + 2) & !3;
    }

    flim
}

/// Computes the required byte length of a Qualcomm 64x32 tiled NV12 source frame.
pub fn qcom_required_src_size(width: usize, height: usize) -> VlcResult<usize> {
    if width == 0 || height < 2 {
        return Err(VlcError::InvalidArg(
            "qcom frame dimensions must be at least 1x2".to_string(),
        ));
    }

    let tile_w = (width - 1) / QCOM_TILE_WIDTH + 1;
    let tile_w_align = (tile_w + 1) & !1;
    let tile_h_luma = (height - 1) / QCOM_TILE_HEIGHT + 1;
    let tile_h_chroma = (height / 2 - 1) / QCOM_TILE_HEIGHT + 1;

    let luma_size = align_luma_size(tile_w_align, tile_h_luma)?;
    let chroma_size = tile_w_align
        .checked_mul(tile_h_chroma)
        .and_then(|v| v.checked_mul(QCOM_TILE_SIZE))
        .ok_or_else(|| VlcError::InvalidArg("chroma tile size overflow".to_string()))?;

    luma_size
        .checked_add(chroma_size)
        .ok_or_else(|| VlcError::InvalidArg("total tiled frame size overflow".to_string()))
}

fn align_luma_size(tile_w_align: usize, tile_h_luma: usize) -> VlcResult<usize> {
    let raw = tile_w_align
        .checked_mul(tile_h_luma)
        .and_then(|v| v.checked_mul(QCOM_TILE_SIZE))
        .ok_or_else(|| VlcError::InvalidArg("luma tile size overflow".to_string()))?;

    if raw % QCOM_TILE_GROUP_SIZE != 0 {
        let groups = (raw - 1) / QCOM_TILE_GROUP_SIZE + 1;
        groups
            .checked_mul(QCOM_TILE_GROUP_SIZE)
            .ok_or_else(|| VlcError::InvalidArg("aligned luma size overflow".to_string()))
    } else {
        Ok(raw)
    }
}

/// Converts a Qualcomm 64x32 tiled NV12 frame (`src`) into planar/semi-planar NV12 `pic`.
///
/// Faithfully mirrors the C declaration `void qcom_convert(const uint8_t *src, picture_t *pic)`
/// in `modules/codec/omxil/qcom.h`, with full bounds validation and zero unsafe code.
pub fn qcom_convert(src: &[u8], pic: &mut Picture) -> VlcResult<()> {
    let width = pic.format.i_width as usize;
    let initial_height = pic.format.i_height as usize;

    if width == 0 || initial_height < 2 {
        return Err(VlcError::InvalidArg(
            "qcom_convert requires picture dimensions >= 1x2".to_string(),
        ));
    }
    if pic.p.len() < 2 {
        return Err(VlcError::InvalidArg(
            "qcom_convert requires at least 2 planes (Y and interleaved UV)".to_string(),
        ));
    }

    let pitch = pic.p[0].i_pitch;
    if pitch < width {
        return Err(VlcError::InvalidArg(format!(
            "luma pitch ({pitch}) is smaller than picture width ({width})"
        )));
    }

    let required_src = qcom_required_src_size(width, initial_height)?;
    if src.len() < required_src {
        return Err(VlcError::InvalidArg(format!(
            "source buffer too small: got {} bytes, need at least {required_src} bytes",
            src.len()
        )));
    }

    let (y_planes, uv_planes) = pic.p.split_at_mut(1);
    let y_dst = &mut y_planes[0].p_pixels;
    let uv_dst = &mut uv_planes[0].p_pixels;

    let min_y_len = (initial_height / 2 * 2)
        .saturating_sub(1)
        .saturating_mul(pitch)
        .saturating_add(width);
    let min_uv_len = (initial_height / 2)
        .saturating_sub(1)
        .saturating_mul(pitch)
        .saturating_add(width);
    if y_dst.len() < min_y_len || uv_dst.len() < min_uv_len {
        return Err(VlcError::InvalidArg(
            "destination picture plane buffer is smaller than required dimensions".to_string(),
        ));
    }

    let tile_w = (width - 1) / QCOM_TILE_WIDTH + 1;
    let tile_w_align = (tile_w + 1) & !1;
    let tile_h_luma = (initial_height - 1) / QCOM_TILE_HEIGHT + 1;
    let tile_h_chroma = (initial_height / 2 - 1) / QCOM_TILE_HEIGHT + 1;
    let luma_size = align_luma_size(tile_w_align, tile_h_luma)?;

    let mut remaining_height = initial_height;
    for y in 0..tile_h_luma {
        let mut row_width = width;
        let tile_height_total = remaining_height.min(QCOM_TILE_HEIGHT);
        let pair_rows = tile_height_total / 2;

        for x in 0..tile_w {
            let mut src_luma = qcom_tile_pos(x, y, tile_w_align, tile_h_luma) * QCOM_TILE_SIZE;
            let mut src_chroma =
                luma_size + qcom_tile_pos(x, y / 2, tile_w_align, tile_h_chroma) * QCOM_TILE_SIZE;
            if (y & 1) != 0 {
                src_chroma += QCOM_TILE_SIZE / 2;
            }

            let tile_width = row_width.min(QCOM_TILE_WIDTH);
            let mut luma_idx = y * QCOM_TILE_HEIGHT * pitch + x * QCOM_TILE_WIDTH;
            let mut chroma_idx = (luma_idx / pitch) * pitch / 2 + (luma_idx % pitch);

            for _ in 0..pair_rows {
                let dst_y0 = y_dst.get_mut(luma_idx..luma_idx + tile_width).ok_or_else(|| {
                    VlcError::InvalidArg("luma plane out of bounds".to_string())
                })?;
                let src_y0 = src.get(src_luma..src_luma + tile_width).ok_or_else(|| {
                    VlcError::InvalidArg("luma source out of bounds".to_string())
                })?;
                dst_y0.copy_from_slice(src_y0);
                src_luma += QCOM_TILE_WIDTH;
                luma_idx += pitch;

                let dst_y1 = y_dst.get_mut(luma_idx..luma_idx + tile_width).ok_or_else(|| {
                    VlcError::InvalidArg("luma plane out of bounds".to_string())
                })?;
                let src_y1 = src.get(src_luma..src_luma + tile_width).ok_or_else(|| {
                    VlcError::InvalidArg("luma source out of bounds".to_string())
                })?;
                dst_y1.copy_from_slice(src_y1);
                src_luma += QCOM_TILE_WIDTH;
                luma_idx += pitch;

                let dst_uv = uv_dst
                    .get_mut(chroma_idx..chroma_idx + tile_width)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("chroma plane out of bounds".to_string())
                    })?;
                let src_uv = src.get(src_chroma..src_chroma + tile_width).ok_or_else(|| {
                    VlcError::InvalidArg("chroma source out of bounds".to_string())
                })?;
                dst_uv.copy_from_slice(src_uv);
                src_chroma += QCOM_TILE_WIDTH;
                chroma_idx += pitch;
            }

            row_width = row_width.saturating_sub(QCOM_TILE_WIDTH);
        }

        remaining_height = remaining_height.saturating_sub(QCOM_TILE_HEIGHT);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_tile_pos_bijection() {
        assert_eq!(QCOM_TILE_WIDTH, 64);
        assert_eq!(QCOM_TILE_HEIGHT, 32);
        assert_eq!(QCOM_TILE_SIZE, 2048);
        assert_eq!(QCOM_TILE_GROUP_SIZE, 8192);
        assert_eq!(QCOM_NV12_FOURCC, VlcFourcc::from_bytes(*b"NV12"));

        // Verify tile_pos produces a strict bijection on 0..(w*h) for even w.
        for &(w, h) in &[(2usize, 2usize), (4, 3), (6, 4)] {
            let mut seen = vec![false; w * h];
            for y in 0..h {
                for x in 0..w {
                    let idx = qcom_tile_pos(x, y, w, h);
                    assert!(idx < w * h, "tile_pos out of range: {idx}");
                    assert!(!seen[idx], "duplicate tile_pos {idx} for ({x},{y})");
                    seen[idx] = true;
                }
            }
            assert!(seen.into_iter().all(|v| v));
        }
    }

    #[test]
    fn convert_single_tile_roundtrip() {
        // 64x32 fits in 1x1 visible tile; tile_w_align = 2, luma aligned to 4 tiles (8192 bytes).
        let width = 64u32;
        let height = 32u32;
        let src_len = qcom_required_src_size(width as usize, height as usize).unwrap();
        assert_eq!(src_len, QCOM_TILE_GROUP_SIZE + 2 * QCOM_TILE_SIZE);

        let mut src = vec![0u8; src_len];
        let luma_tile_offset = qcom_tile_pos(0, 0, 2, 1) * QCOM_TILE_SIZE;
        for row in 0..height as usize {
            for col in 0..width as usize {
                src[luma_tile_offset + row * QCOM_TILE_WIDTH + col] =
                    ((row * 7 + col) & 0xff) as u8;
            }
        }

        let chroma_base = QCOM_TILE_GROUP_SIZE;
        let chroma_tile_offset = chroma_base + qcom_tile_pos(0, 0, 2, 1) * QCOM_TILE_SIZE;
        for row in 0..(height as usize / 2) {
            for col in 0..width as usize {
                src[chroma_tile_offset + row * QCOM_TILE_WIDTH + col] =
                    ((row * 13 + col + 1) & 0xff) as u8;
            }
        }

        let mut pic = Picture::new_nv12(width, height, 64).unwrap();
        QcomTileConverter.convert(&src, &mut pic).unwrap();

        for row in 0..height as usize {
            for col in 0..width as usize {
                assert_eq!(
                    pic.p[0].p_pixels[row * 64 + col],
                    ((row * 7 + col) & 0xff) as u8
                );
            }
        }
        for row in 0..(height as usize / 2) {
            for col in 0..width as usize {
                assert_eq!(
                    pic.p[1].p_pixels[row * 64 + col],
                    ((row * 13 + col + 1) & 0xff) as u8
                );
            }
        }
    }

    #[test]
    fn convert_partial_right_and_bottom_edges_with_pitch() {
        // 80x36 spans 2x2 tiles (right tile 16px wide, bottom tile 4px tall) with pitch 96.
        let width = 80u32;
        let height = 36u32;
        let pitch = 96usize;
        let src_len = qcom_required_src_size(width as usize, height as usize).unwrap();
        let mut src = vec![0u8; src_len];

        // Fill tile (1, 1) luma and chroma with recognizable markers.
        let tile_w_align = 2;
        let tile_h_luma = 2;
        let tile_h_chroma = 1;
        let luma_size = align_luma_size(tile_w_align, tile_h_luma).unwrap();

        let luma_11 = qcom_tile_pos(1, 1, tile_w_align, tile_h_luma) * QCOM_TILE_SIZE;
        for row in 0..4usize {
            for col in 0..16usize {
                src[luma_11 + row * QCOM_TILE_WIDTH + col] = 0xA0 + (row as u8) * 16 + (col as u8);
            }
        }

        let chroma_11 = luma_size
            + qcom_tile_pos(1, 0, tile_w_align, tile_h_chroma) * QCOM_TILE_SIZE
            + QCOM_TILE_SIZE / 2;
        for row in 0..2usize {
            for col in 0..16usize {
                src[chroma_11 + row * QCOM_TILE_WIDTH + col] = 0x50 + (row as u8) * 16 + (col as u8);
            }
        }

        let mut pic = Picture::new_nv12(width, height, pitch).unwrap();
        qcom_convert(&src, &mut pic).unwrap();

        // Check bottom-right 16x4 luma block at y=32..36, x=64..80.
        for row in 0..4usize {
            for col in 0..16usize {
                assert_eq!(
                    pic.p[0].p_pixels[(32 + row) * pitch + 64 + col],
                    0xA0 + (row as u8) * 16 + (col as u8)
                );
            }
        }
        // Check bottom-right 16x2 chroma block at cy=16..18, x=64..80.
        for row in 0..2usize {
            for col in 0..16usize {
                assert_eq!(
                    pic.p[1].p_pixels[(16 + row) * pitch + 64 + col],
                    0x50 + (row as u8) * 16 + (col as u8)
                );
            }
        }
        // Pitch padding columns beyond width (80..96) remain untouched (0).
        assert!(pic.p[0].p_pixels[32 * pitch + 80..32 * pitch + pitch]
            .iter()
            .all(|&b| b == 0));
    }

    #[test]
    fn rejects_invalid_dimensions_and_short_buffers() {
        assert!(Picture::new_nv12(0, 32, 64).is_err());
        assert!(Picture::new_nv12(64, 1, 64).is_err());
        assert!(Picture::new_nv12(64, 32, 32).is_err());

        let mut pic = Picture::new_nv12(64, 32, 64).unwrap();
        let too_short = vec![0u8; 1024];
        assert!(qcom_convert(&too_short, &mut pic).is_err());
    }
}
