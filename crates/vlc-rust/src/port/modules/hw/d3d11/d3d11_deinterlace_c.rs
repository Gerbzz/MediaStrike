//! Pure-Rust port of `videolan/vlc` `modules/hw/d3d11/d3d11_deinterlace.c`
//! (D3D11 hardware video processor deinterlacing filter).
//!
//! Upstream provenance:
//! - Original file: `modules/hw/d3d11/d3d11_deinterlace.c`
//! - Copyright (C) 2017 Videolabs SAS (Author: Steve Lhomme <robux4@gmail.com>)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later), matching `videolan/vlc`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// PCI Vendor ID for Intel GPUs (`GPU_MANUFACTURER_INTEL` from `dxgi_fmt.h`).
pub const GPU_MANUFACTURER_INTEL: u32 = 0x8086;

/// `D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS` bitflags.
pub const D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS_DEINTERLACE_BLEND: u32 = 0x01;
pub const D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS_DEINTERLACE_BOB: u32 = 0x02;
pub const D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS_DEINTERLACE_ADAPTIVE: u32 = 0x04;
pub const D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS_DEINTERLACE_MOTION_COMPENSATION: u32 = 0x08;
pub const D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS_INVERSE_TELECINE: u32 = 0x10;

/// `D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT` bitflags.
pub const D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT: u32 = 0x01;
pub const D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT: u32 = 0x02;

/// Deinterlacer history & output chain constants from `modules/video_filter/deinterlace/common.h`.
pub const METADATA_SIZE: usize = 3;
pub const HISTORY_SIZE: usize = 3;
pub const DEINTERLACE_DST_SIZE: usize = 3;
pub const CUSTOM_PTS: i32 = -1;

/// VLC D3D11 opaque chroma FourCCs (`VLC_CODEC_D3D11_OPAQUE*`).
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DXBG");
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DXA0");

/// Returns `true` when `chroma` is one of VLC's D3D11 GPU-opaque pixel formats.
pub const fn is_d3d11_opaque(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_D3D11_OPAQUE.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_10B.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_RGBA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_BGRA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_ALPHA.0
}

/// Subset of `DXGI_FORMAT` values used by VLC's D3D11 video context and render formats.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown,
    R8G8B8A8Unorm,
    B8G8R8A8Unorm,
    Nv12,
    P010,
    Yuy2,
    Ayuv,
    Custom(u32),
}

/// Mirrors `DxgiFormatToStr` for diagnostic logging.
pub fn dxgi_format_to_str(format: DxgiFormat) -> &'static str {
    match format {
        DxgiFormat::Unknown => "DXGI_FORMAT_UNKNOWN",
        DxgiFormat::R8G8B8A8Unorm => "DXGI_FORMAT_R8G8B8A8_UNORM",
        DxgiFormat::B8G8R8A8Unorm => "DXGI_FORMAT_B8G8R8A8_UNORM",
        DxgiFormat::Nv12 => "DXGI_FORMAT_NV12",
        DxgiFormat::P010 => "DXGI_FORMAT_P010",
        DxgiFormat::Yuy2 => "DXGI_FORMAT_YUY2",
        DxgiFormat::Ayuv => "DXGI_FORMAT_AYUV",
        DxgiFormat::Custom(_) => "DXGI_FORMAT_CUSTOM",
    }
}

/// Mirrors `D3D11_VIDEO_FRAME_FORMAT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum D3D11VideoFrameFormat {
    #[default]
    Progressive = 0,
    InterlacedTopFieldFirst = 1,
    InterlacedBottomFieldFirst = 2,
}

/// Mirrors `D3D11_VPOV_DIMENSION`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum D3D11VpovDimension {
    #[default]
    Unknown = 0,
    Texture2D = 1,
}

/// Mirrors `D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3D11VideoProcessorOutputViewDesc {
    pub view_dimension: D3D11VpovDimension,
}

/// Mirrors `RECT` used for `VideoProcessorSetStreamSourceRect` / `DestRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Mirrors `DXGI_ADAPTER_DESC` fields inspected by `d3d11_deinterlace.c`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DxgiAdapterDesc {
    pub description: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub sub_sys_id: u32,
    pub revision: u32,
}

/// Mirrors `D3D11_VIDEO_PROCESSOR_CAPS`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3D11VideoProcessorCaps {
    pub device_caps: u32,
    pub feature_caps: u32,
    pub filter_caps: u32,
    pub input_format_caps: u32,
    pub auto_stream_caps: u32,
    pub stereo_caps: u32,
    pub rate_conversion_caps_count: u32,
    pub max_input_streams: u32,
    pub max_stream_states: u32,
}

/// Mirrors `D3D11_VIDEO_PROCESSOR_RATE_CONVERSION_CAPS`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3D11VideoProcessorRateConversionCaps {
    pub past_frames: u32,
    pub future_frames: u32,
    pub processor_caps: u32,
    pub i_telecine_caps: u32,
    pub custom_rate_count: u32,
}

/// Opaque handle to a D3D11 texture/resource (`ID3D11Resource*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct D3D11ResourceHandle(pub u64);

/// Opaque handle to `ID3D11VideoProcessorInputView*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ProcessorInputViewHandle(pub u64);

/// Opaque handle to `ID3D11VideoProcessorOutputView*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ProcessorOutputViewHandle(pub u64);

/// Opaque handle to `ID3D11VideoProcessor*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VideoProcessorHandle(pub u64);

/// Opaque handle to `ID3D11VideoProcessorEnumerator*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VideoProcessorEnumeratorHandle(pub u64);

/// Mirrors `D3D11_VIDEO_PROCESSOR_STREAM`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3D11VideoProcessorStream {
    pub enable: bool,
    pub output_index: u32,
    pub input_frame_or_field: u32,
    pub past_frames: u32,
    pub future_frames: u32,
    pub past_surfaces: Vec<ProcessorInputViewHandle>,
    pub input_surface: Option<ProcessorInputViewHandle>,
    pub future_surfaces: Vec<ProcessorInputViewHandle>,
}

/// Mirrors `d3d_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3DFormat {
    pub name: &'static str,
    pub format_texture: DxgiFormat,
    pub alpha_texture: DxgiFormat,
    pub fourcc: VlcFourcc,
}

static RENDER_FORMAT_TABLE: &[D3DFormat] = &[
    D3DFormat {
        name: "NV12",
        format_texture: DxgiFormat::Nv12,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE,
    },
    D3DFormat {
        name: "P010",
        format_texture: DxgiFormat::P010,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_10B,
    },
    D3DFormat {
        name: "B8G8R8A8",
        format_texture: DxgiFormat::B8G8R8A8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_BGRA,
    },
    D3DFormat {
        name: "R8G8B8A8",
        format_texture: DxgiFormat::R8G8B8A8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_RGBA,
    },
    D3DFormat {
        name: "NV12+A",
        format_texture: DxgiFormat::Nv12,
        alpha_texture: DxgiFormat::R8G8B8A8Unorm,
        fourcc: VLC_CODEC_D3D11_OPAQUE_ALPHA,
    },
];

/// Mirrors `D3D11_RenderFormat(opaque, alpha, gpu_based)`.
pub fn d3d11_render_format(
    opaque: DxgiFormat,
    alpha: DxgiFormat,
    gpu_based: bool,
) -> Option<&'static D3DFormat> {
    RENDER_FORMAT_TABLE.iter().find(|fmt| {
        fmt.format_texture == opaque
            && fmt.alpha_texture == alpha
            && is_d3d11_opaque(fmt.fourcc) == gpu_based
    })
}

/// Mirrors `video_format_t` fields used by the D3D11 deinterlacer.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VLC_CODEC_D3D11_OPAQUE,
            i_width: 0,
            i_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            i_sar_num: 1,
            i_sar_den: 1,
            i_frame_rate: 0,
            i_frame_rate_base: 1,
        }
    }
}

/// Mirrors `video_format_IsSimilar` for chroma, dimensions, crop, and SAR.
pub fn video_format_is_similar(f1: &VideoFormat, f2: &VideoFormat) -> bool {
    if f1.i_chroma != f2.i_chroma {
        return false;
    }
    if f1.i_width != f2.i_width
        || f1.i_height != f2.i_height
        || f1.i_visible_width != f2.i_visible_width
        || f1.i_visible_height != f2.i_visible_height
        || f1.i_x_offset != f2.i_x_offset
        || f1.i_y_offset != f2.i_y_offset
    {
        return false;
    }
    if f1.i_sar_num != 0 && f2.i_sar_num != 0 {
        let lhs = u64::from(f1.i_sar_num) * u64::from(f2.i_sar_den);
        let rhs = u64::from(f2.i_sar_num) * u64::from(f1.i_sar_den);
        if lhs != rhs {
            return false;
        }
    }
    true
}

/// Mirrors `picture_sys_d3d11_t`.
#[derive(Debug, Clone, Default)]
pub struct PictureSysD3d11 {
    pub resource: [Option<D3D11ResourceHandle>; 4],
    pub slice_index: u32,
    pub processor_input: Option<ProcessorInputViewHandle>,
    pub processor_output: Option<ProcessorOutputViewHandle>,
}

/// Mirrors `picture_t` with reference-counted D3D11 context and chain support.
#[derive(Debug, Clone)]
pub struct Picture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub i_nb_fields: i32,
    pub b_top_field_first: bool,
    pub b_progressive: bool,
    pub sys: Arc<Mutex<PictureSysD3d11>>,
    pub next: Option<Box<Picture>>,
}

impl Picture {
    pub fn new(format: VideoFormat, sys: PictureSysD3d11) -> Self {
        Self {
            format,
            date: VLC_TICK_INVALID,
            i_nb_fields: 2,
            b_top_field_first: true,
            b_progressive: false,
            sys: Arc::new(Mutex::new(sys)),
            next: None,
        }
    }

    /// Mirrors `picture_Hold`: duplicates the picture handle sharing the underlying D3D11 sys state.
    pub fn hold(&self) -> Self {
        Self {
            format: self.format.clone(),
            date: self.date,
            i_nb_fields: self.i_nb_fields,
            b_top_field_first: self.b_top_field_first,
            b_progressive: self.b_progressive,
            sys: Arc::clone(&self.sys),
            next: None,
        }
    }

    /// Mirrors `picture_CopyProperties`.
    pub fn copy_properties(&mut self, src: &Picture) {
        self.date = src.date;
        self.i_nb_fields = src.i_nb_fields;
        self.b_top_field_first = src.b_top_field_first;
        self.b_progressive = src.b_progressive;
    }

    /// Appends `tail` to the end of this picture chain (`vlc_picture_chain_AppendChain`).
    pub fn append_chain(&mut self, tail: Picture) {
        let mut cur = self;
        while let Some(ref mut nxt) = cur.next {
            cur = nxt;
        }
        cur.next = Some(Box::new(tail));
    }

    /// Counts pictures in the chain (useful for tests and inspection).
    pub fn chain_len(&self) -> usize {
        let mut count = 1usize;
        let mut cur = self;
        while let Some(ref nxt) = cur.next {
            count += 1;
            cur = nxt;
        }
        count
    }
}

/// Safe abstraction over the D3D11 Video Device / Context / Processor COM interface.
pub trait D3D11VideoBackend: Send + Sync {
    /// Creates a `VideoProcessorEnumerator` for `src_fields` and input/output formats.
    fn create_processor_enumerator(
        &self,
        src_fields: D3D11VideoFrameFormat,
        fmt_in: &VideoFormat,
        fmt_out: &VideoFormat,
    ) -> VlcResult<VideoProcessorEnumeratorHandle>;

    /// Releases a `VideoProcessorEnumerator` and any active `VideoProcessor`.
    fn release_processor(
        &self,
        enumerator: Option<VideoProcessorEnumeratorHandle>,
        processor: Option<VideoProcessorHandle>,
    );

    /// Mirrors `ID3D11VideoProcessorEnumerator_CheckVideoProcessorFormat`.
    fn check_video_processor_format(
        &self,
        enumerator: VideoProcessorEnumeratorHandle,
        format: DxgiFormat,
    ) -> VlcResult<u32>;

    /// Mirrors `ID3D11VideoProcessorEnumerator_GetVideoProcessorCaps`.
    fn get_video_processor_caps(
        &self,
        enumerator: VideoProcessorEnumeratorHandle,
    ) -> VlcResult<D3D11VideoProcessorCaps>;

    /// Mirrors `ID3D11VideoProcessorEnumerator_GetVideoProcessorRateConversionCaps`.
    fn get_video_processor_rate_conversion_caps(
        &self,
        enumerator: VideoProcessorEnumeratorHandle,
        type_index: u32,
    ) -> VlcResult<D3D11VideoProcessorRateConversionCaps>;

    /// Mirrors `ID3D11VideoDevice_CreateVideoProcessor`.
    fn create_video_processor(
        &self,
        enumerator: VideoProcessorEnumeratorHandle,
        type_index: u32,
    ) -> VlcResult<VideoProcessorHandle>;

    /// Mirrors `D3D11_Assert_ProcessorInput`.
    fn assert_processor_input(
        &self,
        enumerator: VideoProcessorEnumeratorHandle,
        picsys: &mut PictureSysD3d11,
    ) -> VlcResult<ProcessorInputViewHandle>;

    /// Mirrors `D3D11_AllocPicture` + `ID3D11VideoDevice_CreateVideoProcessorOutputView`.
    fn alloc_d3d11_picture(
        &self,
        fmt_out: &VideoFormat,
        vctx_out: &D3D11VideoContext,
        shared: bool,
        output_format: &D3DFormat,
    ) -> VlcResult<Picture>;

    /// Mirrors `ID3D11VideoDevice_CreateVideoProcessorOutputView`.
    fn create_video_processor_output_view(
        &self,
        resource: D3D11ResourceHandle,
        enumerator: VideoProcessorEnumeratorHandle,
        desc: &D3D11VideoProcessorOutputViewDesc,
    ) -> VlcResult<ProcessorOutputViewHandle>;

    /// Mirrors `ID3D11VideoContext_VideoProcessorSetStreamFrameFormat`.
    fn set_stream_frame_format(
        &self,
        processor: VideoProcessorHandle,
        stream_index: u32,
        frame_format: D3D11VideoFrameFormat,
    );

    /// Mirrors `ID3D11VideoContext_VideoProcessorSetStreamAutoProcessingMode`.
    fn set_stream_auto_processing_mode(
        &self,
        processor: VideoProcessorHandle,
        stream_index: u32,
        enable: bool,
    );

    /// Mirrors `ID3D11VideoContext_VideoProcessorSetStreamSourceRect`.
    fn set_stream_source_rect(
        &self,
        processor: VideoProcessorHandle,
        stream_index: u32,
        enable: bool,
        rect: &Rect,
    );

    /// Mirrors `ID3D11VideoContext_VideoProcessorSetStreamDestRect`.
    fn set_stream_dest_rect(
        &self,
        processor: VideoProcessorHandle,
        stream_index: u32,
        enable: bool,
        rect: &Rect,
    );

    /// Mirrors `ID3D11VideoContext_VideoProcessorBlt`.
    fn video_processor_blt(
        &self,
        processor: VideoProcessorHandle,
        output_view: ProcessorOutputViewHandle,
        output_frame: u32,
        streams: &[D3D11VideoProcessorStream],
    ) -> VlcResult<()>;
}

/// Mirrors `d3d11_device_t`.
#[derive(Clone)]
pub struct D3D11Device {
    pub adapter_desc: DxgiAdapterDesc,
    pub context_mutex: Arc<Mutex<()>>,
    pub backend: Arc<dyn D3D11VideoBackend>,
}

impl D3D11Device {
    pub fn new(adapter_desc: DxgiAdapterDesc, backend: Arc<dyn D3D11VideoBackend>) -> Self {
        Self {
            adapter_desc,
            context_mutex: Arc::new(Mutex::new(())),
            backend,
        }
    }
}

/// Mirrors `d3d11_processor_t`.
#[derive(Debug, Clone, Default)]
pub struct D3D11Processor {
    pub proc_enumerator: Option<VideoProcessorEnumeratorHandle>,
    pub video_processor: Option<VideoProcessorHandle>,
}

/// Mirrors `d3d11_video_context_t` + held decoder device.
#[derive(Clone)]
pub struct D3D11VideoContext {
    pub format: DxgiFormat,
    pub secondary: DxgiFormat,
    pub device: Option<Arc<D3D11Device>>,
}

/// Mirrors `deinterlace_algo` (`modules/video_filter/deinterlace/common.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DeinterlaceAlgo {
    pub b_double_rate: bool,
    pub b_use_frame_history: bool,
    pub b_custom_pts: bool,
    pub b_half_height: bool,
}

/// Mirrors `struct filter_mode_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FilterMode {
    pub psz_mode: &'static str,
    pub i_mode: u32,
    pub settings: DeinterlaceAlgo,
}

/// Supported D3D11 video processor deinterlacing modes (`filter_mode[]` in `d3d11_deinterlace.c`).
pub static FILTER_MODES: [FilterMode; 5] = [
    FilterMode {
        psz_mode: "blend",
        i_mode: D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS_DEINTERLACE_BLEND,
        settings: DeinterlaceAlgo {
            b_double_rate: false,
            b_use_frame_history: false,
            b_custom_pts: false,
            b_half_height: false,
        },
    },
    FilterMode {
        psz_mode: "bob",
        i_mode: D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS_DEINTERLACE_BOB,
        settings: DeinterlaceAlgo {
            b_double_rate: true,
            b_use_frame_history: false,
            b_custom_pts: false,
            b_half_height: false,
        },
    },
    FilterMode {
        psz_mode: "x",
        i_mode: D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS_DEINTERLACE_MOTION_COMPENSATION,
        settings: DeinterlaceAlgo {
            b_double_rate: true,
            b_use_frame_history: true,
            b_custom_pts: false,
            b_half_height: false,
        },
    },
    FilterMode {
        psz_mode: "ivtc",
        i_mode: D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS_INVERSE_TELECINE,
        settings: DeinterlaceAlgo {
            b_double_rate: false,
            b_use_frame_history: true,
            b_custom_pts: true,
            b_half_height: false,
        },
    },
    FilterMode {
        psz_mode: "yadif2x",
        i_mode: D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS_DEINTERLACE_ADAPTIVE,
        settings: DeinterlaceAlgo {
            b_double_rate: true,
            b_use_frame_history: true,
            b_custom_pts: false,
            b_half_height: false,
        },
    },
];

/// Mirrors `GetFilterMode(const char *mode)`.
///
/// `None` or `Some("auto")` maps to `"x"` (motion-compensated double-rate deinterlacing).
pub fn get_filter_mode(mode: Option<&str>) -> Option<&'static FilterMode> {
    let resolved = match mode {
        None | Some("auto") => "x",
        Some(m) => m,
    };
    FILTER_MODES.iter().find(|entry| entry.psz_mode == resolved)
}

/// Mirrors `metadata_history_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MetadataHistory {
    pub pi_date: VlcTick,
    pub pi_nb_fields: i32,
    pub pb_top_field_first: bool,
}

impl Default for MetadataHistory {
    fn default() -> Self {
        Self {
            pi_date: VLC_TICK_INVALID,
            pi_nb_fields: 2,
            pb_top_field_first: true,
        }
    }
}

/// Render callback selection matching the union of `pf_render_ordered` / `pf_render_single_pic`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum RenderStrategy {
    #[default]
    SinglePic,
    Ordered,
}

/// Mirrors `struct deinterlace_ctx`.
#[derive(Debug, Clone)]
pub struct DeinterlaceCtx {
    pub settings: DeinterlaceAlgo,
    pub meta: [MetadataHistory; METADATA_SIZE],
    pub i_frame_offset: i32,
    pub pp_history: [Option<Picture>; HISTORY_SIZE],
    pub render_strategy: RenderStrategy,
}

impl Default for DeinterlaceCtx {
    fn default() -> Self {
        Self {
            settings: DeinterlaceAlgo::default(),
            meta: [MetadataHistory::default(); METADATA_SIZE],
            i_frame_offset: 0,
            pp_history: [None, None, None],
            render_strategy: RenderStrategy::SinglePic,
        }
    }
}

/// Mirrors `InitDeinterlacingContext`.
pub fn init_deinterlacing_context(context: &mut DeinterlaceCtx) {
    context.settings = DeinterlaceAlgo::default();
    context.meta = [MetadataHistory::default(); METADATA_SIZE];
    context.i_frame_offset = 0;
    context.pp_history = [None, None, None];
    context.render_strategy = RenderStrategy::SinglePic;
}

/// Mirrors `FlushDeinterlacing`.
pub fn flush_deinterlacing(context: &mut DeinterlaceCtx) {
    context.meta = [MetadataHistory::default(); METADATA_SIZE];
    context.i_frame_offset = 0;
    for slot in &mut context.pp_history {
        *slot = None;
    }
}

/// Mirrors `GetFieldDuration`.
pub fn get_field_duration(
    context: &DeinterlaceCtx,
    fmt: &VideoFormat,
    pic: &Picture,
) -> VlcTick {
    let iend = METADATA_SIZE - 1;
    let mut first_valid = None;
    for (i, entry) in context.meta.iter().enumerate().take(iend) {
        if entry.pi_date != VLC_TICK_INVALID {
            first_valid = Some(i);
            break;
        }
    }

    if let Some(i) = first_valid {
        let mut fields_total: i64 = 0;
        for entry in context.meta.iter().take(iend).skip(i) {
            fields_total += i64::from(entry.pi_nb_fields);
        }
        if fields_total > 0 {
            return (pic.date - context.meta[i].pi_date) / fields_total;
        }
    }

    if fmt.i_frame_rate != 0 {
        let num = i64::from(fmt.i_frame_rate_base);
        let den = i64::from(fmt.i_frame_rate);
        return (num * CLOCK_FREQ) / den;
    }

    0
}

/// Mirrors `GetDeinterlacingOutput`.
pub fn get_deinterlacing_output(context: &DeinterlaceCtx, src: &VideoFormat) -> VideoFormat {
    let mut dst = src.clone();
    if context.settings.b_half_height {
        dst.i_height /= 2;
        dst.i_visible_height /= 2;
        dst.i_y_offset /= 2;
        dst.i_sar_den *= 2;
    }
    if context.settings.b_double_rate {
        dst.i_frame_rate *= 2;
    }
    dst
}

/// Mirrors `filter_sys_t` from `d3d11_deinterlace.c`.
pub struct FilterSys {
    pub d3d_dev: Arc<D3D11Device>,
    pub d3d_proc: D3D11Processor,
    pub context: DeinterlaceCtx,
    pub output_format: &'static D3DFormat,
}

/// Mirrors `es_format_t` video container on `filter_t`.
#[derive(Debug, Clone, Default)]
pub struct EsFormat {
    pub video: VideoFormat,
}

/// Mirrors `vlc_filter_operations` presence when `D3D11OpenDeinterlace` succeeds.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcFilterOperations {
    pub has_filter_video: bool,
    pub has_flush: bool,
    pub has_close: bool,
}

pub const D3D11_DEINTERLACE_FILTER_OPS: VlcFilterOperations = VlcFilterOperations {
    has_filter_video: true,
    has_flush: true,
    has_close: true,
};

/// Mirrors `filter_t` for the D3D11 deinterlacing filter.
pub struct Filter {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub vctx_in: Option<D3D11VideoContext>,
    pub vctx_out: Option<D3D11VideoContext>,
    pub b_allow_fmt_out_change: bool,
    pub vars: HashMap<String, String>,
    pub ops: Option<VlcFilterOperations>,
    pub p_sys: Option<FilterSys>,
    pub debug_logs: Vec<String>,
}

impl Filter {
    pub fn new(fmt_in: VideoFormat, fmt_out: VideoFormat, vctx_in: Option<D3D11VideoContext>) -> Self {
        Self {
            fmt_in: EsFormat { video: fmt_in },
            fmt_out: EsFormat { video: fmt_out },
            vctx_in,
            vctx_out: None,
            b_allow_fmt_out_change: true,
            vars: HashMap::new(),
            ops: None,
            p_sys: None,
            debug_logs: Vec::new(),
        }
    }

    pub fn var_inherit_string(&self, name: &str) -> Option<&str> {
        self.vars.get(name).map(|s| s.as_str())
    }

    fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.debug_logs.push(msg.into());
    }
}

/// Mirrors `D3D11_CreateProcessor` wrapper used during `D3D11OpenDeinterlace`.
fn d3d11_create_processor(
    d3d_dev: &D3D11Device,
    src_fields: D3D11VideoFrameFormat,
    fmt_in: &VideoFormat,
    fmt_out: &VideoFormat,
) -> VlcResult<D3D11Processor> {
    let enumerator = d3d_dev
        .backend
        .create_processor_enumerator(src_fields, fmt_in, fmt_out)?;
    Ok(D3D11Processor {
        proc_enumerator: Some(enumerator),
        video_processor: None,
    })
}

/// Mirrors `D3D11_ReleaseProcessor`.
fn d3d11_release_processor(d3d_dev: &D3D11Device, proc_state: &mut D3D11Processor) {
    d3d_dev
        .backend
        .release_processor(proc_state.proc_enumerator.take(), proc_state.video_processor.take());
}

/// Mirrors `Flush(filter_t *filter)`.
pub fn flush(filter: &mut Filter) {
    if let Some(ref mut sys) = filter.p_sys {
        flush_deinterlacing(&mut sys.context);
    }
}

/// Mirrors `RenderPic(filter_t *p_filter, picture_t *p_outpic, picture_t *p_pic, int order, int i_field)`.
pub fn render_pic(
    filter: &mut Filter,
    outpic: &mut Picture,
    pic: &Picture,
    order: i32,
    i_field: i32,
) -> VlcResult<()> {
    let _ = order;
    let sys = filter
        .p_sys
        .as_ref()
        .ok_or_else(|| VlcError::Generic("D3D11 deinterlace filter not initialized".into()))?;

    let enumerator = sys
        .d3d_proc
        .proc_enumerator
        .ok_or_else(|| VlcError::Generic("missing D3D11 processor enumerator".into()))?;
    let video_processor = sys
        .d3d_proc
        .video_processor
        .ok_or_else(|| VlcError::Generic("missing D3D11 video processor".into()))?;

    let processor_output = {
        let guard = outpic
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("output picture lock poisoned".into()))?;
        guard
            .processor_output
            .ok_or_else(|| VlcError::Generic("output picture missing processorOutput view".into()))?
    };

    let p_prev = sys.context.pp_history[0].as_ref();
    let p_cur = sys.context.pp_history[1].as_ref();
    let p_next = sys.context.pp_history[2].as_ref();

    let frame_format = if i_field == 0 {
        D3D11VideoFrameFormat::InterlacedTopFieldFirst
    } else {
        D3D11VideoFrameFormat::InterlacedBottomFieldFirst
    };

    let backend = &sys.d3d_dev.backend;
    backend.set_stream_frame_format(video_processor, 0, frame_format);
    backend.set_stream_auto_processing_mode(video_processor, 0, false);

    let mut stream = D3D11VideoProcessorStream {
        enable: true,
        output_index: 0,
        input_frame_or_field: if i_field != 0 { 1 } else { 0 },
        ..D3D11VideoProcessorStream::default()
    };

    if let (Some(cur), Some(next)) = (p_cur, p_next) {
        let next_input = {
            let mut guard = next
                .sys
                .lock()
                .map_err(|_| VlcError::Generic("next picture lock poisoned".into()))?;
            backend.assert_processor_input(enumerator, &mut guard)?
        };
        let cur_input = {
            let mut guard = cur
                .sys
                .lock()
                .map_err(|_| VlcError::Generic("current picture lock poisoned".into()))?;
            backend.assert_processor_input(enumerator, &mut guard)?
        };

        if let Some(prev) = p_prev.filter(|_| sys.d3d_dev.adapter_desc.vendor_id != GPU_MANUFACTURER_INTEL)
        {
            let prev_input = {
                let mut guard = prev
                    .sys
                    .lock()
                    .map_err(|_| VlcError::Generic("previous picture lock poisoned".into()))?;
                backend.assert_processor_input(enumerator, &mut guard)?
            };

            stream.input_surface = Some(cur_input);
            stream.future_surfaces = vec![next_input];
            stream.past_surfaces = vec![prev_input];
            stream.past_frames = 1;
            stream.future_frames = 1;
        } else {
            /* p_next is the current, p_cur is the previous frame */
            stream.input_surface = Some(next_input);
            stream.past_surfaces = vec![cur_input];
            stream.past_frames = 1;
        }
    } else {
        let src_input = {
            let mut guard = pic
                .sys
                .lock()
                .map_err(|_| VlcError::Generic("source picture lock poisoned".into()))?;
            backend.assert_processor_input(enumerator, &mut guard)?
        };

        /* first single frame */
        stream.input_surface = Some(src_input);
    }

    let left = pic.format.i_x_offset as i32;
    let top = pic.format.i_y_offset as i32;
    let src_rect = Rect {
        left,
        top,
        right: left + pic.format.i_visible_width as i32,
        bottom: top + pic.format.i_visible_height as i32,
    };

    backend.set_stream_source_rect(video_processor, 0, true, &src_rect);
    backend.set_stream_dest_rect(video_processor, 0, true, &src_rect);

    backend.video_processor_blt(video_processor, processor_output, 0, &[stream])
}

/// Mirrors `RenderSinglePic(filter_t *p_filter, picture_t *p_outpic, picture_t *p_pic)`.
pub fn render_single_pic(
    filter: &mut Filter,
    outpic: &mut Picture,
    pic: &Picture,
) -> VlcResult<()> {
    render_pic(filter, outpic, pic, 0, 0)
}

/// Mirrors `AllocPicture(filter_t *p_filter)`.
pub fn alloc_picture(filter: &mut Filter) -> Option<Picture> {
    let (backend, fmt_out, vctx_out, output_format, proc_enumerator) = {
        let sys = filter.p_sys.as_ref()?;
        let vctx_out = filter.vctx_out.as_ref()?;
        let proc_enumerator = sys.d3d_proc.proc_enumerator?;
        (
            Arc::clone(&sys.d3d_dev.backend),
            filter.fmt_out.video.clone(),
            vctx_out.clone(),
            sys.output_format,
            proc_enumerator,
        )
    };

    let pic = match backend.alloc_d3d11_picture(&fmt_out, &vctx_out, false, output_format) {
        Ok(p) => p,
        Err(_) => return None,
    };

    let resource = {
        let guard = pic.sys.lock().ok()?;
        guard.resource[0]?
    };

    let out_desc = D3D11VideoProcessorOutputViewDesc {
        view_dimension: D3D11VpovDimension::Texture2D,
    };

    match backend.create_video_processor_output_view(resource, proc_enumerator, &out_desc) {
        Ok(view) => {
            {
                let mut guard = pic.sys.lock().ok()?;
                guard.processor_output = Some(view);
            }
            Some(pic)
        }
        Err(err) => {
            filter.msg_dbg(format!("Failed to create processor output. ({err})"));
            None
        }
    }
}

/// Mirrors `DoDeinterlacing` from `modules/video_filter/deinterlace/common.c` driven by
/// `d3d11_deinterlace.c`'s `AllocPicture`, `RenderPic`, and `RenderSinglePic`.
fn do_deinterlacing(filter: &mut Filter, pic: Picture) -> Option<Picture> {
    let mut dst_chain: [Option<Picture>; DEINTERLACE_DST_SIZE] = [None, None, None];

    let mut first = alloc_picture(filter)?;
    first.copy_properties(&pic);
    dst_chain[0] = Some(first);

    let (
        settings,
        i_frame_offset,
        i_meta_idx,
        b_top_field_first,
        i_nb_fields,
        render_strategy,
    ) = {
        let sys = filter.p_sys.as_mut()?;
        let ctx = &mut sys.context;

        if ctx.settings.b_use_frame_history {
            let dup = pic.hold();
            for i in 1..HISTORY_SIZE {
                ctx.pp_history[i - 1] = ctx.pp_history[i].take();
            }
            ctx.pp_history[HISTORY_SIZE - 1] = Some(dup);
        }

        for i in 1..METADATA_SIZE {
            ctx.meta[i - 1] = ctx.meta[i];
        }
        ctx.meta[METADATA_SIZE - 1] = MetadataHistory {
            pi_date: pic.date,
            pi_nb_fields: pic.i_nb_fields,
            pb_top_field_first: pic.b_top_field_first,
        };

        let frame_offset = ctx.i_frame_offset;
        let meta_idx = if frame_offset != CUSTOM_PTS {
            ((METADATA_SIZE as i32 - 1) - frame_offset).clamp(0, METADATA_SIZE as i32 - 1) as usize
        } else {
            METADATA_SIZE - 1
        };

        let (tff, nb_fields) = if frame_offset != CUSTOM_PTS {
            (
                ctx.meta[meta_idx].pb_top_field_first,
                ctx.meta[meta_idx].pi_nb_fields,
            )
        } else {
            (pic.b_top_field_first, pic.i_nb_fields)
        };

        (
            ctx.settings,
            frame_offset,
            meta_idx,
            tff,
            nb_fields,
            ctx.render_strategy,
        )
    };

    let mut i_double_rate_alloc_end: usize = 0;
    if settings.b_double_rate {
        i_double_rate_alloc_end = (i_nb_fields.max(0) as usize).min(DEINTERLACE_DST_SIZE);
        for (i, slot) in dst_chain
            .iter_mut()
            .enumerate()
            .take(i_double_rate_alloc_end)
            .skip(1)
        {
            if let Some(mut extra) = alloc_picture(filter) {
                extra.copy_properties(&pic);
                *slot = Some(extra);
            } else {
                filter.msg_dbg(format!(
                    "Framerate doubler: could not allocate output frame {}",
                    i + 1
                ));
                i_double_rate_alloc_end = i;
                break;
            }
        }
    }

    match render_strategy {
        RenderStrategy::SinglePic => {
            let mut out0 = dst_chain[0].take()?;
            if render_single_pic(filter, &mut out0, &pic).is_err() {
                return None;
            }
            dst_chain[0] = Some(out0);
        }
        RenderStrategy::Ordered => {
            let first_field = if b_top_field_first { 0 } else { 1 };
            let second_field = if b_top_field_first { 1 } else { 0 };

            let mut out0 = dst_chain[0].take()?;
            if render_pic(filter, &mut out0, &pic, 0, first_field).is_err() {
                return None;
            }
            dst_chain[0] = Some(out0);

            if let Some(mut out1) = dst_chain[1].take() {
                let _ = render_pic(filter, &mut out1, &pic, 1, second_field);
                dst_chain[1] = Some(out1);
            }
            if let Some(mut out2) = dst_chain[2].take() {
                let _ = render_pic(filter, &mut out2, &pic, 2, first_field);
                dst_chain[2] = Some(out2);
            }
        }
    }

    if let Some(sys) = filter.p_sys.as_mut() {
        let ctx = &mut sys.context;
        if ctx.settings.b_custom_pts {
            if (ctx.pp_history[0].is_some() && ctx.pp_history[1].is_some())
                || (ctx.pp_history[0].is_some() ^ ctx.pp_history[1].is_some())
            {
                ctx.i_frame_offset = CUSTOM_PTS;
            }
        }

        if i_frame_offset != CUSTOM_PTS {
            let i_base_pts = ctx.meta[i_meta_idx].pi_date;
            if let Some(ref mut p0) = dst_chain[0] {
                p0.date = i_base_pts;
            }
            if ctx.settings.b_double_rate {
                let i_field_dur = get_field_duration(ctx, &filter.fmt_out.video, &pic);
                for (i, slot) in dst_chain
                    .iter_mut()
                    .enumerate()
                    .take(i_double_rate_alloc_end)
                    .skip(1)
                {
                    if let Some(p) = slot {
                        p.date = if i_base_pts != VLC_TICK_INVALID {
                            i_base_pts + (i as VlcTick) * i_field_dur
                        } else {
                            VLC_TICK_INVALID
                        };
                    }
                }
            }
        }
    }

    for p in dst_chain.iter_mut().flatten() {
        p.b_progressive = true;
        p.i_nb_fields = 2;
    }

    let mut head = dst_chain[0].take()?;
    for tail in dst_chain.into_iter().skip(1).flatten() {
        head.append_chain(tail);
    }
    Some(head)
}

/// Mirrors `Deinterlace(filter_t *p_filter, picture_t *p_pic)`.
pub fn deinterlace(filter: &mut Filter, pic: Picture) -> Option<Picture> {
    let ctx_mutex = Arc::clone(&filter.p_sys.as_ref()?.d3d_dev.context_mutex);
    let _guard = ctx_mutex.lock().ok()?;
    do_deinterlacing(filter, pic)
}

/// Mirrors `D3D11CloseDeinterlace(filter_t *filter)`.
pub fn d3d11_close_deinterlace(filter: &mut Filter) {
    flush(filter);
    if let Some(mut sys) = filter.p_sys.take() {
        d3d11_release_processor(&sys.d3d_dev, &mut sys.d3d_proc);
    }
    filter.vctx_out = None;
    filter.ops = None;
}

/// Mirrors `D3D11OpenDeinterlace(filter_t *filter)`.
pub fn d3d11_open_deinterlace(filter: &mut Filter) -> VlcResult<()> {
    if !is_d3d11_opaque(filter.fmt_in.video.i_chroma) {
        return Err(VlcError::Generic("input chroma is not D3D11 opaque".into()));
    }

    let vctx_in = filter
        .vctx_in
        .clone()
        .ok_or_else(|| VlcError::Generic("missing D3D11 input video context".into()))?;

    if !video_format_is_similar(&filter.fmt_in.video, &filter.fmt_out.video) {
        return Err(VlcError::Generic(
            "input and output video formats are not similar".into(),
        ));
    }

    let d3d_dev = vctx_in
        .device
        .clone()
        .ok_or_else(|| VlcError::Generic("missing D3D11 decoder device".into()))?;

    let output_format = d3d11_render_format(vctx_in.format, vctx_in.secondary, true)
        .ok_or_else(|| VlcError::Generic("unsupported D3D11 render format".into()))?;

    let (d3d_proc, context, out_fmt) = {
        let _device_lock = d3d_dev
            .context_mutex
            .lock()
            .map_err(|_| VlcError::Generic("D3D11 device mutex poisoned".into()))?;

        let mut d3d_proc = d3d11_create_processor(
            &d3d_dev,
            D3D11VideoFrameFormat::InterlacedTopFieldFirst,
            &filter.fmt_out.video,
            &filter.fmt_out.video,
        )?;

        let result: VlcResult<(DeinterlaceCtx, VideoFormat)> = (|| {
            let enumerator = d3d_proc
                .proc_enumerator
                .ok_or_else(|| VlcError::Generic("missing processor enumerator".into()))?;

            let flags = match d3d_dev
                .backend
                .check_video_processor_format(enumerator, vctx_in.format)
            {
                Ok(f) => f,
                Err(e) => {
                    filter.msg_dbg(format!(
                        "can't read processor support for {}",
                        dxgi_format_to_str(vctx_in.format)
                    ));
                    return Err(e);
                }
            };

            if (flags & D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT) == 0
                || (flags & D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT) == 0
            {
                filter.msg_dbg(format!(
                    "deinterlacing {} is not supported",
                    dxgi_format_to_str(vctx_in.format)
                ));
                return Err(VlcError::Unsupported(format!(
                    "deinterlacing {} is not supported",
                    dxgi_format_to_str(vctx_in.format)
                )));
            }

            let processor_caps = d3d_dev.backend.get_video_processor_caps(enumerator)?;

            let psz_mode = filter.var_inherit_string("deinterlace-mode").map(str::to_string);
            let mut p_mode = get_filter_mode(psz_mode.as_deref());
            if p_mode.is_none() {
                if let Some(ref m) = psz_mode {
                    filter.msg_dbg(format!("unknown mode {m}, trying blend"));
                }
                p_mode = get_filter_mode(Some("blend"));
            }
            let mut p_mode = p_mode.expect("blend mode is always defined in FILTER_MODES");
            if psz_mode.as_deref() != Some(p_mode.psz_mode) {
                filter.msg_dbg(format!("using {} deinterlacing mode", p_mode.psz_mode));
            }

            let mut selected_rate_caps = D3D11VideoProcessorRateConversionCaps::default();
            for type_idx in 0..processor_caps.rate_conversion_caps_count {
                let rate_caps = d3d_dev
                    .backend
                    .get_video_processor_rate_conversion_caps(enumerator, type_idx)?;
                if (rate_caps.processor_caps & p_mode.i_mode) == 0 {
                    continue;
                }
                if let Ok(vp) = d3d_dev.backend.create_video_processor(enumerator, type_idx) {
                    d3d_proc.video_processor = Some(vp);
                    selected_rate_caps = rate_caps;
                    break;
                }
                d3d_proc.video_processor = None;
            }

            if d3d_proc.video_processor.is_none()
                && p_mode.i_mode != D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS_DEINTERLACE_BOB
            {
                filter.msg_dbg(format!(
                    "mode {} not available, trying bob",
                    p_mode.psz_mode
                ));
                p_mode = get_filter_mode(Some("bob")).expect("bob mode is always defined");
                for type_idx in 0..processor_caps.rate_conversion_caps_count {
                    let rate_caps = d3d_dev
                        .backend
                        .get_video_processor_rate_conversion_caps(enumerator, type_idx)?;
                    if (rate_caps.processor_caps
                        & D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS_DEINTERLACE_BOB)
                        == 0
                    {
                        continue;
                    }
                    if let Ok(vp) = d3d_dev.backend.create_video_processor(enumerator, type_idx) {
                        d3d_proc.video_processor = Some(vp);
                        selected_rate_caps = rate_caps;
                        break;
                    }
                    d3d_proc.video_processor = None;
                }
            }

            if d3d_proc.video_processor.is_none() {
                filter.msg_dbg("couldn't find a deinterlacing filter");
                return Err(VlcError::Unsupported(
                    "couldn't find a deinterlacing filter".into(),
                ));
            }

            let mut context = DeinterlaceCtx::default();
            init_deinterlacing_context(&mut context);
            context.settings = p_mode.settings;
            context.settings.b_use_frame_history =
                selected_rate_caps.past_frames != 0 || selected_rate_caps.future_frames != 0;
            if context.settings.b_use_frame_history != p_mode.settings.b_use_frame_history {
                filter.msg_dbg("deinterlacing not using frame history as requested");
            }
            context.render_strategy = if context.settings.b_double_rate {
                RenderStrategy::Ordered
            } else {
                RenderStrategy::SinglePic
            };

            let out_fmt = get_deinterlacing_output(&context, &filter.fmt_in.video);
            if !filter.b_allow_fmt_out_change && out_fmt.i_height != filter.fmt_in.video.i_height {
                return Err(VlcError::Generic(
                    "output format height change not allowed".into(),
                ));
            }

            Ok((context, out_fmt))
        })();

        match result {
            Ok((context, out_fmt)) => (d3d_proc, context, out_fmt),
            Err(err) => {
                d3d11_release_processor(&d3d_dev, &mut d3d_proc);
                return Err(err);
            }
        }
    };

    filter.fmt_out.video = out_fmt;
    filter.vctx_out = Some(vctx_in);
    filter.ops = Some(D3D11_DEINTERLACE_FILTER_OPS);
    filter.p_sys = Some(FilterSys {
        d3d_dev,
        d3d_proc,
        context,
        output_format,
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockState {
        next_handle: u64,
        format_support: u32,
        rate_caps: Vec<D3D11VideoProcessorRateConversionCaps>,
        fail_create_for_caps: u32,
        blt_calls: Vec<(ProcessorOutputViewHandle, D3D11VideoProcessorStream)>,
        frame_formats: Vec<D3D11VideoFrameFormat>,
        released_count: usize,
    }

    struct MockD3D11Backend {
        state: Mutex<MockState>,
    }

    impl MockD3D11Backend {
        fn new(format_support: u32, rate_caps: Vec<D3D11VideoProcessorRateConversionCaps>) -> Arc<Self> {
            Arc::new(Self {
                state: Mutex::new(MockState {
                    next_handle: 1,
                    format_support,
                    rate_caps,
                    fail_create_for_caps: 0,
                    blt_calls: Vec::new(),
                    frame_formats: Vec::new(),
                    released_count: 0,
                }),
            })
        }

        fn alloc_id(st: &mut MockState) -> u64 {
            let id = st.next_handle;
            st.next_handle += 1;
            id
        }
    }

    impl D3D11VideoBackend for MockD3D11Backend {
        fn create_processor_enumerator(
            &self,
            _src_fields: D3D11VideoFrameFormat,
            _fmt_in: &VideoFormat,
            _fmt_out: &VideoFormat,
        ) -> VlcResult<VideoProcessorEnumeratorHandle> {
            let mut st = self.state.lock().unwrap();
            Ok(VideoProcessorEnumeratorHandle(Self::alloc_id(&mut st)))
        }

        fn release_processor(
            &self,
            _enumerator: Option<VideoProcessorEnumeratorHandle>,
            _processor: Option<VideoProcessorHandle>,
        ) {
            let mut st = self.state.lock().unwrap();
            st.released_count += 1;
        }

        fn check_video_processor_format(
            &self,
            _enumerator: VideoProcessorEnumeratorHandle,
            _format: DxgiFormat,
        ) -> VlcResult<u32> {
            Ok(self.state.lock().unwrap().format_support)
        }

        fn get_video_processor_caps(
            &self,
            _enumerator: VideoProcessorEnumeratorHandle,
        ) -> VlcResult<D3D11VideoProcessorCaps> {
            let st = self.state.lock().unwrap();
            Ok(D3D11VideoProcessorCaps {
                rate_conversion_caps_count: st.rate_caps.len() as u32,
                ..D3D11VideoProcessorCaps::default()
            })
        }

        fn get_video_processor_rate_conversion_caps(
            &self,
            _enumerator: VideoProcessorEnumeratorHandle,
            type_index: u32,
        ) -> VlcResult<D3D11VideoProcessorRateConversionCaps> {
            let st = self.state.lock().unwrap();
            st.rate_caps
                .get(type_index as usize)
                .copied()
                .ok_or_else(|| VlcError::InvalidArg("rate cap index out of bounds".into()))
        }

        fn create_video_processor(
            &self,
            _enumerator: VideoProcessorEnumeratorHandle,
            type_index: u32,
        ) -> VlcResult<VideoProcessorHandle> {
            let mut st = self.state.lock().unwrap();
            let caps = st.rate_caps[type_index as usize].processor_caps;
            if (caps & st.fail_create_for_caps) != 0 {
                return Err(VlcError::Unsupported("simulated processor failure".into()));
            }
            Ok(VideoProcessorHandle(Self::alloc_id(&mut st)))
        }

        fn assert_processor_input(
            &self,
            _enumerator: VideoProcessorEnumeratorHandle,
            picsys: &mut PictureSysD3d11,
        ) -> VlcResult<ProcessorInputViewHandle> {
            if let Some(existing) = picsys.processor_input {
                return Ok(existing);
            }
            let mut st = self.state.lock().unwrap();
            let view = ProcessorInputViewHandle(Self::alloc_id(&mut st));
            picsys.processor_input = Some(view);
            Ok(view)
        }

        fn alloc_d3d11_picture(
            &self,
            fmt_out: &VideoFormat,
            _vctx_out: &D3D11VideoContext,
            _shared: bool,
            _output_format: &D3DFormat,
        ) -> VlcResult<Picture> {
            let mut st = self.state.lock().unwrap();
            let res = D3D11ResourceHandle(Self::alloc_id(&mut st));
            let mut sys = PictureSysD3d11::default();
            sys.resource[0] = Some(res);
            Ok(Picture::new(fmt_out.clone(), sys))
        }

        fn create_video_processor_output_view(
            &self,
            _resource: D3D11ResourceHandle,
            _enumerator: VideoProcessorEnumeratorHandle,
            _desc: &D3D11VideoProcessorOutputViewDesc,
        ) -> VlcResult<ProcessorOutputViewHandle> {
            let mut st = self.state.lock().unwrap();
            Ok(ProcessorOutputViewHandle(Self::alloc_id(&mut st)))
        }

        fn set_stream_frame_format(
            &self,
            _processor: VideoProcessorHandle,
            _stream_index: u32,
            frame_format: D3D11VideoFrameFormat,
        ) {
            self.state.lock().unwrap().frame_formats.push(frame_format);
        }

        fn set_stream_auto_processing_mode(
            &self,
            _processor: VideoProcessorHandle,
            _stream_index: u32,
            _enable: bool,
        ) {
        }

        fn set_stream_source_rect(
            &self,
            _processor: VideoProcessorHandle,
            _stream_index: u32,
            _enable: bool,
            _rect: &Rect,
        ) {
        }

        fn set_stream_dest_rect(
            &self,
            _processor: VideoProcessorHandle,
            _stream_index: u32,
            _enable: bool,
            _rect: &Rect,
        ) {
        }

        fn video_processor_blt(
            &self,
            _processor: VideoProcessorHandle,
            output_view: ProcessorOutputViewHandle,
            _output_frame: u32,
            streams: &[D3D11VideoProcessorStream],
        ) -> VlcResult<()> {
            let mut st = self.state.lock().unwrap();
            if let Some(s) = streams.first() {
                st.blt_calls.push((output_view, s.clone()));
            }
            Ok(())
        }
    }

    fn make_video_format() -> VideoFormat {
        VideoFormat {
            i_chroma: VLC_CODEC_D3D11_OPAQUE,
            i_width: 1920,
            i_height: 1080,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 1920,
            i_visible_height: 1080,
            i_sar_num: 1,
            i_sar_den: 1,
            i_frame_rate: 30_000,
            i_frame_rate_base: 1001,
        }
    }

    #[test]
    fn filter_mode_lookup_and_auto_alias() {
        let auto = get_filter_mode(Some("auto")).expect("auto should resolve");
        let default = get_filter_mode(None).expect("None should resolve");
        let x = get_filter_mode(Some("x")).expect("x should resolve");
        assert_eq!(auto, x);
        assert_eq!(default, x);
        assert!(x.settings.b_double_rate);
        assert!(x.settings.b_use_frame_history);

        let ivtc = get_filter_mode(Some("ivtc")).expect("ivtc should resolve");
        assert!(!ivtc.settings.b_double_rate);
        assert!(ivtc.settings.b_custom_pts);
        assert!(get_filter_mode(Some("nonexistent")).is_none());
    }

    #[test]
    fn open_falls_back_to_bob_and_doubles_frame_rate() {
        let backend = MockD3D11Backend::new(
            D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT | D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT,
            vec![D3D11VideoProcessorRateConversionCaps {
                past_frames: 0,
                future_frames: 0,
                processor_caps: D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS_DEINTERLACE_BOB,
                ..Default::default()
            }],
        );
        let dev = Arc::new(D3D11Device::new(DxgiAdapterDesc::default(), backend.clone()));
        let fmt = make_video_format();
        let vctx = D3D11VideoContext {
            format: DxgiFormat::Nv12,
            secondary: DxgiFormat::Unknown,
            device: Some(dev),
        };
        let mut filter = Filter::new(fmt.clone(), fmt, Some(vctx));
        filter
            .vars
            .insert("deinterlace-mode".into(), "yadif2x".into());

        d3d11_open_deinterlace(&mut filter).expect("should fall back to bob");
        assert_eq!(filter.fmt_out.video.i_frame_rate, 60_000);
        assert_eq!(filter.ops, Some(D3D11_DEINTERLACE_FILTER_OPS));
        assert_eq!(
            filter.p_sys.as_ref().unwrap().context.render_strategy,
            RenderStrategy::Ordered
        );

        d3d11_close_deinterlace(&mut filter);
        assert!(filter.p_sys.is_none());
        assert_eq!(backend.state.lock().unwrap().released_count, 1);
    }

    #[test]
    fn open_rejects_non_opaque_or_unsupported_format() {
        let backend = MockD3D11Backend::new(D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT, vec![]);
        let dev = Arc::new(D3D11Device::new(DxgiAdapterDesc::default(), backend.clone()));
        let mut bad_fmt = make_video_format();
        bad_fmt.i_chroma = VlcFourcc::from_bytes(*b"I420");
        let vctx = D3D11VideoContext {
            format: DxgiFormat::Nv12,
            secondary: DxgiFormat::Unknown,
            device: Some(dev),
        };

        let mut f_bad_chroma = Filter::new(bad_fmt.clone(), bad_fmt, Some(vctx.clone()));
        assert!(d3d11_open_deinterlace(&mut f_bad_chroma).is_err());

        let ok_fmt = make_video_format();
        let mut f_missing_out_support = Filter::new(ok_fmt.clone(), ok_fmt, Some(vctx));
        assert!(d3d11_open_deinterlace(&mut f_missing_out_support).is_err());
        assert_eq!(backend.state.lock().unwrap().released_count, 1);
    }

    #[test]
    fn deinterlace_history_and_intel_workaround() {
        for (vendor_id, expected_past_on_3rd, expected_future_on_3rd) in [
            (0x10DE_u32, 1_u32, 1_u32),             // Non-Intel uses past + cur + future
            (GPU_MANUFACTURER_INTEL, 1_u32, 0_u32), // Intel skips 3rd-frame future surface
        ] {
            let backend = MockD3D11Backend::new(
                D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT
                    | D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT,
                vec![D3D11VideoProcessorRateConversionCaps {
                    past_frames: 1,
                    future_frames: 1,
                    processor_caps: D3D11_VIDEO_PROCESSOR_PROCESSOR_CAPS_DEINTERLACE_MOTION_COMPENSATION,
                    ..Default::default()
                }],
            );
            let adapter = DxgiAdapterDesc {
                vendor_id,
                ..Default::default()
            };
            let dev = Arc::new(D3D11Device::new(adapter, backend.clone()));
            let fmt = make_video_format();
            let vctx = D3D11VideoContext {
                format: DxgiFormat::Nv12,
                secondary: DxgiFormat::Unknown,
                device: Some(dev),
            };
            let mut filter = Filter::new(fmt.clone(), fmt.clone(), Some(vctx));
            filter.vars.insert("deinterlace-mode".into(), "x".into());
            d3d11_open_deinterlace(&mut filter).expect("open x mode");

            for frame_idx in 0..3 {
                let mut pic = Picture::new(fmt.clone(), PictureSysD3d11::default());
                pic.date = VLC_TICK_0 + frame_idx * vlc_tick_from_ms(33);
                pic.i_nb_fields = 2;
                pic.b_top_field_first = true;
                let out = deinterlace(&mut filter, pic).expect("deinterlace output");
                assert_eq!(out.chain_len(), 2);
                assert!(out.b_progressive);
            }

            let st = backend.state.lock().unwrap();
            // 3 input frames * 2 output fields each = 6 blts.
            assert_eq!(st.blt_calls.len(), 6);
            let third_frame_first_blt = &st.blt_calls[4].1;
            assert_eq!(third_frame_first_blt.past_frames, expected_past_on_3rd);
            assert_eq!(third_frame_first_blt.future_frames, expected_future_on_3rd);
            assert_eq!(st.frame_formats[0], D3D11VideoFrameFormat::InterlacedTopFieldFirst);
            assert_eq!(st.frame_formats[1], D3D11VideoFrameFormat::InterlacedBottomFieldFirst);
        }
    }
}
