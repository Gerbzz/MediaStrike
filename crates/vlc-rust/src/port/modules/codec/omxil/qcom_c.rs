//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/qcom.c` (and `qcom.h`).
//!
//! Pixel format translation for Qualcomm 64x32 tiled NV12
//! (`QOMX_COLOR_FormatYUV420PackedSemiPlanar64x32Tile2m8ka`).
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2012 Rafaël Carré
//! - Licensed under the GNU Lesser General Public License as published by the
//!   Free Software Foundation; either version 2.1 of the License, or (at your
//!   option) any later version (compatible with LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;

/// Width in pixels of one Qualcomm tiled NV12 macroblock tile.
pub const TILE_WIDTH: usize = 64;

/// Height in lines of one Qualcomm tiled NV12 macroblock tile.
pub const TILE_HEIGHT: usize = 32;

/// Byte size of one 64x32 tile (`TILE_WIDTH * TILE_HEIGHT`).
pub const TILE_SIZE: usize = TILE_WIDTH * TILE_HEIGHT;

/// Alignment granularity in bytes for the luma plane (`4 * TILE_SIZE`).
pub const TILE_GROUP_SIZE: usize = 4 * TILE_SIZE;

/// Upstream OpenMAX IL Qualcomm tiled color format identifier.
pub const QCOM_COLOR_FORMAT_NAME: &str = "QOMX_COLOR_FormatYUV420PackedSemiPlanar64x32Tile2m8ka";

/// NV12 four-character code (`VlcFourcc`).
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");

/// Video format dimensions needed by [`qcom_convert`], mirroring `video_format_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub i_width: usize,
    pub i_height: usize,
    pub i_chroma: VlcFourcc,
}

/// Single image plane buffer, mirroring VLC's `plane_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plane {
    pub p_pixels: Vec<u8>,
    pub i_pitch: usize,
    pub i_lines: usize,
}

/// NV12 destination picture buffer, mirroring VLC's `picture_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub p: [Plane; 2],
}

impl Picture {
    /// Allocates a zeroed 2-plane NV12 [`Picture`] with the given dimensions and byte pitch.
    pub fn new_nv12(width: usize, height: usize, pitch: usize) -> VlcResult<Self> {
        if width == 0 || height < 2 {
            return Err(VlcError::InvalidArg(format!(
                "invalid NV12 picture dimensions: {width}x{height}"
            )));
        }
        if pitch < width {
            return Err(VlcError::InvalidArg(format!(
                "pitch ({pitch}) must be at least width ({width})"
            )));
        }

        let y_bytes = pitch
            .checked_mul(height)
            .ok_or_else(|| VlcError::InvalidArg("luma plane byte size overflow".to_string()))?;
        let uv_lines = height / 2;
        let uv_bytes = pitch
            .checked_mul(uv_lines)
            .ok_or_else(|| VlcError::InvalidArg("chroma plane byte size overflow".to_string()))?;

        Ok(Self {
            format: VideoFormat {
                i_width: width,
                i_height: height,
                i_chroma: VLC_CODEC_NV12,
            },
            p: [
                Plane {
                    p_pixels: vec![0u8; y_bytes],
                    i_pitch: pitch,
                    i_lines: height,
                },
                Plane {
                    p_pixels: vec![0u8; uv_bytes],
                    i_pitch: pitch,
                    i_lines: uv_lines,
                },
            ],
        })
    }
}

/// Computed tile grid and plane layout for a Qualcomm 64x32 tiled NV12 frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QcomLayout {
    pub width: usize,
    pub height: usize,
    pub tile_w: usize,
    pub tile_w_align: usize,
    pub tile_h_luma: usize,
    pub tile_h_chroma: usize,
    pub luma_size: usize,
}

impl QcomLayout {
    /// Computes tile grid dimensions and aligned luma byte size for `width` x `height`.
    pub fn new(width: usize, height: usize) -> VlcResult<Self> {
        if width == 0 || height < 2 {
            return Err(VlcError::InvalidArg(format!(
                "invalid frame dimensions for Qualcomm tiled NV12: {width}x{height}"
            )));
        }

        let tile_w = width.div_ceil(TILE_WIDTH);
        let tile_w_align = (tile_w + 1) & !1usize;

        let tile_h_luma = height.div_ceil(TILE_HEIGHT);
        let tile_h_chroma = (height / 2).div_ceil(TILE_HEIGHT);

        let raw_luma_size = tile_w_align
            .checked_mul(tile_h_luma)
            .and_then(|v| v.checked_mul(TILE_SIZE))
            .ok_or_else(|| VlcError::InvalidArg("luma tile size overflow".to_string()))?;

        let luma_size = if raw_luma_size % TILE_GROUP_SIZE != 0 {
            raw_luma_size
                .div_ceil(TILE_GROUP_SIZE)
                .checked_mul(TILE_GROUP_SIZE)
                .ok_or_else(|| VlcError::InvalidArg("aligned luma size overflow".to_string()))?
        } else {
            raw_luma_size
        };

        Ok(Self {
            width,
            height,
            tile_w,
            tile_w_align,
            tile_h_luma,
            tile_h_chroma,
            luma_size,
        })
    }

    /// Returns the total byte size of the tiled source buffer (aligned luma + chroma tiles).
    pub fn min_src_size(&self) -> VlcResult<usize> {
        let chroma_size = self
            .tile_w_align
            .checked_mul(self.tile_h_chroma)
            .and_then(|v| v.checked_mul(TILE_SIZE))
            .ok_or_else(|| VlcError::InvalidArg("chroma tile size overflow".to_string()))?;
        self.luma_size
            .checked_add(chroma_size)
            .ok_or_else(|| VlcError::InvalidArg("tiled buffer size overflow".to_string()))
    }
}

/// Computes the linear tile index for tile coordinate `(x, y)` in a grid of `(w, h)` tiles.
///
/// Mirrors `tile_pos()` in `modules/codec/omxil/qcom.c`.
#[inline]
pub const fn tile_pos(x: usize, y: usize, w: usize, h: usize) -> usize {
    let mut flim = x + (y & !1usize) * w;

    if (y & 1) != 0 {
        flim += (x & !3usize) + 2;
    } else if (h & 1) == 0 || (h > 0 && y != (h - 1)) {
        flim += (x + 2) & !3usize;
    }

    flim
}

#[inline]
fn copy_row(
    dst: &mut [u8],
    dst_off: usize,
    src: &[u8],
    src_off: usize,
    len: usize,
) -> VlcResult<()> {
    let src_end = src_off
        .checked_add(len)
        .ok_or_else(|| VlcError::InvalidArg("source offset overflow".to_string()))?;
    let dst_end = dst_off
        .checked_add(len)
        .ok_or_else(|| VlcError::InvalidArg("destination offset overflow".to_string()))?;

    let dst_len = dst.len();
    let src_slice = src.get(src_off..src_end).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "source buffer too small: need {src_end} bytes, got {}",
            src.len()
        ))
    })?;
    let dst_slice = dst.get_mut(dst_off..dst_end).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "destination plane too small: need {dst_end} bytes, got {dst_len}"
        ))
    })?;

    dst_slice.copy_from_slice(src_slice);
    Ok(())
}

/// Converts a Qualcomm 64x32 tiled NV12 buffer (`src`) into a linear 2-plane NV12 [`Picture`].
///
/// Mirrors `qcom_convert()` in `modules/codec/omxil/qcom.c`.
pub fn qcom_convert(src: &[u8], pic: &mut Picture) -> VlcResult<()> {
    let width = pic.format.i_width;
    let pitch = pic.p[0].i_pitch;
    let height = pic.format.i_height;

    if pitch < width {
        return Err(VlcError::InvalidArg(format!(
            "luma pitch ({pitch}) is smaller than picture width ({width})"
        )));
    }

    let layout = QcomLayout::new(width, height)?;
    let [y_plane, uv_plane] = &mut pic.p;

    let mut rem_height = height;
    for y in 0..layout.tile_h_luma {
        let mut row_width = width;
        for x in 0..layout.tile_w {
            let mut src_luma = tile_pos(x, y, layout.tile_w_align, layout.tile_h_luma) * TILE_SIZE;

            let mut src_chroma = layout.luma_size
                + tile_pos(x, y / 2, layout.tile_w_align, layout.tile_h_chroma) * TILE_SIZE;
            if (y & 1) != 0 {
                src_chroma += TILE_SIZE / 2;
            }

            let tile_width = row_width.min(TILE_WIDTH);
            let tile_height = rem_height.min(TILE_HEIGHT);

            let mut luma_idx = y * TILE_HEIGHT * pitch + x * TILE_WIDTH;
            let mut chroma_idx = (luma_idx / pitch) * pitch / 2 + (luma_idx % pitch);

            // Copy 2 luma lines and 1 interleaved chroma line per iteration.
            let line_pairs = tile_height / 2;
            for _ in 0..line_pairs {
                copy_row(&mut y_plane.p_pixels, luma_idx, src, src_luma, tile_width)?;
                src_luma += TILE_WIDTH;
                luma_idx += pitch;

                copy_row(&mut y_plane.p_pixels, luma_idx, src, src_luma, tile_width)?;
                src_luma += TILE_WIDTH;
                luma_idx += pitch;

                copy_row(
                    &mut uv_plane.p_pixels,
                    chroma_idx,
                    src,
                    src_chroma,
                    tile_width,
                )?;
                src_chroma += TILE_WIDTH;
                chroma_idx += pitch;
            }

            row_width = row_width.saturating_sub(TILE_WIDTH);
        }
        rem_height = rem_height.saturating_sub(TILE_HEIGHT);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_layout_alignment() {
        assert_eq!(TILE_WIDTH, 64);
        assert_eq!(TILE_HEIGHT, 32);
        assert_eq!(TILE_SIZE, 2048);
        assert_eq!(TILE_GROUP_SIZE, 8192);

        let aligned = QcomLayout::new(128, 64).expect("valid 128x64 layout");
        assert_eq!(aligned.tile_w, 2);
        assert_eq!(aligned.tile_w_align, 2);
        assert_eq!(aligned.tile_h_luma, 2);
        assert_eq!(aligned.tile_h_chroma, 1);
        assert_eq!(aligned.luma_size, 4 * TILE_SIZE);
        assert_eq!(aligned.luma_size % TILE_GROUP_SIZE, 0);

        let unaligned = QcomLayout::new(70, 34).expect("valid 70x34 layout");
        assert_eq!(unaligned.tile_w, 2);
        assert_eq!(unaligned.tile_w_align, 2);
        assert_eq!(unaligned.tile_h_luma, 2);
        assert_eq!(unaligned.tile_h_chroma, 1);
        assert_eq!(unaligned.luma_size % TILE_GROUP_SIZE, 0);

        let odd_tiles = QcomLayout::new(192, 96).expect("valid 192x96 layout");
        assert_eq!(odd_tiles.tile_w, 3);
        assert_eq!(odd_tiles.tile_w_align, 4);
        assert_eq!(odd_tiles.tile_h_luma, 3);
        assert_eq!(odd_tiles.tile_h_chroma, 2);
        // 4 * 3 * 2048 = 24576, which is 3 * TILE_GROUP_SIZE.
        assert_eq!(odd_tiles.luma_size, 24576);
    }

    #[test]
    fn tile_pos_pattern_and_bijection() {
        let row0: Vec<usize> = (0..4).map(|x| tile_pos(x, 0, 4, 4)).collect();
        let row1: Vec<usize> = (0..4).map(|x| tile_pos(x, 1, 4, 4)).collect();
        assert_eq!(row0, vec![0, 1, 6, 7]);
        assert_eq!(row1, vec![2, 3, 4, 5]);

        // For every even tile-grid width w, tile_pos must be a bijection on 0..(w * h).
        for &(w, h) in &[(2, 1), (2, 2), (2, 3), (4, 3), (4, 4), (6, 5)] {
            let mut seen = vec![false; w * h];
            for y in 0..h {
                for x in 0..w {
                    let pos = tile_pos(x, y, w, h);
                    assert!(pos < w * h, "out of range pos {pos} for ({w}, {h})");
                    assert!(!seen[pos], "duplicate pos {pos} for ({w}, {h})");
                    seen[pos] = true;
                }
            }
            assert!(seen.into_iter().all(|v| v));
        }
    }

    #[test]
    fn qcom_convert_detiles_cropped_multi_tile_frame_with_pitch() {
        let width = 70;
        let height = 36;
        let pitch = 80;
        let layout = QcomLayout::new(width, height).expect("layout");
        let src_len = layout.min_src_size().expect("src size");
        let mut src = vec![0xAAu8; src_len];

        let expected_y = |x: usize, y: usize| -> u8 { ((x * 7 + y * 13 + 1) & 0xFF) as u8 };
        let expected_uv = |x: usize, y: usize| -> u8 { ((x * 11 + y * 17 + 3) & 0xFF) as u8 };

        // Populate tiled luma source.
        for ty in 0..layout.tile_h_luma {
            for tx in 0..layout.tile_w {
                let tile_base = tile_pos(tx, ty, layout.tile_w_align, layout.tile_h_luma) * TILE_SIZE;
                let max_x = (width - tx * TILE_WIDTH).min(TILE_WIDTH);
                let max_y = (height - ty * TILE_HEIGHT).min(TILE_HEIGHT);
                for ly in 0..max_y {
                    for lx in 0..max_x {
                        let gx = tx * TILE_WIDTH + lx;
                        let gy = ty * TILE_HEIGHT + ly;
                        src[tile_base + ly * TILE_WIDTH + lx] = expected_y(gx, gy);
                    }
                }
            }
        }

        // Populate tiled chroma source (1 chroma line per 2 luma lines).
        for ty in 0..layout.tile_h_luma {
            for tx in 0..layout.tile_w {
                let mut tile_base = layout.luma_size
                    + tile_pos(tx, ty / 2, layout.tile_w_align, layout.tile_h_chroma) * TILE_SIZE;
                if (ty & 1) != 0 {
                    tile_base += TILE_SIZE / 2;
                }
                let max_x = (width - tx * TILE_WIDTH).min(TILE_WIDTH);
                let max_cy = (height - ty * TILE_HEIGHT).min(TILE_HEIGHT) / 2;
                for cy in 0..max_cy {
                    for cx in 0..max_x {
                        let gx = tx * TILE_WIDTH + cx;
                        let gy = (ty * TILE_HEIGHT) / 2 + cy;
                        src[tile_base + cy * TILE_WIDTH + cx] = expected_uv(gx, gy);
                    }
                }
            }
        }

        let mut pic = Picture::new_nv12(width, height, pitch).expect("picture");
        // Fill padding sentinel to ensure pitch padding bytes remain untouched.
        pic.p[0].p_pixels.fill(0x55);
        pic.p[1].p_pixels.fill(0x55);

        qcom_convert(&src, &mut pic).expect("qcom_convert should succeed");

        for y in 0..height {
            for x in 0..width {
                assert_eq!(
                    pic.p[0].p_pixels[y * pitch + x],
                    expected_y(x, y),
                    "Y mismatch at ({x}, {y})"
                );
            }
            for x in width..pitch {
                assert_eq!(pic.p[0].p_pixels[y * pitch + x], 0x55);
            }
        }

        for cy in 0..(height / 2) {
            for x in 0..width {
                assert_eq!(
                    pic.p[1].p_pixels[cy * pitch + x],
                    expected_uv(x, cy),
                    "UV mismatch at ({x}, {cy})"
                );
            }
            for x in width..pitch {
                assert_eq!(pic.p[1].p_pixels[cy * pitch + x], 0x55);
            }
        }
    }

    #[test]
    fn rejects_invalid_dimensions_and_short_buffers() {
        assert!(matches!(
            QcomLayout::new(0, 32),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            QcomLayout::new(64, 1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            Picture::new_nv12(64, 32, 32),
            Err(VlcError::InvalidArg(_))
        ));

        let mut pic = Picture::new_nv12(64, 32, 64).expect("picture");
        let short_src = vec![0u8; 100];
        assert!(matches!(
            qcom_convert(&short_src, &mut pic),
            Err(VlcError::InvalidArg(_))
        ));

        let layout = QcomLayout::new(64, 32).expect("layout");
        let full_src = vec![0u8; layout.min_src_size().expect("src size")];
        pic.p[1].p_pixels.truncate(10);
        assert!(matches!(
            qcom_convert(&full_src, &mut pic),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
