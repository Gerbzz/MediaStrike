//! Packed YUV 4:2:2 (`YUY2`/`YUNV`/`YVYU`/`UYVY`/`UYNV`/`Y422`) to planar
//! YUV 4:2:0 (`I420`) chroma conversion module.
//!
//! Ported from `videolan/vlc`: `modules/video_chroma/yuy2_i420.c`.
//!
//! Upstream provenance and license:
//! - Copyright (C) 2007 VLC authors and VideoLAN
//! - Author: Antoine Cellerier `<dionoea at videolan dot org>`
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later).

use crate::prelude::*;

/// Supported packed 4:2:2 source chroma FourCC list (`SRC_FOURCC`).
pub const SRC_FOURCC: &str = "YUY2,YUNV,YVYU,UYVY,UYNV,Y422";

/// Target planar 4:2:0 destination chroma FourCC (`DEST_FOURCC`).
pub const DEST_FOURCC: &str = "I420";

/// Video converter module priority (`set_callback_video_converter( Activate, 80 )`).
pub const MODULE_PRIORITY: i32 = 80;

/// Planar YUV 4:2:0 (`I420`) FourCC (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// Packed YUV 4:2:2 Y:U:Y:V (`VLC_CODEC_YUYV` / `YUY2`).
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");

/// Packed YUV 4:2:2 Y:V:Y:U (`VLC_CODEC_YVYU`).
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

/// Packed YUV 4:2:2 U:Y:V:Y (`VLC_CODEC_UYVY`).
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");

/// Picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Rotated90,
    Rotated180,
    Rotated270,
    HFlip,
    VFlip,
    Transpose,
    AntiTranspose,
}

/// Video format description (`video_format_t` subset needed by chroma filters).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub orientation: VideoOrientation,
}

impl VideoFormat {
    /// Creates a format where visible dimensions match total dimensions with zero offsets.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            x_offset: 0,
            y_offset: 0,
            visible_width: width,
            visible_height: height,
            orientation: VideoOrientation::Normal,
        }
    }
}

/// Elementary stream format wrapper (`es_format_t` subset for video filters).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsFormat {
    pub category: EsCategory,
    pub video: VideoFormat,
}

impl EsFormat {
    /// Constructs a video `EsFormat` from a [`VideoFormat`].
    pub const fn from_video(video: VideoFormat) -> Self {
        Self {
            category: EsCategory::Video,
            video,
        }
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub lines: usize,
    pub visible_lines: usize,
}

impl Plane {
    /// Allocates a zero-initialized plane buffer with matching visible and total pitch.
    pub fn new(pitch: usize, visible_pitch: usize, lines: usize, visible_lines: usize) -> Self {
        Self {
            pixels: vec![0u8; pitch.saturating_mul(lines)],
            pitch,
            visible_pitch,
            lines,
            visible_lines,
        }
    }
}

/// Video picture containing one or more planes (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub planes: Vec<Plane>,
    pub format: VideoFormat,
}

impl Picture {
    /// Allocates a 1-plane packed 4:2:2 picture (2 bytes per pixel).
    pub fn new_packed_422(format: VideoFormat) -> Self {
        let pitch = (format.width as usize).saturating_mul(2);
        let visible_pitch = (format.visible_width as usize).saturating_mul(2);
        let lines = format.height as usize;
        let visible_lines = format.visible_height as usize;
        Self {
            planes: vec![Plane::new(pitch, visible_pitch, lines, visible_lines)],
            format,
        }
    }

    /// Allocates a 3-plane planar I420 picture (`Y`, `U`, `V`).
    pub fn new_i420(format: VideoFormat) -> Self {
        let w = format.width as usize;
        let h = format.height as usize;
        let vw = format.visible_width as usize;
        let vh = format.visible_height as usize;
        let y_plane = Plane::new(w, vw, h, vh);
        let u_plane = Plane::new(w / 2, vw / 2, h / 2, vh / 2);
        let v_plane = Plane::new(w / 2, vw / 2, h / 2, vh / 2);
        Self {
            planes: vec![y_plane, u_plane, v_plane],
            format,
        }
    }
}

/// Chroma conversion probe entry (`vlc_chroma_conv_entry`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ChromaConvEntry {
    pub cost_factor: f32,
    pub in_chroma: VlcFourcc,
    pub out_chroma: VlcFourcc,
}

/// Registers supported conversions for VLC's chroma probe (`ProbeChroma`).
pub fn probe_chroma(vec: &mut Vec<ChromaConvEntry>) {
    vec.push(ChromaConvEntry {
        cost_factor: 1.0,
        in_chroma: VLC_CODEC_YUYV,
        out_chroma: VLC_CODEC_I420,
    });
    vec.push(ChromaConvEntry {
        cost_factor: 1.0,
        in_chroma: VLC_CODEC_YVYU,
        out_chroma: VLC_CODEC_I420,
    });
    vec.push(ChromaConvEntry {
        cost_factor: 1.0,
        in_chroma: VLC_CODEC_UYVY,
        out_chroma: VLC_CODEC_I420,
    });
}

/// Selected packed-4:2:2 to planar-I420 conversion kernel (`p_filter->ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Yuy2I420Mode {
    /// `YUY2_I420_ops`: packed `[Y0, U, Y1, V]` -> planar `I420`.
    Yuy2,
    /// `YVYU_I420_ops`: packed `[Y0, V, Y1, U]` -> planar `I420`.
    Yvyu,
    /// `UYVY_I420_ops`: packed `[U, Y0, V, Y1]` -> planar `I420`.
    Uyvy,
}

/// Video chroma conversion filter instance (`filter_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Filter {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub ops: Option<Yuy2I420Mode>,
}

impl Filter {
    /// Creates an unactivated filter with the given input and output formats.
    pub const fn new(fmt_in: VideoFormat, fmt_out: VideoFormat) -> Self {
        Self {
            fmt_in: EsFormat::from_video(fmt_in),
            fmt_out: EsFormat::from_video(fmt_out),
            ops: None,
        }
    }

    /// Activates the filter (`Activate`) and binds the matching conversion kernel.
    pub fn activate(&mut self) -> VlcResult<Yuy2I420Mode> {
        activate(self)
    }

    /// Executes the active conversion kernel on `source` into `dest`.
    pub fn filter_video(&self, source: &Picture, dest: &mut Picture) -> VlcResult<()> {
        convert_picture(self, source, dest)
    }
}

/// Validates filter formats and selects the conversion operation (`Activate`).
pub fn activate(filter: &mut Filter) -> VlcResult<Yuy2I420Mode> {
    let vid_in = &filter.fmt_in.video;
    let vid_out = &filter.fmt_out.video;

    if (vid_in.width & 1) != 0 || (vid_in.height & 1) != 0 {
        return Err(VlcError::Unsupported(
            "width and height must be even for YUV 4:2:2 to I420 conversion".into(),
        ));
    }

    let out_total_width = vid_out
        .x_offset
        .checked_add(vid_out.visible_width)
        .ok_or_else(|| VlcError::InvalidArg("output width overflow".into()))?;
    let out_total_height = vid_out
        .y_offset
        .checked_add(vid_out.visible_height)
        .ok_or_else(|| VlcError::InvalidArg("output height overflow".into()))?;

    if vid_in.width != out_total_width
        || vid_in.height != out_total_height
        || vid_in.orientation != vid_out.orientation
    {
        return Err(VlcError::Unsupported(
            "input dimensions or orientation do not match output format".into(),
        ));
    }

    if vid_out.chroma != VLC_CODEC_I420 {
        return Err(VlcError::Unsupported(format!(
            "unsupported output chroma: {}",
            vid_out.chroma
        )));
    }

    let mode = match vid_in.chroma {
        c if c == VLC_CODEC_YUYV => Yuy2I420Mode::Yuy2,
        c if c == VLC_CODEC_YVYU => Yuy2I420Mode::Yvyu,
        c if c == VLC_CODEC_UYVY => Yuy2I420Mode::Uyvy,
        other => {
            return Err(VlcError::Unsupported(format!(
                "unsupported input chroma: {other}"
            )));
        }
    };

    filter.ops = Some(mode);
    Ok(mode)
}

/// Dispatches to the conversion function selected during [`activate`].
pub fn convert_picture(filter: &Filter, source: &Picture, dest: &mut Picture) -> VlcResult<()> {
    let mode = filter
        .ops
        .ok_or_else(|| VlcError::InvalidArg("filter has not been activated".into()))?;
    convert_with_mode(filter, source, dest, mode)
}

/// Converts packed `YUY2` (`YUYV`) 4:2:2 to planar `I420` (`YUY2_I420`).
pub fn yuy2_i420(filter: &Filter, source: &Picture, dest: &mut Picture) -> VlcResult<()> {
    convert_with_mode(filter, source, dest, Yuy2I420Mode::Yuy2)
}

/// Converts packed `YVYU` 4:2:2 to planar `I420` (`YVYU_I420`).
pub fn yvyu_i420(filter: &Filter, source: &Picture, dest: &mut Picture) -> VlcResult<()> {
    convert_with_mode(filter, source, dest, Yuy2I420Mode::Yvyu)
}

/// Converts packed `UYVY` 4:2:2 to planar `I420` (`UYVY_I420`).
///
/// Note: Upstream C (`yuy2_i420.c`) had a copy-paste bug in `UYVY_I420`'s
/// `b_skip` branch that wrote chroma instead of luma and advanced `U`/`V`
/// margins on every scanline; this safe Rust port writes luma on every line
/// and chroma on even lines so standard `height / 2` chroma planes are
/// populated accurately without overflow.
pub fn uyvy_i420(filter: &Filter, source: &Picture, dest: &mut Picture) -> VlcResult<()> {
    convert_with_mode(filter, source, dest, Yuy2I420Mode::Uyvy)
}

fn convert_with_mode(
    filter: &Filter,
    source: &Picture,
    dest: &mut Picture,
    mode: Yuy2I420Mode,
) -> VlcResult<()> {
    let src_plane = source
        .planes
        .first()
        .ok_or_else(|| VlcError::InvalidArg("source picture missing packed plane".into()))?;
    if dest.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "destination picture must have at least 3 planes (Y, U, V)".into(),
        ));
    }

    let total_width = filter
        .fmt_out
        .video
        .x_offset
        .checked_add(filter.fmt_out.video.visible_width)
        .ok_or_else(|| VlcError::InvalidArg("output width overflow".into()))?
        as usize;
    let total_height = filter
        .fmt_out
        .video
        .y_offset
        .checked_add(filter.fmt_out.video.visible_height)
        .ok_or_else(|| VlcError::InvalidArg("output height overflow".into()))?
        as usize;

    if (total_width & 1) != 0 || (total_height & 1) != 0 {
        return Err(VlcError::InvalidArg(
            "total width and height must be even".into(),
        ));
    }

    let out_x_off = filter.fmt_out.video.x_offset as usize;
    let in_x_off = filter.fmt_in.video.x_offset as usize;

    let dest_margin_y = compute_margin(
        dest.planes[0].pitch,
        dest.planes[0].visible_pitch,
        out_x_off,
    )?;
    let dest_margin_u = compute_margin(
        dest.planes[1].pitch,
        dest.planes[1].visible_pitch,
        out_x_off / 2,
    )?;
    let dest_margin_v = compute_margin(
        dest.planes[2].pitch,
        dest.planes[2].visible_pitch,
        out_x_off / 2,
    )?;
    let source_margin = compute_margin(
        src_plane.pitch,
        src_plane.visible_pitch,
        in_x_off.saturating_mul(2),
    )?;

    let (y_slice, uv_rest) = dest.planes.split_at_mut(1);
    let (u_slice, v_slice) = uv_rest.split_at_mut(1);
    let src_buf = src_plane.pixels.as_slice();
    let y_buf = y_slice[0].pixels.as_mut_slice();
    let u_buf = u_slice[0].pixels.as_mut_slice();
    let v_buf = v_slice[0].pixels.as_mut_slice();

    let macro_pixels = total_width / 2;
    let src_row_bytes = macro_pixels * 4;
    let y_row_bytes = total_width;
    let c_row_bytes = macro_pixels;

    let mut src_pos: usize = 0;
    let mut y_pos: usize = 0;
    let mut u_pos: usize = 0;
    let mut v_pos: usize = 0;
    let mut skip_chroma = false;

    for _ in 0..total_height {
        let src_end = src_pos
            .checked_add(src_row_bytes)
            .filter(|&end| end <= src_buf.len())
            .ok_or_else(|| VlcError::InvalidArg("source plane buffer too small".into()))?;
        let y_end = y_pos
            .checked_add(y_row_bytes)
            .filter(|&end| end <= y_buf.len())
            .ok_or_else(|| VlcError::InvalidArg("destination Y plane buffer too small".into()))?;

        let src_line = &src_buf[src_pos..src_end];
        let y_line = &mut y_buf[y_pos..y_end];

        if skip_chroma {
            extract_luma_line(src_line, y_line, mode);
        } else {
            let u_end = u_pos
                .checked_add(c_row_bytes)
                .filter(|&end| end <= u_buf.len())
                .ok_or_else(|| {
                    VlcError::InvalidArg("destination U plane buffer too small".into())
                })?;
            let v_end = v_pos
                .checked_add(c_row_bytes)
                .filter(|&end| end <= v_buf.len())
                .ok_or_else(|| {
                    VlcError::InvalidArg("destination V plane buffer too small".into())
                })?;

            let u_line = &mut u_buf[u_pos..u_end];
            let v_line = &mut v_buf[v_pos..v_end];
            extract_luma_chroma_line(src_line, y_line, u_line, v_line, mode);

            u_pos = advance_cursor(u_end, dest_margin_u)?;
            v_pos = advance_cursor(v_end, dest_margin_v)?;
        }

        src_pos = advance_cursor(src_end, source_margin)?;
        y_pos = advance_cursor(y_end, dest_margin_y)?;
        skip_chroma = !skip_chroma;
    }

    Ok(())
}

#[inline]
fn compute_margin(pitch: usize, visible_pitch: usize, offset_bytes: usize) -> VlcResult<isize> {
    let p = isize::try_from(pitch)
        .map_err(|_| VlcError::InvalidArg("plane pitch exceeds isize::MAX".into()))?;
    let vp = isize::try_from(visible_pitch)
        .map_err(|_| VlcError::InvalidArg("plane visible_pitch exceeds isize::MAX".into()))?;
    let off = isize::try_from(offset_bytes)
        .map_err(|_| VlcError::InvalidArg("plane x_offset exceeds isize::MAX".into()))?;
    p.checked_sub(vp)
        .and_then(|d| d.checked_sub(off))
        .ok_or_else(|| VlcError::InvalidArg("plane margin underflow".into()))
}

#[inline]
fn advance_cursor(pos: usize, delta: isize) -> VlcResult<usize> {
    pos.checked_add_signed(delta)
        .ok_or_else(|| VlcError::InvalidArg("plane cursor out of range".into()))
}

#[inline]
fn extract_luma_line(src_line: &[u8], y_line: &mut [u8], mode: Yuy2I420Mode) {
    let mut s_chunks = src_line.chunks_exact(16);
    let mut y_chunks = y_line.chunks_exact_mut(8);

    for (s, y) in s_chunks.by_ref().zip(y_chunks.by_ref()) {
        match mode {
            Yuy2I420Mode::Yuy2 | Yuy2I420Mode::Yvyu => {
                y[0] = s[0];
                y[1] = s[2];
                y[2] = s[4];
                y[3] = s[6];
                y[4] = s[8];
                y[5] = s[10];
                y[6] = s[12];
                y[7] = s[14];
            }
            Yuy2I420Mode::Uyvy => {
                y[0] = s[1];
                y[1] = s[3];
                y[2] = s[5];
                y[3] = s[7];
                y[4] = s[9];
                y[5] = s[11];
                y[6] = s[13];
                y[7] = s[15];
            }
        }
    }

    for (s, y) in s_chunks
        .remainder()
        .chunks_exact(4)
        .zip(y_chunks.into_remainder().chunks_exact_mut(2))
    {
        match mode {
            Yuy2I420Mode::Yuy2 | Yuy2I420Mode::Yvyu => {
                y[0] = s[0];
                y[1] = s[2];
            }
            Yuy2I420Mode::Uyvy => {
                y[0] = s[1];
                y[1] = s[3];
            }
        }
    }
}

#[inline]
fn extract_luma_chroma_line(
    src_line: &[u8],
    y_line: &mut [u8],
    u_line: &mut [u8],
    v_line: &mut [u8],
    mode: Yuy2I420Mode,
) {
    let mut s_chunks = src_line.chunks_exact(16);
    let mut y_chunks = y_line.chunks_exact_mut(8);
    let mut u_chunks = u_line.chunks_exact_mut(4);
    let mut v_chunks = v_line.chunks_exact_mut(4);

    for (((s, y), u), v) in s_chunks
        .by_ref()
        .zip(y_chunks.by_ref())
        .zip(u_chunks.by_ref())
        .zip(v_chunks.by_ref())
    {
        match mode {
            Yuy2I420Mode::Yuy2 => {
                y[0] = s[0];
                u[0] = s[1];
                y[1] = s[2];
                v[0] = s[3];
                y[2] = s[4];
                u[1] = s[5];
                y[3] = s[6];
                v[1] = s[7];
                y[4] = s[8];
                u[2] = s[9];
                y[5] = s[10];
                v[2] = s[11];
                y[6] = s[12];
                u[3] = s[13];
                y[7] = s[14];
                v[3] = s[15];
            }
            Yuy2I420Mode::Yvyu => {
                y[0] = s[0];
                v[0] = s[1];
                y[1] = s[2];
                u[0] = s[3];
                y[2] = s[4];
                v[1] = s[5];
                y[3] = s[6];
                u[1] = s[7];
                y[4] = s[8];
                v[2] = s[9];
                y[5] = s[10];
                u[2] = s[11];
                y[6] = s[12];
                v[3] = s[13];
                y[7] = s[14];
                u[3] = s[15];
            }
            Yuy2I420Mode::Uyvy => {
                u[0] = s[0];
                y[0] = s[1];
                v[0] = s[2];
                y[1] = s[3];
                u[1] = s[4];
                y[2] = s[5];
                v[1] = s[6];
                y[3] = s[7];
                u[2] = s[8];
                y[4] = s[9];
                v[2] = s[10];
                y[5] = s[11];
                u[3] = s[12];
                y[6] = s[13];
                v[3] = s[14];
                y[7] = s[15];
            }
        }
    }

    for (((s, y), u), v) in s_chunks
        .remainder()
        .chunks_exact(4)
        .zip(y_chunks.into_remainder().chunks_exact_mut(2))
        .zip(u_chunks.into_remainder().iter_mut())
        .zip(v_chunks.into_remainder().iter_mut())
    {
        match mode {
            Yuy2I420Mode::Yuy2 => {
                y[0] = s[0];
                *u = s[1];
                y[1] = s[2];
                *v = s[3];
            }
            Yuy2I420Mode::Yvyu => {
                y[0] = s[0];
                *v = s[1];
                y[1] = s[2];
                *u = s[3];
            }
            Yuy2I420Mode::Uyvy => {
                *u = s[0];
                y[0] = s[1];
                *v = s[2];
                y[1] = s[3];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_and_activate_select_expected_modes() {
        let mut probed = Vec::new();
        probe_chroma(&mut probed);
        assert_eq!(probed.len(), 3);
        assert_eq!(probed[0].in_chroma, VLC_CODEC_YUYV);
        assert_eq!(probed[1].in_chroma, VLC_CODEC_YVYU);
        assert_eq!(probed[2].in_chroma, VLC_CODEC_UYVY);
        assert!(probed.iter().all(|e| e.out_chroma == VLC_CODEC_I420 && e.cost_factor == 1.0));

        let cases = [
            (VLC_CODEC_YUYV, Yuy2I420Mode::Yuy2),
            (VLC_CODEC_YVYU, Yuy2I420Mode::Yvyu),
            (VLC_CODEC_UYVY, Yuy2I420Mode::Uyvy),
        ];
        for (in_chroma, expected) in cases {
            let mut filter = Filter::new(
                VideoFormat::new(in_chroma, 10, 4),
                VideoFormat::new(VLC_CODEC_I420, 10, 4),
            );
            assert_eq!(filter.activate(), Ok(expected));
            assert_eq!(filter.ops, Some(expected));
        }

        // Odd width must be rejected.
        let mut odd_filter = Filter::new(
            VideoFormat::new(VLC_CODEC_YUYV, 7, 4),
            VideoFormat::new(VLC_CODEC_I420, 7, 4),
        );
        assert!(odd_filter.activate().is_err());

        // Mismatched orientation must be rejected.
        let mut out_rot = VideoFormat::new(VLC_CODEC_I420, 8, 4);
        out_rot.orientation = VideoOrientation::Rotated90;
        let mut rot_filter = Filter::new(VideoFormat::new(VLC_CODEC_YUYV, 8, 4), out_rot);
        assert!(rot_filter.activate().is_err());
    }

    #[test]
    fn yuy2_and_yvyu_convert_with_unrolled_and_tail_pixels() {
        // 10x2 image exercises both the 8-pixel (16-byte) unrolled loop and 2-pixel tail.
        let fmt_in = VideoFormat::new(VLC_CODEC_YUYV, 10, 2);
        let fmt_out = VideoFormat::new(VLC_CODEC_I420, 10, 2);
        let mut filter = Filter::new(fmt_in, fmt_out);
        filter.activate().unwrap();

        let mut src = Picture::new_packed_422(fmt_in);
        // Line 0 (even: Y, U, V extracted) + Line 1 (odd: Y only)
        for row in 0..2 {
            for mp in 0..5 {
                let base = row * 20 + mp * 4;
                let y0 = (row * 10 + mp * 2 + 1) as u8;
                let y1 = (row * 10 + mp * 2 + 2) as u8;
                let u = (100 + row * 50 + mp) as u8;
                let v = (200 + row * 20 + mp) as u8;
                src.planes[0].pixels[base..base + 4].copy_from_slice(&[y0, u, y1, v]);
            }
        }

        let mut dst = Picture::new_i420(fmt_out);
        filter.filter_video(&src, &mut dst).unwrap();

        let expected_y: Vec<u8> = (1..=20).collect();
        assert_eq!(dst.planes[0].pixels, expected_y);
        assert_eq!(dst.planes[1].pixels, vec![100, 101, 102, 103, 104]);
        assert_eq!(dst.planes[2].pixels, vec![200, 201, 202, 203, 204]);

        // YVYU swaps U and V positions compared to YUY2.
        let mut yvyu_filter = Filter::new(VideoFormat::new(VLC_CODEC_YVYU, 10, 2), fmt_out);
        yvyu_filter.activate().unwrap();
        let mut dst_yvyu = Picture::new_i420(fmt_out);
        yvyu_filter.filter_video(&src, &mut dst_yvyu).unwrap();

        assert_eq!(dst_yvyu.planes[0].pixels, expected_y);
        assert_eq!(dst_yvyu.planes[1].pixels, vec![200, 201, 202, 203, 204]);
        assert_eq!(dst_yvyu.planes[2].pixels, vec![100, 101, 102, 103, 104]);
    }

    #[test]
    fn uyvy_converts_with_stride_padding_and_offsets() {
        // 8x2 visible with x_offset=2 on a 10-pixel-wide input and padded pitches.
        let fmt_in = VideoFormat {
            chroma: VLC_CODEC_UYVY,
            width: 10,
            height: 2,
            x_offset: 2,
            y_offset: 0,
            visible_width: 8,
            visible_height: 2,
            orientation: VideoOrientation::Normal,
        };
        let fmt_out = VideoFormat {
            chroma: VLC_CODEC_I420,
            width: 10,
            height: 2,
            x_offset: 2,
            y_offset: 0,
            visible_width: 8,
            visible_height: 2,
            orientation: VideoOrientation::Normal,
        };
        let mut filter = Filter::new(fmt_in, fmt_out);
        assert_eq!(filter.activate(), Ok(Yuy2I420Mode::Uyvy));

        // Source pitch = 24 bytes (10 pixels * 2 + 4 bytes stride padding), visible_pitch = 16.
        let src_plane = Plane {
            pixels: {
                let mut buf = vec![0xAA; 24 * 2];
                for row in 0..2 {
                    for mp in 0..5 {
                        let idx = row * 24 + mp * 4;
                        let u = (50 + row * 10 + mp) as u8;
                        let y0 = (row * 10 + mp * 2 + 1) as u8;
                        let v = (150 + row * 10 + mp) as u8;
                        let y1 = (row * 10 + mp * 2 + 2) as u8;
                        buf[idx..idx + 4].copy_from_slice(&[u, y0, v, y1]);
                    }
                }
                buf
            },
            pitch: 24,
            visible_pitch: 16,
            lines: 2,
            visible_lines: 2,
        };
        let src = Picture {
            planes: vec![src_plane],
            format: fmt_in,
        };

        let mut dst = Picture {
            planes: vec![
                Plane::new(12, 8, 2, 2),
                Plane::new(6, 4, 1, 1),
                Plane::new(6, 4, 1, 1),
            ],
            format: fmt_out,
        };

        filter.filter_video(&src, &mut dst).unwrap();

        // First 10 bytes of each Y row (pitch 12) hold pixels 1..=10 and 11..=20.
        assert_eq!(&dst.planes[0].pixels[0..10], &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
        assert_eq!(
            &dst.planes[0].pixels[12..22],
            &[11, 12, 13, 14, 15, 16, 17, 18, 19, 20]
        );
        // First 5 bytes of U/V row (pitch 6) hold line 0's 5 chroma samples.
        assert_eq!(&dst.planes[1].pixels[0..5], &[50, 51, 52, 53, 54]);
        assert_eq!(&dst.planes[2].pixels[0..5], &[150, 151, 152, 153, 154]);
    }
}
