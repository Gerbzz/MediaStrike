//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/V210.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/sdi/V210.cpp` (and `V210.hpp` interface)
//! - Copyright © 2014-2016 VideoLAN and VideoLAN Authors, 2018 VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Required 16-bit sample group alignment for V210 packing (`V210::ALIGNMENT_U16`).
pub const V210_ALIGNMENT_U16: usize = 6;

/// Minimum valid 10-bit SDI sample level (reserved sync words 0..=3 excluded).
pub const V210_SAMPLE_MIN: u32 = 4;

/// Maximum valid 10-bit SDI sample level (reserved sync words 1020..=1023 excluded).
pub const V210_SAMPLE_MAX: u32 = 1019;

/// Read-only 16-bit planar component buffer corresponding to a VLC `plane_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct V210Plane<'a> {
    /// Planar 16-bit (10-bit effective) sample data.
    pub pixels: &'a [u16],
    /// Byte pitch (`i_pitch`) between consecutive rows; must be even.
    pub pitch_bytes: usize,
}

impl<'a> V210Plane<'a> {
    /// Creates a new plane view from a `u16` pixel slice and row pitch in bytes.
    pub const fn new(pixels: &'a [u16], pitch_bytes: usize) -> Self {
        Self {
            pixels,
            pitch_bytes,
        }
    }
}

/// 4:2:2 10-bit YUV planar input picture corresponding to `picture_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct V210Picture<'a> {
    /// Visible picture width in pixels (`format.i_width`).
    pub width: u32,
    /// Visible picture height in lines (`format.i_height`).
    pub height: u32,
    /// Luma plane (`p[0]`).
    pub y: V210Plane<'a>,
    /// Chroma Cb/U plane (`p[1]`).
    pub u: V210Plane<'a>,
    /// Chroma Cr/V plane (`p[2]`).
    pub v: V210Plane<'a>,
}

impl<'a> V210Picture<'a> {
    /// Creates a new `V210Picture` from dimensions and Y/U/V planes.
    pub const fn new(
        width: u32,
        height: u32,
        y: V210Plane<'a>,
        u: V210Plane<'a>,
        v: V210Plane<'a>,
    ) -> Self {
        Self {
            width,
            height,
            y,
            u,
            v,
        }
    }
}

/// V210 picture and 16-bit stream packer (`sdi::V210`).
pub struct V210;

impl V210 {
    /// Sample alignment in `u16` elements (`V210::ALIGNMENT_U16`).
    pub const ALIGNMENT_U16: usize = V210_ALIGNMENT_U16;

    /// Clips a 10-bit sample to the SDI legal active range `[4, 1019]`.
    #[inline]
    pub const fn clip(a: u32) -> u32 {
        if a < V210_SAMPLE_MIN {
            V210_SAMPLE_MIN
        } else if a > V210_SAMPLE_MAX {
            V210_SAMPLE_MAX
        } else {
            a
        }
    }

    /// Computes the V210 active line payload size in bytes for `width` pixels:
    /// `((width * 8 + 11) / 12) * 4`.
    #[inline]
    pub const fn payload_size(width: u32) -> usize {
        (((width as usize) * 8 + 11) / 12) * 4
    }

    /// Packs a planar 10-bit 4:2:2 YUV picture into V210 bytes with optional
    /// destination row stride padding (`V210::Convert(const picture_t *, unsigned, void *)`).
    ///
    /// Returns the total number of bytes written to `frame_bytes`.
    pub fn convert_picture(
        pic: &V210Picture<'_>,
        dst_stride: usize,
        frame_bytes: &mut [u8],
    ) -> VlcResult<usize> {
        let width = pic.width as usize;
        let height = pic.height as usize;

        if height == 0 {
            return Ok(0);
        }

        if pic.y.pitch_bytes % 2 != 0
            || pic.u.pitch_bytes % 2 != 0
            || pic.v.pitch_bytes % 2 != 0
        {
            return Err(VlcError::InvalidArg(
                "V210 plane pitch_bytes must be a multiple of 2".to_string(),
            ));
        }

        let y_stride = pic.y.pitch_bytes / 2;
        let u_stride = pic.u.pitch_bytes / 2;
        let v_stride = pic.v.pitch_bytes / 2;

        let (y_samples_per_row, uv_samples_per_row, packed_bytes_per_row) =
            row_requirements(width);

        validate_plane(pic.y.pixels, y_stride, y_samples_per_row, height, "Y")?;
        validate_plane(pic.u.pixels, u_stride, uv_samples_per_row, height, "U")?;
        validate_plane(pic.v.pixels, v_stride, uv_samples_per_row, height, "V")?;

        let payload_size = Self::payload_size(pic.width);
        let line_padding = dst_stride.saturating_sub(payload_size);
        let total_out_bytes = height
            .checked_mul(packed_bytes_per_row + line_padding)
            .ok_or_else(|| VlcError::InvalidArg("V210 output size overflow".to_string()))?;

        if frame_bytes.len() < total_out_bytes {
            return Err(VlcError::InvalidArg(format!(
                "V210 output buffer too small: need {total_out_bytes} bytes, got {}",
                frame_bytes.len()
            )));
        }

        let mut dst_pos = 0usize;

        for h in 0..height {
            let mut yi = h * y_stride;
            let mut ui = h * u_stride;
            let mut vi = h * v_stride;
            let mut w = 0usize;
            let mut val: u32 = 0;

            while w + 5 < width {
                write_pixels(
                    frame_bytes,
                    &mut dst_pos,
                    pic.u.pixels[ui],
                    pic.y.pixels[yi],
                    pic.v.pixels[vi],
                );
                ui += 1;
                yi += 1;
                vi += 1;

                write_pixels(
                    frame_bytes,
                    &mut dst_pos,
                    pic.y.pixels[yi],
                    pic.u.pixels[ui],
                    pic.y.pixels[yi + 1],
                );
                yi += 2;
                ui += 1;

                write_pixels(
                    frame_bytes,
                    &mut dst_pos,
                    pic.v.pixels[vi],
                    pic.y.pixels[yi],
                    pic.u.pixels[ui],
                );
                vi += 1;
                yi += 1;
                ui += 1;

                write_pixels(
                    frame_bytes,
                    &mut dst_pos,
                    pic.y.pixels[yi],
                    pic.v.pixels[vi],
                    pic.y.pixels[yi + 1],
                );
                yi += 2;
                vi += 1;

                w += 6;
            }

            if w + 1 < width {
                write_pixels(
                    frame_bytes,
                    &mut dst_pos,
                    pic.u.pixels[ui],
                    pic.y.pixels[yi],
                    pic.v.pixels[vi],
                );
                ui += 1;
                yi += 1;
                vi += 1;

                val = Self::clip(pic.y.pixels[yi] as u32);
                yi += 1;
                if w + 2 == width {
                    put_le32(frame_bytes, &mut dst_pos, val);
                }
            }

            if w + 3 < width {
                val |= (Self::clip(pic.u.pixels[ui] as u32) << 10)
                    | (Self::clip(pic.y.pixels[yi] as u32) << 20);
                ui += 1;
                yi += 1;
                put_le32(frame_bytes, &mut dst_pos, val);

                val = Self::clip(pic.v.pixels[vi] as u32)
                    | (Self::clip(pic.y.pixels[yi] as u32) << 10);
                put_le32(frame_bytes, &mut dst_pos, val);
            }

            if line_padding > 0 {
                frame_bytes[dst_pos..dst_pos + line_padding].fill(0);
                dst_pos += line_padding;
            }
        }

        Ok(dst_pos)
    }

    /// Allocates and returns a V210-packed buffer for `pic` with `dst_stride`.
    pub fn convert_picture_to_vec(pic: &V210Picture<'_>, dst_stride: usize) -> VlcResult<Vec<u8>> {
        let height = pic.height as usize;
        let (_, _, packed_bytes_per_row) = row_requirements(pic.width as usize);
        let line_padding = dst_stride.saturating_sub(Self::payload_size(pic.width));
        let total = height
            .checked_mul(packed_bytes_per_row + line_padding)
            .ok_or_else(|| VlcError::InvalidArg("V210 output size overflow".to_string()))?;
        let mut out = vec![0u8; total];
        let written = Self::convert_picture(pic, dst_stride, &mut out)?;
        out.truncate(written);
        Ok(out)
    }

    /// Converts a picture into a [`VlcFrame`] containing the V210 payload.
    pub fn convert_frame(pic: &V210Picture<'_>, dst_stride: usize) -> VlcResult<VlcFrame> {
        let data = Self::convert_picture_to_vec(pic, dst_stride)?;
        Ok(VlcFrame::new(data))
    }

    /// Packs groups of 6 `u16` 10-bit values into 4 little-endian `u32` words
    /// (16 bytes per 6-sample group), matching `V210::Convert(const uint16_t *, size_t, void *)`.
    ///
    /// Trailing samples beyond `src.len() / 6 * 6` are ignored, matching upstream behavior.
    /// Returns the total number of bytes written to `out`.
    pub fn convert_u16_slice(src: &[u16], out: &mut [u8]) -> VlcResult<usize> {
        let groups = src.len() / Self::ALIGNMENT_U16;
        let needed = groups
            .checked_mul(16)
            .ok_or_else(|| VlcError::InvalidArg("V210 output size overflow".to_string()))?;
        if out.len() < needed {
            return Err(VlcError::InvalidArg(format!(
                "V210 output buffer too small: need {needed} bytes, got {}",
                out.len()
            )));
        }

        let mut dst_pos = 0usize;
        for chunk in src.chunks_exact(Self::ALIGNMENT_U16) {
            put_le32(out, &mut dst_pos, (chunk[0] as u32) << 10);
            put_le32(
                out,
                &mut dst_pos,
                (chunk[1] as u32) | ((chunk[2] as u32) << 20),
            );
            put_le32(out, &mut dst_pos, (chunk[3] as u32) << 10);
            put_le32(
                out,
                &mut dst_pos,
                (chunk[4] as u32) | ((chunk[5] as u32) << 20),
            );
        }

        Ok(dst_pos)
    }

    /// Allocates and packs `src` into V210 words (`src.len() / 6 * 16` bytes).
    pub fn convert_u16_to_vec(src: &[u16]) -> Vec<u8> {
        let groups = src.len() / Self::ALIGNMENT_U16;
        let mut out = vec![0u8; groups * 16];
        let _ = Self::convert_u16_slice(src, &mut out);
        out
    }
}

#[inline]
fn put_le32(dst: &mut [u8], pos: &mut usize, d: u32) {
    dst[*pos..*pos + 4].copy_from_slice(&d.to_le_bytes());
    *pos += 4;
}

#[inline]
fn write_pixels(dst: &mut [u8], pos: &mut usize, a: u16, b: u16, c: u16) {
    let val = V210::clip(a as u32)
        | (V210::clip(b as u32) << 10)
        | (V210::clip(c as u32) << 20);
    put_le32(dst, pos, val);
}

#[inline]
const fn row_requirements(width: usize) -> (usize, usize, usize) {
    let full_groups = width / 6;
    let rem = width % 6;
    let (tail_y, tail_uv, tail_bytes) = match rem {
        0 | 1 => (0, 0, 0),
        2 => (2, 1, 8),
        3 => (2, 1, 4),
        _ => (4, 2, 12),
    };
    (
        full_groups * 6 + tail_y,
        full_groups * 3 + tail_uv,
        full_groups * 16 + tail_bytes,
    )
}

fn validate_plane(
    pixels: &[u16],
    stride_u16: usize,
    needed_per_row: usize,
    height: usize,
    name: &str,
) -> VlcResult<()> {
    if needed_per_row == 0 || height == 0 {
        return Ok(());
    }
    if stride_u16 < needed_per_row {
        return Err(VlcError::InvalidArg(format!(
            "V210 plane {name} stride ({stride_u16} u16) smaller than row samples ({needed_per_row})"
        )));
    }
    let min_len = (height - 1)
        .checked_mul(stride_u16)
        .and_then(|offset| offset.checked_add(needed_per_row))
        .ok_or_else(|| VlcError::InvalidArg(format!("V210 plane {name} size overflow")))?;
    if pixels.len() < min_len {
        return Err(VlcError::InvalidArg(format!(
            "V210 plane {name} buffer too small: need {min_len} u16, got {}",
            pixels.len()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_le32(buf: &[u8], word_idx: usize) -> u32 {
        let off = word_idx * 4;
        u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
    }

    #[test]
    fn clip_and_payload_size_match_upstream() {
        assert_eq!(V210::ALIGNMENT_U16, 6);
        assert_eq!(V210::clip(0), 4);
        assert_eq!(V210::clip(3), 4);
        assert_eq!(V210::clip(4), 4);
        assert_eq!(V210::clip(512), 512);
        assert_eq!(V210::clip(1019), 1019);
        assert_eq!(V210::clip(1020), 1019);
        assert_eq!(V210::clip(u32::MAX), 1019);

        assert_eq!(V210::payload_size(0), 0);
        assert_eq!(V210::payload_size(2), 8);
        assert_eq!(V210::payload_size(4), 12);
        assert_eq!(V210::payload_size(6), 16);
        assert_eq!(V210::payload_size(1920), 5120);
    }

    #[test]
    fn convert_picture_full_6px_group_and_padding() {
        // 6x2 image with clipping at extremes (0 -> 4, 1023 -> 1019) and row stride padding.
        let y = [
            0u16, 100, 200, 300, 400, 1023, 99, 99, // row 0 (6 active + 2 pitch slack)
            10, 20, 30, 40, 50, 60, 99, 99, // row 1
        ];
        let u = [
            2u16, 500, 600, 99, // row 0 (3 active + 1 pitch slack)
            70, 80, 90, 99, // row 1
        ];
        let v = [
            1021u16, 700, 800, 99, // row 0
            100, 110, 120, 99, // row 1
        ];

        let pic = V210Picture::new(
            6,
            2,
            V210Plane::new(&y, 8 * 2),
            V210Plane::new(&u, 4 * 2),
            V210Plane::new(&v, 4 * 2),
        );

        let mut out = vec![0xAAu8; 48];
        let written = V210::convert_picture(&pic, 24, &mut out).unwrap();
        assert_eq!(written, 48);

        // Row 0: 4 words + 8 bytes zero padding
        assert_eq!(read_le32(&out, 0), 4 | (4 << 10) | (1019 << 20));
        assert_eq!(read_le32(&out, 1), 100 | (500 << 10) | (200 << 20));
        assert_eq!(read_le32(&out, 2), 700 | (300 << 10) | (600 << 20));
        assert_eq!(read_le32(&out, 3), 400 | (800 << 10) | (1019 << 20));
        assert_eq!(&out[16..24], &[0u8; 8]);

        // Row 1 starts at byte 24 (word 6)
        assert_eq!(read_le32(&out, 6), 70 | (10 << 10) | (100 << 20));
        assert_eq!(read_le32(&out, 7), 20 | (80 << 10) | (30 << 20));
        assert_eq!(read_le32(&out, 8), 110 | (40 << 10) | (90 << 20));
        assert_eq!(read_le32(&out, 9), 50 | (120 << 10) | (60 << 20));
        assert_eq!(&out[40..48], &[0u8; 8]);
    }

    #[test]
    fn convert_picture_width_tails_2_and_4() {
        // Width = 2 tail
        let y2 = [10u16, 20];
        let u2 = [30u16];
        let v2 = [40u16];
        let pic2 = V210Picture::new(
            2,
            1,
            V210Plane::new(&y2, 4),
            V210Plane::new(&u2, 2),
            V210Plane::new(&v2, 2),
        );
        let out2 = V210::convert_picture_to_vec(&pic2, 8).unwrap();
        assert_eq!(out2.len(), 8);
        assert_eq!(read_le32(&out2, 0), 30 | (10 << 10) | (40 << 20));
        assert_eq!(read_le32(&out2, 1), 20);

        // Width = 4 tail
        let y4 = [10u16, 20, 30, 40];
        let u4 = [50u16, 60];
        let v4 = [70u16, 80];
        let pic4 = V210Picture::new(
            4,
            1,
            V210Plane::new(&y4, 8),
            V210Plane::new(&u4, 4),
            V210Plane::new(&v4, 4),
        );
        let out4 = V210::convert_picture_to_vec(&pic4, 12).unwrap();
        assert_eq!(out4.len(), 12);
        assert_eq!(read_le32(&out4, 0), 50 | (10 << 10) | (70 << 20));
        assert_eq!(read_le32(&out4, 1), 20 | (60 << 10) | (30 << 20));
        assert_eq!(read_le32(&out4, 2), 80 | (40 << 10));
    }

    #[test]
    fn convert_u16_slice_packs_groups_of_six() {
        // 8 samples -> 1 full group of 6 (16 bytes); trailing 2 ignored.
        let src = [0x155u16, 0x2AA, 0x301, 0x123, 0x045, 0x3FF, 0x111, 0x222];
        let packed = V210::convert_u16_to_vec(&src);
        assert_eq!(packed.len(), 16);
        assert_eq!(read_le32(&packed, 0), 0x155 << 10);
        assert_eq!(read_le32(&packed, 1), 0x2AA | (0x301 << 20));
        assert_eq!(read_le32(&packed, 2), 0x123 << 10);
        assert_eq!(read_le32(&packed, 3), 0x045 | (0x3FF << 20));

        // Buffer too small returns InvalidArg error
        let mut small = [0u8; 8];
        assert!(matches!(
            V210::convert_u16_slice(&src, &mut small),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
