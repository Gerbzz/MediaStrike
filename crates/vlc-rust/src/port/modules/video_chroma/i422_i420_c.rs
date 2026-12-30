//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/i422_i420.c`.
//!
//! Planar YUV 4:2:2 (`I422`) to Planar YUV 4:2:0 (`I420`, `YV12`, `YUV420A`)
//! chroma conversion module.
//!
//! Upstream provenance: `modules/video_chroma/i422_i420.c`
//! Copyright (C) 2000, 2001 - 2007 VLC authors and VideoLAN
//! Authors: Samuel Hocevar <sam@zoy.org>, Damien Fouilleul <damienf@videolan.org>
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;

/// Upstream `SRC_FOURCC` macro (`"I422,J422"`).
pub const SRC_FOURCC: &str = "I422,J422";

/// Upstream `DEST_FOURCC` macro (`"I420,IYUV,J420,YV12,YUVA"`).
pub const DEST_FOURCC: &str = "I420,IYUV,J420,YV12,YUVA";

/// Upstream module description string.
pub const MODULE_DESCRIPTION: &str = "Conversions from I422,J422 to I420,IYUV,J420,YV12,YUVA";

/// Upstream video converter callback priority (`set_callback_video_converter( Activate, 60 )`).
pub const MODULE_PRIORITY: i32 = 60;

/// FourCC for planar 4:2:2 YUV (`VLC_CODEC_I422`).
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");

/// FourCC for planar 4:2:0 YUV (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// FourCC for planar 4:2:0 YVU (`VLC_CODEC_YV12`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");

/// FourCC for planar 4:2:0 YUVA (`VLC_CODEC_YUV420A` = `'I','4','0','A'`).
pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");

/// Plane index for luma (`Y_PLANE`).
pub const Y_PLANE: usize = 0;

/// Plane index for blue-difference chroma (`U_PLANE`).
pub const U_PLANE: usize = 1;

/// Plane index for red-difference chroma (`V_PLANE`).
pub const V_PLANE: usize = 2;

/// Plane index for alpha (`A_PLANE`).
pub const A_PLANE: usize = 3;

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    HFlipped,
    VFlipped,
    Rotated180,
    Rotated90,
    Rotated270,
    Transposed,
    AntiTransposed,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub orientation: VideoOrientation,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            i_chroma: chroma,
            i_width: width,
            i_height: height,
            i_visible_width: width,
            i_visible_height: height,
            orientation: VideoOrientation::Normal,
        }
    }
}

/// Elementary stream format wrapper (`es_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub video: VideoFormat,
}

impl EsFormat {
    pub const fn from_video(video: VideoFormat) -> Self {
        Self { video }
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub p_pixels: Vec<u8>,
    pub i_lines: usize,
    pub i_pitch: usize,
    pub i_pixel_pitch: usize,
    pub i_visible_lines: usize,
    pub i_visible_pitch: usize,
}

impl Plane {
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

/// Planar video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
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
    /// Allocate a zero-initialized picture matching `format` for `I422`, `I420`, `YV12`, or `I40A`.
    pub fn new_for_format(format: VideoFormat) -> VlcResult<Self> {
        let w = format.i_width as usize;
        let h = format.i_height as usize;
        let planes = if format.i_chroma == VLC_CODEC_I422 {
            vec![
                Plane::new(h, w),
                Plane::new(h, w / 2),
                Plane::new(h, w / 2),
            ]
        } else if format.i_chroma == VLC_CODEC_I420 || format.i_chroma == VLC_CODEC_YV12 {
            vec![
                Plane::new(h, w),
                Plane::new(h / 2, w / 2),
                Plane::new(h / 2, w / 2),
            ]
        } else if format.i_chroma == VLC_CODEC_YUV420A {
            vec![
                Plane::new(h, w),
                Plane::new(h / 2, w / 2),
                Plane::new(h / 2, w / 2),
                Plane::new(h, w),
            ]
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported picture chroma {}",
                format.i_chroma
            )));
        };

        Ok(Self {
            format,
            p: planes,
            date: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: false,
            b_top_field_first: false,
            i_nb_fields: 2,
        })
    }

    /// Copy picture timing and frame metadata (`picture_CopyProperties`).
    pub fn copy_properties(&mut self, src: &Picture) {
        self.date = src.date;
        self.b_force = src.b_force;
        self.b_progressive = src.b_progressive;
        self.b_top_field_first = src.b_top_field_first;
        self.i_nb_fields = src.i_nb_fields;
    }
}

/// Chroma conversion probe table entry (`vlc_chroma_conv_vec` item).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaConvEntry {
    pub cost: u32,
    pub in_chroma: VlcFourcc,
    pub out_chroma: VlcFourcc,
}

/// Port of `ProbeChroma(vlc_chroma_conv_vec *vec)`.
///
/// Registers conversions from `VLC_CODEC_I422` to `VLC_CODEC_I420`,
/// `VLC_CODEC_YV12`, and `VLC_CODEC_YUV420A` with cost `1`.
pub fn probe_chroma(vec: &mut Vec<ChromaConvEntry>) {
    for out_chroma in [VLC_CODEC_I420, VLC_CODEC_YV12, VLC_CODEC_YUV420A] {
        vec.push(ChromaConvEntry {
            cost: 1,
            in_chroma: VLC_CODEC_I422,
            out_chroma,
        });
    }
}

/// Conversion variant selected by `activate`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ChromaConversionKind {
    I422ToI420,
    I422ToYv12,
    I422ToYuva,
}

/// Static filter operation descriptor matching `vlc_filter_operations`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FilterOps {
    pub name: &'static str,
    pub kind: ChromaConversionKind,
}

/// `VIDEO_FILTER_WRAPPER( I422_I420 )` operations descriptor (`I422_I420_ops`).
pub static I422_I420_OPS: FilterOps = FilterOps {
    name: "I422_I420",
    kind: ChromaConversionKind::I422ToI420,
};

/// `VIDEO_FILTER_WRAPPER( I422_YV12 )` operations descriptor (`I422_YV12_ops`).
pub static I422_YV12_OPS: FilterOps = FilterOps {
    name: "I422_YV12",
    kind: ChromaConversionKind::I422ToYv12,
};

/// `VIDEO_FILTER_WRAPPER( I422_YUVA )` operations descriptor (`I422_YUVA_ops`).
pub static I422_YUVA_OPS: FilterOps = FilterOps {
    name: "I422_YUVA",
    kind: ChromaConversionKind::I422ToYuva,
};

/// Video filter state (`filter_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Filter {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub ops: Option<&'static FilterOps>,
}

impl Filter {
    pub const fn new(fmt_in: EsFormat, fmt_out: EsFormat) -> Self {
        Self {
            fmt_in,
            fmt_out,
            ops: None,
        }
    }
}

/// Port of `Activate( filter_t *p_filter )`.
///
/// Validates even input dimensions, matching input/output dimensions and
/// orientation, and selects the appropriate conversion ops table for
/// `I422 -> {I420, YV12, YUV420A}`.
pub fn activate(filter: &mut Filter) -> VlcResult<()> {
    let vid_in = &filter.fmt_in.video;
    let vid_out = &filter.fmt_out.video;

    if (vid_in.i_width & 1) != 0 || (vid_in.i_height & 1) != 0 {
        return Err(VlcError::InvalidArg(
            "input width and height must be even for I422 to I420 conversion".into(),
        ));
    }

    if vid_in.i_width != vid_out.i_width
        || vid_in.i_height != vid_out.i_height
        || vid_in.orientation != vid_out.orientation
    {
        return Err(VlcError::InvalidArg(
            "input and output video dimensions and orientation must match".into(),
        ));
    }

    if vid_in.i_chroma != VLC_CODEC_I422 {
        return Err(VlcError::Unsupported(format!(
            "unsupported input chroma: {}",
            vid_in.i_chroma
        )));
    }

    filter.ops = match vid_out.i_chroma {
        c if c == VLC_CODEC_I420 => Some(&I422_I420_OPS),
        c if c == VLC_CODEC_YV12 => Some(&I422_YV12_OPS),
        c if c == VLC_CODEC_YUV420A => Some(&I422_YUVA_OPS),
        other => {
            return Err(VlcError::Unsupported(format!(
                "unsupported output chroma: {other}"
            )));
        }
    };

    Ok(())
}

/// Validate plane geometry and buffer bounds prior to planar 4:2:2 -> 4:2:0 copy.
fn validate_yuv_planes(
    filter: &Filter,
    source: &Picture,
    dest: &Picture,
    swap_uv_dest: bool,
) -> VlcResult<(usize, usize)> {
    let width = filter.fmt_in.video.i_width as usize;
    let height = filter.fmt_in.video.i_height as usize;

    if (width & 1) != 0 || (height & 1) != 0 {
        return Err(VlcError::InvalidArg(
            "width and height must be even".into(),
        ));
    }

    if source.p.len() < 3 || dest.p.len() < 3 {
        return Err(VlcError::InvalidArg(
            "source and destination pictures must have at least 3 YUV planes".into(),
        ));
    }

    if width == 0 || height == 0 {
        return Ok((0, 0));
    }

    let half_w = width / 2;
    let half_h = height / 2;

    let sy = &source.p[Y_PLANE];
    let dy = &dest.p[Y_PLANE];
    let su = &source.p[U_PLANE];
    let sv = &source.p[V_PLANE];
    let (du, dv) = if swap_uv_dest {
        (&dest.p[V_PLANE], &dest.p[U_PLANE])
    } else {
        (&dest.p[U_PLANE], &dest.p[V_PLANE])
    };

    if sy.i_pitch < width || dy.i_pitch < width {
        return Err(VlcError::InvalidArg("Y plane pitch smaller than width".into()));
    }
    if su.i_pitch < half_w || sv.i_pitch < half_w || du.i_pitch < half_w || dv.i_pitch < half_w {
        return Err(VlcError::InvalidArg(
            "chroma plane pitch smaller than half width".into(),
        ));
    }

    let sy_req = (height - 1).saturating_mul(sy.i_pitch).saturating_add(width);
    let dy_req = (height - 1).saturating_mul(dy.i_pitch).saturating_add(width);
    let su_req = (height - 1).saturating_mul(su.i_pitch).saturating_add(half_w);
    let sv_req = (height - 1).saturating_mul(sv.i_pitch).saturating_add(half_w);
    let du_req = (half_h - 1).saturating_mul(du.i_pitch).saturating_add(half_w);
    let dv_req = (half_h - 1).saturating_mul(dv.i_pitch).saturating_add(half_w);

    if sy.p_pixels.len() < sy_req
        || dy.p_pixels.len() < dy_req
        || su.p_pixels.len() < su_req
        || sv.p_pixels.len() < sv_req
        || du.p_pixels.len() < du_req
        || dv.p_pixels.len() < dv_req
    {
        return Err(VlcError::InvalidArg(
            "plane buffer smaller than required frame dimensions".into(),
        ));
    }

    Ok((width, height))
}

/// Core planar 4:2:2 -> 4:2:0 copy shared by `i422_i420` and `i422_yv12`.
///
/// Mirrors the bottom-up two-luma-lines-per-chroma-line loop in `i422_i420.c`:
/// for each chroma output row `j` from `height/2 - 1` down to `0`, copies
/// luma rows `2*j + 1` and `2*j` verbatim and subsamples chroma vertically
/// by taking source chroma row `2*j + 1`.
fn convert_i422_to_420_inner(
    filter: &Filter,
    source: &Picture,
    dest: &mut Picture,
    swap_uv_dest: bool,
) -> VlcResult<()> {
    let (width, height) = validate_yuv_planes(filter, source, dest, swap_uv_dest)?;
    if width == 0 || height == 0 {
        return Ok(());
    }

    let half_w = width / 2;
    let half_h = height / 2;

    let spy = source.p[Y_PLANE].i_pitch;
    let dpy = dest.p[Y_PLANE].i_pitch;
    let spu = source.p[U_PLANE].i_pitch;
    let spv = source.p[V_PLANE].i_pitch;

    let (dest_u_idx, dest_v_idx) = if swap_uv_dest {
        (V_PLANE, U_PLANE)
    } else {
        (U_PLANE, V_PLANE)
    };
    let dpu = dest.p[dest_u_idx].i_pitch;
    let dpv = dest.p[dest_v_idx].i_pitch;

    let sy_pixels = &source.p[Y_PLANE].p_pixels;
    let su_pixels = &source.p[U_PLANE].p_pixels;
    let sv_pixels = &source.p[V_PLANE].p_pixels;

    // Copy Y plane bottom-up in pairs of lines, matching the upstream loop.
    {
        let dy_pixels = &mut dest.p[Y_PLANE].p_pixels;
        for j in (0..half_h).rev() {
            let line_hi = 2 * j + 1;
            let line_lo = 2 * j;

            let sy_hi = line_hi * spy;
            let dy_hi = line_hi * dpy;
            dy_pixels[dy_hi..dy_hi + width].copy_from_slice(&sy_pixels[sy_hi..sy_hi + width]);

            let sy_lo = line_lo * spy;
            let dy_lo = line_lo * dpy;
            dy_pixels[dy_lo..dy_lo + width].copy_from_slice(&sy_pixels[sy_lo..sy_lo + width]);
        }
    }

    // Copy subsampled U plane (takes odd source lines 2*j + 1 bottom-up).
    {
        let du_pixels = &mut dest.p[dest_u_idx].p_pixels;
        for j in (0..half_h).rev() {
            let src_line = 2 * j + 1;
            let su_off = src_line * spu;
            let du_off = j * dpu;
            du_pixels[du_off..du_off + half_w].copy_from_slice(&su_pixels[su_off..su_off + half_w]);
        }
    }

    // Copy subsampled V plane (takes odd source lines 2*j + 1 bottom-up).
    {
        let dv_pixels = &mut dest.p[dest_v_idx].p_pixels;
        for j in (0..half_h).rev() {
            let src_line = 2 * j + 1;
            let sv_off = src_line * spv;
            let dv_off = j * dpv;
            dv_pixels[dv_off..dv_off + half_w].copy_from_slice(&sv_pixels[sv_off..sv_off + half_w]);
        }
    }

    Ok(())
}

/// Port of `I422_I420( filter_t *p_filter, picture_t *p_source, picture_t *p_dest )`.
///
/// Planar YUV 4:2:2 (`I422`) to planar `I420` 4:2:0 (`Y:U:V`).
pub fn i422_i420(filter: &Filter, source: &Picture, dest: &mut Picture) -> VlcResult<()> {
    convert_i422_to_420_inner(filter, source, dest, false)
}

/// Port of `I422_YV12( filter_t *p_filter, picture_t *p_source, picture_t *p_dest )`.
///
/// Planar YUV 4:2:2 (`I422`) to planar `YV12` 4:2:0 (`Y:V:U`, U and V swapped in dest).
pub fn i422_yv12(filter: &Filter, source: &Picture, dest: &mut Picture) -> VlcResult<()> {
    convert_i422_to_420_inner(filter, source, dest, true)
}

/// Port of `I422_YUVA( filter_t *p_filter, picture_t *p_source, picture_t *p_dest )`.
///
/// Planar YUV 4:2:2 (`I422`) to planar `YUVA` 4:2:0:4 (`Y:U:V:A`) with opaque `0xff` alpha.
pub fn i422_yuva(filter: &Filter, source: &Picture, dest: &mut Picture) -> VlcResult<()> {
    if dest.p.len() <= A_PLANE {
        return Err(VlcError::InvalidArg(
            "destination YUVA picture must have an alpha plane".into(),
        ));
    }

    let alpha_len = dest.p[A_PLANE]
        .i_lines
        .saturating_mul(dest.p[A_PLANE].i_pitch);
    if dest.p[A_PLANE].p_pixels.len() < alpha_len {
        return Err(VlcError::InvalidArg(
            "destination alpha plane buffer smaller than i_lines * i_pitch".into(),
        ));
    }

    i422_i420(filter, source, dest)?;
    dest.p[A_PLANE].p_pixels[..alpha_len].fill(0xff);
    Ok(())
}

/// Execute the activated filter wrapper (`VIDEO_FILTER_WRAPPER`) into `dest` and copy properties.
pub fn filter_video_into(filter: &Filter, source: &Picture, dest: &mut Picture) -> VlcResult<()> {
    let ops = filter
        .ops
        .ok_or_else(|| VlcError::InvalidArg("filter has not been activated".into()))?;

    match ops.kind {
        ChromaConversionKind::I422ToI420 => i422_i420(filter, source, dest)?,
        ChromaConversionKind::I422ToYv12 => i422_yv12(filter, source, dest)?,
        ChromaConversionKind::I422ToYuva => i422_yuva(filter, source, dest)?,
    }

    dest.copy_properties(source);
    Ok(())
}

/// Execute the activated filter wrapper, allocating a fresh output [`Picture`].
pub fn filter_video(filter: &Filter, source: &Picture) -> VlcResult<Picture> {
    let mut dest = Picture::new_for_format(filter.fmt_out.video)?;
    filter_video_into(filter, source, &mut dest)?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_i422_sample(width: u32, height: u32) -> Picture {
        let mut pic = Picture::new_for_format(VideoFormat::new(VLC_CODEC_I422, width, height))
            .expect("valid I422 picture");
        pic.date = vlc_tick_from_ms(40);
        let w = width as usize;
        let h = height as usize;
        let y_pitch = pic.p[Y_PLANE].i_pitch;
        let u_pitch = pic.p[U_PLANE].i_pitch;
        let v_pitch = pic.p[V_PLANE].i_pitch;
        for y in 0..h {
            for x in 0..w {
                pic.p[Y_PLANE].p_pixels[y * y_pitch + x] = ((y * 16 + x) & 0xff) as u8;
            }
            for x in 0..(w / 2) {
                pic.p[U_PLANE].p_pixels[y * u_pitch + x] = (0x40 + y) as u8;
                pic.p[V_PLANE].p_pixels[y * v_pitch + x] = (0x80 + y) as u8;
            }
        }
        pic
    }

    #[test]
    fn probe_and_activate_selects_expected_ops_and_rejects_invalid() {
        let mut probe = Vec::new();
        probe_chroma(&mut probe);
        assert_eq!(probe.len(), 3);
        assert!(probe.iter().all(|e| e.cost == 1 && e.in_chroma == VLC_CODEC_I422));

        // Odd dimensions rejected
        let mut odd_filter = Filter::new(
            EsFormat::from_video(VideoFormat::new(VLC_CODEC_I422, 5, 4)),
            EsFormat::from_video(VideoFormat::new(VLC_CODEC_I420, 5, 4)),
        );
        assert!(activate(&mut odd_filter).is_err());

        // Mismatched orientation rejected
        let mut fmt_out = VideoFormat::new(VLC_CODEC_I420, 4, 4);
        fmt_out.orientation = VideoOrientation::Rotated90;
        let mut orient_filter = Filter::new(
            EsFormat::from_video(VideoFormat::new(VLC_CODEC_I422, 4, 4)),
            EsFormat::from_video(fmt_out),
        );
        assert!(activate(&mut orient_filter).is_err());

        // Valid activations
        for (chroma, expected) in [
            (VLC_CODEC_I420, ChromaConversionKind::I422ToI420),
            (VLC_CODEC_YV12, ChromaConversionKind::I422ToYv12),
            (VLC_CODEC_YUV420A, ChromaConversionKind::I422ToYuva),
        ] {
            let mut f = Filter::new(
                EsFormat::from_video(VideoFormat::new(VLC_CODEC_I422, 8, 6)),
                EsFormat::from_video(VideoFormat::new(chroma, 8, 6)),
            );
            activate(&mut f).expect("valid activation");
            assert_eq!(f.ops.unwrap().kind, expected);
        }
    }

    #[test]
    fn i422_to_i420_copies_luma_and_subsamples_odd_chroma_rows() {
        let src = make_i422_sample(4, 4);
        let mut filter = Filter::new(
            EsFormat::from_video(src.format),
            EsFormat::from_video(VideoFormat::new(VLC_CODEC_I420, 4, 4)),
        );
        activate(&mut filter).unwrap();

        let dest = filter_video(&filter, &src).unwrap();
        assert_eq!(dest.date, src.date);
        assert_eq!(dest.p[Y_PLANE].p_pixels, src.p[Y_PLANE].p_pixels);
        // Row 0 of dest U/V comes from row 1 of src U/V; row 1 comes from row 3.
        assert_eq!(&dest.p[U_PLANE].p_pixels[0..2], &[0x41, 0x41]);
        assert_eq!(&dest.p[U_PLANE].p_pixels[2..4], &[0x43, 0x43]);
        assert_eq!(&dest.p[V_PLANE].p_pixels[0..2], &[0x81, 0x81]);
        assert_eq!(&dest.p[V_PLANE].p_pixels[2..4], &[0x83, 0x83]);
    }

    #[test]
    fn i422_to_yv12_swaps_u_and_v_planes() {
        let src = make_i422_sample(4, 4);
        let mut filter = Filter::new(
            EsFormat::from_video(src.format),
            EsFormat::from_video(VideoFormat::new(VLC_CODEC_YV12, 4, 4)),
        );
        activate(&mut filter).unwrap();

        let dest = filter_video(&filter, &src).unwrap();
        assert_eq!(dest.p[Y_PLANE].p_pixels, src.p[Y_PLANE].p_pixels);
        // In YV12, dest U_PLANE receives V samples and dest V_PLANE receives U samples.
        assert_eq!(&dest.p[U_PLANE].p_pixels[0..4], &[0x81, 0x81, 0x83, 0x83]);
        assert_eq!(&dest.p[V_PLANE].p_pixels[0..4], &[0x41, 0x41, 0x43, 0x43]);
    }

    #[test]
    fn i422_to_yuva_fills_opaque_alpha_plane() {
        let src = make_i422_sample(4, 4);
        let mut filter = Filter::new(
            EsFormat::from_video(src.format),
            EsFormat::from_video(VideoFormat::new(VLC_CODEC_YUV420A, 4, 4)),
        );
        activate(&mut filter).unwrap();

        let dest = filter_video(&filter, &src).unwrap();
        assert_eq!(dest.p.len(), 4);
        assert_eq!(dest.p[Y_PLANE].p_pixels, src.p[Y_PLANE].p_pixels);
        assert_eq!(&dest.p[U_PLANE].p_pixels[0..4], &[0x41, 0x41, 0x43, 0x43]);
        assert_eq!(&dest.p[V_PLANE].p_pixels[0..4], &[0x81, 0x81, 0x83, 0x83]);
        assert!(dest.p[A_PLANE].p_pixels.iter().all(|&b| b == 0xff));
    }

    #[test]
    fn stride_padded_planes_convert_correctly() {
        let mut src = make_i422_sample(4, 2);
        // Add stride padding to source Y and destination U/V.
        src.p[Y_PLANE] = Plane::new(2, 6);
        src.p[Y_PLANE].p_pixels[0..4].copy_from_slice(&[10, 11, 12, 13]);
        src.p[Y_PLANE].p_pixels[6..10].copy_from_slice(&[20, 21, 22, 23]);

        let mut filter = Filter::new(
            EsFormat::from_video(src.format),
            EsFormat::from_video(VideoFormat::new(VLC_CODEC_I420, 4, 2)),
        );
        activate(&mut filter).unwrap();

        let mut dest = Picture {
            format: filter.fmt_out.video,
            p: vec![Plane::new(2, 8), Plane::new(1, 4), Plane::new(1, 4)],
            date: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: false,
            b_top_field_first: false,
            i_nb_fields: 2,
        };
        filter_video_into(&filter, &src, &mut dest).unwrap();
        assert_eq!(&dest.p[Y_PLANE].p_pixels[0..4], &[10, 11, 12, 13]);
        assert_eq!(&dest.p[Y_PLANE].p_pixels[8..12], &[20, 21, 22, 23]);
        assert_eq!(&dest.p[U_PLANE].p_pixels[0..2], &[0x41, 0x41]);
        assert_eq!(&dest.p[V_PLANE].p_pixels[0..2], &[0x81, 0x81]);
    }
}
