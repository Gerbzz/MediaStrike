//! Pure-Rust port of `videolan/vlc` `modules/codec/gstreamer/gstvlcpictureplaneallocator.c`
//! (and its companion definitions in `gstvlcpictureplaneallocator.h` / `fourcc.c`).
//!
//! Copyright (C) 2016 VLC authors and VideoLAN
//! Author: Vikram Fugro <vikram.fugro@gmail.com>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), preserving upstream `videolan/vlc` provenance.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Allocator name constant (`GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME`).
pub const GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME: &str = "vlcpictureplane";

/// Unknown VLC codec / chroma code (`VLC_CODEC_UNKNOWN`).
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc(0);

/// Maximum number of picture planes supported (`PICTURE_PLANE_MAX`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Memory flag preventing sharing (`GST_MEMORY_FLAG_NO_SHARE`).
pub const GST_MEMORY_FLAG_NO_SHARE: u32 = 1 << 4;

/// Allocator flag indicating custom allocation (`GST_ALLOCATOR_FLAG_CUSTOM_ALLOC`).
pub const GST_ALLOCATOR_FLAG_CUSTOM_ALLOC: u32 = 1 << 4;

/// Flags passed when mapping a `GstVlcPicturePlane` (`GstMapFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct GstMapFlags(pub u32);

impl GstMapFlags {
    pub const READ: Self = Self(1 << 0);
    pub const WRITE: Self = Self(1 << 1);
    pub const READWRITE: Self = Self((1 << 0) | (1 << 1));
}

/// GStreamer allocation parameters (`GstAllocationParams`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GstAllocationParams {
    pub flags: u32,
    pub align: usize,
    pub prefix: usize,
    pub padding: usize,
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    pub fn new(lines: usize, pitch: usize, pixel_pitch: usize) -> Self {
        let len = lines.saturating_mul(pitch);
        Self {
            pixels: vec![0; len],
            lines,
            pitch,
            pixel_pitch,
            visible_lines: lines,
            visible_pitch: pitch,
        }
    }
}

/// VLC video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self::new(VLC_CODEC_UNKNOWN)
    }
}

impl VideoFormat {
    /// Mirrors `video_format_Init`.
    pub fn new(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 0,
            sar_den: 0,
            frame_rate: 0,
            frame_rate_base: 0,
        }
    }

    /// Mirrors `video_format_Init(p_fmt, i_chroma)`.
    pub fn init(&mut self, chroma: VlcFourcc) {
        *self = Self::new(chroma);
    }

    /// Mirrors `video_format_Setup`.
    #[allow(clippy::too_many_arguments)]
    pub fn setup(
        &mut self,
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        visible_width: u32,
        visible_height: u32,
        sar_num: u32,
        sar_den: u32,
    ) {
        self.chroma = chroma;
        self.width = width;
        self.height = height;
        self.visible_width = visible_width;
        self.visible_height = visible_height;
        self.sar_num = sar_num;
        self.sar_den = sar_den;
    }

    /// Mirrors `video_format_Clean`.
    pub fn clean(&mut self) {
        *self = Self::new(VLC_CODEC_UNKNOWN);
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VLC_CODEC_UNKNOWN,
            video: VideoFormat::default(),
        }
    }
}

/// VLC picture buffer (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub released: bool,
}

impl Picture {
    pub fn new(format: VideoFormat, planes: Vec<Plane>) -> Self {
        Self {
            format,
            planes,
            released: false,
        }
    }

    pub fn plane_count(&self) -> usize {
        self.planes.len()
    }
}

/// Release a VLC picture (`picture_Release`).
pub fn picture_release(pic: &Arc<Mutex<Picture>>) {
    if let Ok(mut guard) = pic.lock() {
        guard.released = true;
    }
}

/// GStreamer per-plane format subsampling and pixel stride metadata (`GstVideoFormatInfo`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstVideoFormatInfo {
    pub name: String,
    pub n_planes: usize,
    pub w_sub: [u32; 4],
    pub h_sub: [u32; 4],
    pub pixel_stride: [usize; 4],
}

impl Default for GstVideoFormatInfo {
    fn default() -> Self {
        Self::i420()
    }
}

impl GstVideoFormatInfo {
    /// Planar 4:2:0 YUV (`I420`) format metadata.
    pub fn i420() -> Self {
        Self {
            name: "I420".to_string(),
            n_planes: 3,
            w_sub: [0, 1, 1, 0],
            h_sub: [0, 1, 1, 0],
            pixel_stride: [1, 1, 1, 0],
        }
    }

    /// Semi-planar 4:2:0 Y/UV (`NV12`) format metadata.
    pub fn nv12() -> Self {
        Self {
            name: "NV12".to_string(),
            n_planes: 2,
            w_sub: [0, 1, 0, 0],
            h_sub: [0, 1, 0, 0],
            pixel_stride: [1, 2, 0, 0],
        }
    }

    /// Packed 32-bit `RGBA` format metadata.
    pub fn rgba() -> Self {
        Self {
            name: "RGBA".to_string(),
            n_planes: 1,
            w_sub: [0, 0, 0, 0],
            h_sub: [0, 0, 0, 0],
            pixel_stride: [4, 0, 0, 0],
        }
    }

    /// Mirrors `GST_VIDEO_FORMAT_INFO_SCALE_WIDTH(info, plane, val)`.
    pub fn scale_width(&self, plane: usize, val: u32) -> usize {
        if plane >= 4 {
            return val as usize;
        }
        let shift = self.w_sub[plane];
        ((val as usize).saturating_add((1usize << shift) - 1)) >> shift
    }

    /// Mirrors `GST_VIDEO_FORMAT_INFO_SCALE_HEIGHT(info, plane, val)`.
    pub fn scale_height(&self, plane: usize, val: u32) -> usize {
        if plane >= 4 {
            return val as usize;
        }
        let shift = self.h_sub[plane];
        ((val as usize).saturating_add((1usize << shift) - 1)) >> shift
    }

    /// Mirrors `GST_VIDEO_FORMAT_INFO_PSTRIDE(info, plane)`.
    pub fn pstride(&self, plane: usize) -> usize {
        if plane >= 4 {
            0
        } else {
            self.pixel_stride[plane]
        }
    }
}

/// GStreamer video alignment padding and stride masks (`GstVideoAlignment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GstVideoAlignment {
    pub padding_top: u32,
    pub padding_bottom: u32,
    pub padding_left: u32,
    pub padding_right: u32,
    pub stride_align: [u32; 4],
}

/// GStreamer video frame info (`GstVideoInfo`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstVideoInfo {
    pub finfo: GstVideoFormatInfo,
    pub width: u32,
    pub height: u32,
    pub size: usize,
    pub par_n: u32,
    pub par_d: u32,
    pub fps_n: u32,
    pub fps_d: u32,
    pub stride: [usize; 4],
    pub offset: [usize; 4],
}

impl Default for GstVideoInfo {
    fn default() -> Self {
        Self {
            finfo: GstVideoFormatInfo::default(),
            width: 0,
            height: 0,
            size: 0,
            par_n: 1,
            par_d: 1,
            fps_n: 0,
            fps_d: 1,
            stride: [0; 4],
            offset: [0; 4],
        }
    }
}

impl GstVideoInfo {
    /// Constructs a `GstVideoInfo` with default tightly packed strides/offsets.
    pub fn new(finfo: GstVideoFormatInfo, width: u32, height: u32) -> Self {
        let mut info = Self {
            finfo,
            width,
            height,
            size: 0,
            par_n: 1,
            par_d: 1,
            fps_n: 30,
            fps_d: 1,
            stride: [0; 4],
            offset: [0; 4],
        };
        info.align(&GstVideoAlignment::default());
        info
    }

    /// Mirrors `gst_video_info_align`.
    pub fn align(&mut self, align: &GstVideoAlignment) {
        let padded_width = self
            .width
            .saturating_add(align.padding_left)
            .saturating_add(align.padding_right);
        let padded_height = self
            .height
            .saturating_add(align.padding_top)
            .saturating_add(align.padding_bottom);

        let n_planes = self.finfo.n_planes.min(4);
        let mut total_size = 0usize;

        for i in 0..n_planes {
            let plane_w = self.finfo.scale_width(i, padded_width);
            let plane_h = self.finfo.scale_height(i, padded_height);
            let raw_stride = plane_w.saturating_mul(self.finfo.pstride(i));
            let mask = align.stride_align[i] as usize;
            let aligned_stride = if mask > 0 {
                (raw_stride.saturating_add(mask)) & !mask
            } else {
                raw_stride
            };
            self.stride[i] = self.stride[i].max(aligned_stride);
            self.offset[i] = total_size;
            total_size = total_size.saturating_add(self.stride[i].saturating_mul(plane_h));
        }

        self.size = total_size;
    }
}

/// Minimal GStreamer structure (`GstStructure`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct GstStructure {
    pub name: String,
    pub string_fields: HashMap<String, String>,
}

impl GstStructure {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            string_fields: HashMap::new(),
        }
    }

    pub fn set_string(&mut self, field: impl Into<String>, value: impl Into<String>) {
        self.string_fields.insert(field.into(), value.into());
    }

    /// Mirrors `gst_structure_get_string`.
    pub fn get_string(&self, field: &str) -> Option<&str> {
        self.string_fields.get(field).map(String::as_str)
    }
}

/// Minimal GStreamer capabilities container (`GstCaps`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct GstCaps {
    pub structures: Vec<GstStructure>,
}

impl GstCaps {
    pub fn new_video_raw(format: &str) -> Self {
        let mut s = GstStructure::new("video/x-raw");
        s.set_string("format", format);
        Self {
            structures: vec![s],
        }
    }

    /// Mirrors `gst_caps_get_structure`.
    pub fn get_structure(&self, index: usize) -> Option<&GstStructure> {
        self.structures.get(index)
    }
}

/// A single wrapped VLC picture plane (`GstVlcPicturePlane`, inheriting `GstMemory`).
#[derive(Debug, Clone)]
pub struct GstVlcPicturePlane {
    pub mem_type: &'static str,
    pub flags: u32,
    pub allocator_name: &'static str,
    pub maxsize: usize,
    pub align: usize,
    pub offset: usize,
    pub size: usize,
    pub pic: Option<Arc<Mutex<Picture>>>,
    pub plane_index: Option<usize>,
}

impl GstVlcPicturePlane {
    /// Mirrors `gst_memory_init` for `GstVlcPicturePlane`.
    pub fn init(
        flags: u32,
        allocator_name: &'static str,
        maxsize: usize,
        align: usize,
        offset: usize,
        size: usize,
    ) -> Self {
        Self {
            mem_type: allocator_name,
            flags,
            allocator_name,
            maxsize,
            align,
            offset,
            size,
            pic: None,
            plane_index: None,
        }
    }
}

/// GStreamer buffer holding per-plane `GstVlcPicturePlane` memory blocks (`GstBuffer`).
#[derive(Debug, Clone, Default)]
pub struct GstBuffer {
    pub memories: Vec<GstVlcPicturePlane>,
}

impl GstBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `gst_buffer_n_memory`.
    pub fn n_memory(&self) -> usize {
        self.memories.len()
    }

    /// Mirrors `gst_buffer_peek_memory`.
    pub fn peek_memory(&self, idx: usize) -> Option<&GstVlcPicturePlane> {
        self.memories.get(idx)
    }

    /// Mutable equivalent of `gst_buffer_peek_memory`.
    pub fn peek_memory_mut(&mut self, idx: usize) -> Option<&mut GstVlcPicturePlane> {
        self.memories.get_mut(idx)
    }

    /// Mirrors `gst_buffer_append_memory`.
    pub fn append_memory(&mut self, mem: GstVlcPicturePlane) {
        self.memories.push(mem);
    }
}

/// Trait abstracting VLC decoder video-output callbacks used by the allocator.
pub trait VlcVideoOutput: Send {
    /// Mirrors `decoder_UpdateVideoFormat(p_dec)` (returns `Ok(())` for `0`, `Err` otherwise).
    fn update_video_format(&mut self, fmt_out: &EsFormat) -> VlcResult<()>;

    /// Mirrors `decoder_NewPicture(p_dec)`.
    fn new_picture(&mut self, fmt_out: &EsFormat) -> Option<Arc<Mutex<Picture>>>;

    /// Mirrors `gst_vlc_dec_ensure_empty_queue(p_dec)`.
    fn ensure_empty_queue(&mut self);
}

/// Default in-memory video output provider allocating standard VLC `Picture` buffers.
#[derive(Debug, Clone, Default)]
pub struct DefaultVlcVideoOutput {
    pub fail_update: bool,
    pub fail_new_picture: bool,
    pub override_pitch: Option<Vec<usize>>,
    pub queue_flushed_count: usize,
    pub allocated_pictures: Vec<Arc<Mutex<Picture>>>,
}

impl VlcVideoOutput for DefaultVlcVideoOutput {
    fn update_video_format(&mut self, _fmt_out: &EsFormat) -> VlcResult<()> {
        if self.fail_update {
            Err(VlcError::Generic("video format update rejected".into()))
        } else {
            Ok(())
        }
    }

    fn new_picture(&mut self, fmt_out: &EsFormat) -> Option<Arc<Mutex<Picture>>> {
        if self.fail_new_picture {
            return None;
        }
        let w = fmt_out.video.width as usize;
        let h = fmt_out.video.height as usize;
        let planes = build_default_planes(fmt_out.codec, w, h, self.override_pitch.as_deref());
        let pic = Arc::new(Mutex::new(Picture::new(fmt_out.video.clone(), planes)));
        self.allocated_pictures.push(Arc::clone(&pic));
        Some(pic)
    }

    fn ensure_empty_queue(&mut self) {
        self.queue_flushed_count += 1;
    }
}

fn build_default_planes(
    codec: VlcFourcc,
    width: usize,
    height: usize,
    override_pitch: Option<&[usize]>,
) -> Vec<Plane> {
    let bytes = codec.to_bytes();
    let mut planes = match &bytes {
        b"RGBA" | b"BGRA" | b"ARGB" | b"ABGR" | b"RGBX" | b"BGRX" | b"XBGR" | b"RV32" => {
            vec![Plane::new(height, width * 4, 4)]
        }
        b"NV12" | b"NV21" => {
            let uv_h = height.div_ceil(2);
            vec![
                Plane::new(height, width, 1),
                Plane::new(uv_h, width.div_ceil(2) * 2, 2),
            ]
        }
        b"I422" => {
            let uv_w = width.div_ceil(2);
            vec![
                Plane::new(height, width, 1),
                Plane::new(height, uv_w, 1),
                Plane::new(height, uv_w, 1),
            ]
        }
        b"I444" => {
            vec![
                Plane::new(height, width, 1),
                Plane::new(height, width, 1),
                Plane::new(height, width, 1),
            ]
        }
        _ => {
            let uv_w = width.div_ceil(2);
            let uv_h = height.div_ceil(2);
            vec![
                Plane::new(height, width, 1),
                Plane::new(uv_h, uv_w, 1),
                Plane::new(uv_h, uv_w, 1),
            ]
        }
    };

    if let Some(pitches) = override_pitch {
        for (i, plane) in planes.iter_mut().enumerate() {
            if let Some(&pitch) = pitches.get(i) {
                plane.pitch = pitch;
                plane.visible_pitch = pitch;
                plane.pixels.resize(plane.lines.saturating_mul(pitch), 0);
            }
        }
    }
    planes
}

/// VLC decoder context (`decoder_t`) used by `GstVlcPicturePlaneAllocator`.
pub struct Decoder {
    pub fmt_out: EsFormat,
    pub errors: Vec<String>,
    vout: Box<dyn VlcVideoOutput>,
}

impl Default for Decoder {
    fn default() -> Self {
        Self::new(Box::new(DefaultVlcVideoOutput::default()))
    }
}

impl Decoder {
    pub fn new(vout: Box<dyn VlcVideoOutput>) -> Self {
        Self {
            fmt_out: EsFormat::default(),
            errors: Vec::new(),
            vout,
        }
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }

    /// Mirrors `decoder_UpdateVideoFormat(p_dec)` (0 on success, -1 on failure).
    pub fn update_video_format(&mut self) -> i32 {
        match self.vout.update_video_format(&self.fmt_out) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    }

    /// Mirrors `decoder_NewPicture(p_dec)`.
    pub fn new_picture(&mut self) -> Option<Arc<Mutex<Picture>>> {
        self.vout.new_picture(&self.fmt_out)
    }

    /// Mirrors `gst_vlc_dec_ensure_empty_queue(p_dec)`.
    pub fn ensure_empty_queue(&mut self) {
        self.vout.ensure_empty_queue();
    }
}

/// GStreamer `GstAllocator` subclass wrapping VLC `picture_t` planes (`GstVlcPicturePlaneAllocator`).
pub struct GstVlcPicturePlaneAllocator {
    pub mem_type: &'static str,
    pub allocator_flags: u32,
    pub pic_info: Picture,
    pub dec: Arc<Mutex<Decoder>>,
}

/// Sorted raw video format table from `modules/codec/gstreamer/fourcc.c` (`GetGstVLCFourcc`).
const RAW_VIDEO_FMTS: &[(&str, VlcFourcc)] = &[
    ("I420_10BE", VlcFourcc::from_bytes(*b"I0AB")),
    ("I420_10LE", VlcFourcc::from_bytes(*b"I0AL")),
    ("I420_12BE", VlcFourcc::from_bytes(*b"I0CB")),
    ("I420_12LE", VlcFourcc::from_bytes(*b"I0CL")),
    ("I420_16BE", VlcFourcc::from_bytes(*b"I0FB")),
    ("I420_16LE", VlcFourcc::from_bytes(*b"I0FL")),
    ("I420_9BE", VlcFourcc::from_bytes(*b"I09B")),
    ("I420_9LE", VlcFourcc::from_bytes(*b"I09L")),
    ("I422_10BE", VlcFourcc::from_bytes(*b"I2AB")),
    ("I422_10LE", VlcFourcc::from_bytes(*b"I2AL")),
    ("I422_12BE", VlcFourcc::from_bytes(*b"I2CB")),
    ("I422_12LE", VlcFourcc::from_bytes(*b"I2CL")),
    ("I422_16BE", VlcFourcc::from_bytes(*b"I2FB")),
    ("I422_16LE", VlcFourcc::from_bytes(*b"I2FL")),
    ("I422_9BE", VlcFourcc::from_bytes(*b"I29B")),
    ("I422_9LE", VlcFourcc::from_bytes(*b"I29L")),
    ("I444_10BE", VlcFourcc::from_bytes(*b"I4AB")),
    ("I444_10LE", VlcFourcc::from_bytes(*b"I4AL")),
    ("I444_12BE", VlcFourcc::from_bytes(*b"I4CB")),
    ("I444_12LE", VlcFourcc::from_bytes(*b"I4CL")),
    ("I444_16BE", VlcFourcc::from_bytes(*b"I4FB")),
    ("I444_16LE", VlcFourcc::from_bytes(*b"I4FL")),
    ("I444_9BE", VlcFourcc::from_bytes(*b"I49B")),
    ("I444_9LE", VlcFourcc::from_bytes(*b"I49L")),
];

/// Binary-search lookup matching `GetGstVLCFourcc` in `modules/codec/gstreamer/fourcc.c`.
pub fn get_gst_vlc_fourcc(gst: &str) -> VlcFourcc {
    match RAW_VIDEO_FMTS.binary_search_by_key(&gst, |&(name, _)| name) {
        Ok(idx) => RAW_VIDEO_FMTS[idx].1,
        Err(_) => VLC_CODEC_UNKNOWN,
    }
}

/// Self-contained lookup matching `vlc_fourcc_GetCodecFromString(VIDEO_ES, psz_fourcc)`.
fn vlc_fourcc_get_video_codec_from_string(fourcc: &str) -> VlcFourcc {
    match fourcc {
        "I420" => VlcFourcc::from_bytes(*b"I420"),
        "YV12" => VlcFourcc::from_bytes(*b"YV12"),
        "I422" | "Y42B" => VlcFourcc::from_bytes(*b"I422"),
        "I444" | "Y444" => VlcFourcc::from_bytes(*b"I444"),
        "I440" => VlcFourcc::from_bytes(*b"I440"),
        "I410" => VlcFourcc::from_bytes(*b"I410"),
        "I411" => VlcFourcc::from_bytes(*b"I411"),
        "NV12" => VlcFourcc::from_bytes(*b"NV12"),
        "NV21" => VlcFourcc::from_bytes(*b"NV21"),
        "NV16" => VlcFourcc::from_bytes(*b"NV16"),
        "NV61" => VlcFourcc::from_bytes(*b"NV61"),
        "NV24" => VlcFourcc::from_bytes(*b"NV24"),
        "NV42" => VlcFourcc::from_bytes(*b"NV42"),
        "YUY2" | "YUYV" => VlcFourcc::from_bytes(*b"YUY2"),
        "UYVY" => VlcFourcc::from_bytes(*b"UYVY"),
        "YVYU" => VlcFourcc::from_bytes(*b"YVYU"),
        "VYUY" => VlcFourcc::from_bytes(*b"VYUY"),
        "AYUV" | "VUYA" => VlcFourcc::from_bytes(*b"VUYA"),
        "P010" | "P010_10LE" => VlcFourcc::from_bytes(*b"P010"),
        "RGBA" => VlcFourcc::from_bytes(*b"RGBA"),
        "BGRA" => VlcFourcc::from_bytes(*b"BGRA"),
        "ARGB" => VlcFourcc::from_bytes(*b"ARGB"),
        "ABGR" => VlcFourcc::from_bytes(*b"ABGR"),
        "RGBx" | "RGBX" => VlcFourcc::from_bytes(*b"RGBX"),
        "BGRx" | "BGRX" => VlcFourcc::from_bytes(*b"BGRX"),
        "xRGB" | "RV32" => VlcFourcc::from_bytes(*b"RV32"),
        "xBGR" | "XBGR" => VlcFourcc::from_bytes(*b"XBGR"),
        "RGB" | "RV24" => VlcFourcc::from_bytes(*b"RV24"),
        "BGR" | "BGR3" => VlcFourcc::from_bytes(*b"BGR3"),
        "RGB16" | "RV16" => VlcFourcc::from_bytes(*b"RV16"),
        "RGB15" | "RV15" => VlcFourcc::from_bytes(*b"RV15"),
        "GRAY8" | "GREY" => VlcFourcc::from_bytes(*b"GREY"),
        "GRAY16_LE" | "GRFL" => VlcFourcc::from_bytes(*b"GRFL"),
        "GRAY16_BE" | "GRFB" => VlcFourcc::from_bytes(*b"GRFB"),
        _ => VLC_CODEC_UNKNOWN,
    }
}

/// Mirrors `gst_vlc_to_map_format`.
pub fn gst_vlc_to_map_format(fourcc: Option<&str>) -> VlcFourcc {
    let Some(psz_fourcc) = fourcc else {
        return VLC_CODEC_UNKNOWN;
    };

    let res = vlc_fourcc_get_video_codec_from_string(psz_fourcc);
    if res == VLC_CODEC_UNKNOWN {
        get_gst_vlc_fourcc(psz_fourcc)
    } else {
        res
    }
}

/// Mirrors `gst_vlc_dec_ensure_empty_queue`.
pub fn gst_vlc_dec_ensure_empty_queue(dec: &mut Decoder) {
    dec.ensure_empty_queue();
}

/// Mirrors `gst_vlc_picture_plane_allocator_dummy_alloc` (always returns `None`).
pub fn gst_vlc_picture_plane_allocator_dummy_alloc(
    _allocator: &GstVlcPicturePlaneAllocator,
    _size: usize,
    _params: Option<&GstAllocationParams>,
) -> Option<GstVlcPicturePlane> {
    None
}

/// Mirrors `gst_vlc_picture_plane_map`.
///
/// When a `picture_t` is attached to `mem`, returns a copy of the mapped plane
/// bytes starting at `mem.offset` (bounded by `maxsize`). Returns `None` if no
/// picture is currently held.
pub fn gst_vlc_picture_plane_map(
    mem: &GstVlcPicturePlane,
    maxsize: usize,
    _flags: GstMapFlags,
) -> Option<Vec<u8>> {
    let pic_arc = mem.pic.as_ref()?;
    let plane_idx = mem.plane_index?;
    let guard = pic_arc.lock().ok()?;
    let plane = guard.planes.get(plane_idx)?;
    if mem.offset > plane.pixels.len() {
        return None;
    }
    let available = plane.pixels.len() - mem.offset;
    let len = maxsize.min(available);
    Some(plane.pixels[mem.offset..mem.offset + len].to_vec())
}

/// Mirrors `gst_vlc_picture_plane_unmap` (no-op).
pub fn gst_vlc_picture_plane_unmap(_mem: &GstVlcPicturePlane) {}

/// Mirrors `gst_vlc_picture_plane_copy` (always returns `None`).
pub fn gst_vlc_picture_plane_copy(
    _mem: &GstVlcPicturePlane,
    _offset: isize,
    _size: isize,
) -> Option<GstVlcPicturePlane> {
    None
}

/// Mirrors `gst_vlc_picture_plane_allocator_release`.
pub fn gst_vlc_picture_plane_allocator_release(
    _allocator: &GstVlcPicturePlaneAllocator,
    buffer: &mut GstBuffer,
) {
    let first_pic = buffer
        .peek_memory(0)
        .and_then(|mem| mem.pic.as_ref().map(Arc::clone));

    if let Some(pic) = first_pic {
        picture_release(&pic);

        for i_plane in 0..buffer.n_memory() {
            if let Some(mem) = buffer.peek_memory_mut(i_plane) {
                mem.pic = None;
                mem.plane_index = None;
            }
        }
    }
}

/// Mirrors `gst_vlc_picture_plane_allocator_hold`.
pub fn gst_vlc_picture_plane_allocator_hold(
    allocator: &mut GstVlcPicturePlaneAllocator,
    buffer: &mut GstBuffer,
) -> bool {
    let mut pic_opt: Option<Arc<Mutex<Picture>>> = None;

    {
        let Ok(mut dec) = allocator.dec.lock() else {
            return false;
        };
        if dec.update_video_format() == 0 {
            pic_opt = dec.new_picture();
        }
        if pic_opt.is_none() {
            dec.msg_err("failed to acquire picture from vout");
            return false;
        }
    }

    let Some(pic_arc) = pic_opt else {
        return false;
    };

    let n_planes = match pic_arc.lock() {
        Ok(guard) => guard.plane_count(),
        Err(_) => return false,
    };

    if buffer.n_memory() < n_planes {
        picture_release(&pic_arc);
        if let Ok(mut dec) = allocator.dec.lock() {
            dec.msg_err("buffer has fewer memory planes than acquired picture");
        }
        return false;
    }

    for i_plane in 0..n_planes {
        if let Some(mem) = buffer.peek_memory_mut(i_plane) {
            mem.pic = Some(Arc::clone(&pic_arc));
            mem.plane_index = Some(i_plane);
        }
    }

    true
}

/// Mirrors `gst_vlc_picture_plane_allocator_alloc`.
pub fn gst_vlc_picture_plane_allocator_alloc(
    allocator: &GstVlcPicturePlaneAllocator,
    buffer: &mut GstBuffer,
) -> bool {
    let pic = &allocator.pic_info;

    for plane in &pic.planes {
        let size = plane.pitch.saturating_mul(plane.lines);
        let max_size = size;
        let align = 0usize;
        let offset = 0usize;

        let mem = GstVlcPicturePlane::init(
            GST_MEMORY_FLAG_NO_SHARE,
            allocator.mem_type,
            max_size,
            align,
            offset,
            size,
        );
        buffer.append_memory(mem);
    }

    true
}

/// Mirrors `gst_vlc_set_vout_fmt`.
pub fn gst_vlc_set_vout_fmt(
    info: &GstVideoInfo,
    align: &GstVideoAlignment,
    caps: &GstCaps,
    dec: &mut Decoder,
) -> bool {
    let psz_fourcc = caps
        .get_structure(0)
        .and_then(|s| s.get_string("format"));

    let chroma = gst_vlc_to_map_format(psz_fourcc);
    dec.fmt_out.codec = chroma;
    if chroma == VLC_CODEC_UNKNOWN {
        dec.msg_err("video chroma type not supported");
        return false;
    }

    let padded_width = info
        .width
        .saturating_add(align.padding_left)
        .saturating_add(align.padding_right);
    let padded_height = info
        .height
        .saturating_add(align.padding_top)
        .saturating_add(align.padding_bottom);

    dec.fmt_out.video.setup(
        chroma,
        padded_width,
        padded_height,
        info.width,
        info.height,
        info.par_n,
        info.par_d,
    );
    dec.fmt_out.video.x_offset = align.padding_left;
    dec.fmt_out.video.y_offset = align.padding_top;
    dec.fmt_out.video.frame_rate = info.fps_n;
    dec.fmt_out.video.frame_rate_base = info.fps_d;

    true
}

fn gst_vlc_video_info_from_vout(
    info: &mut GstVideoInfo,
    align: &GstVideoAlignment,
    caps: &GstCaps,
    dec: &mut Decoder,
    pic_info: &mut Picture,
) -> bool {
    // Ensure the queue is empty
    gst_vlc_dec_ensure_empty_queue(dec);
    info.align(align);

    if !gst_vlc_set_vout_fmt(info, align, caps, dec) {
        dec.msg_err("failed to set output format to vout");
        return false;
    }

    // Acquire a picture and release it. This is to get the picture
    // stride/offsets info for the GStreamer decoder looking to use
    // downstream bufferpool directly; Zero-Copy
    let mut pic_opt = None;
    if dec.update_video_format() == 0 {
        pic_opt = dec.new_picture();
    }
    let Some(pic_arc) = pic_opt else {
        dec.msg_err("failed to acquire picture from vout; for pic info");
        return false;
    };

    let pic_snapshot = match pic_arc.lock() {
        Ok(guard) => guard.clone(),
        Err(_) => {
            picture_release(&pic_arc);
            return false;
        }
    };

    let n_planes = pic_snapshot.planes.len();
    if n_planes == 0 || n_planes > 4 {
        dec.msg_err("invalid number of picture planes");
        picture_release(&pic_arc);
        return false;
    }

    // Reject if strides don't match
    for (i, plane) in pic_snapshot.planes.iter().enumerate() {
        if info.stride[i] != plane.pitch {
            dec.msg_err("strides mismatch");
            picture_release(&pic_arc);
            return false;
        }
    }

    info.offset[0] = 0;
    for i in 1..n_planes {
        let prev = &pic_snapshot.planes[i - 1];
        info.offset[i] = info.offset[i - 1].saturating_add(prev.pitch.saturating_mul(prev.lines));
    }
    let last = &pic_snapshot.planes[n_planes - 1];
    info.size = info.offset[n_planes - 1].saturating_add(last.pitch.saturating_mul(last.lines));

    for i in 0..n_planes {
        let h_edge = info.finfo.scale_width(i, align.padding_left);
        let v_edge = info.finfo.scale_height(i, align.padding_top);
        info.offset[i] = info.offset[i]
            .saturating_add(v_edge.saturating_mul(info.stride[i]))
            .saturating_add(h_edge.saturating_mul(info.finfo.pstride(i)));
    }

    *pic_info = pic_snapshot;
    picture_release(&pic_arc);

    true
}

/// Mirrors `gst_vlc_picture_plane_allocator_query_format`.
pub fn gst_vlc_picture_plane_allocator_query_format(
    allocator: &mut GstVlcPicturePlaneAllocator,
    info: &mut GstVideoInfo,
    align: &GstVideoAlignment,
    caps: &GstCaps,
) -> bool {
    let Ok(mut dec) = allocator.dec.lock() else {
        return false;
    };

    // Back up the original format; as this is just a query
    let v_fmt = dec.fmt_out.video.clone();
    dec.fmt_out.video.init(VLC_CODEC_UNKNOWN);

    let b_ret = gst_vlc_video_info_from_vout(
        info,
        align,
        caps,
        &mut dec,
        &mut allocator.pic_info,
    );

    dec.fmt_out.video.clean();

    // Restore the original format; as this was just a query
    dec.fmt_out.video = v_fmt;

    if !b_ret {
        dec.msg_err("failed to get the vout info");
        return false;
    }

    true
}

/// Mirrors `gst_vlc_picture_plane_allocator_new`.
pub fn gst_vlc_picture_plane_allocator_new(
    dec: Arc<Mutex<Decoder>>,
) -> GstVlcPicturePlaneAllocator {
    GstVlcPicturePlaneAllocator {
        mem_type: GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME,
        allocator_flags: GST_ALLOCATOR_FLAG_CUSTOM_ALLOC,
        pic_info: Picture::default(),
        dec,
    }
}

impl GstVlcPicturePlaneAllocator {
    pub fn new(dec: Arc<Mutex<Decoder>>) -> Self {
        gst_vlc_picture_plane_allocator_new(dec)
    }

    pub fn query_format(
        &mut self,
        info: &mut GstVideoInfo,
        align: &GstVideoAlignment,
        caps: &GstCaps,
    ) -> bool {
        gst_vlc_picture_plane_allocator_query_format(self, info, align, caps)
    }

    pub fn alloc(&self, buffer: &mut GstBuffer) -> bool {
        gst_vlc_picture_plane_allocator_alloc(self, buffer)
    }

    pub fn hold(&mut self, buffer: &mut GstBuffer) -> bool {
        gst_vlc_picture_plane_allocator_hold(self, buffer)
    }

    pub fn release(&self, buffer: &mut GstBuffer) {
        gst_vlc_picture_plane_allocator_release(self, buffer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_format_standard_and_high_bitdepth() {
        assert_eq!(
            gst_vlc_to_map_format(Some("I420")),
            VlcFourcc::from_bytes(*b"I420")
        );
        assert_eq!(
            gst_vlc_to_map_format(Some("NV12")),
            VlcFourcc::from_bytes(*b"NV12")
        );
        assert_eq!(
            gst_vlc_to_map_format(Some("I420_10LE")),
            VlcFourcc::from_bytes(*b"I0AL")
        );
        assert_eq!(
            gst_vlc_to_map_format(Some("I422_12BE")),
            VlcFourcc::from_bytes(*b"I2CB")
        );
        assert_eq!(
            gst_vlc_to_map_format(Some("I444_16LE")),
            VlcFourcc::from_bytes(*b"I4FL")
        );
        assert_eq!(gst_vlc_to_map_format(Some("UNKNOWN_FMT")), VLC_CODEC_UNKNOWN);
        assert_eq!(gst_vlc_to_map_format(None), VLC_CODEC_UNKNOWN);
    }

    #[test]
    fn set_vout_fmt_applies_padding_and_rejects_unknown() {
        let mut dec = Decoder::default();
        let info = GstVideoInfo {
            finfo: GstVideoFormatInfo::i420(),
            width: 1920,
            height: 1080,
            par_n: 4,
            par_d: 3,
            fps_n: 60,
            fps_d: 1,
            ..Default::default()
        };
        let align = GstVideoAlignment {
            padding_top: 8,
            padding_bottom: 8,
            padding_left: 16,
            padding_right: 16,
            stride_align: [0; 4],
        };
        let caps = GstCaps::new_video_raw("I420");

        assert!(gst_vlc_set_vout_fmt(&info, &align, &caps, &mut dec));
        assert_eq!(dec.fmt_out.codec, VlcFourcc::from_bytes(*b"I420"));
        assert_eq!(dec.fmt_out.video.width, 1952);
        assert_eq!(dec.fmt_out.video.height, 1096);
        assert_eq!(dec.fmt_out.video.visible_width, 1920);
        assert_eq!(dec.fmt_out.video.visible_height, 1080);
        assert_eq!(dec.fmt_out.video.x_offset, 16);
        assert_eq!(dec.fmt_out.video.y_offset, 8);
        assert_eq!(dec.fmt_out.video.sar_num, 4);
        assert_eq!(dec.fmt_out.video.sar_den, 3);
        assert_eq!(dec.fmt_out.video.frame_rate, 60);
        assert_eq!(dec.fmt_out.video.frame_rate_base, 1);

        let bad_caps = GstCaps::new_video_raw("NOPE");
        assert!(!gst_vlc_set_vout_fmt(&info, &align, &bad_caps, &mut dec));
        assert!(dec.errors.iter().any(|e| e.contains("not supported")));
    }

    #[test]
    fn query_format_computes_offsets_and_restores_video_fmt() {
        let mut orig_fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"NV12"));
        orig_fmt.width = 640;
        orig_fmt.height = 480;

        let mut dec = Decoder::default();
        dec.fmt_out.video = orig_fmt.clone();
        let dec_arc = Arc::new(Mutex::new(dec));

        let mut alloc = gst_vlc_picture_plane_allocator_new(Arc::clone(&dec_arc));
        assert_eq!(alloc.mem_type, GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME);
        assert_eq!(
            alloc.allocator_flags & GST_ALLOCATOR_FLAG_CUSTOM_ALLOC,
            GST_ALLOCATOR_FLAG_CUSTOM_ALLOC
        );

        let mut info = GstVideoInfo::new(GstVideoFormatInfo::i420(), 16, 8);
        let align = GstVideoAlignment {
            padding_top: 2,
            padding_bottom: 2,
            padding_left: 4,
            padding_right: 4,
            stride_align: [0; 4],
        };
        let caps = GstCaps::new_video_raw("I420");

        assert!(alloc.query_format(&mut info, &align, &caps));

        // Padded size is 24x12 -> plane 0: 24*12 = 288, plane 1: 12*6 = 72, plane 2: 12*6 = 72
        assert_eq!(info.size, 288 + 72 + 72);
        // Plane 0 edge offset: 2 * 24 + 4 * 1 = 52
        assert_eq!(info.offset[0], 52);
        // Plane 1 base 288 + (1 * 12 + 2 * 1) = 302
        assert_eq!(info.offset[1], 302);
        // Plane 2 base 360 + (1 * 12 + 2 * 1) = 374
        assert_eq!(info.offset[2], 374);

        let guard = dec_arc.lock().unwrap();
        assert_eq!(guard.fmt_out.video, orig_fmt);
    }

    #[test]
    fn query_format_rejects_stride_mismatch_and_restores_fmt() {
        let mut orig_fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"YV12"));
        orig_fmt.width = 320;
        orig_fmt.height = 240;

        let vout = DefaultVlcVideoOutput {
            override_pitch: Some(vec![64, 32, 32]),
            ..Default::default()
        };
        let mut dec = Decoder::new(Box::new(vout));
        dec.fmt_out.video = orig_fmt.clone();
        let dec_arc = Arc::new(Mutex::new(dec));

        let mut alloc = GstVlcPicturePlaneAllocator::new(Arc::clone(&dec_arc));
        let mut info = GstVideoInfo::new(GstVideoFormatInfo::i420(), 16, 8);
        let align = GstVideoAlignment::default();
        let caps = GstCaps::new_video_raw("I420");

        assert!(!alloc.query_format(&mut info, &align, &caps));

        let guard = dec_arc.lock().unwrap();
        assert_eq!(guard.fmt_out.video, orig_fmt);
        assert!(guard.errors.iter().any(|e| e == "strides mismatch"));
    }

    #[test]
    fn alloc_hold_map_copy_and_release_lifecycle() {
        let dec_arc = Arc::new(Mutex::new(Decoder::default()));
        let mut alloc = GstVlcPicturePlaneAllocator::new(Arc::clone(&dec_arc));

        let mut info = GstVideoInfo::new(GstVideoFormatInfo::i420(), 8, 4);
        let align = GstVideoAlignment::default();
        let caps = GstCaps::new_video_raw("I420");
        assert!(alloc.query_format(&mut info, &align, &caps));
        // `query_format` restores `dec.fmt_out.video`; commit the negotiated format before holding.
        assert!(gst_vlc_set_vout_fmt(
            &info,
            &align,
            &caps,
            &mut dec_arc.lock().unwrap()
        ));

        let mut buffer = GstBuffer::new();
        assert!(alloc.alloc(&mut buffer));
        assert_eq!(buffer.n_memory(), 3);
        assert_eq!(
            buffer.peek_memory(0).unwrap().flags & GST_MEMORY_FLAG_NO_SHARE,
            GST_MEMORY_FLAG_NO_SHARE
        );
        // Unheld memory maps to None
        assert!(gst_vlc_picture_plane_map(buffer.peek_memory(0).unwrap(), 8, GstMapFlags::READ).is_none());

        assert!(alloc.hold(&mut buffer));
        let pic_arc = buffer
            .peek_memory(0)
            .unwrap()
            .pic
            .as_ref()
            .map(Arc::clone)
            .unwrap();
        {
            let mut pic = pic_arc.lock().unwrap();
            pic.planes[0].pixels[0..4].copy_from_slice(&[10, 20, 30, 40]);
        }

        let mapped = gst_vlc_picture_plane_map(buffer.peek_memory(0).unwrap(), 4, GstMapFlags::READ)
            .expect("held plane should map");
        assert_eq!(mapped, vec![10, 20, 30, 40]);
        assert!(gst_vlc_picture_plane_copy(buffer.peek_memory(0).unwrap(), 0, 4).is_none());
        assert!(gst_vlc_picture_plane_allocator_dummy_alloc(&alloc, 32, None).is_none());

        alloc.release(&mut buffer);
        assert!(pic_arc.lock().unwrap().released);
        for i in 0..buffer.n_memory() {
            let mem = buffer.peek_memory(i).unwrap();
            assert!(mem.pic.is_none());
            assert!(mem.plane_index.is_none());
        }
    }
}
