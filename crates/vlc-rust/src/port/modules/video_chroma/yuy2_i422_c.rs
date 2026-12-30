//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/yuy2_i422.c`:
//! Packed YUV 4:2:2 (`YUY2`/`YUNV`, `YVYU`, `UYVY`/`UYNV`/`Y422`) to Planar YUV 4:2:2 (`I422`)
//! video chroma conversion module.
//!
//! Upstream provenance:
//! - File: `modules/video_chroma/yuy2_i422.c`
//! - Copyright (C) 2007 VLC authors and VideoLAN
//! - Authors: Antoine Cellerier `<dionoea at videolan dot org>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Supported source FourCC description string from upstream `SRC_FOURCC`.
pub const SRC_FOURCC: &str = "YUY2,YUNV,YVYU,UYVY,UYNV,Y422";

/// Supported destination FourCC description string from upstream `DEST_FOURCC`.
pub const DEST_FOURCC: &str = "I422";

/// Video converter capability score from `set_callback_video_converter( Activate, 80 )`.
pub const CAPABILITY_PRIORITY: i32 = 80;

/// Planar YUV 4:2:2 Y:U:V 8-bit (`VLC_CODEC_I422` = `'I','4','2','2'`).
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");

/// Packed YUV 4:2:2 Y:U:Y:V (`VLC_CODEC_YUYV` = `'Y','U','Y','2'`).
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");

/// Packed YUV 4:2:2 Y:V:Y:U (`VLC_CODEC_YVYU` = `'Y','V','Y','U'`).
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

/// Packed YUV 4:2:2 U:Y:V:Y (`VLC_CODEC_UYVY` = `'U','Y','V','Y'`).
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");

/// Alias FourCC for `VLC_CODEC_YUYV` listed in `SRC_FOURCC`.
pub const VLC_CODEC_YUNV: VlcFourcc = VlcFourcc::from_bytes(*b"YUNV");

/// Alias FourCC for `VLC_CODEC_UYVY` listed in `SRC_FOURCC`.
pub const VLC_CODEC_UYNV: VlcFourcc = VlcFourcc::from_bytes(*b"UYNV");

/// Alias FourCC for `VLC_CODEC_UYVY` listed in `SRC_FOURCC`.
pub const VLC_CODEC_Y422: VlcFourcc = VlcFourcc::from_bytes(*b"Y422");

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Transposed,
    AntiTransposed,
    Rotated90,
    Rotated180,
    Rotated270,
    HFlipped,
    VFlipped,
}

/// Video stream format descriptor (`video_format_t` subset used by `Activate`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub orientation: VideoOrientation,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            orientation: VideoOrientation::Normal,
        }
    }

    pub const fn with_orientation(mut self, orientation: VideoOrientation) -> Self {
        self.orientation = orientation;
        self
    }
}

/// Chroma conversion probe entry emitted by `ProbeChroma` (`vlc_chroma_conv_add`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ChromaConvEntry {
    pub cost: u32,
    pub in_chroma: VlcFourcc,
    pub out_chroma: VlcFourcc,
    pub fallback: bool,
}

/// Mirrors `ProbeChroma(vlc_chroma_conv_vec *vec)` from `yuy2_i422.c`.
pub fn probe_chroma(vec: &mut Vec<ChromaConvEntry>) {
    vec.push(ChromaConvEntry {
        cost: 1,
        in_chroma: VLC_CODEC_YUYV,
        out_chroma: VLC_CODEC_I422,
        fallback: false,
    });
    vec.push(ChromaConvEntry {
        cost: 1,
        in_chroma: VLC_CODEC_YVYU,
        out_chroma: VLC_CODEC_I422,
        fallback: false,
    });
    vec.push(ChromaConvEntry {
        cost: 1,
        in_chroma: VLC_CODEC_UYVY,
        out_chroma: VLC_CODEC_I422,
        fallback: false,
    });
}

/// Canonicalizes `SRC_FOURCC` aliases to their primary VLC chroma code.
pub const fn canonicalize_src_fourcc(chroma: VlcFourcc) -> VlcFourcc {
    if chroma.0 == VLC_CODEC_YUNV.0 {
        VLC_CODEC_YUYV
    } else if chroma.0 == VLC_CODEC_UYNV.0 || chroma.0 == VLC_CODEC_Y422.0 {
        VLC_CODEC_UYVY
    } else {
        chroma
    }
}

/// Selected conversion kernel (`p_filter->ops` in `Activate`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Yuy2ToI422Op {
    /// `YUY2_I422`: packed `[Y0, U, Y1, V]` -> planar `I422`.
    Yuy2I422,
    /// `YVYU_I422`: packed `[Y0, V, Y1, U]` -> planar `I422`.
    YvyuI422,
    /// `UYVY_I422`: packed `[U, Y0, V, Y1]` -> planar `I422`.
    UyvyI422,
}

impl Yuy2ToI422Op {
    /// Returns the byte offsets `(y0, y1, u, v)` inside a 4-byte packed macropixel.
    const fn byte_offsets(self) -> (usize, usize, usize, usize) {
        match self {
            Self::Yuy2I422 => (0, 2, 1, 3),
            Self::YvyuI422 => (0, 2, 3, 1),
            Self::UyvyI422 => (1, 3, 0, 2),
        }
    }
}

/// Single picture plane buffer (`plane_t` equivalent).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaneBuffer {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
}

impl PlaneBuffer {
    /// Allocates a zeroed plane with `visible_pitch == pitch` when unpadded.
    pub fn new(pitch: usize, visible_pitch: usize, lines: usize) -> VlcResult<Self> {
        if pitch < visible_pitch {
            return Err(VlcError::InvalidArg(format!(
                "plane pitch ({pitch}) is smaller than visible_pitch ({visible_pitch})"
            )));
        }
        let total = pitch
            .checked_mul(lines)
            .ok_or_else(|| VlcError::InvalidArg("plane buffer size overflow".to_string()))?;
        Ok(Self {
            pixels: vec![0u8; total],
            pitch,
            visible_pitch,
        })
    }
}

/// Packed YUV 4:2:2 source picture (`p_source` with single packed plane `p_source->p`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PackedPicture {
    pub plane: PlaneBuffer,
}

/// Planar YUV 4:2:2 (`I422`) destination picture (`p_dest` with `Y`, `U`, `V` planes).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlanarI422Picture {
    pub y: PlaneBuffer,
    pub u: PlaneBuffer,
    pub v: PlaneBuffer,
}

impl PlanarI422Picture {
    /// Allocates a tight `I422` destination picture for `width` x `height` (even `width`).
    pub fn new(width: u32, height: u32) -> VlcResult<Self> {
        if width & 1 != 0 || height & 1 != 0 {
            return Err(VlcError::InvalidArg(format!(
                "dimensions must be even, got {width}x{height}"
            )));
        }
        let w = width as usize;
        let h = height as usize;
        let cw = w / 2;
        Ok(Self {
            y: PlaneBuffer::new(w, w, h)?,
            u: PlaneBuffer::new(cw, cw, h)?,
            v: PlaneBuffer::new(cw, cw, h)?,
        })
    }
}

/// Activated `yuy2_i422` video chroma filter instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Yuy2ToI422Filter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub op: Yuy2ToI422Op,
}

/// Mirrors `Activate(filter_t *p_filter)` from `yuy2_i422.c`.
pub fn activate(fmt_in: VideoFormat, fmt_out: VideoFormat) -> VlcResult<Yuy2ToI422Filter> {
    if (fmt_in.width & 1) != 0 || (fmt_in.height & 1) != 0 {
        return Err(VlcError::Unsupported(format!(
            "odd dimensions not supported: {}x{}",
            fmt_in.width, fmt_in.height
        )));
    }

    if fmt_in.width != fmt_out.width
        || fmt_in.height != fmt_out.height
        || fmt_in.orientation != fmt_out.orientation
    {
        return Err(VlcError::Unsupported(
            "input and output dimensions/orientation must match".to_string(),
        ));
    }

    if fmt_out.chroma != VLC_CODEC_I422 {
        return Err(VlcError::Unsupported(format!(
            "unsupported destination chroma: {}",
            fmt_out.chroma
        )));
    }

    let op = match canonicalize_src_fourcc(fmt_in.chroma) {
        c if c == VLC_CODEC_YUYV => Yuy2ToI422Op::Yuy2I422,
        c if c == VLC_CODEC_YVYU => Yuy2ToI422Op::YvyuI422,
        c if c == VLC_CODEC_UYVY => Yuy2ToI422Op::UyvyI422,
        other => {
            return Err(VlcError::Unsupported(format!(
                "unsupported source chroma: {other}"
            )));
        }
    };

    Ok(Yuy2ToI422Filter {
        fmt_in,
        fmt_out,
        op,
    })
}

impl Yuy2ToI422Filter {
    /// Converts `src` (packed 4:2:2) into `dst` (planar `I422`).
    pub fn convert(&self, src: &PackedPicture, dst: &mut PlanarI422Picture) -> VlcResult<()> {
        if dst.u.pitch != dst.v.pitch || dst.u.visible_pitch != dst.v.visible_pitch {
            return Err(VlcError::InvalidArg(
                "dest U and V planes must have matching pitch and visible_pitch".to_string(),
            ));
        }
        self.convert_planes(
            &src.plane.pixels,
            src.plane.pitch,
            src.plane.visible_pitch,
            &mut dst.y.pixels,
            dst.y.pitch,
            dst.y.visible_pitch,
            &mut dst.u.pixels,
            &mut dst.v.pixels,
            dst.u.pitch,
            dst.u.visible_pitch,
        )
    }

    /// Converts raw plane slices with explicit `pitch` and `visible_pitch` margins,
    /// mirroring `YUY2_I422`, `YVYU_I422`, and `UYVY_I422`.
    #[allow(clippy::too_many_arguments)]
    pub fn convert_planes(
        &self,
        src_pixels: &[u8],
        src_pitch: usize,
        src_visible_pitch: usize,
        dst_y: &mut [u8],
        dst_y_pitch: usize,
        dst_y_visible_pitch: usize,
        dst_u: &mut [u8],
        dst_v: &mut [u8],
        dst_c_pitch: usize,
        dst_c_visible_pitch: usize,
    ) -> VlcResult<()> {
        let width = self.fmt_out.width as usize;
        let height = self.fmt_out.height as usize;
        if (width & 1) != 0 || (height & 1) != 0 {
            return Err(VlcError::InvalidArg(format!(
                "dimensions must be even, got {width}x{height}"
            )));
        }
        if height == 0 || width == 0 {
            return Ok(());
        }

        let src_row_bytes = width * 2;
        let dst_y_row_bytes = width;
        let dst_c_row_bytes = width / 2;

        let src_margin = compute_margin("source", src_pitch, src_visible_pitch, src_row_bytes)?;
        let dst_y_margin =
            compute_margin("dest Y", dst_y_pitch, dst_y_visible_pitch, dst_y_row_bytes)?;
        let dst_c_margin =
            compute_margin("dest UV", dst_c_pitch, dst_c_visible_pitch, dst_c_row_bytes)?;

        // Each row consumes `row_bytes` plus `margin`, matching upstream pointer advancement.
        let src_stride = src_row_bytes + src_margin;
        let dst_y_stride = dst_y_row_bytes + dst_y_margin;
        let dst_c_stride = dst_c_row_bytes + dst_c_margin;

        validate_plane_len("source", src_pixels.len(), src_row_bytes, src_stride, height)?;
        validate_plane_len("dest Y", dst_y.len(), dst_y_row_bytes, dst_y_stride, height)?;
        validate_plane_len("dest U", dst_u.len(), dst_c_row_bytes, dst_c_stride, height)?;
        validate_plane_len("dest V", dst_v.len(), dst_c_row_bytes, dst_c_stride, height)?;

        let (y0_off, y1_off, u_off, v_off) = self.op.byte_offsets();
        let unrolled_groups = width / 8;
        let rem_pairs = (width % 8) / 2;

        let mut src_pos = 0usize;
        let mut y_pos = 0usize;
        let mut c_pos = 0usize;

        for _ in 0..height {
            // 8 pixels per iteration (4 macropixels = 16 source bytes, 8 Y, 4 U, 4 V).
            for _ in 0..unrolled_groups {
                for _ in 0..4 {
                    let s = &src_pixels[src_pos..src_pos + 4];
                    dst_y[y_pos] = s[y0_off];
                    dst_y[y_pos + 1] = s[y1_off];
                    dst_u[c_pos] = s[u_off];
                    dst_v[c_pos] = s[v_off];
                    src_pos += 4;
                    y_pos += 2;
                    c_pos += 1;
                }
            }
            // Remaining pixel pairs: `(width % 8) / 2`.
            for _ in 0..rem_pairs {
                let s = &src_pixels[src_pos..src_pos + 4];
                dst_y[y_pos] = s[y0_off];
                dst_y[y_pos + 1] = s[y1_off];
                dst_u[c_pos] = s[u_off];
                dst_v[c_pos] = s[v_off];
                src_pos += 4;
                y_pos += 2;
                c_pos += 1;
            }

            src_pos += src_margin;
            y_pos += dst_y_margin;
            c_pos += dst_c_margin;
        }

        Ok(())
    }
}

fn compute_margin(
    label: &str,
    pitch: usize,
    visible_pitch: usize,
    min_row_bytes: usize,
) -> VlcResult<usize> {
    if pitch < visible_pitch {
        return Err(VlcError::InvalidArg(format!(
            "{label} pitch ({pitch}) < visible_pitch ({visible_pitch})"
        )));
    }
    if visible_pitch < min_row_bytes {
        return Err(VlcError::InvalidArg(format!(
            "{label} visible_pitch ({visible_pitch}) < required row bytes ({min_row_bytes})"
        )));
    }
    Ok(pitch - visible_pitch)
}

fn validate_plane_len(
    label: &str,
    actual_len: usize,
    row_bytes: usize,
    stride: usize,
    height: usize,
) -> VlcResult<()> {
    let required = (height - 1)
        .checked_mul(stride)
        .and_then(|v| v.checked_add(row_bytes))
        .ok_or_else(|| VlcError::InvalidArg(format!("{label} buffer size overflow")))?;
    if actual_len < required {
        return Err(VlcError::InvalidArg(format!(
            "{label} buffer too small: got {actual_len} bytes, need at least {required}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_and_activate_validation() {
        let mut entries = Vec::new();
        probe_chroma(&mut entries);
        assert_eq!(entries.len(), 3);
        assert!(entries.iter().all(|e| e.cost == 1 && e.out_chroma == VLC_CODEC_I422 && !e.fallback));
        assert_eq!(CAPABILITY_PRIORITY, 80);

        // Odd width or height must fail activation.
        assert!(activate(
            VideoFormat::new(VLC_CODEC_YUYV, 7, 4),
            VideoFormat::new(VLC_CODEC_I422, 7, 4),
        )
        .is_err());
        assert!(activate(
            VideoFormat::new(VLC_CODEC_YUYV, 8, 3),
            VideoFormat::new(VLC_CODEC_I422, 8, 3),
        )
        .is_err());

        // Mismatched dimensions or orientation must fail.
        assert!(activate(
            VideoFormat::new(VLC_CODEC_YUYV, 8, 4),
            VideoFormat::new(VLC_CODEC_I422, 10, 4),
        )
        .is_err());
        assert!(activate(
            VideoFormat::new(VLC_CODEC_YUYV, 8, 4).with_orientation(VideoOrientation::Rotated90),
            VideoFormat::new(VLC_CODEC_I422, 8, 4),
        )
        .is_err());

        // Unsupported chroma or destination must fail.
        assert!(activate(
            VideoFormat::new(VLC_CODEC_I422, 8, 4),
            VideoFormat::new(VLC_CODEC_I422, 8, 4),
        )
        .is_err());

        // Aliases map to expected kernels.
        let f_yunv = activate(
            VideoFormat::new(VLC_CODEC_YUNV, 8, 4),
            VideoFormat::new(VLC_CODEC_I422, 8, 4),
        )
        .unwrap();
        assert_eq!(f_yunv.op, Yuy2ToI422Op::Yuy2I422);

        let f_y422 = activate(
            VideoFormat::new(VLC_CODEC_Y422, 8, 4),
            VideoFormat::new(VLC_CODEC_I422, 8, 4),
        )
        .unwrap();
        assert_eq!(f_y422.op, Yuy2ToI422Op::UyvyI422);
    }

    #[test]
    fn convert_yuy2_yvyu_uyvy_including_remainder_and_padding() {
        // 10x2 exercises both the 8-pixel unrolled loop (8 px) and remainder pair (2 px),
        // plus non-zero source and destination pitch margins.
        let width = 10u32;
        let height = 2u32;

        let make_row_pixels = |row: u8, chroma: VlcFourcc| -> Vec<u8> {
            let mut out = Vec::with_capacity(20);
            for pair in 0..5u8 {
                let y0 = row * 40 + pair * 2 + 1;
                let y1 = y0 + 1;
                let u = row * 40 + 100 + pair;
                let v = row * 40 + 200 + pair;
                match chroma {
                    c if c == VLC_CODEC_YUYV => out.extend_from_slice(&[y0, u, y1, v]),
                    c if c == VLC_CODEC_YVYU => out.extend_from_slice(&[y0, v, y1, u]),
                    c if c == VLC_CODEC_UYVY => out.extend_from_slice(&[u, y0, v, y1]),
                    _ => unreachable!(),
                }
            }
            out
        };

        for &src_chroma in &[VLC_CODEC_YUYV, VLC_CODEC_YVYU, VLC_CODEC_UYVY] {
            let filter = activate(
                VideoFormat::new(src_chroma, width, height),
                VideoFormat::new(VLC_CODEC_I422, width, height),
            )
            .unwrap();

            // Source has 4 bytes of padding per row (pitch = 24, visible_pitch = 20).
            let mut src_plane = PlaneBuffer::new(24, 20, 2).unwrap();
            let row0 = make_row_pixels(0, src_chroma);
            let row1 = make_row_pixels(1, src_chroma);
            src_plane.pixels[0..20].copy_from_slice(&row0);
            src_plane.pixels[24..44].copy_from_slice(&row1);
            let src = PackedPicture { plane: src_plane };

            // Destination Y has 2 bytes padding (pitch=12, visible=10), U/V have 3 bytes (pitch=8, visible=5).
            let mut dst = PlanarI422Picture {
                y: PlaneBuffer::new(12, 10, 2).unwrap(),
                u: PlaneBuffer::new(8, 5, 2).unwrap(),
                v: PlaneBuffer::new(8, 5, 2).unwrap(),
            };

            filter.convert(&src, &mut dst).unwrap();

            assert_eq!(&dst.y.pixels[0..10], &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
            assert_eq!(&dst.y.pixels[12..22], &[41, 42, 43, 44, 45, 46, 47, 48, 49, 50]);
            assert_eq!(&dst.u.pixels[0..5], &[100, 101, 102, 103, 104]);
            assert_eq!(&dst.u.pixels[8..13], &[140, 141, 142, 143, 144]);
            assert_eq!(&dst.v.pixels[0..5], &[200, 201, 202, 203, 204]);
            assert_eq!(&dst.v.pixels[8..13], &[240, 241, 242, 243, 244]);
        }
    }

    #[test]
    fn rejects_undersized_buffers_safely() {
        let filter = activate(
            VideoFormat::new(VLC_CODEC_YUYV, 4, 2),
            VideoFormat::new(VLC_CODEC_I422, 4, 2),
        )
        .unwrap();

        let src = PackedPicture {
            plane: PlaneBuffer {
                pixels: vec![0u8; 8], // too small for 2 rows of 4px (needs 16)
                pitch: 8,
                visible_pitch: 8,
            },
        };
        let mut dst = PlanarI422Picture::new(4, 2).unwrap();
        assert!(filter.convert(&src, &mut dst).is_err());
    }
}
