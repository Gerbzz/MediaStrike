//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/grey_yuv.c`.
//!
//! Grayscale (`GREY`) to YUV (`I420`, `YUY2`/`YUYV`) chroma conversion module.
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2007, 2008 VLC authors and VideoLAN
//! - Authors: Sam Hocevar <sam@zoy.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Source chroma FourCC string (`SRC_FOURCC`).
pub const SRC_FOURCC: &str = "GREY";

/// Destination chroma FourCC list string (`DEST_FOURCC`).
pub const DEST_FOURCC: &str = "I420,YUY2";

/// 8-bit grayscale chroma FourCC (`VLC_CODEC_GREY`).
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");

/// Planar YUV 4:2:0 8-bit chroma FourCC (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// Packed YUV 4:2:2 (`Y:U:Y:V`) chroma FourCC (`VLC_CODEC_YUYV` / `"YUY2"`).
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");

/// Neutral chroma sample value (`0x80` = 128) for grayscale-to-YUV conversion.
pub const CHROMA_NEUTRAL: u8 = 0x80;

/// Video converter module callback priority (`set_callback_video_converter(Activate, 80)`).
pub const MODULE_PRIORITY: i32 = 80;

/// Chroma conversion probe cost registered by `ProbeChroma`.
pub const CHROMA_PROBE_COST: u32 = 1;

/// Video picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    FlippedHoriz,
    FlippedVert,
    Rotated180,
    Rotated90,
    Rotated270,
    Transpose,
    AntiTranspose,
}

/// Video elementary stream format subset used by `grey_yuv` (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub orientation: VideoOrientation,
}

impl VideoFormat {
    /// Creates a `VideoFormat` with [`VideoOrientation::Normal`].
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            orientation: VideoOrientation::Normal,
        }
    }

    /// Creates a `VideoFormat` with an explicit orientation.
    pub const fn with_orientation(
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        orientation: VideoOrientation,
    ) -> Self {
        Self {
            chroma,
            width,
            height,
            orientation,
        }
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocates a zeroed plane with `lines` rows of stride `pitch`.
    pub fn new(pitch: usize, visible_pitch: usize, lines: usize) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({visible_pitch}) exceeds pitch ({pitch})"
            )));
        }
        let total = pitch
            .checked_mul(lines)
            .ok_or_else(|| VlcError::InvalidArg("plane size overflow".into()))?;
        Ok(Self {
            pixels: vec![0u8; total],
            lines,
            pitch,
            visible_pitch,
        })
    }

    /// Wraps an existing pixel buffer as a plane after validating its geometry.
    pub fn from_pixels(
        pixels: Vec<u8>,
        pitch: usize,
        visible_pitch: usize,
        lines: usize,
    ) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({visible_pitch}) exceeds pitch ({pitch})"
            )));
        }
        let required = pitch
            .checked_mul(lines)
            .ok_or_else(|| VlcError::InvalidArg("plane size overflow".into()))?;
        if pixels.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer too small: {} bytes < {required} bytes",
                pixels.len()
            )));
        }
        Ok(Self {
            pixels,
            lines,
            pitch,
            visible_pitch,
        })
    }
}

/// Video picture buffer (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Creates a `Picture` from a format and pre-built planes.
    pub fn new(format: VideoFormat, planes: Vec<Plane>) -> Self {
        Self { format, planes }
    }

    /// Allocates a zeroed `Picture` matching the layout of `GREY`, `I420`, or `YUY2`.
    pub fn allocate(format: VideoFormat) -> VlcResult<Self> {
        let w = format.width as usize;
        let h = format.height as usize;

        let planes = if format.chroma == VLC_CODEC_GREY {
            vec![Plane::new(w, w, h)?]
        } else if format.chroma == VLC_CODEC_I420 {
            if (w & 1) != 0 || (h & 1) != 0 {
                return Err(VlcError::InvalidArg(
                    "I420 requires even width and height".into(),
                ));
            }
            let cw = w / 2;
            let ch = h / 2;
            vec![
                Plane::new(w, w, h)?,
                Plane::new(cw, cw, ch)?,
                Plane::new(cw, cw, ch)?,
            ]
        } else if format.chroma == VLC_CODEC_YUYV {
            if (w & 1) != 0 {
                return Err(VlcError::InvalidArg(
                    "YUY2 requires even width".into(),
                ));
            }
            let stride = w
                .checked_mul(2)
                .ok_or_else(|| VlcError::InvalidArg("YUY2 stride overflow".into()))?;
            vec![Plane::new(stride, stride, h)?]
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported chroma for Picture::allocate: {}",
                format.chroma
            )));
        };

        Ok(Self { format, planes })
    }
}

/// Entry recorded by `vlc_chroma_conv_add_in_outlist` during chroma probing.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChromaConvEntry {
    pub cost: u32,
    pub in_chroma: VlcFourcc,
    pub out_chromas: Vec<VlcFourcc>,
}

/// Registers the conversions supported by `grey_yuv` (`ProbeChroma`).
pub fn probe_chroma(vec: &mut Vec<ChromaConvEntry>) {
    vec.push(ChromaConvEntry {
        cost: CHROMA_PROBE_COST,
        in_chroma: VLC_CODEC_GREY,
        out_chromas: vec![VLC_CODEC_I420, VLC_CODEC_YUYV],
    });
}

/// Selected filter operation table (`GREY_I420_ops` / `GREY_YUY2_ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GreyYuvOps {
    GreyToI420,
    GreyToYuy2,
}

/// Video chroma conversion filter (`filter_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Filter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub ops: Option<GreyYuvOps>,
}

impl Filter {
    /// Creates an unactivated chroma filter for `fmt_in` -> `fmt_out`.
    pub const fn new(fmt_in: VideoFormat, fmt_out: VideoFormat) -> Self {
        Self {
            fmt_in,
            fmt_out,
            ops: None,
        }
    }

    /// Resolves the filter operations for `fmt_out` (`GetFilterOperations`).
    pub fn get_filter_operations(&self) -> Option<GreyYuvOps> {
        if self.fmt_out.chroma == VLC_CODEC_I420 {
            Some(GreyYuvOps::GreyToI420)
        } else if self.fmt_out.chroma == VLC_CODEC_YUYV {
            Some(GreyYuvOps::GreyToYuy2)
        } else {
            None
        }
    }

    /// Validates formats and initializes `ops` (`Activate`).
    pub fn activate(&mut self) -> VlcResult<()> {
        if (self.fmt_out.width & 1) != 0 || (self.fmt_out.height & 1) != 0 {
            return Err(VlcError::Generic(
                "grey_yuv requires even output width and height".into(),
            ));
        }

        if self.fmt_in.width != self.fmt_out.width
            || self.fmt_in.height != self.fmt_out.height
            || self.fmt_in.orientation != self.fmt_out.orientation
        {
            return Err(VlcError::Generic(
                "grey_yuv requires matching input and output dimensions and orientation".into(),
            ));
        }

        if self.fmt_in.chroma != VLC_CODEC_GREY {
            return Err(VlcError::Generic(format!(
                "grey_yuv requires GREY input chroma, got {}",
                self.fmt_in.chroma
            )));
        }

        let ops = self.get_filter_operations().ok_or_else(|| {
            VlcError::Generic(format!(
                "unsupported grey_yuv output chroma: {}",
                self.fmt_out.chroma
            ))
        })?;
        self.ops = Some(ops);
        Ok(())
    }

    /// Runs the activated chroma conversion from `src` into `dst`.
    pub fn filter_video(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        let ops = self.ops.ok_or_else(|| {
            VlcError::Generic("filter not activated before filter_video".into())
        })?;
        match ops {
            GreyYuvOps::GreyToI420 => grey_i420(self, src, dst),
            GreyYuvOps::GreyToYuy2 => grey_yuy2(self, src, dst),
        }
    }
}

fn validate_plane_bounds(plane: &Plane, min_visible: usize, rows: usize, label: &str) -> VlcResult<()> {
    if plane.visible_pitch < min_visible || plane.pitch < plane.visible_pitch {
        return Err(VlcError::InvalidArg(format!(
            "{label}: invalid pitch ({}) / visible_pitch ({}) for width ({min_visible})",
            plane.pitch, plane.visible_pitch
        )));
    }
    if rows == 0 {
        return Ok(());
    }
    let last_row_end = (rows - 1)
        .checked_mul(plane.pitch)
        .and_then(|off| off.checked_add(plane.visible_pitch))
        .ok_or_else(|| VlcError::InvalidArg(format!("{label}: offset overflow")))?;
    if plane.pixels.len() < last_row_end {
        return Err(VlcError::InvalidArg(format!(
            "{label}: pixel buffer length ({}) < required ({last_row_end})",
            plane.pixels.len()
        )));
    }
    Ok(())
}

/// Converts 8-bit grayscale (`GREY`) to planar YUV 4:2:0 (`I420`) (`GREY_I420`).
pub fn grey_i420(filter: &Filter, source: &Picture, dest: &mut Picture) -> VlcResult<()> {
    let width = filter.fmt_in.width as usize;
    let height = filter.fmt_in.height as usize;

    if (width & 1) != 0 || (height & 1) != 0 {
        return Err(VlcError::InvalidArg(
            "GREY_I420 requires even width and height".into(),
        ));
    }

    let src_plane = source
        .planes
        .first()
        .ok_or_else(|| VlcError::InvalidArg("GREY source missing plane 0".into()))?;
    if dest.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "I420 destination requires 3 planes (Y, U, V)".into(),
        ));
    }

    let chroma_width = width / 2;
    let chroma_height = height / 2;

    validate_plane_bounds(src_plane, width, height, "GREY source")?;
    validate_plane_bounds(&dest.planes[0], width, height, "I420 Y plane")?;
    validate_plane_bounds(&dest.planes[1], chroma_width, chroma_height, "I420 U plane")?;
    validate_plane_bounds(&dest.planes[2], chroma_width, chroma_height, "I420 V plane")?;

    let (y_planes, uv_planes) = dest.planes.split_at_mut(1);
    let y_plane = &mut y_planes[0];
    let (u_planes, v_planes) = uv_planes.split_at_mut(1);
    let u_plane = &mut u_planes[0];
    let v_plane = &mut v_planes[0];

    for row in 0..chroma_height {
        let u_start = row * u_plane.pitch;
        u_plane.pixels[u_start..u_start + u_plane.visible_pitch].fill(CHROMA_NEUTRAL);

        let v_start = row * v_plane.pitch;
        v_plane.pixels[v_start..v_start + v_plane.visible_pitch].fill(CHROMA_NEUTRAL);
    }

    for row in 0..height {
        let src_start = row * src_plane.pitch;
        let dst_start = row * y_plane.pitch;
        y_plane.pixels[dst_start..dst_start + width]
            .copy_from_slice(&src_plane.pixels[src_start..src_start + width]);
    }

    Ok(())
}

/// Converts 8-bit grayscale (`GREY`) to packed YUV 4:2:2 (`YUY2`/`YUYV`) (`GREY_YUY2`).
pub fn grey_yuy2(filter: &Filter, source: &Picture, dest: &mut Picture) -> VlcResult<()> {
    let width = filter.fmt_out.width as usize;
    let height = filter.fmt_out.height as usize;

    if (width & 1) != 0 {
        return Err(VlcError::InvalidArg(
            "GREY_YUY2 requires even width".into(),
        ));
    }

    let src_plane = source
        .planes
        .first()
        .ok_or_else(|| VlcError::InvalidArg("GREY source missing plane 0".into()))?;
    let dst_plane = dest
        .planes
        .first_mut()
        .ok_or_else(|| VlcError::InvalidArg("YUY2 destination missing plane 0".into()))?;

    let dst_row_bytes = width
        .checked_mul(2)
        .ok_or_else(|| VlcError::InvalidArg("YUY2 row byte count overflow".into()))?;

    validate_plane_bounds(src_plane, width, height, "GREY source")?;
    validate_plane_bounds(dst_plane, dst_row_bytes, height, "YUY2 destination")?;

    for row in 0..height {
        let src_start = row * src_plane.pitch;
        let dst_start = row * dst_plane.pitch;
        let src_row = &src_plane.pixels[src_start..src_start + width];
        let dst_row = &mut dst_plane.pixels[dst_start..dst_start + dst_row_bytes];

        for (&luma, pair) in src_row.iter().zip(dst_row.chunks_exact_mut(2)) {
            pair[0] = luma;
            pair[1] = CHROMA_NEUTRAL;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_and_activate_validation() {
        let mut probed = Vec::new();
        probe_chroma(&mut probed);
        assert_eq!(probed.len(), 1);
        assert_eq!(probed[0].cost, 1);
        assert_eq!(probed[0].in_chroma, VLC_CODEC_GREY);
        assert_eq!(probed[0].out_chromas, vec![VLC_CODEC_I420, VLC_CODEC_YUYV]);

        let odd_fmt = VideoFormat::new(VLC_CODEC_GREY, 7, 4);
        let odd_out = VideoFormat::new(VLC_CODEC_I420, 7, 4);
        let mut f_odd = Filter::new(odd_fmt, odd_out);
        assert!(f_odd.activate().is_err());

        let mut f_mismatch_orient = Filter::new(
            VideoFormat::with_orientation(VLC_CODEC_GREY, 4, 4, VideoOrientation::Normal),
            VideoFormat::with_orientation(VLC_CODEC_I420, 4, 4, VideoOrientation::Rotated180),
        );
        assert!(f_mismatch_orient.activate().is_err());

        let mut f_bad_out = Filter::new(
            VideoFormat::new(VLC_CODEC_GREY, 4, 4),
            VideoFormat::new(VLC_CODEC_GREY, 4, 4),
        );
        assert!(f_bad_out.activate().is_err());

        let mut f_ok = Filter::new(
            VideoFormat::new(VLC_CODEC_GREY, 4, 4),
            VideoFormat::new(VLC_CODEC_I420, 4, 4),
        );
        assert_eq!(f_ok.activate(), Ok(()));
        assert_eq!(f_ok.ops, Some(GreyYuvOps::GreyToI420));
    }

    #[test]
    fn grey_to_i420_copies_luma_and_fills_neutral_chroma_with_pitch() {
        let fmt_in = VideoFormat::new(VLC_CODEC_GREY, 10, 4);
        let fmt_out = VideoFormat::new(VLC_CODEC_I420, 10, 4);
        let mut filter = Filter::new(fmt_in, fmt_out);
        filter.activate().expect("activate GREY -> I420");

        // Source pitch 12 (2 bytes padding per row), visible_pitch 10, 4 rows.
        let mut src_pixels = vec![0xFFu8; 12 * 4];
        for row in 0..4usize {
            for col in 0..10usize {
                src_pixels[row * 12 + col] = (row * 10 + col) as u8;
            }
        }
        let src = Picture::new(
            fmt_in,
            vec![Plane::from_pixels(src_pixels, 12, 10, 4).unwrap()],
        );

        let mut dst = Picture::new(
            fmt_out,
            vec![
                Plane::new(16, 10, 4).unwrap(),
                Plane::new(8, 5, 2).unwrap(),
                Plane::new(8, 5, 2).unwrap(),
            ],
        );

        filter.filter_video(&src, &mut dst).expect("grey_i420");

        for row in 0..4usize {
            for col in 0..10usize {
                assert_eq!(dst.planes[0].pixels[row * 16 + col], (row * 10 + col) as u8);
            }
            // Padding untouched
            assert_eq!(&dst.planes[0].pixels[row * 16 + 10..row * 16 + 16], &[0u8; 6]);
        }

        for chroma_plane in [&dst.planes[1], &dst.planes[2]] {
            for row in 0..2usize {
                assert_eq!(
                    &chroma_plane.pixels[row * 8..row * 8 + 5],
                    &[CHROMA_NEUTRAL; 5]
                );
                assert_eq!(&chroma_plane.pixels[row * 8 + 5..row * 8 + 8], &[0u8; 3]);
            }
        }
    }

    #[test]
    fn grey_to_yuy2_packs_luma_and_neutral_chroma() {
        let fmt_in = VideoFormat::new(VLC_CODEC_GREY, 10, 2);
        let fmt_out = VideoFormat::new(VLC_CODEC_YUYV, 10, 2);
        let mut filter = Filter::new(fmt_in, fmt_out);
        filter.activate().expect("activate GREY -> YUY2");
        assert_eq!(filter.ops, Some(GreyYuvOps::GreyToYuy2));

        let mut src = Picture::allocate(fmt_in).unwrap();
        for (idx, px) in src.planes[0].pixels.iter_mut().enumerate() {
            *px = (idx as u8).wrapping_mul(7);
        }

        let mut dst = Picture::allocate(fmt_out).unwrap();
        filter.filter_video(&src, &mut dst).expect("grey_yuy2");

        assert_eq!(dst.planes[0].pixels.len(), 10 * 2 * 2);
        for (idx, chunk) in dst.planes[0].pixels.chunks_exact(2).enumerate() {
            assert_eq!(chunk[0], (idx as u8).wrapping_mul(7));
            assert_eq!(chunk[1], CHROMA_NEUTRAL);
        }
    }
}
