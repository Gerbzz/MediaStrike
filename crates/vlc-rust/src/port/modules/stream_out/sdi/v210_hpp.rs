//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/V210.hpp`
//! (and its associated `V210` packing routines from `V210.cpp`).
//!
//! Upstream copyright & license provenance:
//! - Copyright © 2014–2016 VideoLAN and VideoLAN Authors, 2018 VideoLabs
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (`LGPL-2.1-or-later`).

use crate::prelude::*;

/// Read-only view of a single 10-bit planar component (`plane_t` with 16-bit samples).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct V210Plane<'a> {
    /// Planar 16-bit sample buffer containing 10-bit values in the low bits.
    pub pixels: &'a [u16],
    /// Line pitch in bytes (`plane_t::i_pitch`, must be a multiple of 2).
    pub pitch_bytes: usize,
}

impl<'a> V210Plane<'a> {
    /// Constructs a new `V210Plane`.
    pub const fn new(pixels: &'a [u16], pitch_bytes: usize) -> Self {
        Self {
            pixels,
            pitch_bytes,
        }
    }

    fn validate(&self, width_samples: usize, height: usize, name: &str) -> VlcResult<usize> {
        if self.pitch_bytes % 2 != 0 {
            return Err(VlcError::InvalidArg(format!(
                "V210 {name} plane pitch ({}) must be a multiple of 2 bytes",
                self.pitch_bytes
            )));
        }
        let pitch_u16 = self.pitch_bytes / 2;
        if height > 0 && pitch_u16 < width_samples {
            return Err(VlcError::InvalidArg(format!(
                "V210 {name} plane pitch ({pitch_u16} u16s) is smaller than row width ({width_samples})"
            )));
        }
        if height > 0 {
            let needed = (height - 1)
                .checked_mul(pitch_u16)
                .and_then(|v| v.checked_add(width_samples))
                .ok_or_else(|| VlcError::InvalidArg(format!("V210 {name} plane size overflow")))?;
            if self.pixels.len() < needed {
                return Err(VlcError::InvalidArg(format!(
                    "V210 {name} plane buffer too small: have {} u16s, need {needed}",
                    self.pixels.len()
                )));
            }
        }
        Ok(pitch_u16)
    }
}

/// Planar 10-bit 4:2:2 YUV picture input for [`V210::convert_picture`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct V210Picture<'a> {
    /// Picture width in luma samples (must be even for 4:2:2 subsampling).
    pub width: usize,
    /// Picture height in lines.
    pub height: usize,
    /// Luma plane (`p[0]`).
    pub y: V210Plane<'a>,
    /// Cb chroma plane (`p[1]`, subsampled 2:1 horizontally).
    pub u: V210Plane<'a>,
    /// Cr chroma plane (`p[2]`, subsampled 2:1 horizontally).
    pub v: V210Plane<'a>,
}

impl<'a> V210Picture<'a> {
    /// Constructs a new `V210Picture`.
    pub const fn new(
        width: usize,
        height: usize,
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

/// V210 10-bit 4:2:2 SDI picture & ancillary sample packer (`sdi::V210`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct V210;

impl V210 {
    /// Number of `u16` samples packed per 16-byte V210 4-word block (`V210::ALIGNMENT_U16`).
    pub const ALIGNMENT_U16: usize = 6;

    /// Minimum SDI 10-bit active video sample code (excludes TRS 0x000..0x003).
    pub const MIN_SAMPLE: u16 = 4;

    /// Maximum SDI 10-bit active video sample code (excludes TRS 0x3FC..0x3FF).
    pub const MAX_SAMPLE: u16 = 1019;

    /// Clamps a 10-bit video sample to the valid SDI V210 range `[4, 1019]`.
    #[inline]
    pub const fn clip(sample: u16) -> u32 {
        if sample < Self::MIN_SAMPLE {
            Self::MIN_SAMPLE as u32
        } else if sample > Self::MAX_SAMPLE {
            Self::MAX_SAMPLE as u32
        } else {
            sample as u32
        }
    }

    /// Computes the packed V210 payload byte width for a line of `width` pixels.
    #[inline]
    pub const fn line_payload_bytes(width: usize) -> usize {
        ((width * 8 + 11) / 12) * 4
    }

    /// Computes the number of output bytes produced by [`Self::convert_u16`] for `sample_count`.
    #[inline]
    pub const fn packed_u16_bytes(sample_count: usize) -> usize {
        (sample_count / Self::ALIGNMENT_U16) * 16
    }

    #[inline]
    fn put_le32(dst: &mut [u8], offset: &mut usize, word: u32) {
        let end = *offset + 4;
        dst[*offset..end].copy_from_slice(&word.to_le_bytes());
        *offset = end;
    }

    #[inline]
    fn pack_triplet(a: u16, b: u16, c: u16) -> u32 {
        Self::clip(a) | (Self::clip(b) << 10) | (Self::clip(c) << 20)
    }

    /// Converts a planar 10-bit 4:2:2 YUV picture into packed V210 bytes
    /// (`V210::Convert(const picture_t *, unsigned, void *)`).
    ///
    /// Returns the total number of bytes written to `frame_bytes`.
    pub fn convert_picture(
        pic: &V210Picture<'_>,
        dst_stride: usize,
        frame_bytes: &mut [u8],
    ) -> VlcResult<usize> {
        if pic.width % 2 != 0 {
            return Err(VlcError::InvalidArg(format!(
                "V210 picture width ({}) must be even for 4:2:2 chroma",
                pic.width
            )));
        }

        let y_pitch = pic.y.validate(pic.width, pic.height, "Y")?;
        let u_pitch = pic.u.validate(pic.width / 2, pic.height, "U")?;
        let v_pitch = pic.v.validate(pic.width / 2, pic.height, "V")?;

        if pic.height == 0 || pic.width == 0 {
            return Ok(0);
        }

        let payload_size = Self::line_payload_bytes(pic.width);
        let line_padding = dst_stride.saturating_sub(payload_size);
        let row_stride = payload_size + line_padding;
        let total_bytes = pic
            .height
            .checked_mul(row_stride)
            .ok_or_else(|| VlcError::InvalidArg("V210 output buffer size overflow".to_string()))?;

        if frame_bytes.len() < total_bytes {
            return Err(VlcError::InvalidArg(format!(
                "V210 output buffer too small: have {} bytes, need {total_bytes}",
                frame_bytes.len()
            )));
        }

        let mut dst_off = 0usize;
        for h in 0..pic.height {
            let y_row = &pic.y.pixels[h * y_pitch..h * y_pitch + pic.width];
            let u_row = &pic.u.pixels[h * u_pitch..h * u_pitch + pic.width / 2];
            let v_row = &pic.v.pixels[h * v_pitch..h * v_pitch + pic.width / 2];

            let mut yi = 0usize;
            let mut ui = 0usize;
            let mut vi = 0usize;
            let mut w = 0usize;

            while w + 5 < pic.width {
                let w0 = Self::pack_triplet(u_row[ui], y_row[yi], v_row[vi]);
                Self::put_le32(frame_bytes, &mut dst_off, w0);
                ui += 1;
                yi += 1;
                vi += 1;

                let w1 = Self::pack_triplet(y_row[yi], u_row[ui], y_row[yi + 1]);
                Self::put_le32(frame_bytes, &mut dst_off, w1);
                yi += 2;
                ui += 1;

                let w2 = Self::pack_triplet(v_row[vi], y_row[yi], u_row[ui]);
                Self::put_le32(frame_bytes, &mut dst_off, w2);
                vi += 1;
                yi += 1;
                ui += 1;

                let w3 = Self::pack_triplet(y_row[yi], v_row[vi], y_row[yi + 1]);
                Self::put_le32(frame_bytes, &mut dst_off, w3);
                yi += 2;
                vi += 1;

                w += 6;
            }

            let mut tail_val = 0u32;
            if w + 1 < pic.width {
                let w0 = Self::pack_triplet(u_row[ui], y_row[yi], v_row[vi]);
                Self::put_le32(frame_bytes, &mut dst_off, w0);
                ui += 1;
                yi += 1;
                vi += 1;

                tail_val = Self::clip(y_row[yi]);
                yi += 1;
                if w + 2 == pic.width {
                    Self::put_le32(frame_bytes, &mut dst_off, tail_val);
                }
            }
            if w + 3 < pic.width {
                tail_val |= (Self::clip(u_row[ui]) << 10) | (Self::clip(y_row[yi]) << 20);
                Self::put_le32(frame_bytes, &mut dst_off, tail_val);
                yi += 1;

                let w2 = Self::clip(v_row[vi]) | (Self::clip(y_row[yi]) << 10);
                Self::put_le32(frame_bytes, &mut dst_off, w2);
            }

            if line_padding > 0 {
                frame_bytes[dst_off..dst_off + line_padding].fill(0);
                dst_off += line_padding;
            }
        }

        Ok(dst_off)
    }

    /// Packs groups of [`Self::ALIGNMENT_U16`] (6) raw 10-bit `u16` samples into V210
    /// luma positions (`V210::Convert(const uint16_t *, size_t, void *)`).
    ///
    /// Trailing samples beyond the largest multiple of `ALIGNMENT_U16` are ignored,
    /// matching upstream `srccount / 6`. Returns the number of bytes written to `out`.
    pub fn convert_u16(src: &[u16], out: &mut [u8]) -> VlcResult<usize> {
        let groups = src.len() / Self::ALIGNMENT_U16;
        let required = groups * 16;
        if out.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "V210 u16 output buffer too small: have {} bytes, need {required}",
                out.len()
            )));
        }

        let mut dst_off = 0usize;
        for chunk in src.chunks_exact(Self::ALIGNMENT_U16) {
            let s0 = (chunk[0] as u32) << 10;
            let s1 = (chunk[1] as u32) | ((chunk[2] as u32) << 20);
            let s2 = (chunk[3] as u32) << 10;
            let s3 = (chunk[4] as u32) | ((chunk[5] as u32) << 20);

            Self::put_le32(out, &mut dst_off, s0);
            Self::put_le32(out, &mut dst_off, s1);
            Self::put_le32(out, &mut dst_off, s2);
            Self::put_le32(out, &mut dst_off, s3);
        }

        Ok(dst_off)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alignment_and_clip_bounds() {
        assert_eq!(V210::ALIGNMENT_U16, 6);
        assert_eq!(V210::clip(0), 4);
        assert_eq!(V210::clip(3), 4);
        assert_eq!(V210::clip(4), 4);
        assert_eq!(V210::clip(512), 512);
        assert_eq!(V210::clip(1019), 1019);
        assert_eq!(V210::clip(1023), 1019);
    }

    #[test]
    fn convert_u16_packs_six_samples_into_four_le32_words() {
        let src = [0x010u16, 0x020, 0x030, 0x040, 0x050, 0x060, 0x3FF];
        assert_eq!(V210::packed_u16_bytes(src.len()), 16);

        let mut out = [0xAAu8; 20];
        let written = V210::convert_u16(&src, &mut out).expect("convert_u16 should succeed");
        assert_eq!(written, 16);

        let w0 = u32::from_le_bytes(out[0..4].try_into().unwrap());
        let w1 = u32::from_le_bytes(out[4..8].try_into().unwrap());
        let w2 = u32::from_le_bytes(out[8..12].try_into().unwrap());
        let w3 = u32::from_le_bytes(out[12..16].try_into().unwrap());

        assert_eq!(w0, 0x010 << 10);
        assert_eq!(w1, 0x020 | (0x030 << 20));
        assert_eq!(w2, 0x040 << 10);
        assert_eq!(w3, 0x050 | (0x060 << 20));
        assert_eq!(&out[16..20], &[0xAA; 4]);
    }

    #[test]
    fn convert_picture_packs_six_pixels_and_padding() {
        let y = [100u16, 101, 102, 103, 104, 105];
        let u = [200u16, 201, 202];
        let v = [300u16, 301, 302];
        let pic = V210Picture::new(
            6,
            1,
            V210Plane::new(&y, 12),
            V210Plane::new(&u, 6),
            V210Plane::new(&v, 6),
        );

        assert_eq!(V210::line_payload_bytes(6), 16);
        let mut out = [0xFFu8; 24];
        let written = V210::convert_picture(&pic, 24, &mut out).expect("convert_picture");
        assert_eq!(written, 24);

        let w0 = u32::from_le_bytes(out[0..4].try_into().unwrap());
        let w1 = u32::from_le_bytes(out[4..8].try_into().unwrap());
        let w2 = u32::from_le_bytes(out[8..12].try_into().unwrap());
        let w3 = u32::from_le_bytes(out[12..16].try_into().unwrap());

        assert_eq!(w0, 200 | (100 << 10) | (300 << 20));
        assert_eq!(w1, 101 | (201 << 10) | (102 << 20));
        assert_eq!(w2, 301 | (103 << 10) | (202 << 20));
        assert_eq!(w3, 104 | (302 << 10) | (105 << 20));
        assert_eq!(&out[16..24], &[0u8; 8]);
    }

    #[test]
    fn convert_picture_handles_2_and_4_pixel_tails_and_validation() {
        // Width = 2 (payload = 8 bytes)
        let y2 = [1u16, 1023]; // clipped to 4 and 1019
        let u2 = [500u16];
        let v2 = [600u16];
        let pic2 = V210Picture::new(
            2,
            1,
            V210Plane::new(&y2, 4),
            V210Plane::new(&u2, 2),
            V210Plane::new(&v2, 2),
        );
        let mut out2 = [0u8; 8];
        assert_eq!(V210::convert_picture(&pic2, 8, &mut out2).unwrap(), 8);
        assert_eq!(
            u32::from_le_bytes(out2[0..4].try_into().unwrap()),
            500 | (4 << 10) | (600 << 20)
        );
        assert_eq!(u32::from_le_bytes(out2[4..8].try_into().unwrap()), 1019);

        // Width = 4 (payload = 12 bytes)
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
        let mut out4 = [0u8; 12];
        assert_eq!(V210::convert_picture(&pic4, 12, &mut out4).unwrap(), 12);
        assert_eq!(
            u32::from_le_bytes(out4[0..4].try_into().unwrap()),
            50 | (10 << 10) | (70 << 20)
        );
        assert_eq!(
            u32::from_le_bytes(out4[4..8].try_into().unwrap()),
            20 | (60 << 10) | (30 << 20)
        );
        assert_eq!(
            u32::from_le_bytes(out4[8..12].try_into().unwrap()),
            80 | (40 << 10)
        );

        // Odd width is rejected
        let odd_pic = V210Picture::new(
            3,
            1,
            V210Plane::new(&y4, 8),
            V210Plane::new(&u4, 4),
            V210Plane::new(&v4, 4),
        );
        assert!(matches!(
            V210::convert_picture(&odd_pic, 12, &mut out4),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
