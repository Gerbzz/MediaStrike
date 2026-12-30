//! Pure-Rust port of `modules/codec/gstreamer/gstvlcpictureplaneallocator.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Original file: `modules/codec/gstreamer/gstvlcpictureplaneallocator.h`
//! - Copyright (C) 2016 VLC authors and VideoLAN (Author: Vikram Fugro)
//! - License: LGPL-2.1-or-later (GNU Lesser General Public License v2.1 or later)
//!
//! Provides the GStreamer `GstAllocator` / `GstMemory` wrapper types and public
//! API contracts for wrapping VLC decoder `picture_t` planes inside
//! GStreamer buffers without unsafe raw pointers.

use std::any::Any;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// GObject runtime type identifier (`GType`).
pub type GType = u64;

/// Type identifier for [`GstVlcPicturePlaneAllocator`]
/// (`GST_TYPE_VLC_PICTURE_PLANE_ALLOCATOR`).
pub const GST_TYPE_VLC_PICTURE_PLANE_ALLOCATOR: GType = 0x564C_4350_4C41_4E45; // "VLCPLANE"

/// Type identifier for the base `GstAllocator` type.
pub const GST_TYPE_ALLOCATOR: GType = 0x4753_5441_4C4C_4F43; // "GSTALLOC"

/// Maximum number of video planes supported in a `GstVideoInfo` layout.
pub const GST_VIDEO_MAX_PLANES: usize = 4;

/// Memory name registered by [`GstVlcPicturePlaneAllocator`].
pub const GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME: &str = "VlcPicturePlaneAllocator";

/// Trait implemented by GObject-style runtime-typed instances so
/// `GST_IS_VLC_PICTURE_PLANE_ALLOCATOR` and `GST_VLC_PICTURE_PLANE_ALLOCATOR`
/// can perform checked type queries and downcasts in safe Rust.
pub trait GTypeInstance: Any {
    /// Returns the runtime [`GType`] tag of this instance.
    fn g_type(&self) -> GType;

    /// Returns an upcast `&dyn Any` reference for safe downcasting.
    fn as_any(&self) -> &dyn Any;

    /// Returns a mutable `&mut dyn Any` reference for safe downcasting.
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// Returns the [`GType`] for [`GstVlcPicturePlaneAllocator`]
/// (`gst_vlc_picture_plane_allocator_get_type`).
#[must_use]
pub const fn gst_vlc_picture_plane_allocator_get_type() -> GType {
    GST_TYPE_VLC_PICTURE_PLANE_ALLOCATOR
}

/// Checks whether `obj` is an instance of [`GstVlcPicturePlaneAllocator`]
/// (`GST_IS_VLC_PICTURE_PLANE_ALLOCATOR(obj)`).
#[must_use]
pub fn gst_is_vlc_picture_plane_allocator(obj: &dyn GTypeInstance) -> bool {
    obj.g_type() == gst_vlc_picture_plane_allocator_get_type()
}

/// Checked immutable cast to [`GstVlcPicturePlaneAllocator`]
/// (`GST_VLC_PICTURE_PLANE_ALLOCATOR(obj)`).
#[must_use]
pub fn gst_vlc_picture_plane_allocator(
    obj: &dyn GTypeInstance,
) -> Option<&GstVlcPicturePlaneAllocator> {
    if gst_is_vlc_picture_plane_allocator(obj) {
        obj.as_any().downcast_ref::<GstVlcPicturePlaneAllocator>()
    } else {
        None
    }
}

/// Checked mutable cast to [`GstVlcPicturePlaneAllocator`]
/// (`GST_VLC_PICTURE_PLANE_ALLOCATOR_CAST(obj)`).
#[must_use]
pub fn gst_vlc_picture_plane_allocator_cast(
    obj: &mut dyn GTypeInstance,
) -> Option<&mut GstVlcPicturePlaneAllocator> {
    if gst_is_vlc_picture_plane_allocator(obj) {
        obj.as_any_mut()
            .downcast_mut::<GstVlcPicturePlaneAllocator>()
    } else {
        None
    }
}

/// Video plane buffer descriptor (`plane_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plane {
    /// Plane pixel storage.
    pub pixels: Vec<u8>,
    /// Allocated number of lines.
    pub lines: usize,
    /// Bytes per line (stride).
    pub pitch: usize,
    /// Bytes per pixel sample unit.
    pub pixel_pitch: usize,
    /// Visible line count.
    pub visible_lines: usize,
    /// Visible bytes per line.
    pub visible_pitch: usize,
}

impl Plane {
    /// Returns the total byte size (`lines * pitch`) of this plane.
    #[must_use]
    pub const fn byte_len(&self) -> usize {
        self.lines.saturating_mul(self.pitch)
    }
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VideoFormat {
    /// Pixel chroma four-character code.
    pub chroma: VlcFourcc,
    /// Allocated coded width in pixels.
    pub width: u32,
    /// Allocated coded height in pixels.
    pub height: u32,
    /// Visible crop width in pixels.
    pub visible_width: u32,
    /// Visible crop height in pixels.
    pub visible_height: u32,
    /// Horizontal crop offset in pixels.
    pub x_offset: u32,
    /// Vertical crop offset in pixels.
    pub y_offset: u32,
    /// Sample aspect ratio (`i_sar_num` / `i_sar_den`).
    pub sar: VlcRational,
    /// Frame rate (`i_frame_rate` / `i_frame_rate_base`).
    pub fps: VlcRational,
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Video format metadata for this picture.
    pub format: VideoFormat,
    /// Plane buffers for each color component.
    pub planes: Vec<Plane>,
    /// Presentation timestamp.
    pub date: VlcTick,
    /// Whether the picture is currently held by an active `GstBuffer`.
    pub held: bool,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            format: VideoFormat::default(),
            planes: Vec::new(),
            date: VLC_TICK_INVALID,
            held: false,
        }
    }
}

impl Picture {
    /// Allocates a new picture matching `template` with zero-initialized plane storage.
    #[must_use]
    pub fn from_template(template: &Picture) -> Self {
        let planes = template
            .planes
            .iter()
            .map(|p| {
                let mut cloned = p.clone();
                cloned.pixels = vec![0u8; p.byte_len()];
                cloned
            })
            .collect();
        Self {
            format: template.format,
            planes,
            date: VLC_TICK_INVALID,
            held: false,
        }
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EsFormat {
    /// Stream category (`VIDEO_ES`, etc.).
    pub cat: EsCategory,
    /// Codec or chroma FourCC.
    pub codec: VlcFourcc,
    /// Video format parameters when `cat == EsCategory::Video`.
    pub video: VideoFormat,
}

/// VLC decoder context (`decoder_t`) interacting with the GStreamer allocator.
#[derive(Debug, Default)]
pub struct Decoder {
    /// Input elementary stream format.
    pub fmt_in: EsFormat,
    /// Negotiated output elementary stream format.
    pub fmt_out: EsFormat,
    /// Flag recording whether `decoder_UpdateVideoFormat` has been triggered.
    pub vout_updated: bool,
    /// Pool of reusable pictures owned by the decoder/vout.
    pub picture_pool: VecDeque<Arc<Mutex<Picture>>>,
    /// Queued GStreamer output buffers awaiting drain/release.
    pub queued_buffers: VecDeque<GstBuffer>,
    /// Pictures returned via `gst_vlc_picture_plane_allocator_release`.
    pub released_pictures: Vec<Arc<Mutex<Picture>>>,
}

impl Decoder {
    /// Creates a new video decoder instance with the specified input codec.
    #[must_use]
    pub fn new_video(codec: VlcFourcc) -> Self {
        Self {
            fmt_in: EsFormat {
                cat: EsCategory::Video,
                codec,
                video: VideoFormat::default(),
            },
            fmt_out: EsFormat {
                cat: EsCategory::Video,
                codec: VlcFourcc(0),
                video: VideoFormat::default(),
            },
            vout_updated: false,
            picture_pool: VecDeque::new(),
            queued_buffers: VecDeque::new(),
            released_pictures: Vec::new(),
        }
    }

    /// Simulates `decoder_UpdateVideoFormat(p_dec)` validation.
    pub fn update_video_format(&mut self) -> VlcResult<()> {
        if self.fmt_out.cat != EsCategory::Video
            || self.fmt_out.video.chroma == VlcFourcc(0)
            || self.fmt_out.video.visible_width == 0
            || self.fmt_out.video.visible_height == 0
        {
            return Err(VlcError::InvalidArg(
                "decoder output video format requires valid chroma and non-zero dimensions".into(),
            ));
        }
        self.vout_updated = true;
        Ok(())
    }

    /// Acquires a picture from the decoder pool or allocates one matching `template`.
    #[must_use]
    pub fn acquire_picture(&mut self, template: &Picture) -> Arc<Mutex<Picture>> {
        if let Some(pic) = self.picture_pool.pop_front() {
            if let Ok(mut guard) = pic.lock() {
                guard.format = template.format;
                guard.held = true;
            }
            return pic;
        }
        let mut fresh = Picture::from_template(template);
        fresh.held = true;
        Arc::new(Mutex::new(fresh))
    }
}

/// GStreamer `GstMemory` base struct (`GstMemory`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GstMemory {
    /// Runtime type of the owning allocator.
    pub allocator_type: GType,
    /// Allocated byte size.
    pub size: usize,
    /// Maximum usable byte size.
    pub max_size: usize,
    /// Alignment mask (bytes - 1).
    pub align: usize,
    /// Offset into the underlying memory region.
    pub offset: usize,
    /// Backing storage slice when copied/mapped.
    pub data: Vec<u8>,
}

/// GStreamer `GstAllocator` base struct (`GstAllocator`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstAllocator {
    /// Runtime type identifier (`GType`).
    pub g_type: GType,
    /// Registered allocator memory type name.
    pub mem_type: String,
}

impl Default for GstAllocator {
    fn default() -> Self {
        Self {
            g_type: GST_TYPE_ALLOCATOR,
            mem_type: GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME.to_string(),
        }
    }
}

/// GStreamer `GstAllocatorClass` base class descriptor (`GstAllocatorClass`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GstAllocatorClass {
    /// Parent class `GType`.
    pub parent_type: GType,
    /// Class allocator memory type label.
    pub mem_type: &'static str,
}

impl Default for GstAllocatorClass {
    fn default() -> Self {
        Self {
            parent_type: GST_TYPE_ALLOCATOR,
            mem_type: GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME,
        }
    }
}

/// GStreamer `GstVideoInfo` descriptor (`GstVideoInfo`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GstVideoInfo {
    /// Video format name (e.g. `"I420"`, `"NV12"`, `"BGRA"`).
    pub format_name: String,
    /// Active frame width in pixels.
    pub width: u32,
    /// Active frame height in pixels.
    pub height: u32,
    /// Frame rate (`fps_n / fps_d`).
    pub fps: VlcRational,
    /// Pixel aspect ratio (`par_n / par_d`).
    pub par: VlcRational,
    /// Interlace mode flag (`0` = progressive).
    pub interlace_mode: u32,
    /// Total frame size in bytes.
    pub size: usize,
    /// Number of stereoscopic views.
    pub views: u32,
    /// Number of planes (`1..=4`).
    pub n_planes: usize,
    /// Per-plane line strides in bytes.
    pub stride: [usize; GST_VIDEO_MAX_PLANES],
    /// Per-plane byte offsets in a contiguous buffer.
    pub offset: [usize; GST_VIDEO_MAX_PLANES],
}

/// GStreamer `GstVideoAlignment` padding and stride alignment (`GstVideoAlignment`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GstVideoAlignment {
    /// Top padding in lines.
    pub padding_top: u32,
    /// Bottom padding in lines.
    pub padding_bottom: u32,
    /// Left padding in pixels.
    pub padding_left: u32,
    /// Right padding in pixels.
    pub padding_right: u32,
    /// Per-plane stride alignment masks (`align - 1`).
    pub stride_align: [u32; GST_VIDEO_MAX_PLANES],
}

/// GStreamer `GstCaps` video capability subset (`GstCaps`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GstCaps {
    /// Media mime/structure name (e.g. `"video/x-raw"`).
    pub media_type: String,
    /// Optional format string (e.g. `"I420"`).
    pub format: Option<String>,
    /// Optional negotiated width.
    pub width: Option<u32>,
    /// Optional negotiated height.
    pub height: Option<u32>,
    /// Optional negotiated framerate.
    pub framerate: Option<VlcRational>,
    /// Optional pixel aspect ratio.
    pub pixel_aspect_ratio: Option<VlcRational>,
    /// Capability features (e.g. `"memory:SystemMemory"`).
    pub features: Vec<String>,
}

/// GStreamer `GstBuffer` holding one or more [`GstVlcPicturePlane`] memories (`GstBuffer`).
#[derive(Debug, Clone, Default)]
pub struct GstBuffer {
    /// Attached plane memory blocks.
    pub memories: Vec<GstVlcPicturePlane>,
    /// Presentation timestamp.
    pub pts: VlcTick,
    /// Decoding timestamp.
    pub dts: VlcTick,
    /// Buffer duration.
    pub duration: VlcTick,
}

/// Memory wrapper binding a single VLC `plane_t` of a `picture_t` into a
/// GStreamer buffer (`struct _GstVlcPicturePlane` / `GstVlcPicturePlane`).
#[derive(Debug, Clone, Default)]
pub struct GstVlcPicturePlane {
    /// Base `GstMemory` metadata.
    pub parent: GstMemory,
    /// Owning VLC decoder (`p_dec`).
    pub p_dec: Option<Arc<Mutex<Decoder>>>,
    /// Held VLC picture (`p_pic`).
    pub p_pic: Option<Arc<Mutex<Picture>>>,
    /// Snapshot/descriptor of the bound VLC plane (`p_plane`).
    pub p_plane: Option<Plane>,
}

/// Custom `GstAllocator` subclass wrapping VLC decoder picture planes
/// (`struct _GstVlcPicturePlaneAllocator` / `GstVlcPicturePlaneAllocator`).
#[derive(Debug)]
pub struct GstVlcPicturePlaneAllocator {
    /// Base `GstAllocator` metadata.
    pub parent: GstAllocator,
    /// Negotiated picture geometry template (`pic_info`).
    pub pic_info: Picture,
    /// Associated VLC decoder (`p_dec`).
    pub p_dec: Option<Arc<Mutex<Decoder>>>,
}

impl GTypeInstance for GstVlcPicturePlaneAllocator {
    fn g_type(&self) -> GType {
        self.parent.g_type
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Class structure for [`GstVlcPicturePlaneAllocator`]
/// (`struct _GstVlcPicturePlaneAllocatorClass` / `GstVlcPicturePlaneAllocatorClass`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GstVlcPicturePlaneAllocatorClass {
    /// Base allocator class metadata.
    pub parent_class: GstAllocatorClass,
}

impl Default for GstVlcPicturePlaneAllocatorClass {
    fn default() -> Self {
        Self {
            parent_class: GstAllocatorClass {
                parent_type: GST_TYPE_ALLOCATOR,
                mem_type: GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME,
            },
        }
    }
}

/// Creates a new [`GstVlcPicturePlaneAllocator`] associated with `p_dec`
/// (`gst_vlc_picture_plane_allocator_new`).
#[must_use]
pub fn gst_vlc_picture_plane_allocator_new(
    p_dec: Option<Arc<Mutex<Decoder>>>,
) -> GstVlcPicturePlaneAllocator {
    GstVlcPicturePlaneAllocator {
        parent: GstAllocator {
            g_type: gst_vlc_picture_plane_allocator_get_type(),
            mem_type: GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME.to_string(),
        },
        pic_info: Picture::default(),
        p_dec,
    }
}

/// Maps a GStreamer video format name string to a VLC [`VlcFourcc`] chroma code
/// (`gst_vlc_to_map_format`).
///
/// Returns `VlcFourcc(0)` when `psz_fourcc` is empty or unrecognized.
#[must_use]
pub fn gst_vlc_to_map_format(psz_fourcc: &str) -> VlcFourcc {
    match psz_fourcc {
        "I420" => VlcFourcc::from_bytes(*b"I420"),
        "YV12" => VlcFourcc::from_bytes(*b"YV12"),
        "NV12" => VlcFourcc::from_bytes(*b"NV12"),
        "NV21" => VlcFourcc::from_bytes(*b"NV21"),
        "NV16" => VlcFourcc::from_bytes(*b"NV16"),
        "NV24" => VlcFourcc::from_bytes(*b"NV24"),
        "YUY2" => VlcFourcc::from_bytes(*b"YUY2"),
        "UYVY" => VlcFourcc::from_bytes(*b"UYVY"),
        "YVYU" => VlcFourcc::from_bytes(*b"YVYU"),
        "VYUY" => VlcFourcc::from_bytes(*b"VYUY"),
        "Y42B" | "I422" => VlcFourcc::from_bytes(*b"I422"),
        "Y444" | "I444" => VlcFourcc::from_bytes(*b"I444"),
        "Y41B" | "I411" => VlcFourcc::from_bytes(*b"I411"),
        "GRAY8" => VlcFourcc::from_bytes(*b"GREY"),
        "RGB15" => VlcFourcc::from_bytes(*b"RV15"),
        "RGB16" => VlcFourcc::from_bytes(*b"RV16"),
        "RGB" | "BGR" => VlcFourcc::from_bytes(*b"RV24"),
        "RGBx" | "xRGB" | "BGRx" | "xBGR" => VlcFourcc::from_bytes(*b"RV32"),
        "RGBA" => VlcFourcc::from_bytes(*b"RGBA"),
        "BGRA" => VlcFourcc::from_bytes(*b"BGRA"),
        "ARGB" => VlcFourcc::from_bytes(*b"ARGB"),
        "ABGR" => VlcFourcc::from_bytes(*b"ABGR"),
        "P010_10LE" => VlcFourcc::from_bytes(*b"P010"),
        "I420_10LE" => VlcFourcc::from_bytes(*b"I0AL"),
        "I420_10BE" => VlcFourcc::from_bytes(*b"I0AB"),
        "I422_10LE" => VlcFourcc::from_bytes(*b"I2AL"),
        "I444_10LE" => VlcFourcc::from_bytes(*b"I4AL"),
        _ => VlcFourcc(0),
    }
}

/// Aligns `value` upward to `align_mask + 1` (power-of-two mask or `0`).
#[must_use]
fn align_up(value: usize, align_mask: u32) -> usize {
    let mask = align_mask as usize;
    if mask == 0 {
        return value;
    }
    if (mask + 1).is_power_of_two() {
        (value + mask) & !mask
    } else {
        let step = mask + 1;
        value.div_ceil(step) * step
    }
}

/// Computes per-plane `(width_bytes, lines, pixel_pitch)` descriptors for a
/// mapped VLC chroma and coded dimensions.
fn build_planes_for_chroma(
    chroma: VlcFourcc,
    coded_w: u32,
    coded_h: u32,
    visible_w: u32,
    visible_h: u32,
    align: Option<&GstVideoAlignment>,
) -> Vec<Plane> {
    let w = coded_w as usize;
    let h = coded_h as usize;
    let vw = visible_w as usize;
    let vh = visible_h as usize;
    let stride_align = align.map_or([0; GST_VIDEO_MAX_PLANES], |a| a.stride_align);

    let make_plane = |vis_p: usize, pitch_raw: usize, vis_l: usize, lines: usize, bpp: usize, idx: usize| {
        let pitch = align_up(pitch_raw, stride_align[idx]);
        Plane {
            pixels: Vec::new(),
            lines,
            pitch,
            pixel_pitch: bpp,
            visible_lines: vis_l,
            visible_pitch: vis_p,
        }
    };

    let b = chroma.to_bytes();
    match &b {
        b"I420" | b"YV12" => {
            let cw = w.div_ceil(2);
            let ch = h.div_ceil(2);
            let vcw = vw.div_ceil(2);
            let vch = vh.div_ceil(2);
            vec![
                make_plane(vw, w, vh, h, 1, 0),
                make_plane(vcw, cw, vch, ch, 1, 1),
                make_plane(vcw, cw, vch, ch, 1, 2),
            ]
        }
        b"I422" => {
            let cw = w.div_ceil(2);
            let vcw = vw.div_ceil(2);
            vec![
                make_plane(vw, w, vh, h, 1, 0),
                make_plane(vcw, cw, vh, h, 1, 1),
                make_plane(vcw, cw, vh, h, 1, 2),
            ]
        }
        b"I444" => vec![
            make_plane(vw, w, vh, h, 1, 0),
            make_plane(vw, w, vh, h, 1, 1),
            make_plane(vw, w, vh, h, 1, 2),
        ],
        b"I411" => {
            let cw = w.div_ceil(4);
            let vcw = vw.div_ceil(4);
            vec![
                make_plane(vw, w, vh, h, 1, 0),
                make_plane(vcw, cw, vh, h, 1, 1),
                make_plane(vcw, cw, vh, h, 1, 2),
            ]
        }
        b"NV12" | b"NV21" => {
            let ch = h.div_ceil(2);
            let vch = vh.div_ceil(2);
            let cw = w.div_ceil(2) * 2;
            let vcw = vw.div_ceil(2) * 2;
            vec![
                make_plane(vw, w, vh, h, 1, 0),
                make_plane(vcw, cw, vch, ch, 2, 1),
            ]
        }
        b"NV16" => {
            let cw = w.div_ceil(2) * 2;
            let vcw = vw.div_ceil(2) * 2;
            vec![
                make_plane(vw, w, vh, h, 1, 0),
                make_plane(vcw, cw, vh, h, 2, 1),
            ]
        }
        b"NV24" => vec![
            make_plane(vw, w, vh, h, 1, 0),
            make_plane(vw * 2, w * 2, vh, h, 2, 1),
        ],
        b"P010" => {
            let ch = h.div_ceil(2);
            let vch = vh.div_ceil(2);
            let cw = w.div_ceil(2) * 4;
            let vcw = vw.div_ceil(2) * 4;
            vec![
                make_plane(vw * 2, w * 2, vh, h, 2, 0),
                make_plane(vcw, cw, vch, ch, 4, 1),
            ]
        }
        b"I0AL" | b"I0AB" => {
            let cw = w.div_ceil(2) * 2;
            let ch = h.div_ceil(2);
            let vcw = vw.div_ceil(2) * 2;
            let vch = vh.div_ceil(2);
            vec![
                make_plane(vw * 2, w * 2, vh, h, 2, 0),
                make_plane(vcw, cw, vch, ch, 2, 1),
                make_plane(vcw, cw, vch, ch, 2, 2),
            ]
        }
        b"I2AL" => {
            let cw = w.div_ceil(2) * 2;
            let vcw = vw.div_ceil(2) * 2;
            vec![
                make_plane(vw * 2, w * 2, vh, h, 2, 0),
                make_plane(vcw, cw, vh, h, 2, 1),
                make_plane(vcw, cw, vh, h, 2, 2),
            ]
        }
        b"I4AL" => vec![
            make_plane(vw * 2, w * 2, vh, h, 2, 0),
            make_plane(vw * 2, w * 2, vh, h, 2, 1),
            make_plane(vw * 2, w * 2, vh, h, 2, 2),
        ],
        b"YUY2" | b"UYVY" | b"YVYU" | b"VYUY" | b"RV15" | b"RV16" => {
            vec![make_plane(vw * 2, w * 2, vh, h, 2, 0)]
        }
        b"RV24" => vec![make_plane(vw * 3, w * 3, vh, h, 3, 0)],
        b"RV32" | b"RGBA" | b"BGRA" | b"ARGB" | b"ABGR" => {
            vec![make_plane(vw * 4, w * 4, vh, h, 4, 0)]
        }
        b"GREY" => vec![make_plane(vw, w, vh, h, 1, 0)],
        _ => Vec::new(),
    }
}

/// Configures VLC decoder video output formatting from GStreamer `GstVideoInfo`,
/// `GstVideoAlignment`, and `GstCaps` (`gst_vlc_set_vout_fmt`).
pub fn gst_vlc_set_vout_fmt(
    p_info: &GstVideoInfo,
    p_align: Option<&GstVideoAlignment>,
    p_caps: &GstCaps,
    p_dec: &mut Decoder,
) -> bool {
    let fmt_name = if !p_info.format_name.is_empty() {
        p_info.format_name.as_str()
    } else if let Some(cap_fmt) = p_caps.format.as_deref() {
        cap_fmt
    } else {
        return false;
    };

    let chroma = gst_vlc_to_map_format(fmt_name);
    if chroma == VlcFourcc(0) {
        return false;
    }

    let width = if p_info.width > 0 {
        p_info.width
    } else {
        p_caps.width.unwrap_or(0)
    };
    let height = if p_info.height > 0 {
        p_info.height
    } else {
        p_caps.height.unwrap_or(0)
    };
    if width == 0 || height == 0 {
        return false;
    }

    let (pad_left, pad_right, pad_top, pad_bottom) = p_align.map_or((0, 0, 0, 0), |a| {
        (
            a.padding_left,
            a.padding_right,
            a.padding_top,
            a.padding_bottom,
        )
    });

    let coded_width = width.saturating_add(pad_left).saturating_add(pad_right);
    let coded_height = height.saturating_add(pad_top).saturating_add(pad_bottom);

    let sar = if p_info.par.den > 0 && p_info.par.num > 0 {
        p_info.par
    } else {
        p_caps
            .pixel_aspect_ratio
            .filter(|r| r.den > 0 && r.num > 0)
            .unwrap_or(VlcRational::new(1, 1))
    };

    let fps = if p_info.fps.den > 0 && p_info.fps.num > 0 {
        p_info.fps
    } else {
        p_caps
            .framerate
            .filter(|r| r.den > 0 && r.num > 0)
            .unwrap_or_default()
    };

    p_dec.fmt_out.cat = EsCategory::Video;
    p_dec.fmt_out.codec = chroma;
    p_dec.fmt_out.video = VideoFormat {
        chroma,
        width: coded_width,
        height: coded_height,
        visible_width: width,
        visible_height: height,
        x_offset: pad_left,
        y_offset: pad_top,
        sar,
        fps,
    };

    p_dec.update_video_format().is_ok()
}

/// Queries and negotiates the video format with the VLC decoder and populates
/// `p_gallocator.pic_info` plus `p_info` plane strides/offsets
/// (`gst_vlc_picture_plane_allocator_query_format`).
pub fn gst_vlc_picture_plane_allocator_query_format(
    p_gallocator: &mut GstVlcPicturePlaneAllocator,
    p_info: &mut GstVideoInfo,
    p_align: &mut GstVideoAlignment,
    p_caps: &GstCaps,
) -> bool {
    let Some(dec_arc) = p_gallocator.p_dec.as_ref() else {
        return false;
    };

    let negotiated_fmt = {
        let Ok(mut dec) = dec_arc.lock() else {
            return false;
        };
        if !gst_vlc_set_vout_fmt(p_info, Some(p_align), p_caps, &mut dec) {
            return false;
        }
        dec.fmt_out.video
    };

    let planes = build_planes_for_chroma(
        negotiated_fmt.chroma,
        negotiated_fmt.width,
        negotiated_fmt.height,
        negotiated_fmt.visible_width,
        negotiated_fmt.visible_height,
        Some(p_align),
    );
    if planes.is_empty() || planes.len() > GST_VIDEO_MAX_PLANES {
        return false;
    }

    p_info.width = negotiated_fmt.visible_width;
    p_info.height = negotiated_fmt.visible_height;
    p_info.par = negotiated_fmt.sar;
    p_info.fps = negotiated_fmt.fps;
    p_info.n_planes = planes.len();
    p_info.stride = [0; GST_VIDEO_MAX_PLANES];
    p_info.offset = [0; GST_VIDEO_MAX_PLANES];

    let mut running_offset = 0usize;
    for (idx, plane) in planes.iter().enumerate() {
        p_info.stride[idx] = plane.pitch;
        p_info.offset[idx] = running_offset;
        running_offset = running_offset.saturating_add(plane.byte_len());
    }
    p_info.size = running_offset;

    p_gallocator.pic_info = Picture {
        format: negotiated_fmt,
        planes,
        date: VLC_TICK_INVALID,
        held: false,
    };
    true
}

/// Drains and releases all queued buffers from `p_dec`
/// (`gst_vlc_dec_ensure_empty_queue`).
pub fn gst_vlc_dec_ensure_empty_queue(p_dec: &mut Decoder) {
    while let Some(mut buf) = p_dec.queued_buffers.pop_front() {
        for mem in &mut buf.memories {
            if let Some(pic_arc) = mem.p_pic.take() {
                if let Ok(mut pic) = pic_arc.lock() {
                    pic.held = false;
                }
                if !p_dec
                    .picture_pool
                    .iter()
                    .any(|existing| Arc::ptr_eq(existing, &pic_arc))
                {
                    p_dec.picture_pool.push_back(pic_arc);
                }
            }
            mem.p_plane = None;
        }
    }
}

/// Allocates [`GstVlcPicturePlane`] memory slices on `p_buffer` matching
/// `p_allocator.pic_info` (`gst_vlc_picture_plane_allocator_alloc`).
pub fn gst_vlc_picture_plane_allocator_alloc(
    p_allocator: &GstVlcPicturePlaneAllocator,
    p_buffer: &mut GstBuffer,
) -> bool {
    if p_allocator.pic_info.planes.is_empty() {
        return false;
    }

    p_buffer.memories.clear();
    for (idx, plane) in p_allocator.pic_info.planes.iter().enumerate() {
        let size = plane.byte_len();
        if size == 0 {
            p_buffer.memories.clear();
            return false;
        }
        p_buffer.memories.push(GstVlcPicturePlane {
            parent: GstMemory {
                allocator_type: p_allocator.parent.g_type,
                size,
                max_size: size,
                align: idx,
                offset: 0,
                data: Vec::new(),
            },
            p_dec: p_allocator.p_dec.clone(),
            p_pic: None,
            p_plane: Some(plane.clone()),
        });
    }
    true
}

/// Acquires a VLC decoder `Picture` and binds its planes to `p_buffer`'s
/// [`GstVlcPicturePlane`] memories (`gst_vlc_picture_plane_allocator_hold`).
pub fn gst_vlc_picture_plane_allocator_hold(
    p_allocator: &GstVlcPicturePlaneAllocator,
    p_buffer: &mut GstBuffer,
) -> bool {
    let Some(dec_arc) = p_allocator.p_dec.as_ref() else {
        return false;
    };
    let expected_planes = p_allocator.pic_info.planes.len();
    if expected_planes == 0 || p_buffer.memories.len() != expected_planes {
        return false;
    }

    let pic_arc = {
        let Ok(mut dec) = dec_arc.lock() else {
            return false;
        };
        dec.acquire_picture(&p_allocator.pic_info)
    };

    let pic_planes = {
        let Ok(mut pic) = pic_arc.lock() else {
            return false;
        };
        if pic.planes.len() != expected_planes {
            return false;
        }
        pic.held = true;
        pic.planes.clone()
    };

    for (mem, plane) in p_buffer.memories.iter_mut().zip(pic_planes.into_iter()) {
        mem.p_dec = Some(Arc::clone(dec_arc));
        mem.p_pic = Some(Arc::clone(&pic_arc));
        mem.parent.size = plane.byte_len();
        mem.parent.max_size = plane.byte_len();
        mem.p_plane = Some(plane);
    }

    true
}

/// Releases the VLC `Picture` held by `p_buffer`'s [`GstVlcPicturePlane`]
/// memories back to the decoder pool (`gst_vlc_picture_plane_allocator_release`).
pub fn gst_vlc_picture_plane_allocator_release(
    p_allocator: &GstVlcPicturePlaneAllocator,
    p_buffer: &mut GstBuffer,
) {
    let mut released: Vec<Arc<Mutex<Picture>>> = Vec::new();

    for mem in &mut p_buffer.memories {
        if let Some(pic_arc) = mem.p_pic.take() {
            if let Ok(mut pic) = pic_arc.lock() {
                pic.held = false;
            }
            if !released
                .iter()
                .any(|existing| Arc::ptr_eq(existing, &pic_arc))
            {
                released.push(pic_arc);
            }
        }
        mem.p_plane = None;
    }

    if let Some(dec_arc) = p_allocator.p_dec.as_ref() {
        if let Ok(mut dec) = dec_arc.lock() {
            for pic_arc in released {
                dec.released_pictures.push(Arc::clone(&pic_arc));
                if !dec
                    .picture_pool
                    .iter()
                    .any(|existing| Arc::ptr_eq(existing, &pic_arc))
                {
                    dec.picture_pool.push_back(pic_arc);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gtype_checks_and_casts_identify_allocator() {
        assert_eq!(
            gst_vlc_picture_plane_allocator_get_type(),
            GST_TYPE_VLC_PICTURE_PLANE_ALLOCATOR
        );
        let dec = Arc::new(Mutex::new(Decoder::new_video(VlcFourcc::from_bytes(
            *b"h264",
        ))));
        let mut alloc = gst_vlc_picture_plane_allocator_new(Some(dec));
        assert!(gst_is_vlc_picture_plane_allocator(&alloc));
        assert!(gst_vlc_picture_plane_allocator(&alloc).is_some());
        assert!(gst_vlc_picture_plane_allocator_cast(&mut alloc).is_some());
        assert_eq!(alloc.parent.mem_type, GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME);
    }

    #[test]
    fn gst_vlc_to_map_format_maps_known_and_unknown_chromas() {
        assert_eq!(
            gst_vlc_to_map_format("I420"),
            VlcFourcc::from_bytes(*b"I420")
        );
        assert_eq!(
            gst_vlc_to_map_format("NV12"),
            VlcFourcc::from_bytes(*b"NV12")
        );
        assert_eq!(
            gst_vlc_to_map_format("BGRA"),
            VlcFourcc::from_bytes(*b"BGRA")
        );
        assert_eq!(
            gst_vlc_to_map_format("GRAY8"),
            VlcFourcc::from_bytes(*b"GREY")
        );
        assert_eq!(
            gst_vlc_to_map_format("P010_10LE"),
            VlcFourcc::from_bytes(*b"P010")
        );
        assert_eq!(gst_vlc_to_map_format("UNKNOWN_FMT"), VlcFourcc(0));
    }

    #[test]
    fn query_format_negotiates_vout_and_computes_aligned_planes() {
        let dec = Arc::new(Mutex::new(Decoder::new_video(VlcFourcc::from_bytes(
            *b"h264",
        ))));
        let mut alloc = gst_vlc_picture_plane_allocator_new(Some(Arc::clone(&dec)));

        let mut info = GstVideoInfo {
            format_name: "I420".to_string(),
            width: 30,
            height: 20,
            par: VlcRational::new(1, 1),
            fps: VlcRational::new(30, 1),
            ..GstVideoInfo::default()
        };
        let mut align = GstVideoAlignment {
            padding_left: 2,
            padding_right: 0,
            padding_top: 0,
            padding_bottom: 4,
            stride_align: [15, 7, 7, 0],
        };
        let caps = GstCaps {
            media_type: "video/x-raw".to_string(),
            format: Some("I420".to_string()),
            ..GstCaps::default()
        };

        assert!(gst_vlc_picture_plane_allocator_query_format(
            &mut alloc, &mut info, &mut align, &caps
        ));
        assert_eq!(info.n_planes, 3);
        assert_eq!(info.stride[0], 32);
        assert_eq!(info.stride[1], 16);
        assert_eq!(info.stride[2], 16);
        assert_eq!(info.offset[0], 0);
        assert_eq!(info.offset[1], 32 * 24);
        assert_eq!(info.size, 32 * 24 + 16 * 12 * 2);

        let dec_guard = dec.lock().expect("decoder mutex poisoned");
        assert!(dec_guard.vout_updated);
        assert_eq!(dec_guard.fmt_out.video.visible_width, 30);
        assert_eq!(dec_guard.fmt_out.video.width, 32);
        assert_eq!(dec_guard.fmt_out.video.height, 24);
    }

    #[test]
    fn alloc_hold_release_and_empty_queue_manage_picture_lifecycle() {
        let dec = Arc::new(Mutex::new(Decoder::new_video(VlcFourcc::from_bytes(
            *b"mp4v",
        ))));
        let mut alloc = gst_vlc_picture_plane_allocator_new(Some(Arc::clone(&dec)));

        let mut uninit_buf = GstBuffer::default();
        assert!(!gst_vlc_picture_plane_allocator_alloc(
            &alloc,
            &mut uninit_buf
        ));

        let mut info = GstVideoInfo {
            format_name: "NV12".to_string(),
            width: 16,
            height: 16,
            ..GstVideoInfo::default()
        };
        let mut align = GstVideoAlignment::default();
        let caps = GstCaps::default();
        assert!(gst_vlc_picture_plane_allocator_query_format(
            &mut alloc, &mut info, &mut align, &caps
        ));

        let mut buf = GstBuffer::default();
        assert!(gst_vlc_picture_plane_allocator_alloc(&alloc, &mut buf));
        assert_eq!(buf.memories.len(), 2);

        assert!(gst_vlc_picture_plane_allocator_hold(&alloc, &mut buf));
        let pic_ref = Arc::clone(buf.memories[0].p_pic.as_ref().expect("held pic"));
        assert!(pic_ref.lock().expect("pic lock").held);

        gst_vlc_picture_plane_allocator_release(&alloc, &mut buf);
        assert!(!pic_ref.lock().expect("pic lock").held);
        assert!(buf.memories.iter().all(|m| m.p_pic.is_none()));

        // Re-hold and enqueue into decoder, then ensure queue drains cleanly.
        assert!(gst_vlc_picture_plane_allocator_hold(&alloc, &mut buf));
        {
            let mut dec_guard = dec.lock().expect("decoder lock");
            dec_guard.queued_buffers.push_back(buf);
            gst_vlc_dec_ensure_empty_queue(&mut dec_guard);
            assert!(dec_guard.queued_buffers.is_empty());
            assert!(!dec_guard.picture_pool.is_empty());
        }
        assert!(!pic_ref.lock().expect("pic lock").held);
    }
}
