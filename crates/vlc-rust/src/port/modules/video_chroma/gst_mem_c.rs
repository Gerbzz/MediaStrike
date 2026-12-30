//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/gst_mem.c`
//! (and companion declarations from `modules/codec/gstreamer/gst_mem.h`,
//! `modules/codec/gstreamer/gstcopypicture.h`, and `include/vlc_chroma_probe.h`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/video_chroma/gst_mem.c`
//! - Copyright (C) 2022 VLC authors and VideoLAN (Author: Yann Lochet <yann@l0chet.fr>)
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later
//!
//! Converts `VLC_CODEC_GST_MEM_OPAQUE` (`GSTM`) GStreamer-backed memory pictures
//! either directly into `VLC_CODEC_NV12` pictures or through a two-stage video
//! filter chain (`GSTM -> NV12 -> fmt_out`).

use std::fmt;

use crate::prelude::*;

/// FourCC for GStreamer opaque memory (`VLC_CODEC_GST_MEM_OPAQUE`, `'G','S','T','M'`).
pub const VLC_CODEC_GST_MEM_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"GSTM");

/// FourCC for semi-planar YUV 4:2:0 NV12 (`VLC_CODEC_NV12`, `'N','V','1','2'`).
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");

/// FourCC for planar YUV 4:2:0 I420 (`VLC_CODEC_I420`, `'I','4','2','0'`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// VLC module short name from `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "GST_MEM converter";

/// VLC module description from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "GST_MEM Chroma Converter filter";

/// Video converter capability score from `set_callback_video_converter(Open, 10)`.
pub const MODULE_VIDEO_CONVERTER_SCORE: u32 = 10;

/// Chroma probe submodule capability name from `set_callback_chroma_conv_probe`.
pub const CHROMA_PROBE_CAPABILITY: &str = "chroma probe";

/// Chroma probe submodule score from `set_callback_chroma_conv_probe`.
pub const CHROMA_PROBE_SCORE: u32 = 100;

/// Cost factor advertised by `ProbeChroma` for `GSTM -> NV12`.
pub const GST_MEM_CHROMA_COST_FACTOR: f32 = 1.1;

/// Chroma conversion probe entry (`struct vlc_chroma_conv_entry`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChromaConvEntry {
    pub cost_factor: f32,
    pub in_chroma: VlcFourcc,
    pub out_chroma: VlcFourcc,
}

/// Rust equivalent of `vlc_chroma_conv_add`.
pub fn vlc_chroma_conv_add(
    vec: &mut Vec<ChromaConvEntry>,
    cost_factor: f32,
    in_chroma: VlcFourcc,
    out_chroma: VlcFourcc,
    twoway: bool,
) {
    vec.push(ChromaConvEntry {
        cost_factor,
        in_chroma,
        out_chroma,
    });
    if twoway {
        vec.push(ChromaConvEntry {
            cost_factor,
            in_chroma: out_chroma,
            out_chroma: in_chroma,
        });
    }
}

/// Rust equivalent of `ProbeChroma(vlc_chroma_conv_vec *vec)`.
pub fn probe_chroma(vec: &mut Vec<ChromaConvEntry>) {
    vlc_chroma_conv_add(
        vec,
        GST_MEM_CHROMA_COST_FACTOR,
        VLC_CODEC_GST_MEM_OPAQUE,
        VLC_CODEC_NV12,
        false,
    );
}

/// Video format description (`video_format_t` subset used by `gst_mem`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
        }
    }
}

/// Elementary stream format (`es_format_t` subset used by `gst_mem`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl EsFormat {
    pub const fn new_video(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            category: EsCategory::Video,
            codec: chroma,
            video: VideoFormat::new(chroma, width, height),
        }
    }
}

/// Plane storage inside a `Picture` (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
    pub pixel_pitch: usize,
}

impl PicturePlane {
    pub fn new(pitch: usize, lines: usize, pixel_pitch: usize) -> VlcResult<Self> {
        let size = pitch
            .checked_mul(lines)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            pixels: vec![0u8; size],
            pitch,
            lines,
            pixel_pitch,
        })
    }
}

/// Plane view inside a mapped `GstVideoFrame`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstVideoPlane {
    pub data: Vec<u8>,
    pub stride: usize,
    pub comp_width: usize,
    pub comp_pstride: usize,
    pub comp_height: usize,
}

/// GStreamer video metadata (`GstVideoInfo` subset).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GstVideoInfo {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

/// GStreamer memory buffer (`GstBuffer` abstraction).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstBuffer {
    pub planes: Vec<GstVideoPlane>,
    pub mappable: bool,
}

impl GstBuffer {
    pub fn new(planes: Vec<GstVideoPlane>) -> Self {
        Self {
            planes,
            mappable: true,
        }
    }

    pub fn unmappable() -> Self {
        Self {
            planes: Vec::new(),
            mappable: false,
        }
    }
}

/// Mapped GStreamer video frame (`GstVideoFrame`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstVideoFrame {
    pub info: GstVideoInfo,
    pub planes: Vec<GstVideoPlane>,
    pub mapped: bool,
}

/// Picture context holding a GStreamer buffer and video info (`struct gst_mem_pic_context`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstMemPicContext {
    pub buffer: GstBuffer,
    pub video_info: GstVideoInfo,
}

/// VLC picture (`picture_t` subset needed by `gst_mem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub date: VlcTick,
    pub frame_rate: VlcRational,
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u32,
    pub gst_context: Option<GstMemPicContext>,
}

impl Picture {
    /// Allocate a picture matching `fmt` (`picture_NewFromFormat` / `filter_NewPicture`).
    pub fn from_video_format(fmt: &VideoFormat) -> VlcResult<Self> {
        let w = fmt.width as usize;
        let h = fmt.height as usize;
        let planes = if fmt.chroma == VLC_CODEC_NV12 {
            let uv_lines = h.div_ceil(2);
            let uv_pitch = w.div_ceil(2).checked_mul(2).ok_or(VlcError::NoMem)?;
            vec![
                PicturePlane::new(w, h, 1)?,
                PicturePlane::new(uv_pitch, uv_lines, 2)?,
            ]
        } else if fmt.chroma == VLC_CODEC_I420 {
            let uv_w = w.div_ceil(2);
            let uv_h = h.div_ceil(2);
            vec![
                PicturePlane::new(w, h, 1)?,
                PicturePlane::new(uv_w, uv_h, 1)?,
                PicturePlane::new(uv_w, uv_h, 1)?,
            ]
        } else if fmt.chroma == VLC_CODEC_GST_MEM_OPAQUE {
            Vec::new()
        } else {
            // Generic single-plane fallback for custom downstream formats.
            vec![PicturePlane::new(w, h, 1)?]
        };

        Ok(Self {
            format: *fmt,
            planes,
            date: VLC_TICK_INVALID,
            frame_rate: VlcRational::default(),
            progressive: true,
            top_field_first: false,
            nb_fields: 2,
            gst_context: None,
        })
    }

    /// Copy timing and interlacing properties from `src` (`picture_CopyProperties`).
    pub fn copy_properties(&mut self, src: &Self) {
        self.date = src.date;
        self.frame_rate = src.frame_rate;
        self.progressive = src.progressive;
        self.top_field_first = src.top_field_first;
        self.nb_fields = src.nb_fields;
    }
}

/// Map a `GstBuffer` for reading (`gst_video_frame_map(..., GST_MAP_READ)`).
pub fn gst_video_frame_map(
    video_info: &GstVideoInfo,
    buffer: &GstBuffer,
) -> VlcResult<GstVideoFrame> {
    if !buffer.mappable {
        return Err(VlcError::Generic("failed to map gst video frame".to_string()));
    }
    Ok(GstVideoFrame {
        info: *video_info,
        planes: buffer.planes.clone(),
        mapped: true,
    })
}

/// Unmap a previously mapped `GstVideoFrame` (`gst_video_frame_unmap`).
pub fn gst_video_frame_unmap(frame: &mut GstVideoFrame) {
    frame.mapped = false;
}

/// Copy pixel planes from a mapped `GstVideoFrame` into `dst` (`gst_CopyPicture`).
pub fn gst_copy_picture(dst: &mut Picture, frame: &GstVideoFrame) {
    let plane_count = dst.planes.len().min(frame.planes.len());
    for i_plane in 0..plane_count {
        let dst_plane = &mut dst.planes[i_plane];
        let src_plane = &frame.planes[i_plane];

        let line_bytes = src_plane
            .comp_width
            .saturating_mul(src_plane.comp_pstride)
            .min(dst_plane.pitch)
            .min(src_plane.stride);
        let lines = dst_plane.lines.min(src_plane.comp_height);

        for i_line in 0..lines {
            let src_off = i_line.saturating_mul(src_plane.stride);
            let dst_off = i_line.saturating_mul(dst_plane.pitch);
            let Some(src_slice) = src_plane.data.get(src_off..src_off + line_bytes) else {
                break;
            };
            let Some(dst_slice) = dst_plane.pixels.get_mut(dst_off..dst_off + line_bytes) else {
                break;
            };
            dst_slice.copy_from_slice(src_slice);
        }
    }
}

/// Downstream converter callback type for `filter_chain_AppendConverter`.
pub type DownstreamConverter =
    Box<dyn Fn(Picture, &EsFormat, &EsFormat) -> VlcResult<Picture> + Send + Sync>;

/// Default pure-Rust downstream chroma converter supporting `NV12 -> NV12` and `NV12 -> I420`.
pub fn default_downstream_converter(
    src: Picture,
    fmt_in: &EsFormat,
    fmt_out: &EsFormat,
) -> VlcResult<Picture> {
    if fmt_in.video.chroma == fmt_out.video.chroma {
        return Ok(src);
    }
    if fmt_in.video.chroma == VLC_CODEC_NV12 && fmt_out.video.chroma == VLC_CODEC_I420 {
        return convert_nv12_to_i420(&src, &fmt_out.video);
    }
    Err(VlcError::Unsupported(format!(
        "no converter from {} to {}",
        fmt_in.video.chroma, fmt_out.video.chroma
    )))
}

fn convert_nv12_to_i420(src: &Picture, out_fmt: &VideoFormat) -> VlcResult<Picture> {
    if src.planes.len() < 2 {
        return Err(VlcError::InvalidArg(
            "NV12 source picture requires at least 2 planes".to_string(),
        ));
    }
    let mut dst = Picture::from_video_format(out_fmt)?;
    dst.copy_properties(src);

    // Copy Y plane line-by-line.
    let y_lines = dst.planes[0].lines.min(src.planes[0].lines);
    let y_bytes = dst.planes[0].pitch.min(src.planes[0].pitch);
    for row in 0..y_lines {
        let s_off = row * src.planes[0].pitch;
        let d_off = row * dst.planes[0].pitch;
        if let (Some(s_slice), Some(d_slice)) = (
            src.planes[0].pixels.get(s_off..s_off + y_bytes),
            dst.planes[0].pixels.get_mut(d_off..d_off + y_bytes),
        ) {
            d_slice.copy_from_slice(s_slice);
        }
    }

    // De-interleave NV12 UV plane into I420 U and V planes.
    let uv_lines = dst.planes[1].lines.min(dst.planes[2].lines).min(src.planes[1].lines);
    let uv_cols = dst.planes[1].pitch.min(dst.planes[2].pitch);
    let (y_plane_and_u, v_plane_slice) = dst.planes.split_at_mut(2);
    let u_plane = &mut y_plane_and_u[1];
    let v_plane = &mut v_plane_slice[0];
    let src_uv = &src.planes[1];

    for row in 0..uv_lines {
        let s_row = row * src_uv.pitch;
        let u_row = row * u_plane.pitch;
        let v_row = row * v_plane.pitch;
        for col in 0..uv_cols {
            let pair_off = s_row + col * 2;
            if pair_off + 1 >= src_uv.pixels.len() {
                break;
            }
            u_plane.pixels[u_row + col] = src_uv.pixels[pair_off];
            v_plane.pixels[v_row + col] = src_uv.pixels[pair_off + 1];
        }
    }

    Ok(dst)
}

/// Filter operation dispatch matching `vlc_filter_operations` (`filter_ops` vs `chain_ops`).
pub enum FilterOps {
    /// Direct `GSTM -> NV12` conversion (`Filter`).
    Direct,
    /// Two-stage `GSTM -> NV12 -> fmt_out` conversion (`Filter_chain`).
    Chain(FilterChain),
}

impl fmt::Debug for FilterOps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Direct => f.write_str("FilterOps::Direct"),
            Self::Chain(chain) => f.debug_tuple("FilterOps::Chain").field(chain).finish(),
        }
    }
}

/// Video filter chain (`filter_chain_t`) built when `fmt_out` is not `NV12`.
pub struct FilterChain {
    fmt_in: EsFormat,
    fmt_out: EsFormat,
    stages: Vec<EsFormat>,
    downstream: DownstreamConverter,
}

impl fmt::Debug for FilterChain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilterChain")
            .field("fmt_in", &self.fmt_in)
            .field("fmt_out", &self.fmt_out)
            .field("stages", &self.stages)
            .finish()
    }
}

impl FilterChain {
    /// Equivalent of `filter_chain_NewVideo` + `filter_chain_Reset`.
    pub fn new_video(fmt_in: EsFormat, fmt_out: EsFormat, downstream: DownstreamConverter) -> Self {
        Self {
            fmt_in,
            fmt_out,
            stages: Vec::new(),
            downstream,
        }
    }

    /// Equivalent of `filter_chain_AppendConverter(p_chain, fmt_target)`.
    ///
    /// Passing `Some(fmt_intermediate)` appends the first-stage `GSTM -> NV12` converter;
    /// passing `None` appends the final converter targeting `self.fmt_out`.
    pub fn append_converter(&mut self, fmt_target: Option<&EsFormat>) -> VlcResult<()> {
        let prev = self.stages.last().copied().unwrap_or(self.fmt_in);
        let next = fmt_target.copied().unwrap_or(self.fmt_out);

        if prev.video.chroma == VLC_CODEC_GST_MEM_OPAQUE {
            if next.video.chroma != VLC_CODEC_NV12 {
                return Err(VlcError::Unsupported(format!(
                    "gst_mem first stage only converts to NV12, got {}",
                    next.video.chroma
                )));
            }
            self.stages.push(next);
            return Ok(());
        }

        // Validate that the downstream converter can handle `prev -> next`.
        let probe_pic = Picture::from_video_format(&prev.video)?;
        let _ = (self.downstream)(probe_pic, &prev, &next)?;
        self.stages.push(next);
        Ok(())
    }

    /// Equivalent of `filter_chain_VideoFilter(p_chain, src)`.
    pub fn video_filter(&self, src: Picture) -> VlcResult<Picture> {
        let Some(intermediate_fmt) = self.stages.first() else {
            return Err(VlcError::Generic("filter chain has no stages".to_string()));
        };
        let mut pic = filter_direct_with_out(&intermediate_fmt.video, src)?;
        let mut prev_fmt = *intermediate_fmt;

        for stage_fmt in self.stages.iter().skip(1) {
            pic = (self.downstream)(pic, &prev_fmt, stage_fmt)?;
            prev_fmt = *stage_fmt;
        }
        Ok(pic)
    }

    /// Configured target formats of the chain stages in order.
    pub fn stages(&self) -> &[EsFormat] {
        &self.stages
    }
}

/// Core `GSTM -> NV12` conversion routine (`Filter`).
fn filter_direct_with_out(fmt_out: &VideoFormat, src: Picture) -> VlcResult<Picture> {
    let pctx = src.gst_context.as_ref().ok_or_else(|| {
        VlcError::InvalidArg("source picture missing gst_mem_pic_context".to_string())
    })?;

    let mut dst = Picture::from_video_format(fmt_out)?;
    dst.copy_properties(&src);

    let mut frame = gst_video_frame_map(&pctx.video_info, &pctx.buffer)?;
    gst_copy_picture(&mut dst, &frame);
    gst_video_frame_unmap(&mut frame);

    drop(src);
    Ok(dst)
}

/// Pure-Rust representation of an opened `gst_mem` VLC video filter (`filter_t`).
#[derive(Debug)]
pub struct GstMemFilter {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    ops: FilterOps,
}

impl GstMemFilter {
    /// Open the `gst_mem` video converter (`Open(filter_t *p_filter)`).
    pub fn open(fmt_in: EsFormat, fmt_out: EsFormat) -> VlcResult<Self> {
        Self::open_with_converter(fmt_in, fmt_out, Box::new(default_downstream_converter))
    }

    /// Open with a custom downstream converter callback for chained conversions.
    pub fn open_with_converter(
        fmt_in: EsFormat,
        fmt_out: EsFormat,
        downstream: DownstreamConverter,
    ) -> VlcResult<Self> {
        if fmt_in.video.chroma != VLC_CODEC_GST_MEM_OPAQUE {
            return Err(VlcError::Generic(format!(
                "expected VLC_CODEC_GST_MEM_OPAQUE ({}), got {}",
                VLC_CODEC_GST_MEM_OPAQUE, fmt_in.video.chroma
            )));
        }

        if fmt_out.video.chroma == VLC_CODEC_NV12 {
            return Ok(Self {
                fmt_in,
                fmt_out,
                ops: FilterOps::Direct,
            });
        }

        let mut fmt_intermediate = fmt_out;
        fmt_intermediate.video.chroma = VLC_CODEC_NV12;
        fmt_intermediate.codec = VLC_CODEC_NV12;

        let mut chain = FilterChain::new_video(fmt_in, fmt_out, downstream);
        chain.append_converter(Some(&fmt_intermediate))?;
        chain.append_converter(None)?;

        Ok(Self {
            fmt_in,
            fmt_out,
            ops: FilterOps::Chain(chain),
        })
    }

    /// Run the active filter operation (`filter_video`: `Filter` or `Filter_chain`).
    pub fn filter(&self, src: Picture) -> VlcResult<Picture> {
        match &self.ops {
            FilterOps::Direct => filter_direct_with_out(&self.fmt_out.video, src),
            FilterOps::Chain(chain) => chain.video_filter(src),
        }
    }

    /// Inspect the active filter operation mode (`filter_ops` vs `chain_ops`).
    pub fn ops(&self) -> &FilterOps {
        &self.ops
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_gst_nv12_source(width: u32, height: u32, date: VlcTick) -> Picture {
        let w = width as usize;
        let h = height as usize;
        let y_data: Vec<u8> = (0..(w * h)).map(|i| (i % 251) as u8).collect();
        let uv_h = h.div_ceil(2);
        let uv_data: Vec<u8> = (0..(w * uv_h))
            .map(|i| if i % 2 == 0 { 0x40 } else { 0xC0 })
            .collect();

        let buffer = GstBuffer::new(vec![
            GstVideoPlane {
                data: y_data,
                stride: w,
                comp_width: w,
                comp_pstride: 1,
                comp_height: h,
            },
            GstVideoPlane {
                data: uv_data,
                stride: w,
                comp_width: w / 2,
                comp_pstride: 2,
                comp_height: uv_h,
            },
        ]);

        let mut pic =
            Picture::from_video_format(&VideoFormat::new(VLC_CODEC_GST_MEM_OPAQUE, width, height))
                .expect("opaque picture allocation");
        pic.date = date;
        pic.frame_rate = VlcRational::new(30000, 1001);
        pic.progressive = false;
        pic.top_field_first = true;
        pic.nb_fields = 2;
        pic.gst_context = Some(GstMemPicContext {
            buffer,
            video_info: GstVideoInfo {
                chroma: VLC_CODEC_NV12,
                width,
                height,
            },
        });
        pic
    }

    #[test]
    fn test_probe_chroma_and_fourccs() {
        assert_eq!(VLC_CODEC_GST_MEM_OPAQUE.to_string(), "GSTM");
        assert_eq!(VLC_CODEC_NV12.to_string(), "NV12");

        let mut vec = Vec::new();
        probe_chroma(&mut vec);
        assert_eq!(vec.len(), 1);
        assert_eq!(vec[0].cost_factor, 1.1_f32);
        assert_eq!(vec[0].in_chroma, VLC_CODEC_GST_MEM_OPAQUE);
        assert_eq!(vec[0].out_chroma, VLC_CODEC_NV12);
    }

    #[test]
    fn test_open_rejects_non_gstm_input() {
        let fmt_in = EsFormat::new_video(VLC_CODEC_NV12, 64, 64);
        let fmt_out = EsFormat::new_video(VLC_CODEC_NV12, 64, 64);
        let err = GstMemFilter::open(fmt_in, fmt_out).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn test_direct_gstm_to_nv12_filter_copies_planes_and_properties() {
        let fmt_in = EsFormat::new_video(VLC_CODEC_GST_MEM_OPAQUE, 4, 4);
        let fmt_out = EsFormat::new_video(VLC_CODEC_NV12, 4, 4);
        let filter = GstMemFilter::open(fmt_in, fmt_out).expect("open direct");
        assert!(matches!(filter.ops(), FilterOps::Direct));

        let ts = vlc_tick_from_ms(1250);
        let src = make_gst_nv12_source(4, 4, ts);
        let dst = filter.filter(src).expect("filter direct");

        assert_eq!(dst.format.chroma, VLC_CODEC_NV12);
        assert_eq!(dst.date, ts);
        assert_eq!(dst.frame_rate, VlcRational::new(30000, 1001));
        assert!(!dst.progressive);
        assert!(dst.top_field_first);
        assert_eq!(dst.planes.len(), 2);
        assert_eq!(dst.planes[0].pixels, (0..16).map(|i| i as u8).collect::<Vec<u8>>());
        assert_eq!(dst.planes[1].pixels, vec![0x40, 0xC0, 0x40, 0xC0, 0x40, 0xC0, 0x40, 0xC0]);
    }

    #[test]
    fn test_chained_gstm_to_i420_and_unmappable_buffer_error() {
        let fmt_in = EsFormat::new_video(VLC_CODEC_GST_MEM_OPAQUE, 4, 4);
        let fmt_out = EsFormat::new_video(VLC_CODEC_I420, 4, 4);
        let filter = GstMemFilter::open(fmt_in, fmt_out).expect("open chained");
        match filter.ops() {
            FilterOps::Chain(chain) => {
                assert_eq!(chain.stages().len(), 2);
                assert_eq!(chain.stages()[0].video.chroma, VLC_CODEC_NV12);
                assert_eq!(chain.stages()[1].video.chroma, VLC_CODEC_I420);
            }
            FilterOps::Direct => panic!("expected FilterOps::Chain"),
        }

        let src = make_gst_nv12_source(4, 4, VLC_TICK_0 + 500);
        let dst = filter.filter(src).expect("filter chain");
        assert_eq!(dst.format.chroma, VLC_CODEC_I420);
        assert_eq!(dst.planes.len(), 3);
        assert_eq!(dst.planes[1].pixels, vec![0x40; 4]);
        assert_eq!(dst.planes[2].pixels, vec![0xC0; 4]);

        let mut unmappable = make_gst_nv12_source(4, 4, VLC_TICK_0);
        unmappable.gst_context = Some(GstMemPicContext {
            buffer: GstBuffer::unmappable(),
            video_info: GstVideoInfo {
                chroma: VLC_CODEC_NV12,
                width: 4,
                height: 4,
            },
        });
        let err = filter.filter(unmappable).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
