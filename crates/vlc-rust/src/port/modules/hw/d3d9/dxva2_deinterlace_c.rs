//! Pure-Rust port of `videolan/vlc` `modules/hw/d3d9/dxva2_deinterlace.c`.
//!
//! Original C module:
//! - Path: `modules/hw/d3d9/dxva2_deinterlace.c`
//! - Copyright (C) 2017 Videolabs SAS
//! - Authors: Steve Lhomme <robux4@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements the DXVA2 hardware deinterlacing filter for D3D9 opaque
//! video surfaces, including mode selection, DXVA2 extended color format mapping,
//! ProcAmp range initialization, field/sample timing, temporal history management,
//! and single-rate / double-rate picture rendering.

use std::sync::Arc;

use crate::prelude::*;

/// FourCC for 8-bit 4:2:0 DXVA2 opaque D3D9 surface (`VLC_CODEC_D3D9_OPAQUE`).
pub const VLC_CODEC_D3D9_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DXA9");
/// FourCC for 10-bit 4:2:0 DXVA2 opaque D3D9 surface (`VLC_CODEC_D3D9_OPAQUE_10B`).
pub const VLC_CODEC_D3D9_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DXA0");

/// Metadata history ring capacity (`METADATA_SIZE`).
pub const METADATA_SIZE: usize = 3;
/// Temporal input frame history buffer size (`HISTORY_SIZE`).
pub const HISTORY_SIZE: usize = 3;
/// Maximum output frames emitted per input frame (`DEINTERLACE_DST_SIZE`).
pub const DEINTERLACE_DST_SIZE: usize = 3;
/// Sentinel frame offset indicating custom PTS handling (`CUSTOM_PTS`).
pub const CUSTOM_PTS: isize = -1;

/// Microsoft 100-nanosecond time unit (`msftime_t`).
pub type MsfTime = i64;

/// Converts a `VlcTick` (microseconds at `CLOCK_FREQ = 1_000_000`) to `MsfTime` (100ns units).
/// Mirrors `MSFTIME_FROM_VLC_TICK`.
pub const fn msftime_from_vlc_tick(vtk: VlcTick) -> MsfTime {
    vtk.saturating_mul(10_000_000 / CLOCK_FREQ)
}

/// Converts sample count and sample rate to `VlcTick`, mirroring `vlc_tick_from_samples`.
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    CLOCK_FREQ.saturating_mul(samples) / (samp_rate as i64)
}

/// DXVA2 deinterlace technology bitflags (`DXVA2_DeinterlaceTech_*`).
pub mod dxva2_deinterlace_tech {
    pub const UNKNOWN: u32 = 0x0000;
    pub const BOB_LINE_REPLICATE: u32 = 0x0001;
    pub const BOB_VERTICAL_STRETCH: u32 = 0x0002;
    pub const BOB_VERTICAL_STRETCH_4_TAP: u32 = 0x0004;
    pub const MEDIAN_FILTERING: u32 = 0x0008;
    pub const EDGE_FILTERING: u32 = 0x0010;
    pub const FIELD_ADAPTIVE: u32 = 0x0020;
    pub const PIXEL_ADAPTIVE: u32 = 0x0040;
    pub const MOTION_VECTOR_STEERED: u32 = 0x0080;
    pub const INVERSE_TELECINE: u32 = 0x0100;
}

/// DXVA2 sample data bitflags (`DXVA2_SampleData_*`).
pub mod dxva2_sample_data {
    pub const RFF: u32 = 1;
    pub const TFF: u32 = 2;
    pub const RFF_TFF_PRESENT: u32 = 4;
}

/// DXVA2 ProcAmp property flags (`DXVA2_ProcAmp_*`).
pub mod dxva2_proc_amp {
    pub const BRIGHTNESS: u32 = 1;
    pub const CONTRAST: u32 = 2;
    pub const HUE: u32 = 4;
    pub const SATURATION: u32 = 8;
}

/// DXVA2 surface pool (`D3DPOOL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3dPool {
    #[default]
    Default = 0,
    Managed = 1,
    SystemMem = 2,
    Scratch = 3,
}

/// DXVA2 video processor surface usage (`DXVA2_VideoProcessorRenderTarget`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Dxva2SurfaceType {
    DecoderRenderTarget = 0,
    #[default]
    VideoProcessorRenderTarget = 1,
}

/// D3D9 texture filter mode (`D3DTEXTUREFILTERTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3dTextureFilterType {
    #[default]
    None = 0,
    Point = 1,
    Linear = 2,
}

/// D3D9 pixel format identifier (`D3DFORMAT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct D3dFormat(pub u32);

impl D3dFormat {
    pub const UNKNOWN: Self = Self(0);
    pub const X8R8G8B8: Self = Self(22);
    pub const A8R8G8B8: Self = Self(21);
    pub const NV12: Self = Self(u32::from_le_bytes(*b"NV12"));
    pub const P010: Self = Self(u32::from_le_bytes(*b"P010"));
    pub const YUY2: Self = Self(u32::from_le_bytes(*b"YUY2"));
}

/// D3D9 surface descriptor (`D3DSURFACE_DESC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3dSurfaceDesc {
    pub format: D3dFormat,
    pub pool: D3dPool,
    pub width: u32,
    pub height: u32,
}

/// Win32 `RECT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Win32 `SIZE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Size {
    pub cx: i32,
    pub cy: i32,
}

/// Win32 / COM `GUID`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// VLC video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// VLC video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// VLC video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

impl VideoColorPrimaries {
    /// Alias matching `COLOR_PRIMARIES_SMTPE_170`.
    pub const SMPTE_170: Self = Self::Bt601_525;
    /// Alias matching `COLOR_PRIMARIES_BT470_BG`.
    pub const BT470_BG: Self = Self::Bt601_625;
}

/// VLC video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    SRgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

/// VLC video format (`video_format_t`) fields relevant to DXVA2 deinterlacing.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 0,
            frame_rate_base: 0,
            primaries: VideoColorPrimaries::Undef,
            transfer: VideoTransferFunc::Undef,
            space: VideoColorSpace::Undef,
            color_range: VideoColorRange::Undef,
        }
    }
}

impl VideoFormat {
    /// Checks similarity matching VLC's `video_format_IsSimilar` for filter negotiation.
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.chroma != other.chroma {
            return false;
        }
        if self.width != other.width
            || self.height != other.height
            || self.visible_width != other.visible_width
            || self.visible_height != other.visible_height
            || self.x_offset != other.x_offset
            || self.y_offset != other.y_offset
        {
            return false;
        }
        if (self.sar_num as u64) * (other.sar_den as u64)
            != (other.sar_num as u64) * (self.sar_den as u64)
        {
            return false;
        }
        true
    }
}

/// DXVA2 sample format (`DXVA2_SampleFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Dxva2SampleFormat {
    #[default]
    Unknown = 0,
    ProgressiveFrame = 2,
    FieldInterleavedEvenFirst = 3,
    FieldInterleavedOddFirst = 4,
}

/// DXVA2 nominal range (`DXVA2_NominalRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Dxva2NominalRange {
    #[default]
    Unknown = 0,
    Range0_255 = 1,
    Range16_235 = 2,
}

/// DXVA2 video transfer matrix (`DXVA2_VideoTransferMatrix`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Dxva2VideoTransferMatrix {
    #[default]
    Unknown = 0,
    Bt709 = 1,
    Bt601 = 2,
}

/// DXVA2 video lighting (`DXVA2_VideoLighting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Dxva2VideoLighting {
    #[default]
    Unknown = 0,
    Bright = 1,
    Office = 2,
    Dim = 3,
    Dark = 4,
}

/// DXVA2 video primaries (`DXVA2_VideoPrimaries`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Dxva2VideoPrimaries {
    #[default]
    Unknown = 0,
    Bt709 = 2,
    Bt470_2SysM = 3,
    Bt470_2SysBg = 4,
    Smpte170M = 5,
}

/// DXVA2 video transfer function (`DXVA2_VideoTransferFunction`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Dxva2VideoTransferFunction {
    #[default]
    Unknown = 0,
    Func10 = 1,
    Func18 = 2,
    Func20 = 3,
    Func22 = 4,
    Func709 = 5,
    Func240M = 6,
    FuncSRgb = 7,
    Func28 = 8,
}

/// DXVA2 extended format (`DXVA2_ExtendedFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2ExtendedFormat {
    pub sample_format: Dxva2SampleFormat,
    pub video_chroma_subsampling: u32,
    pub nominal_range: Dxva2NominalRange,
    pub video_transfer_matrix: Dxva2VideoTransferMatrix,
    pub video_lighting: Dxva2VideoLighting,
    pub video_primaries: Dxva2VideoPrimaries,
    pub video_transfer_function: Dxva2VideoTransferFunction,
}

/// DXVA2 16.16 fixed-point number (`DXVA2_Fixed32`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2Fixed32 {
    pub fraction: u16,
    pub value: i16,
}

/// Returns opaque alpha `DXVA2_Fixed32` (`1.0`), matching `DXVA2_Fixed32OpaqueAlpha()`.
pub const fn dxva2_fixed32_opaque_alpha() -> Dxva2Fixed32 {
    Dxva2Fixed32 {
        fraction: 0,
        value: 1,
    }
}

/// DXVA2 16-bit AYUV color (`DXVA2_AYUVSample16`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2AyuvSample16 {
    pub cr: u16,
    pub cb: u16,
    pub y: u16,
    pub alpha: u16,
}

/// DXVA2 ProcAmp values (`DXVA2_ProcAmpValues`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2ProcAmpValues {
    pub brightness: Dxva2Fixed32,
    pub contrast: Dxva2Fixed32,
    pub hue: Dxva2Fixed32,
    pub saturation: Dxva2Fixed32,
}

/// DXVA2 ProcAmp value range (`DXVA2_ValueRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2ValueRange {
    pub min_value: Dxva2Fixed32,
    pub max_value: Dxva2Fixed32,
    pub default_value: Dxva2Fixed32,
    pub step_size: Dxva2Fixed32,
}

/// DXVA2 frequency (`DXVA2_Frequency`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2Frequency {
    pub numerator: u32,
    pub denominator: u32,
}

/// DXVA2 video description (`DXVA2_VideoDesc`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2VideoDesc {
    pub sample_width: u32,
    pub sample_height: u32,
    pub sample_format: Dxva2ExtendedFormat,
    pub format: D3dFormat,
    pub input_sample_freq: Dxva2Frequency,
    pub output_frame_freq: Dxva2Frequency,
    pub uab_protection_level: u32,
    pub reserved: u32,
}

/// DXVA2 video processor capabilities (`DXVA2_VideoProcessorCaps`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2VideoProcessorCaps {
    pub device_caps: u32,
    pub input_pool: D3dPool,
    pub num_forward_ref_samples: u32,
    pub num_backward_ref_samples: u32,
    pub reserved: u32,
    pub deinterlace_technology: u32,
    pub proc_amp_control_caps: u32,
    pub video_processor_operations: u32,
    pub noise_filter_technology: u32,
    pub detail_filter_technology: u32,
}

/// Handle to an opaque D3D9 surface (`IDirect3DSurface9 *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct D3d9SurfaceHandle(pub u64);

/// DXVA2 video sample (`DXVA2_VideoSample`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Dxva2VideoSample {
    pub start: MsfTime,
    pub end: MsfTime,
    pub sample_format: Dxva2ExtendedFormat,
    pub src_surface: D3d9SurfaceHandle,
    pub src_rect: Rect,
    pub dst_rect: Rect,
    pub planar_alpha: Dxva2Fixed32,
    pub sample_data: u32,
}

impl Default for Dxva2VideoSample {
    fn default() -> Self {
        Self {
            start: 0,
            end: 0,
            sample_format: Dxva2ExtendedFormat::default(),
            src_surface: D3d9SurfaceHandle(0),
            src_rect: Rect::default(),
            dst_rect: Rect::default(),
            planar_alpha: Dxva2Fixed32::default(),
            sample_data: 0,
        }
    }
}

/// DXVA2 VideoProcessBlt parameters (`DXVA2_VideoProcessBltParams`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2VideoProcessBltParams {
    pub target_frame: MsfTime,
    pub target_rect: Rect,
    pub constriction_size: Size,
    pub streaming_flags: u32,
    pub background_color: Dxva2AyuvSample16,
    pub dest_format: Dxva2ExtendedFormat,
    pub proc_amp_values: Dxva2ProcAmpValues,
    pub alpha: Dxva2Fixed32,
    pub dest_data: u32,
}

/// Metadata history entry (`metadata_history_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MetadataHistory {
    pub date: VlcTick,
    pub nb_fields: i32,
    pub top_field_first: bool,
}

impl Default for MetadataHistory {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            nb_fields: 2,
            top_field_first: true,
        }
    }
}

/// Deinterlace algorithm configuration (`deinterlace_algo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DeinterlaceAlgo {
    pub double_rate: bool,
    pub use_frame_history: bool,
    pub custom_pts: bool,
    pub half_height: bool,
}

/// Filter mode mapping (`struct filter_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FilterMode {
    pub mode: &'static str,
    pub dxva2_mode: u32,
    pub settings: DeinterlaceAlgo,
}

/// Supported DXVA2 deinterlace modes (`filter_mode[]`).
pub const FILTER_MODES: [FilterMode; 5] = [
    FilterMode {
        mode: "blend",
        dxva2_mode: dxva2_deinterlace_tech::BOB_LINE_REPLICATE,
        settings: DeinterlaceAlgo {
            double_rate: false,
            use_frame_history: false,
            custom_pts: false,
            half_height: false,
        },
    },
    FilterMode {
        mode: "bob",
        dxva2_mode: dxva2_deinterlace_tech::BOB_VERTICAL_STRETCH,
        settings: DeinterlaceAlgo {
            double_rate: true,
            use_frame_history: false,
            custom_pts: false,
            half_height: false,
        },
    },
    FilterMode {
        mode: "x",
        dxva2_mode: dxva2_deinterlace_tech::BOB_VERTICAL_STRETCH_4_TAP,
        settings: DeinterlaceAlgo {
            double_rate: true,
            use_frame_history: true,
            custom_pts: false,
            half_height: false,
        },
    },
    FilterMode {
        mode: "ivtc",
        dxva2_mode: dxva2_deinterlace_tech::INVERSE_TELECINE,
        settings: DeinterlaceAlgo {
            double_rate: false,
            use_frame_history: true,
            custom_pts: true,
            half_height: false,
        },
    },
    FilterMode {
        mode: "yadif2x",
        dxva2_mode: dxva2_deinterlace_tech::PIXEL_ADAPTIVE,
        settings: DeinterlaceAlgo {
            double_rate: true,
            use_frame_history: true,
            custom_pts: false,
            half_height: false,
        },
    },
];

/// Looks up a deinterlace mode by name (`GetFilterMode`).
/// `"auto"` and `None` default to `"x"`.
pub fn get_filter_mode(mode: Option<&str>) -> Option<&'static FilterMode> {
    let resolved = match mode {
        None | Some("auto") => "x",
        Some(m) => m,
    };
    FILTER_MODES.iter().find(|entry| entry.mode == resolved)
}

/// D3D9 picture representation (`picture_t` + `picture_sys_d3d9_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d9Picture {
    pub format: VideoFormat,
    pub surface: D3d9SurfaceHandle,
    pub date: VlcTick,
    pub nb_fields: i32,
    pub top_field_first: bool,
    pub progressive: bool,
}

impl D3d9Picture {
    /// Creates a new picture from format and surface handle.
    pub fn new(format: VideoFormat, surface: D3d9SurfaceHandle) -> Self {
        Self {
            format,
            surface,
            date: VLC_TICK_INVALID,
            nb_fields: 2,
            top_field_first: true,
            progressive: false,
        }
    }

    /// Copies picture timing/field properties (`picture_CopyProperties`).
    pub fn copy_properties(&mut self, src: &Self) {
        self.date = src.date;
        self.nb_fields = src.nb_fields;
        self.top_field_first = src.top_field_first;
        self.progressive = src.progressive;
    }
}

/// Deinterlace timing and frame history context (`struct deinterlace_ctx`).
#[derive(Debug, Clone, Default)]
pub struct DeinterlaceContext {
    pub settings: DeinterlaceAlgo,
    pub meta: [MetadataHistory; METADATA_SIZE],
    pub frame_offset: isize,
    pub history: [Option<Arc<D3d9Picture>>; HISTORY_SIZE],
}

impl DeinterlaceContext {
    /// Initializes context to default metadata and empty history (`InitDeinterlacingContext`).
    pub fn init(&mut self) {
        self.settings = DeinterlaceAlgo::default();
        self.meta = [MetadataHistory::default(); METADATA_SIZE];
        self.frame_offset = 0;
        self.history = [None, None, None];
    }

    /// Flushes metadata and releases frame history (`FlushDeinterlacing`).
    pub fn flush(&mut self) {
        self.meta = [MetadataHistory::default(); METADATA_SIZE];
        self.frame_offset = 0;
        self.history = [None, None, None];
    }

    /// Calculates one field duration based on previous fields or frame rate (`GetFieldDuration`).
    pub fn get_field_duration(&self, fmt: &VideoFormat, pic: &D3d9Picture) -> VlcTick {
        let mut i_field_dur: VlcTick = 0;
        let iend = METADATA_SIZE - 1;
        let mut first_valid = None;
        for i in 0..iend {
            if self.meta[i].date != VLC_TICK_INVALID {
                first_valid = Some(i);
                break;
            }
        }
        if let Some(i) = first_valid {
            let mut i_fields_total: i32 = 0;
            for j in i..iend {
                i_fields_total += self.meta[j].nb_fields;
            }
            if i_fields_total > 0 {
                i_field_dur = (pic.date - self.meta[i].date) / (i_fields_total as i64);
            }
        } else if fmt.frame_rate != 0 {
            i_field_dur = vlc_tick_from_samples(fmt.frame_rate_base as i64, fmt.frame_rate);
        }
        i_field_dur
    }

    /// Computes output `VideoFormat` for this deinterlacing configuration (`GetDeinterlacingOutput`).
    pub fn get_output_format(&self, src: &VideoFormat) -> VideoFormat {
        let mut dst = src.clone();
        if self.settings.half_height {
            dst.height /= 2;
            dst.visible_height /= 2;
            dst.y_offset /= 2;
            dst.sar_den = dst.sar_den.saturating_mul(2);
        }
        if self.settings.double_rate {
            dst.frame_rate = dst.frame_rate.saturating_mul(2);
        }
        dst
    }
}

/// Maps VLC colorimetry onto `Dxva2ExtendedFormat` (`FillExtendedFormat`).
pub fn fill_extended_format(fmt: &VideoFormat, out: &mut Dxva2ExtendedFormat) {
    out.nominal_range = if fmt.color_range == VideoColorRange::Full {
        Dxva2NominalRange::Range0_255
    } else {
        Dxva2NominalRange::Range16_235
    };

    out.video_transfer_matrix = match fmt.space {
        VideoColorSpace::Bt601 => Dxva2VideoTransferMatrix::Bt601,
        VideoColorSpace::Bt709 => Dxva2VideoTransferMatrix::Bt709,
        _ => Dxva2VideoTransferMatrix::Unknown,
    };

    out.video_primaries = match fmt.primaries {
        VideoColorPrimaries::Bt709 => Dxva2VideoPrimaries::Bt709,
        VideoColorPrimaries::Bt601_625 => Dxva2VideoPrimaries::Bt470_2SysBg,
        VideoColorPrimaries::Bt601_525 => Dxva2VideoPrimaries::Smpte170M,
        _ => Dxva2VideoPrimaries::Unknown,
    };

    out.video_transfer_function = match fmt.transfer {
        VideoTransferFunc::Bt709 => Dxva2VideoTransferFunction::Func709,
        VideoTransferFunc::Smpte240 => Dxva2VideoTransferFunction::Func240M,
        VideoTransferFunc::SRgb => Dxva2VideoTransferFunction::FuncSRgb,
        _ => Dxva2VideoTransferFunction::Unknown,
    };

    out.video_lighting = Dxva2VideoLighting::Dim;
}

/// Fills a `Dxva2VideoSample` for a given picture and field (`FillSample`).
pub fn fill_sample(
    sample: &mut Dxva2VideoSample,
    context: &DeinterlaceContext,
    pic: &D3d9Picture,
    fmt: &VideoFormat,
    area: &Rect,
    field: i32,
) {
    sample.src_surface = pic.surface;
    sample.sample_format.sample_format = if pic.top_field_first {
        Dxva2SampleFormat::FieldInterleavedEvenFirst
    } else {
        Dxva2SampleFormat::FieldInterleavedOddFirst
    };
    fill_extended_format(fmt, &mut sample.sample_format);
    sample.start = 0;
    sample.end = msftime_from_vlc_tick(context.get_field_duration(fmt, pic));
    sample.sample_data = dxva2_sample_data::RFF_TFF_PRESENT
        | if field == 0 {
            dxva2_sample_data::TFF
        } else {
            dxva2_sample_data::RFF
        };
    sample.src_rect = *area;
    sample.dst_rect = *area;
    sample.planar_alpha = dxva2_fixed32_opaque_alpha();
}

/// Populates `Dxva2VideoProcessBltParams` (`FillBlitParams`).
pub fn fill_blit_params(
    proc_amp: &ProcAmpDefaults,
    params: &mut Dxva2VideoProcessBltParams,
    area: &Rect,
    samples: &[Dxva2VideoSample],
    order: i32,
    fmt: &VideoFormat,
) {
    *params = Dxva2VideoProcessBltParams::default();
    let sample_span = samples
        .first()
        .map(|s| s.end.saturating_sub(s.start))
        .unwrap_or(0);
    params.target_frame = sample_span.saturating_mul(order as i64) / 2;
    params.target_rect = *area;
    params.dest_data = 0;
    params.alpha = dxva2_fixed32_opaque_alpha();
    params.dest_format.sample_format = Dxva2SampleFormat::ProgressiveFrame;
    fill_extended_format(fmt, &mut params.dest_format);
    params.background_color.alpha = 0xFFFF;
    params.constriction_size = Size {
        cx: params.target_rect.right,
        cy: params.target_rect.bottom,
    };

    params.proc_amp_values.brightness.value = proc_amp.brightness;
    params.proc_amp_values.contrast.value = proc_amp.contrast;
    params.proc_amp_values.hue.value = proc_amp.hue;
    params.proc_amp_values.saturation.value = proc_amp.saturation;
}

/// Default ProcAmp values queried during `D3D9OpenDeinterlace`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ProcAmpDefaults {
    pub brightness: i16,
    pub contrast: i16,
    pub hue: i16,
    pub saturation: i16,
}

/// Private D3D9 video context (`d3d9_video_context_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d9VideoContext {
    pub format: D3dFormat,
}

/// Abstraction over D3D9 device and DXVA2 video processor service operations.
pub trait Dxva2Backend {
    /// Queries a surface's dimensions and format (`IDirect3DSurface9_GetDesc`).
    fn surface_desc(&self, surface: D3d9SurfaceHandle) -> VlcResult<D3dSurfaceDesc>;

    /// Creates an offscreen plain surface (`IDirect3DDevice9_CreateOffscreenPlainSurface`).
    fn create_offscreen_plain_surface(
        &mut self,
        width: u32,
        height: u32,
        format: D3dFormat,
        pool: D3dPool,
    ) -> VlcResult<D3d9SurfaceHandle>;

    /// Copies a surface region (`IDirect3DDevice9_StretchRect`).
    fn stretch_rect(
        &mut self,
        src: D3d9SurfaceHandle,
        dst: D3d9SurfaceHandle,
        filter: D3dTextureFilterType,
    ) -> VlcResult<()>;

    /// Enumerates DXVA2 video processor device GUIDs (`GetVideoProcessorDeviceGuids`).
    fn get_video_processor_device_guids(&self, desc: &Dxva2VideoDesc) -> VlcResult<Vec<Guid>>;

    /// Queries processor capabilities for a GUID (`GetVideoProcessorCaps`).
    fn get_video_processor_caps(
        &self,
        guid: &Guid,
        desc: &Dxva2VideoDesc,
        render_target_format: D3dFormat,
    ) -> VlcResult<Dxva2VideoProcessorCaps>;

    /// Creates a video processor instance (`CreateVideoProcessor`).
    fn create_video_processor(
        &mut self,
        guid: &Guid,
        desc: &Dxva2VideoDesc,
        render_target_format: D3dFormat,
        max_num_sub_streams: u32,
    ) -> VlcResult<u64>;

    /// Creates a DXVA2 video processor render-target surface (`CreateSurface`).
    fn create_dxva2_surface(
        &mut self,
        width: u32,
        height: u32,
        back_buffers: u32,
        format: D3dFormat,
        pool: D3dPool,
        usage: u32,
        surface_type: Dxva2SurfaceType,
    ) -> VlcResult<D3d9SurfaceHandle>;

    /// Queries ProcAmp value range (`GetProcAmpRange`).
    fn get_proc_amp_range(
        &self,
        guid: &Guid,
        desc: &Dxva2VideoDesc,
        render_target_format: D3dFormat,
        proc_amp_cap: u32,
    ) -> VlcResult<Dxva2ValueRange>;

    /// Executes `IDirectXVideoProcessor_VideoProcessBlt`.
    fn video_process_blt(
        &mut self,
        processor_id: u64,
        render_target: D3d9SurfaceHandle,
        params: &Dxva2VideoProcessBltParams,
        samples: &[Dxva2VideoSample],
    ) -> VlcResult<()>;

    /// Releases a D3D9 surface handle on flush/close/drop.
    fn release_surface(&mut self, _surface: D3d9SurfaceHandle) {}

    /// Releases a video processor handle on close.
    fn release_processor(&mut self, _processor_id: u64) {}
}

/// Filter initialization parameters (`filter_t` inputs).
#[derive(Debug, Clone)]
pub struct D3d9DeinterlaceConfig {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx_in: Option<D3d9VideoContext>,
    pub deinterlace_mode: Option<String>,
    pub allow_fmt_out_change: bool,
}

/// Filter state (`filter_sys_t` + active filter metadata).
#[derive(Debug, Clone)]
pub struct Dxva2DeinterlaceFilter {
    pub processor_id: u64,
    pub hw_surface: D3d9SurfaceHandle,
    pub decoder_caps: Dxva2VideoProcessorCaps,
    pub proc_amp: ProcAmpDefaults,
    pub context: DeinterlaceContext,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx_out: D3d9VideoContext,
    pub selected_mode: &'static FilterMode,
    pub debug_log: Vec<String>,
}

impl Dxva2DeinterlaceFilter {
    /// Opens and configures the DXVA2 deinterlace filter (`D3D9OpenDeinterlace`).
    pub fn open<B: Dxva2Backend>(
        backend: &mut B,
        cfg: &D3d9DeinterlaceConfig,
    ) -> VlcResult<Self> {
        if cfg.fmt_in.chroma != VLC_CODEC_D3D9_OPAQUE
            && cfg.fmt_in.chroma != VLC_CODEC_D3D9_OPAQUE_10B
        {
            return Err(VlcError::Unsupported(
                "input chroma is not a D3D9 opaque surface".to_string(),
            ));
        }

        let vctx_sys = cfg.vctx_in.ok_or_else(|| {
            VlcError::InvalidArg("missing D3D9 video context on input".to_string())
        })?;

        if !cfg.fmt_in.is_similar(&cfg.fmt_out) {
            return Err(VlcError::InvalidArg(
                "input and output video formats are not similar".to_string(),
            ));
        }

        let mut dsc = Dxva2VideoDesc {
            sample_width: cfg.fmt_out.width,
            sample_height: cfg.fmt_out.height,
            format: vctx_sys.format,
            input_sample_freq: if cfg.fmt_in.frame_rate != 0 && cfg.fmt_in.frame_rate_base != 0 {
                Dxva2Frequency {
                    numerator: cfg.fmt_in.frame_rate,
                    denominator: cfg.fmt_in.frame_rate_base,
                }
            } else {
                Dxva2Frequency {
                    numerator: 0,
                    denominator: 0,
                }
            },
            output_frame_freq: Dxva2Frequency::default(),
            sample_format: Dxva2ExtendedFormat {
                sample_format: Dxva2SampleFormat::FieldInterleavedEvenFirst,
                ..Dxva2ExtendedFormat::default()
            },
            uab_protection_level: 0,
            reserved: 0,
        };
        dsc.output_frame_freq = dsc.input_sample_freq;
        fill_extended_format(&cfg.fmt_out, &mut dsc.sample_format);

        let processor_guids = backend.get_video_processor_device_guids(&dsc)?;

        let mut debug_log = Vec::new();
        let requested_mode = cfg.deinterlace_mode.as_deref();
        let p_mode = match get_filter_mode(requested_mode) {
            Some(m) => m,
            None => {
                if let Some(name) = requested_mode {
                    debug_log.push(format!("unknown mode {name}, trying blend"));
                }
                get_filter_mode(Some("blend")).ok_or_else(|| {
                    VlcError::Generic("blend fallback mode missing".to_string())
                })?
            }
        };
        if requested_mode.is_none_or(|m| m != p_mode.mode) {
            debug_log.push(format!("using {} deinterlacing mode", p_mode.mode));
        }

        let mut best_score = 0u32;
        let mut best_caps = Dxva2VideoProcessorCaps::default();
        let mut best_guid: Option<Guid> = None;

        for guid in &processor_guids {
            let Ok(caps) = backend.get_video_processor_caps(guid, &dsc, dsc.format) else {
                continue;
            };
            if caps.deinterlace_technology == 0 {
                continue;
            }
            let score = if (caps.deinterlace_technology & p_mode.dxva2_mode) != 0 {
                10
            } else {
                1
            };
            if best_score < score {
                best_score = score;
                best_caps = caps;
                best_guid = Some(*guid);
            }
        }

        let processor_guid = best_guid.ok_or_else(|| {
            debug_log.push("Could not find a filter to output the required format".to_string());
            VlcError::NotFound("no matching DXVA2 deinterlace processor GUID".to_string())
        })?;

        let processor_id =
            backend.create_video_processor(&processor_guid, &dsc, dsc.format, 1)?;

        let hw_surface = match backend.create_dxva2_surface(
            dsc.sample_width,
            dsc.sample_height,
            0,
            dsc.format,
            D3dPool::Default,
            0,
            Dxva2SurfaceType::VideoProcessorRenderTarget,
        ) {
            Ok(s) => s,
            Err(e) => {
                backend.release_processor(processor_id);
                return Err(e);
            }
        };

        let proc_amp_res = (|| -> VlcResult<ProcAmpDefaults> {
            let brightness = backend
                .get_proc_amp_range(
                    &processor_guid,
                    &dsc,
                    dsc.format,
                    dxva2_proc_amp::BRIGHTNESS,
                )?
                .default_value
                .value;
            let contrast = backend
                .get_proc_amp_range(&processor_guid, &dsc, dsc.format, dxva2_proc_amp::CONTRAST)?
                .default_value
                .value;
            let hue = backend
                .get_proc_amp_range(&processor_guid, &dsc, dsc.format, dxva2_proc_amp::HUE)?
                .default_value
                .value;
            let saturation = backend
                .get_proc_amp_range(
                    &processor_guid,
                    &dsc,
                    dsc.format,
                    dxva2_proc_amp::SATURATION,
                )?
                .default_value
                .value;
            Ok(ProcAmpDefaults {
                brightness,
                contrast,
                hue,
                saturation,
            })
        })();

        let proc_amp = match proc_amp_res {
            Ok(pa) => pa,
            Err(e) => {
                backend.release_surface(hw_surface);
                backend.release_processor(processor_id);
                return Err(e);
            }
        };

        let mut context = DeinterlaceContext::default();
        context.init();
        context.settings = p_mode.settings;
        context.settings.use_frame_history =
            best_caps.num_backward_ref_samples != 0 || best_caps.num_forward_ref_samples != 0;
        if context.settings.use_frame_history != p_mode.settings.use_frame_history {
            debug_log.push("deinterlacing not using frame history as requested".to_string());
        }

        let out_fmt = context.get_output_format(&cfg.fmt_in);
        if !cfg.allow_fmt_out_change && out_fmt.height != cfg.fmt_in.height {
            backend.release_surface(hw_surface);
            backend.release_processor(processor_id);
            return Err(VlcError::Generic(
                "output format height change disallowed".to_string(),
            ));
        }

        Ok(Self {
            processor_id,
            hw_surface,
            decoder_caps: best_caps,
            proc_amp,
            context,
            fmt_in: cfg.fmt_in.clone(),
            fmt_out: out_fmt,
            vctx_out: vctx_sys,
            selected_mode: p_mode,
            debug_log,
        })
    }

    /// Allocates an output picture backed by an offscreen plain D3D9 surface (`AllocPicture`).
    pub fn alloc_picture<B: Dxva2Backend>(&self, backend: &mut B) -> VlcResult<D3d9Picture> {
        let surface = backend.create_offscreen_plain_surface(
            self.fmt_out.width,
            self.fmt_out.height,
            self.vctx_out.format,
            D3dPool::Default,
        )?;
        Ok(D3d9Picture::new(self.fmt_out.clone(), surface))
    }

    /// Flushes temporal deinterlace state (`Flush`).
    pub fn flush(&mut self) {
        self.context.flush();
    }

    /// Closes the filter and releases hardware surface and video processor (`D3D9CloseDeinterlace`).
    pub fn close<B: Dxva2Backend>(mut self, backend: &mut B) {
        self.flush();
        backend.release_surface(self.hw_surface);
        backend.release_processor(self.processor_id);
    }

    /// Renders a deinterlaced output picture from `src` (`RenderPic`).
    pub fn render_pic<B: Dxva2Backend>(
        &self,
        backend: &mut B,
        out_pic: &D3d9Picture,
        src: &D3d9Picture,
        order: i32,
        field: i32,
    ) -> VlcResult<()> {
        let i_samples = (self.decoder_caps.num_backward_ref_samples as usize)
            .saturating_add(1)
            .saturating_add(self.decoder_caps.num_forward_ref_samples as usize);

        let src_desc = backend.surface_desc(src.surface)?;
        let dst_desc = backend.surface_desc(self.hw_surface)?;

        let area = Rect {
            left: 0,
            top: 0,
            right: src_desc.width.min(dst_desc.width) as i32,
            bottom: src_desc.height.min(dst_desc.height) as i32,
        };

        let p_prev = self.context.history[0].as_deref();
        let p_cur = self.context.history[1].as_deref();
        let p_next = self.context.history[2].as_deref();

        let mut pictures: Vec<Option<&D3d9Picture>> = vec![None; i_samples];
        let mut idx: isize = (i_samples as isize) - 1;
        if let Some(next_pic) = p_next {
            if idx >= 0 {
                pictures[idx as usize] = Some(next_pic);
                idx -= 1;
            }
            if idx >= 0 {
                if let Some(cur_pic) = p_cur {
                    pictures[idx as usize] = Some(cur_pic);
                    idx -= 1;
                }
            }
            if idx >= 0 {
                if let Some(prev_pic) = p_prev {
                    pictures[idx as usize] = Some(prev_pic);
                }
            }
        } else if idx >= 0 {
            pictures[idx as usize] = Some(src);
        }

        let mut samples = vec![Dxva2VideoSample::default(); i_samples];
        for (i, slot) in pictures.iter().enumerate() {
            if let Some(pic) = slot {
                fill_sample(&mut samples[i], &self.context, pic, &self.fmt_out, &area, field);
            } else {
                fill_sample(&mut samples[i], &self.context, src, &self.fmt_out, &area, field);
                samples[i].sample_format.sample_format = Dxva2SampleFormat::Unknown;
            }
        }

        let mut params = Dxva2VideoProcessBltParams::default();
        fill_blit_params(
            &self.proc_amp,
            &mut params,
            &area,
            &samples,
            order,
            &out_pic.format,
        );

        backend.video_process_blt(self.processor_id, self.hw_surface, &params, &samples)?;
        backend.stretch_rect(self.hw_surface, out_pic.surface, D3dTextureFilterType::None)?;

        Ok(())
    }

    /// Renders a single deinterlaced picture (`RenderSinglePic`).
    pub fn render_single_pic<B: Dxva2Backend>(
        &self,
        backend: &mut B,
        out_pic: &D3d9Picture,
        src: &D3d9Picture,
    ) -> VlcResult<()> {
        self.render_pic(backend, out_pic, src, 0, 0)
    }

    /// Deinterlaces an incoming picture (`Deinterlace` / `DoDeinterlacing`), returning the
    /// produced progressive output picture(s) in display order.
    pub fn deinterlace<B: Dxva2Backend>(
        &mut self,
        backend: &mut B,
        pic: Arc<D3d9Picture>,
    ) -> VlcResult<Vec<D3d9Picture>> {
        let mut dst: [Option<D3d9Picture>; DEINTERLACE_DST_SIZE] = [None, None, None];

        let first_dst = self.alloc_picture(backend)?;
        dst[0] = Some(first_dst);
        if let Some(ref mut d0) = dst[0] {
            d0.copy_properties(&pic);
        }

        if self.context.settings.use_frame_history {
            let dup = Arc::clone(&pic);
            for i in 1..HISTORY_SIZE {
                self.context.history[i - 1] = self.context.history[i].take();
            }
            self.context.history[HISTORY_SIZE - 1] = Some(dup);
        }

        for i in 1..METADATA_SIZE {
            self.context.meta[i - 1] = self.context.meta[i];
        }
        self.context.meta[METADATA_SIZE - 1] = MetadataHistory {
            date: pic.date,
            nb_fields: pic.nb_fields,
            top_field_first: pic.top_field_first,
        };

        let i_frame_offset = self.context.frame_offset;
        let i_meta_idx = ((METADATA_SIZE as isize) - 1 - i_frame_offset) as usize;

        let (b_top_field_first, i_nb_fields) = if i_frame_offset != CUSTOM_PTS {
            (
                self.context.meta[i_meta_idx].top_field_first,
                self.context.meta[i_meta_idx].nb_fields,
            )
        } else {
            (pic.top_field_first, pic.nb_fields)
        };

        let mut i_double_rate_alloc_end: usize = 0;
        if self.context.settings.double_rate {
            i_double_rate_alloc_end = (i_nb_fields.max(0) as usize).min(DEINTERLACE_DST_SIZE);
            for i in 1..i_double_rate_alloc_end {
                match self.alloc_picture(backend) {
                    Ok(mut next_pic) => {
                        next_pic.copy_properties(&pic);
                        dst[i] = Some(next_pic);
                    }
                    Err(_) => {
                        i_double_rate_alloc_end = i;
                        break;
                    }
                }
            }
        }

        let render_res = if !self.context.settings.double_rate {
            let d0 = dst[0].as_ref().ok_or_else(|| {
                VlcError::Generic("missing destination frame 0".to_string())
            })?;
            self.render_single_pic(backend, d0, &pic)
        } else {
            let d0 = dst[0].as_ref().ok_or_else(|| {
                VlcError::Generic("missing destination frame 0".to_string())
            })?;
            let first_field = if b_top_field_first { 0 } else { 1 };
            let second_field = if b_top_field_first { 1 } else { 0 };
            self.render_pic(backend, d0, &pic, 0, first_field)?;
            if let Some(ref d1) = dst[1] {
                let _ = self.render_pic(backend, d1, &pic, 1, second_field);
            }
            if let Some(ref d2) = dst[2] {
                let _ = self.render_pic(backend, d2, &pic, 2, first_field);
            }
            Ok(())
        };

        if let Err(err) = render_res {
            for item in dst.into_iter().flatten() {
                backend.release_surface(item.surface);
            }
            return Err(err);
        }

        if self.context.settings.custom_pts {
            if self.context.history[0].is_some() && self.context.history[1].is_some() {
                self.context.frame_offset = CUSTOM_PTS;
            } else if self.context.history[0].is_none() && self.context.history[1].is_none() {
                // First frame: keep frame_offset unchanged.
            } else {
                self.context.frame_offset = CUSTOM_PTS;
            }
        }

        if i_frame_offset != CUSTOM_PTS {
            let i_base_pts = self.context.meta[i_meta_idx].date;
            if let Some(ref mut d0) = dst[0] {
                d0.date = i_base_pts;
            }
            if self.context.settings.double_rate {
                let i_field_dur = self.context.get_field_duration(&self.fmt_out, &pic);
                for (i, slot) in dst
                    .iter_mut()
                    .enumerate()
                    .take(i_double_rate_alloc_end)
                    .skip(1)
                {
                    if let Some(d_i) = slot {
                        d_i.date = if i_base_pts != VLC_TICK_INVALID {
                            i_base_pts + (i as i64) * i_field_dur
                        } else {
                            VLC_TICK_INVALID
                        };
                    }
                }
            }
        }

        let mut out = Vec::with_capacity(DEINTERLACE_DST_SIZE);
        for mut item in dst.into_iter().flatten() {
            item.progressive = true;
            item.nb_fields = 2;
            out.push(item);
        }

        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MockDxva2Backend {
        next_surface_id: u64,
        next_processor_id: u64,
        surfaces: HashMap<u64, D3dSurfaceDesc>,
        processors: Vec<(Guid, Dxva2VideoProcessorCaps)>,
        blts: Vec<(Dxva2VideoProcessBltParams, Vec<Dxva2VideoSample>)>,
        stretches: Vec<(D3d9SurfaceHandle, D3d9SurfaceHandle)>,
    }

    impl MockDxva2Backend {
        fn add_processor(&mut self, guid: Guid, caps: Dxva2VideoProcessorCaps) {
            self.processors.push((guid, caps));
        }

        fn insert_surface(&mut self, width: u32, height: u32, format: D3dFormat) -> D3d9SurfaceHandle {
            self.next_surface_id += 1;
            let handle = D3d9SurfaceHandle(self.next_surface_id);
            self.surfaces.insert(
                handle.0,
                D3dSurfaceDesc {
                    format,
                    pool: D3dPool::Default,
                    width,
                    height,
                },
            );
            handle
        }
    }

    impl Dxva2Backend for MockDxva2Backend {
        fn surface_desc(&self, surface: D3d9SurfaceHandle) -> VlcResult<D3dSurfaceDesc> {
            self.surfaces
                .get(&surface.0)
                .copied()
                .ok_or_else(|| VlcError::NotFound(format!("surface {}", surface.0)))
        }

        fn create_offscreen_plain_surface(
            &mut self,
            width: u32,
            height: u32,
            format: D3dFormat,
            _pool: D3dPool,
        ) -> VlcResult<D3d9SurfaceHandle> {
            Ok(self.insert_surface(width, height, format))
        }

        fn stretch_rect(
            &mut self,
            src: D3d9SurfaceHandle,
            dst: D3d9SurfaceHandle,
            _filter: D3dTextureFilterType,
        ) -> VlcResult<()> {
            self.stretches.push((src, dst));
            Ok(())
        }

        fn get_video_processor_device_guids(&self, _desc: &Dxva2VideoDesc) -> VlcResult<Vec<Guid>> {
            Ok(self.processors.iter().map(|(g, _)| *g).collect())
        }

        fn get_video_processor_caps(
            &self,
            guid: &Guid,
            _desc: &Dxva2VideoDesc,
            _render_target_format: D3dFormat,
        ) -> VlcResult<Dxva2VideoProcessorCaps> {
            self.processors
                .iter()
                .find(|(g, _)| g == guid)
                .map(|(_, c)| *c)
                .ok_or_else(|| VlcError::NotFound("guid".to_string()))
        }

        fn create_video_processor(
            &mut self,
            _guid: &Guid,
            _desc: &Dxva2VideoDesc,
            _render_target_format: D3dFormat,
            _max_num_sub_streams: u32,
        ) -> VlcResult<u64> {
            self.next_processor_id += 1;
            Ok(self.next_processor_id)
        }

        fn create_dxva2_surface(
            &mut self,
            width: u32,
            height: u32,
            _back_buffers: u32,
            format: D3dFormat,
            _pool: D3dPool,
            _usage: u32,
            _surface_type: Dxva2SurfaceType,
        ) -> VlcResult<D3d9SurfaceHandle> {
            Ok(self.insert_surface(width, height, format))
        }

        fn get_proc_amp_range(
            &self,
            _guid: &Guid,
            _desc: &Dxva2VideoDesc,
            _render_target_format: D3dFormat,
            proc_amp_cap: u32,
        ) -> VlcResult<Dxva2ValueRange> {
            let default_val = match proc_amp_cap {
                dxva2_proc_amp::BRIGHTNESS => 10,
                dxva2_proc_amp::CONTRAST => 1,
                dxva2_proc_amp::HUE => 0,
                dxva2_proc_amp::SATURATION => 2,
                _ => 0,
            };
            Ok(Dxva2ValueRange {
                min_value: Dxva2Fixed32::default(),
                max_value: Dxva2Fixed32::default(),
                default_value: Dxva2Fixed32 {
                    fraction: 0,
                    value: default_val,
                },
                step_size: Dxva2Fixed32::default(),
            })
        }

        fn video_process_blt(
            &mut self,
            _processor_id: u64,
            _render_target: D3d9SurfaceHandle,
            params: &Dxva2VideoProcessBltParams,
            samples: &[Dxva2VideoSample],
        ) -> VlcResult<()> {
            self.blts.push((*params, samples.to_vec()));
            Ok(())
        }
    }

    fn base_video_format() -> VideoFormat {
        VideoFormat {
            chroma: VLC_CODEC_D3D9_OPAQUE,
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 30000,
            frame_rate_base: 1001,
            primaries: VideoColorPrimaries::Bt709,
            transfer: VideoTransferFunc::Bt709,
            space: VideoColorSpace::Bt709,
            color_range: VideoColorRange::Limited,
            ..VideoFormat::default()
        }
    }

    #[test]
    fn mode_lookup_and_extended_format_mapping() {
        assert_eq!(get_filter_mode(None).map(|m| m.mode), Some("x"));
        assert_eq!(get_filter_mode(Some("auto")).map(|m| m.mode), Some("x"));
        assert_eq!(get_filter_mode(Some("yadif2x")).map(|m| m.mode), Some("yadif2x"));
        assert!(get_filter_mode(Some("unknown")).is_none());

        let mut fmt = base_video_format();
        fmt.color_range = VideoColorRange::Full;
        fmt.space = VideoColorSpace::Bt601;
        fmt.primaries = VideoColorPrimaries::Bt601_625;
        fmt.transfer = VideoTransferFunc::SRgb;

        let mut ext = Dxva2ExtendedFormat::default();
        fill_extended_format(&fmt, &mut ext);
        assert_eq!(ext.nominal_range, Dxva2NominalRange::Range0_255);
        assert_eq!(ext.video_transfer_matrix, Dxva2VideoTransferMatrix::Bt601);
        assert_eq!(ext.video_primaries, Dxva2VideoPrimaries::Bt470_2SysBg);
        assert_eq!(ext.video_transfer_function, Dxva2VideoTransferFunction::FuncSRgb);
        assert_eq!(ext.video_lighting, Dxva2VideoLighting::Dim);
    }

    #[test]
    fn open_selects_best_processor_and_doubles_output_rate() {
        let mut backend = MockDxva2Backend::default();
        let fallback_guid = Guid {
            data1: 1,
            ..Guid::default()
        };
        let preferred_guid = Guid {
            data1: 2,
            ..Guid::default()
        };
        backend.add_processor(
            fallback_guid,
            Dxva2VideoProcessorCaps {
                deinterlace_technology: dxva2_deinterlace_tech::BOB_LINE_REPLICATE,
                num_backward_ref_samples: 0,
                num_forward_ref_samples: 0,
                ..Dxva2VideoProcessorCaps::default()
            },
        );
        backend.add_processor(
            preferred_guid,
            Dxva2VideoProcessorCaps {
                deinterlace_technology: dxva2_deinterlace_tech::PIXEL_ADAPTIVE,
                num_backward_ref_samples: 1,
                num_forward_ref_samples: 1,
                ..Dxva2VideoProcessorCaps::default()
            },
        );

        let fmt = base_video_format();
        let cfg = D3d9DeinterlaceConfig {
            fmt_in: fmt.clone(),
            fmt_out: fmt,
            vctx_in: Some(D3d9VideoContext {
                format: D3dFormat::NV12,
            }),
            deinterlace_mode: Some("yadif2x".to_string()),
            allow_fmt_out_change: false,
        };

        let filter = Dxva2DeinterlaceFilter::open(&mut backend, &cfg).unwrap();
        assert_eq!(filter.selected_mode.mode, "yadif2x");
        assert_eq!(filter.fmt_out.frame_rate, 60000);
        assert_eq!(filter.proc_amp.brightness, 10);
        assert_eq!(filter.proc_amp.contrast, 1);
        assert_eq!(filter.proc_amp.saturation, 2);
        assert!(filter.context.settings.use_frame_history);
        filter.close(&mut backend);
    }

    #[test]
    fn double_rate_deinterlace_populates_samples_and_timestamps() {
        let mut backend = MockDxva2Backend::default();
        backend.add_processor(
            Guid {
                data1: 7,
                ..Guid::default()
            },
            Dxva2VideoProcessorCaps {
                deinterlace_technology: dxva2_deinterlace_tech::BOB_VERTICAL_STRETCH_4_TAP,
                num_backward_ref_samples: 1,
                num_forward_ref_samples: 1,
                ..Dxva2VideoProcessorCaps::default()
            },
        );

        let fmt = base_video_format();
        let cfg = D3d9DeinterlaceConfig {
            fmt_in: fmt.clone(),
            fmt_out: fmt.clone(),
            vctx_in: Some(D3d9VideoContext {
                format: D3dFormat::NV12,
            }),
            deinterlace_mode: Some("auto".to_string()),
            allow_fmt_out_change: false,
        };

        let mut filter = Dxva2DeinterlaceFilter::open(&mut backend, &cfg).unwrap();
        let surf = backend.insert_surface(1920, 1080, D3dFormat::NV12);
        let mut pic = D3d9Picture::new(fmt, surf);
        pic.date = vlc_tick_from_ms(100);
        pic.nb_fields = 2;
        pic.top_field_first = true;

        let out_pics = filter.deinterlace(&mut backend, Arc::new(pic)).unwrap();
        assert_eq!(out_pics.len(), 2);
        assert!(out_pics.iter().all(|p| p.progressive && p.nb_fields == 2));
        assert_eq!(out_pics[0].date, vlc_tick_from_ms(100));
        assert!(out_pics[1].date > out_pics[0].date);
        assert_eq!(backend.blts.len(), 2);
        assert_eq!(backend.stretches.len(), 2);
        assert_eq!(backend.blts[0].1.len(), 3);
        assert_eq!(
            backend.blts[0].1[0].sample_format.sample_format,
            Dxva2SampleFormat::Unknown
        );
        assert_eq!(
            backend.blts[0].1[2].sample_format.sample_format,
            Dxva2SampleFormat::FieldInterleavedEvenFirst
        );
        assert_eq!(
            backend.blts[0].1[2].sample_data,
            dxva2_sample_data::RFF_TFF_PRESENT | dxva2_sample_data::TFF
        );
        assert_eq!(
            backend.blts[1].1[2].sample_data,
            dxva2_sample_data::RFF_TFF_PRESENT | dxva2_sample_data::RFF
        );
    }

    #[test]
    fn rejects_non_d3d9_chroma() {
        let mut backend = MockDxva2Backend::default();
        let mut fmt = base_video_format();
        fmt.chroma = VlcFourcc::from_bytes(*b"I420");
        let cfg = D3d9DeinterlaceConfig {
            fmt_in: fmt.clone(),
            fmt_out: fmt,
            vctx_in: Some(D3d9VideoContext {
                format: D3dFormat::NV12,
            }),
            deinterlace_mode: None,
            allow_fmt_out_change: false,
        };
        assert!(matches!(
            Dxva2DeinterlaceFilter::open(&mut backend, &cfg),
            Err(VlcError::Unsupported(_))
        ));
    }
}
