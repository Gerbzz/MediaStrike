//! Pure-Rust port of `videolan/vlc` `modules/hw/d3d11/d3d11_filters.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/hw/d3d11/d3d11_filters.c` (`d3d11_adjust.c: D3D11 filters module callbacks`)
//! - Copyright © 2017 VLC authors, VideoLAN and VideoLabs
//! - Author: Steve Lhomme `<robux4@gmail.com>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements the Direct3D11 video adjustment filter (`contrast`,
//! `brightness`, `hue`, `saturation`, `gamma`), ping-pong `D3D11VideoProcessor`
//! surface orchestration across [`PROCESSOR_SLICES`], runtime variable
//! callback level scaling (`InitLevel` / `SetLevel` / `AdjustCallback`), chroma
//! conversion probing (`ProbeChroma`), and module/submodule descriptors.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering};

use crate::prelude::*;

/// Number of intermediate processor slices used for ping-pong filter chaining
/// (`#define PROCESSOR_SLICES 2`).
pub const PROCESSOR_SLICES: usize = 2;

/// Option UI strings matching upstream `d3d11_filters.c`.
pub const CONT_TEXT: &str = "Image contrast (0-2)";
pub const CONT_LONGTEXT: &str = "Set the image contrast, between 0 and 2. Defaults to 1.";
pub const HUE_TEXT: &str = "Image hue (0-360)";
pub const HUE_LONGTEXT: &str = "Set the image hue, between 0 and 360. Defaults to 0.";
pub const SAT_TEXT: &str = "Image saturation (0-3)";
pub const SAT_LONGTEXT: &str = "Set the image saturation, between 0 and 3. Defaults to 1.";
pub const LUM_TEXT: &str = "Image brightness (0-2)";
pub const LUM_LONGTEXT: &str = "Set the image brightness, between 0 and 2. Defaults to 1.";
pub const GAMMA_TEXT: &str = "Image gamma (0-10)";
pub const GAMMA_LONGTEXT: &str = "Set the image gamma, between 0.01 and 10. Defaults to 1.";

/// Option names parsed by `config_ChainParse` (`ppsz_filter_options`).
pub const PPSZ_FILTER_OPTIONS: [&str; 5] = [
    "contrast",
    "brightness",
    "hue",
    "saturation",
    "gamma",
];

/// FourCC codec constants referenced by `ProbeChroma` and `is_d3d11_opaque`.
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DAGR");
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DA11");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");

/// Returns `true` if `chroma` is one of VLC's D3D11 opaque GPU surface chromas
/// (ported from `is_d3d11_opaque` in `d3d11_fmt.h`).
pub const fn is_d3d11_opaque(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_D3D11_OPAQUE.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_10B.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_RGBA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_BGRA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_ALPHA.0
}

/// D3D11 video processor filter types (`D3D11_VIDEO_PROCESSOR_FILTER`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum D3d11VideoProcessorFilter {
    Brightness,
    Contrast,
    Hue,
    Saturation,
    NoiseReduction,
    EdgeEnhancement,
    AnamorphicScaling,
    StereoAdjustment,
}

/// Bitmask of D3D11 video processor filter capabilities
/// (`D3D11_VIDEO_PROCESSOR_FILTER_CAPS_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoProcessorFilterCaps(pub u32);

impl D3d11VideoProcessorFilterCaps {
    pub const BRIGHTNESS: Self = Self(0x01);
    pub const CONTRAST: Self = Self(0x02);
    pub const HUE: Self = Self(0x04);
    pub const SATURATION: Self = Self(0x08);
    pub const NOISE_REDUCTION: Self = Self(0x10);
    pub const EDGE_ENHANCEMENT: Self = Self(0x20);
    pub const ANAMORPHIC_SCALING: Self = Self(0x40);
    pub const STEREO_ADJUSTMENT: Self = Self(0x80);

    pub const NEEDED_ADJUST_CAPS: Self = Self(
        Self::BRIGHTNESS.0 | Self::CONTRAST.0 | Self::HUE.0 | Self::SATURATION.0,
    );

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn missing(self, required: Self) -> u32 {
        required.0 - (self.0 & required.0)
    }
}

/// Bitmask of D3D11 video processor format support flags
/// (`D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoProcessorFormatSupport(pub u32);

impl D3d11VideoProcessorFormatSupport {
    pub const INPUT: Self = Self(0x01);
    pub const OUTPUT: Self = Self(0x02);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Hardware range for a D3D11 video processor filter
/// (`D3D11_VIDEO_PROCESSOR_FILTER_RANGE`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct D3d11VideoProcessorFilterRange {
    pub minimum: i32,
    pub maximum: i32,
    pub default: i32,
    pub multiplier: f32,
}

impl Default for D3d11VideoProcessorFilterRange {
    fn default() -> Self {
        Self {
            minimum: -100,
            maximum: 100,
            default: 0,
            multiplier: 1.0,
        }
    }
}

/// Hardware capabilities of a D3D11 video processor enumerator
/// (`D3D11_VIDEO_PROCESSOR_CAPS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoProcessorCaps {
    pub device_caps: u32,
    pub feature_caps: u32,
    pub filter_caps: D3d11VideoProcessorFilterCaps,
    pub input_format_caps: u32,
    pub auto_stream_caps: u32,
    pub stereo_caps: u32,
    pub rate_conversion_caps_count: u32,
    pub max_input_streams: u32,
    pub max_stream_states: u32,
}

/// D3D11 video frame format (`D3D11_VIDEO_FRAME_FORMAT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11VideoFrameFormat {
    #[default]
    Progressive,
    InterlacedTopFieldFirst,
    InterlacedBottomFieldFirst,
}

/// Subset of DXGI pixel formats used by VLC's D3D11 pipeline.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown,
    R8G8B8A8Unorm,
    B8G8R8A8Unorm,
    Nv12,
    P010,
    P016,
    Yuy2,
    Ayuv,
}

/// Returns the human-readable DXGI format name (`DxgiFormatToStr`).
pub const fn dxgi_format_to_str(format: DxgiFormat) -> &'static str {
    match format {
        DxgiFormat::Unknown => "DXGI_FORMAT_UNKNOWN",
        DxgiFormat::R8G8B8A8Unorm => "DXGI_FORMAT_R8G8B8A8_UNORM",
        DxgiFormat::B8G8R8A8Unorm => "DXGI_FORMAT_B8G8R8A8_UNORM",
        DxgiFormat::Nv12 => "DXGI_FORMAT_NV12",
        DxgiFormat::P010 => "DXGI_FORMAT_P010",
        DxgiFormat::P016 => "DXGI_FORMAT_P016",
        DxgiFormat::Yuy2 => "DXGI_FORMAT_YUY2",
        DxgiFormat::Ayuv => "DXGI_FORMAT_AYUV",
    }
}

/// Win32-style integer rectangle (`RECT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Video format subset required by the D3D11 adjust filter (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
}

impl Default for D3d11VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_CODEC_D3D11_OPAQUE,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
        }
    }
}

impl D3d11VideoFormat {
    /// Checks format similarity (`video_format_IsSimilar`) for D3D11 in-place
    /// adjustment.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.chroma == other.chroma
            && self.width == other.width
            && self.height == other.height
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
            && self.x_offset == other.x_offset
            && self.y_offset == other.y_offset
            && self.sar == other.sar
    }

    /// Computes the source/destination `RECT` from `x_offset`, `y_offset`,
    /// `visible_width`, and `visible_height`.
    pub fn visible_rect(&self) -> D3d11Rect {
        let left = self.x_offset as i32;
        let top = self.y_offset as i32;
        D3d11Rect {
            left,
            top,
            right: left.saturating_add(self.visible_width as i32),
            bottom: top.saturating_add(self.visible_height as i32),
        }
    }
}

/// D3D11 video context metadata (`d3d11_video_context_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d11VideoContext {
    pub format: DxgiFormat,
    pub secondary: bool,
}

impl Default for D3d11VideoContext {
    fn default() -> Self {
        Self {
            format: DxgiFormat::Nv12,
            secondary: false,
        }
    }
}

/// Surface handle referencing either an external picture surface or one of the
/// filter's intermediate `PROCESSOR_SLICES` textures.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ProcessorSurfaceId {
    Picture(u64),
    Slice(usize),
}

/// D3D11 picture backend descriptor (`picture_sys_d3d11_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d11PictureSys {
    pub resource_id: u64,
    pub slice_index: u32,
    pub processor_input: Option<u64>,
}

/// Picture wrapper combining a [`VlcFrame`], [`D3d11VideoFormat`], and
/// [`D3d11PictureSys`].
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11Picture {
    pub frame: VlcFrame,
    pub format: D3d11VideoFormat,
    pub sys: Option<D3d11PictureSys>,
}

impl D3d11Picture {
    pub fn new(frame: VlcFrame, format: D3d11VideoFormat, sys: Option<D3d11PictureSys>) -> Self {
        Self { frame, format, sys }
    }

    /// Mirrors `picture_CopyProperties(p_outpic, p_pic)` by propagating timing,
    /// flags, and sample metadata.
    pub fn copy_properties_from(&mut self, src: &Self) {
        self.frame.pts = src.frame.pts;
        self.frame.dts = src.frame.dts;
        self.frame.length = src.frame.length;
        self.frame.flags = src.frame.flags;
        self.frame.nb_samples = src.frame.nb_samples;
    }
}

/// Static specification for a float filter parameter (`add_float_with_range`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct FilterOptionSpec {
    pub name: &'static str,
    pub default_val: f32,
    pub min: f32,
    pub max: f32,
    pub short_desc: &'static str,
    pub long_desc: &'static str,
    pub safe: bool,
}

/// All five adjust filter options declared in `vlc_module_begin()`.
pub const FILTER_OPTION_SPECS: [FilterOptionSpec; 5] = [
    FilterOptionSpec {
        name: "contrast",
        default_val: 1.0,
        min: 0.0,
        max: 2.0,
        short_desc: CONT_TEXT,
        long_desc: CONT_LONGTEXT,
        safe: true,
    },
    FilterOptionSpec {
        name: "brightness",
        default_val: 1.0,
        min: 0.0,
        max: 2.0,
        short_desc: LUM_TEXT,
        long_desc: LUM_LONGTEXT,
        safe: true,
    },
    FilterOptionSpec {
        name: "hue",
        default_val: 0.0,
        min: -180.0,
        max: 180.0,
        short_desc: HUE_TEXT,
        long_desc: HUE_LONGTEXT,
        safe: true,
    },
    FilterOptionSpec {
        name: "saturation",
        default_val: 1.0,
        min: 0.0,
        max: 3.0,
        short_desc: SAT_TEXT,
        long_desc: SAT_LONGTEXT,
        safe: true,
    },
    FilterOptionSpec {
        name: "gamma",
        default_val: 1.0,
        min: 0.01,
        max: 10.0,
        short_desc: GAMMA_TEXT,
        long_desc: GAMMA_LONGTEXT,
        safe: true,
    },
];

/// Looks up the static [`FilterOptionSpec`] by variable name (`config_FindConfig`).
pub fn find_filter_option_spec(name: &str) -> Option<&'static FilterOptionSpec> {
    FILTER_OPTION_SPECS.iter().find(|spec| spec.name == name)
}

/// Configuration values passed to `D3D11OpenAdjust` (simulating `config_ChainParse`
/// + `var_CreateGetFloatCommand`).
#[derive(Debug, Clone, Default)]
pub struct FilterConfig {
    pub values: HashMap<String, f32>,
    /// Optional explicit `(min, max)` overrides; when absent, falls back to
    /// [`find_filter_option_spec`].
    pub ranges: HashMap<String, (f32, f32)>,
}

impl FilterConfig {
    pub fn with_option(mut self, name: &str, value: f32) -> Self {
        self.values.insert(name.to_owned(), value);
        self
    }

    pub fn config_bounds(&self, name: &str) -> Option<(f32, f32)> {
        self.ranges
            .get(name)
            .copied()
            .or_else(|| find_filter_option_spec(name).map(|s| (s.min, s.max)))
    }

    pub fn get_float(&self, name: &str, default_val: f32) -> f32 {
        self.values.get(name).copied().unwrap_or(default_val)
    }
}

/// Thread-safe scaled filter parameter (`struct filter_level`).
#[derive(Debug)]
pub struct FilterLevel {
    level: AtomicI32,
    pub default_val: f32,
    pub min: f32,
    pub max: f32,
    pub range: D3d11VideoProcessorFilterRange,
}

impl FilterLevel {
    pub fn new(range: D3d11VideoProcessorFilterRange) -> Self {
        Self {
            level: AtomicI32::new(range.default),
            default_val: 1.0,
            min: 0.0,
            max: 2.0,
            range,
        }
    }

    /// Computes the integer D3D11 processor delta from `val` relative to
    /// `default_val`, `min`, `max`, and `range` (`SetLevel` / `InitLevel`).
    fn compute_offset(&self, val: f32) -> i32 {
        if !val.is_finite() {
            return 0;
        }
        if val > self.default_val {
            let denom = self.max - self.default_val;
            if denom.abs() <= f32::EPSILON {
                0
            } else {
                let span = (self.range.maximum - self.range.default) as f32;
                (span * (val - self.default_val) / denom) as i32
            }
        } else if val < self.default_val {
            let denom = self.min - self.default_val;
            if denom.abs() <= f32::EPSILON {
                0
            } else {
                let span = (self.range.minimum - self.range.default) as f32;
                (span * (val - self.default_val) / denom) as i32
            }
        } else {
            0
        }
    }

    /// Initializes the filter level from module configuration (`InitLevel`).
    pub fn init_level(&mut self, cfg: &FilterConfig, name: &str, def: f32) {
        let level_offset = match cfg.config_bounds(name) {
            None => {
                self.min = 0.0;
                self.max = 2.0;
                self.default_val = 1.0;
                0
            }
            Some((cfg_min, cfg_max)) => {
                self.min = cfg_min;
                self.max = cfg_max;
                self.default_val = def;
                let val = cfg.get_float(name, def);
                self.compute_offset(val)
            }
        };
        self.level
            .store(self.range.default + level_offset, Ordering::SeqCst);
    }

    /// Updates the atomic hardware level for a new user float value (`SetLevel`).
    pub fn set_level(&self, val: f32) {
        let level_offset = self.compute_offset(val);
        self.level
            .store(self.range.default + level_offset, Ordering::SeqCst);
    }

    /// Returns the currently active D3D11 integer level.
    pub fn load(&self) -> i32 {
        self.level.load(Ordering::SeqCst)
    }

    /// Returns `true` when the active level equals `range.default`.
    pub fn is_default(&self) -> bool {
        self.load() == self.range.default
    }
}

/// Abstract backend encapsulating D3D11 VideoDevice / VideoContext / DeviceContext
/// operations invoked by `d3d11_filters.c`.
pub trait D3d11VideoProcessorBackend {
    fn create_processor(
        &mut self,
        frame_format: D3d11VideoFrameFormat,
        fmt_in: &D3d11VideoFormat,
        fmt_out: &D3d11VideoFormat,
    ) -> VlcResult<()>;

    fn check_video_processor_format(
        &self,
        format: DxgiFormat,
    ) -> VlcResult<D3d11VideoProcessorFormatSupport>;

    fn get_video_processor_caps(&self) -> VlcResult<D3d11VideoProcessorCaps>;

    fn get_video_processor_filter_range(
        &self,
        filter: D3d11VideoProcessorFilter,
    ) -> VlcResult<D3d11VideoProcessorFilterRange>;

    fn create_video_processor(&mut self) -> VlcResult<()>;

    fn create_slice_texture(&mut self, slice: usize, format: DxgiFormat, width: u32, height: u32) -> VlcResult<()>;

    fn create_processor_output_view(&mut self, slice: usize) -> VlcResult<()>;

    fn create_processor_input_view(&mut self, slice: usize) -> VlcResult<()>;

    fn release_processor_input_view(&mut self, slice: usize);

    fn release_processor_output_view(&mut self, slice: usize);

    fn release_slice_texture(&mut self, slice: usize);

    fn release_processor(&mut self);

    fn assert_processor_input(&mut self, sys: &mut D3d11PictureSys) -> VlcResult<()>;

    fn alloc_picture(
        &mut self,
        fmt_out: &D3d11VideoFormat,
        vctx_out: &D3d11VideoContext,
    ) -> VlcResult<D3d11Picture>;

    fn set_stream_filter(
        &mut self,
        stream_index: u32,
        filter: D3d11VideoProcessorFilter,
        enable: bool,
        level: i32,
    );

    fn set_stream_auto_processing_mode(&mut self, stream_index: u32, enable: bool);

    fn set_stream_source_rect(&mut self, stream_index: u32, enable: bool, rect: D3d11Rect);

    fn set_stream_dest_rect(&mut self, stream_index: u32, enable: bool, rect: D3d11Rect);

    fn video_processor_blt(
        &mut self,
        input: ProcessorSurfaceId,
        output_slice: usize,
    ) -> VlcResult<()>;

    fn copy_subresource_region(
        &mut self,
        dst_resource_id: u64,
        dst_slice: u32,
        src: ProcessorSurfaceId,
        src_slice: u32,
    );

    fn device_lock(&mut self);

    fn device_unlock(&mut self);
}

/// Recorded command emitted by [`SoftwareD3d11Backend`] for deterministic inspection.
#[derive(Debug, Clone, PartialEq)]
pub enum RecordedD3d11Op {
    SetStreamFilter {
        stream_index: u32,
        filter: D3d11VideoProcessorFilter,
        enable: bool,
        level: i32,
    },
    SetAutoProcessing {
        stream_index: u32,
        enable: bool,
    },
    SetSourceRect {
        stream_index: u32,
        rect: D3d11Rect,
    },
    SetDestRect {
        stream_index: u32,
        rect: D3d11Rect,
    },
    VideoProcessorBlt {
        input: ProcessorSurfaceId,
        output_slice: usize,
    },
    CopySubresourceRegion {
        dst_resource_id: u64,
        dst_slice: u32,
        src: ProcessorSurfaceId,
        src_slice: u32,
    },
}

/// Deterministic pure-Rust reference implementation of [`D3d11VideoProcessorBackend`]
/// modeling capability checks, slice allocation, lock balance, and command sequencing.
#[derive(Debug, Clone)]
pub struct SoftwareD3d11Backend {
    pub supported_formats: HashMap<DxgiFormat, D3d11VideoProcessorFormatSupport>,
    pub caps: D3d11VideoProcessorCaps,
    pub filter_ranges: HashMap<D3d11VideoProcessorFilter, D3d11VideoProcessorFilterRange>,
    pub processor_created: bool,
    pub video_processor_created: bool,
    pub textures: [bool; PROCESSOR_SLICES],
    pub input_views: [bool; PROCESSOR_SLICES],
    pub output_views: [bool; PROCESSOR_SLICES],
    pub fail_on_slice_output_view: Option<usize>,
    pub fail_on_blt: bool,
    pub lock_depth: usize,
    pub next_resource_id: u64,
    pub ops: Vec<RecordedD3d11Op>,
}

impl Default for SoftwareD3d11Backend {
    fn default() -> Self {
        let mut supported_formats = HashMap::new();
        let rw = D3d11VideoProcessorFormatSupport(
            D3d11VideoProcessorFormatSupport::INPUT.0 | D3d11VideoProcessorFormatSupport::OUTPUT.0,
        );
        supported_formats.insert(DxgiFormat::Nv12, rw);
        supported_formats.insert(DxgiFormat::P010, rw);
        supported_formats.insert(DxgiFormat::R8G8B8A8Unorm, rw);
        supported_formats.insert(DxgiFormat::B8G8R8A8Unorm, rw);

        let mut filter_ranges = HashMap::new();
        let default_range = D3d11VideoProcessorFilterRange {
            minimum: -100,
            maximum: 100,
            default: 0,
            multiplier: 1.0,
        };
        filter_ranges.insert(D3d11VideoProcessorFilter::Brightness, default_range);
        filter_ranges.insert(D3d11VideoProcessorFilter::Contrast, default_range);
        filter_ranges.insert(D3d11VideoProcessorFilter::Hue, D3d11VideoProcessorFilterRange {
            minimum: -180,
            maximum: 180,
            default: 0,
            multiplier: 1.0,
        });
        filter_ranges.insert(D3d11VideoProcessorFilter::Saturation, default_range);

        Self {
            supported_formats,
            caps: D3d11VideoProcessorCaps {
                filter_caps: D3d11VideoProcessorFilterCaps::NEEDED_ADJUST_CAPS,
                max_input_streams: 1,
                max_stream_states: 1,
                ..D3d11VideoProcessorCaps::default()
            },
            filter_ranges,
            processor_created: false,
            video_processor_created: false,
            textures: [false; PROCESSOR_SLICES],
            input_views: [false; PROCESSOR_SLICES],
            output_views: [false; PROCESSOR_SLICES],
            fail_on_slice_output_view: None,
            fail_on_blt: false,
            lock_depth: 0,
            next_resource_id: 100,
            ops: Vec::new(),
        }
    }
}

impl D3d11VideoProcessorBackend for SoftwareD3d11Backend {
    fn create_processor(
        &mut self,
        _frame_format: D3d11VideoFrameFormat,
        _fmt_in: &D3d11VideoFormat,
        _fmt_out: &D3d11VideoFormat,
    ) -> VlcResult<()> {
        self.processor_created = true;
        Ok(())
    }

    fn check_video_processor_format(
        &self,
        format: DxgiFormat,
    ) -> VlcResult<D3d11VideoProcessorFormatSupport> {
        self.supported_formats
            .get(&format)
            .copied()
            .ok_or_else(|| VlcError::Unsupported(dxgi_format_to_str(format).to_owned()))
    }

    fn get_video_processor_caps(&self) -> VlcResult<D3d11VideoProcessorCaps> {
        if !self.processor_created {
            return Err(VlcError::Generic("processor enumerator not created".into()));
        }
        Ok(self.caps)
    }

    fn get_video_processor_filter_range(
        &self,
        filter: D3d11VideoProcessorFilter,
    ) -> VlcResult<D3d11VideoProcessorFilterRange> {
        self.filter_ranges
            .get(&filter)
            .copied()
            .ok_or_else(|| VlcError::Unsupported(format!("filter range {filter:?}")))
    }

    fn create_video_processor(&mut self) -> VlcResult<()> {
        self.video_processor_created = true;
        Ok(())
    }

    fn create_slice_texture(
        &mut self,
        slice: usize,
        _format: DxgiFormat,
        width: u32,
        height: u32,
    ) -> VlcResult<()> {
        if slice >= PROCESSOR_SLICES || width == 0 || height == 0 {
            return Err(VlcError::InvalidArg("invalid slice texture geometry".into()));
        }
        self.textures[slice] = true;
        Ok(())
    }

    fn create_processor_output_view(&mut self, slice: usize) -> VlcResult<()> {
        if self.fail_on_slice_output_view == Some(slice) || !self.textures.get(slice).copied().unwrap_or(false) {
            return Err(VlcError::Generic("CreateVideoProcessorOutputView failed".into()));
        }
        self.output_views[slice] = true;
        Ok(())
    }

    fn create_processor_input_view(&mut self, slice: usize) -> VlcResult<()> {
        if !self.textures.get(slice).copied().unwrap_or(false) {
            return Err(VlcError::Generic("CreateVideoProcessorInputView failed".into()));
        }
        self.input_views[slice] = true;
        Ok(())
    }

    fn release_processor_input_view(&mut self, slice: usize) {
        if let Some(slot) = self.input_views.get_mut(slice) {
            *slot = false;
        }
    }

    fn release_processor_output_view(&mut self, slice: usize) {
        if let Some(slot) = self.output_views.get_mut(slice) {
            *slot = false;
        }
    }

    fn release_slice_texture(&mut self, slice: usize) {
        if let Some(slot) = self.textures.get_mut(slice) {
            *slot = false;
        }
    }

    fn release_processor(&mut self) {
        self.video_processor_created = false;
        self.processor_created = false;
    }

    fn assert_processor_input(&mut self, sys: &mut D3d11PictureSys) -> VlcResult<()> {
        if sys.processor_input.is_none() {
            sys.processor_input = Some(sys.resource_id);
        }
        Ok(())
    }

    fn alloc_picture(
        &mut self,
        fmt_out: &D3d11VideoFormat,
        _vctx_out: &D3d11VideoContext,
    ) -> VlcResult<D3d11Picture> {
        let id = self.next_resource_id;
        self.next_resource_id += 1;
        Ok(D3d11Picture::new(
            VlcFrame::new(Vec::new()),
            fmt_out.clone(),
            Some(D3d11PictureSys {
                resource_id: id,
                slice_index: 0,
                processor_input: Some(id),
            }),
        ))
    }

    fn set_stream_filter(
        &mut self,
        stream_index: u32,
        filter: D3d11VideoProcessorFilter,
        enable: bool,
        level: i32,
    ) {
        self.ops.push(RecordedD3d11Op::SetStreamFilter {
            stream_index,
            filter,
            enable,
            level,
        });
    }

    fn set_stream_auto_processing_mode(&mut self, stream_index: u32, enable: bool) {
        self.ops.push(RecordedD3d11Op::SetAutoProcessing {
            stream_index,
            enable,
        });
    }

    fn set_stream_source_rect(&mut self, stream_index: u32, _enable: bool, rect: D3d11Rect) {
        self.ops
            .push(RecordedD3d11Op::SetSourceRect { stream_index, rect });
    }

    fn set_stream_dest_rect(&mut self, stream_index: u32, _enable: bool, rect: D3d11Rect) {
        self.ops
            .push(RecordedD3d11Op::SetDestRect { stream_index, rect });
    }

    fn video_processor_blt(
        &mut self,
        input: ProcessorSurfaceId,
        output_slice: usize,
    ) -> VlcResult<()> {
        if self.fail_on_blt {
            return Err(VlcError::Generic("VideoProcessorBlt failed".into()));
        }
        self.ops.push(RecordedD3d11Op::VideoProcessorBlt {
            input,
            output_slice,
        });
        Ok(())
    }

    fn copy_subresource_region(
        &mut self,
        dst_resource_id: u64,
        dst_slice: u32,
        src: ProcessorSurfaceId,
        src_slice: u32,
    ) {
        self.ops.push(RecordedD3d11Op::CopySubresourceRegion {
            dst_resource_id,
            dst_slice,
            src,
            src_slice,
        });
    }

    fn device_lock(&mut self) {
        self.lock_depth += 1;
    }

    fn device_unlock(&mut self) {
        self.lock_depth = self.lock_depth.saturating_sub(1);
    }
}

/// Active state for the Direct3D11 adjust video filter (`filter_sys_t` +
/// attached `filter_t` format/context state).
#[derive(Debug)]
pub struct D3d11AdjustFilter<B: D3d11VideoProcessorBackend> {
    pub gamma: f32,
    pub brightness: FilterLevel,
    pub contrast: FilterLevel,
    pub hue: FilterLevel,
    pub saturation: FilterLevel,
    pub fmt_out: D3d11VideoFormat,
    pub vctx_out: D3d11VideoContext,
    pub backend: B,
    proc_input_ready: [bool; PROCESSOR_SLICES],
    proc_output_ready: [bool; PROCESSOR_SLICES],
    out_texture_ready: [bool; PROCESSOR_SLICES],
    closed: bool,
}

impl<B: D3d11VideoProcessorBackend> D3d11AdjustFilter<B> {
    /// Opens and validates the Direct3D11 adjust filter (`D3D11OpenAdjust`).
    pub fn open_adjust(
        mut backend: B,
        fmt_in: &D3d11VideoFormat,
        fmt_out: &D3d11VideoFormat,
        vctx_in: Option<&D3d11VideoContext>,
        cfg: &FilterConfig,
    ) -> VlcResult<Self> {
        if !is_d3d11_opaque(fmt_in.chroma) {
            return Err(VlcError::Unsupported("input chroma is not D3D11 opaque".into()));
        }
        let vctx = vctx_in.ok_or_else(|| VlcError::Generic("missing D3D11 video context".into()))?;
        if !fmt_in.is_similar(fmt_out) {
            return Err(VlcError::Generic("input and output formats are not similar".into()));
        }

        let format = vctx.format;
        let mut proc_input_ready = [false; PROCESSOR_SLICES];
        let mut proc_output_ready = [false; PROCESSOR_SLICES];
        let mut out_texture_ready = [false; PROCESSOR_SLICES];

        backend.device_lock();

        let init_result = (|| -> VlcResult<(f32, FilterLevel, FilterLevel, FilterLevel, FilterLevel)> {
            backend.create_processor(D3d11VideoFrameFormat::Progressive, fmt_out, fmt_out)?;

            let flags = backend.check_video_processor_format(format)?;
            let needed_fmt = D3d11VideoProcessorFormatSupport(
                D3d11VideoProcessorFormatSupport::INPUT.0
                    | D3d11VideoProcessorFormatSupport::OUTPUT.0,
            );
            if !flags.contains(needed_fmt) {
                return Err(VlcError::Unsupported(format!(
                    "input/output {} is not supported",
                    dxgi_format_to_str(format)
                )));
            }

            let processor_caps = backend.get_video_processor_caps()?;
            if !processor_caps
                .filter_caps
                .contains(D3d11VideoProcessorFilterCaps::NEEDED_ADJUST_CAPS)
            {
                let missing = processor_caps
                    .filter_caps
                    .missing(D3d11VideoProcessorFilterCaps::NEEDED_ADJUST_CAPS);
                return Err(VlcError::Unsupported(format!(
                    "missing capabilities 0x{missing:x}"
                )));
            }

            let mut brightness = FilterLevel::new(
                backend.get_video_processor_filter_range(D3d11VideoProcessorFilter::Brightness)?,
            );
            let mut contrast = FilterLevel::new(
                backend.get_video_processor_filter_range(D3d11VideoProcessorFilter::Contrast)?,
            );
            let mut hue = FilterLevel::new(
                backend.get_video_processor_filter_range(D3d11VideoProcessorFilter::Hue)?,
            );
            let mut saturation = FilterLevel::new(
                backend.get_video_processor_filter_range(D3d11VideoProcessorFilter::Saturation)?,
            );

            contrast.init_level(cfg, "contrast", 1.0);
            brightness.init_level(cfg, "brightness", 1.0);
            hue.init_level(cfg, "hue", 0.0);
            saturation.init_level(cfg, "saturation", 1.0);
            let gamma = cfg.get_float("gamma", 1.0);

            backend.create_video_processor()?;

            for (i, tex_slot) in out_texture_ready.iter_mut().enumerate() {
                backend.create_slice_texture(i, format, fmt_out.width, fmt_out.height)?;
                *tex_slot = true;
            }

            for i in 0..PROCESSOR_SLICES {
                backend.create_processor_output_view(i)?;
                proc_output_ready[i] = true;
                backend.create_processor_input_view(i)?;
                proc_input_ready[i] = true;
            }

            Ok((gamma, brightness, contrast, hue, saturation))
        })();

        match init_result {
            Ok((gamma, brightness, contrast, hue, saturation)) => {
                backend.device_unlock();
                Ok(Self {
                    gamma,
                    brightness,
                    contrast,
                    hue,
                    saturation,
                    fmt_out: fmt_out.clone(),
                    vctx_out: *vctx,
                    backend,
                    proc_input_ready,
                    proc_output_ready,
                    out_texture_ready,
                    closed: false,
                })
            }
            Err(err) => {
                for i in 0..PROCESSOR_SLICES {
                    if proc_input_ready[i] {
                        backend.release_processor_input_view(i);
                    }
                    if proc_output_ready[i] {
                        backend.release_processor_output_view(i);
                    }
                    if out_texture_ready[i] {
                        backend.release_slice_texture(i);
                    }
                }
                backend.release_processor();
                backend.device_unlock();
                Err(err)
            }
        }
    }

    /// Applies a single D3D11 video processor filter if its active level differs
    /// from the hardware default (`ApplyFilter`).
    fn apply_filter(
        backend: &mut B,
        filter: D3d11VideoProcessorFilter,
        level_state: &FilterLevel,
        input: ProcessorSurfaceId,
        output_slice: usize,
        fmt: &D3d11VideoFormat,
    ) -> bool {
        let level = level_state.load();
        if level == level_state.range.default {
            return false;
        }

        backend.set_stream_filter(0, filter, true, level);
        backend.set_stream_auto_processing_mode(0, false);

        let src_rect = fmt.visible_rect();
        backend.set_stream_source_rect(0, true, src_rect);
        backend.set_stream_dest_rect(0, true, src_rect);

        backend.video_processor_blt(input, output_slice).is_ok()
    }

    /// Processes a single D3D11 picture through Contrast -> Brightness -> Hue ->
    /// Saturation using the 2-slice ping-pong chain (`Filter`).
    pub fn filter_picture(&mut self, mut pic: D3d11Picture) -> VlcResult<D3d11Picture> {
        let src_sys = pic
            .sys
            .as_mut()
            .ok_or_else(|| VlcError::Generic("missing source D3D11 picture sys".into()))?;
        self.backend.assert_processor_input(src_sys)?;

        let src_resource_id = src_sys.resource_id;
        let src_slice_index = src_sys.slice_index;
        let src_input = ProcessorSurfaceId::Picture(
            src_sys.processor_input.unwrap_or(src_resource_id),
        );

        let mut out_pic = self.backend.alloc_picture(&self.fmt_out, &self.vctx_out)?;
        let out_sys = out_pic
            .sys
            .ok_or_else(|| VlcError::Generic("missing output D3D11 picture sys".into()))?;

        out_pic.copy_properties_from(&pic);

        let inputs: [ProcessorSurfaceId; 4] = [
            src_input,
            ProcessorSurfaceId::Slice(0),
            ProcessorSurfaceId::Slice(1),
            ProcessorSurfaceId::Slice(0),
        ];
        let outputs: [usize; 4] = [0, 1, 0, 1];

        self.backend.device_lock();

        let mut idx: usize = 0;
        let mut count: usize = 0;

        let stages = [
            (D3d11VideoProcessorFilter::Contrast, &self.contrast),
            (D3d11VideoProcessorFilter::Brightness, &self.brightness),
            (D3d11VideoProcessorFilter::Hue, &self.hue),
            (D3d11VideoProcessorFilter::Saturation, &self.saturation),
        ];

        for (filter_kind, level_state) in stages {
            if Self::apply_filter(
                &mut self.backend,
                filter_kind,
                level_state,
                inputs[idx],
                outputs[idx],
                &self.fmt_out,
            ) {
                idx += 1;
                count += 1;
            }
        }

        if count == 0 {
            self.backend.copy_subresource_region(
                out_sys.resource_id,
                out_sys.slice_index,
                ProcessorSurfaceId::Picture(src_resource_id),
                src_slice_index,
            );
        } else {
            let final_slice = outputs[idx - 1];
            self.backend.copy_subresource_region(
                out_sys.resource_id,
                out_sys.slice_index,
                ProcessorSurfaceId::Slice(final_slice),
                0,
            );
        }

        self.backend.device_unlock();

        Ok(out_pic)
    }

    /// Handles live parameter updates (`AdjustCallback`).
    pub fn adjust_callback(&mut self, var_name: &str, new_val: &VlcValue) -> VlcResult<()> {
        let VlcValue::Float(val) = *new_val else {
            return Err(VlcError::BadVar);
        };
        match var_name {
            "contrast" => self.contrast.set_level(val),
            "brightness" => self.brightness.set_level(val),
            "hue" => self.hue.set_level(val),
            "saturation" => self.saturation.set_level(val),
            "gamma" => self.gamma = val,
            _ => return Err(VlcError::NoVar),
        }
        Ok(())
    }

    /// Releases all D3D11 views, slice textures, and processor resources (`D3D11CloseAdjust`).
    pub fn close(mut self) -> B {
        self.release_inner();
        self.backend
    }

    fn release_inner(&mut self) {
        if self.closed {
            return;
        }
        for i in 0..PROCESSOR_SLICES {
            if self.proc_input_ready[i] {
                self.backend.release_processor_input_view(i);
                self.proc_input_ready[i] = false;
            }
            if self.proc_output_ready[i] {
                self.backend.release_processor_output_view(i);
                self.proc_output_ready[i] = false;
            }
            if self.out_texture_ready[i] {
                self.backend.release_slice_texture(i);
                self.out_texture_ready[i] = false;
            }
        }
        self.backend.release_processor();
        self.closed = true;
    }
}

/// Entry registered in `vlc_chroma_conv_vec` by `ProbeChroma`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChromaConvEntry {
    pub cost: f32,
    pub in_chroma: VlcFourcc,
    pub out_chromas: Vec<VlcFourcc>,
}

/// Helper mirroring `vlc_chroma_conv_add_in_outlist`.
pub fn vlc_chroma_conv_add_in_outlist(
    vec: &mut Vec<ChromaConvEntry>,
    cost: f32,
    in_chroma: VlcFourcc,
    out_chromas: &[VlcFourcc],
) {
    vec.push(ChromaConvEntry {
        cost,
        in_chroma,
        out_chromas: out_chromas.to_vec(),
    });
}

/// Populates supported GPU<->CPU chroma conversions for D3D11 (`ProbeChroma`).
pub fn probe_chroma(vec: &mut Vec<ChromaConvEntry>) {
    const OUT_GPU_CHROMAS: [VlcFourcc; 2] =
        [VLC_CODEC_D3D11_OPAQUE, VLC_CODEC_D3D11_OPAQUE_10B];

    vlc_chroma_conv_add_in_outlist(
        vec,
        1.1,
        VLC_CODEC_D3D11_OPAQUE,
        &[VLC_CODEC_I420, VLC_CODEC_YV12, VLC_CODEC_NV12],
    );
    vlc_chroma_conv_add_in_outlist(
        vec,
        1.1,
        VLC_CODEC_D3D11_OPAQUE_10B,
        &[VLC_CODEC_I420_10L, VLC_CODEC_P010],
    );
    vlc_chroma_conv_add_in_outlist(vec, 1.1, VLC_CODEC_D3D11_OPAQUE_RGBA, &[VLC_CODEC_RGBA]);
    vlc_chroma_conv_add_in_outlist(vec, 1.1, VLC_CODEC_D3D11_OPAQUE_BGRA, &[VLC_CODEC_BGRA]);

    vlc_chroma_conv_add_in_outlist(vec, 1.1, VLC_CODEC_I420, &OUT_GPU_CHROMAS);
    vlc_chroma_conv_add_in_outlist(vec, 1.1, VLC_CODEC_I420_10L, &OUT_GPU_CHROMAS);
    vlc_chroma_conv_add_in_outlist(vec, 1.1, VLC_CODEC_YV12, &OUT_GPU_CHROMAS);
    vlc_chroma_conv_add_in_outlist(vec, 1.1, VLC_CODEC_NV12, &OUT_GPU_CHROMAS);
    vlc_chroma_conv_add_in_outlist(vec, 1.1, VLC_CODEC_P010, &OUT_GPU_CHROMAS);
}

/// Submodule capability classification mirroring `vlc_module_begin`..`vlc_module_end`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum D3d11SubmoduleKind {
    DeinterlaceFilter,
    VideoConverter,
    DecoderDevice,
    VideoDecoder,
    ChromaConvProbe,
}

/// Descriptor for a submodule registered by `d3d11_filters.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d11SubmoduleDescriptor {
    pub description: Option<&'static str>,
    pub kind: D3d11SubmoduleKind,
    pub capability: &'static str,
    pub score: i32,
    pub subcategory: Option<&'static str>,
    pub shortcut: Option<&'static str>,
    pub open_symbol: &'static str,
    pub close_symbol: Option<&'static str>,
}

/// Top-level VLC module descriptor mirroring `vlc_module_begin()` in
/// `modules/hw/d3d11/d3d11_filters.c`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct D3d11ModuleDescriptor {
    pub description: &'static str,
    pub subcategory: &'static str,
    pub shortcut: &'static str,
    pub open_symbol: &'static str,
    pub close_symbol: &'static str,
    pub options: &'static [FilterOptionSpec],
    pub submodules: &'static [D3d11SubmoduleDescriptor],
}

/// Static module descriptor table matching `d3d11_filters.c`.
pub const D3D11_FILTER_MODULE_DESCRIPTOR: D3d11ModuleDescriptor = D3d11ModuleDescriptor {
    description: "Direct3D11 adjust filter",
    subcategory: "SUBCAT_VIDEO_VFILTER",
    shortcut: "adjust",
    open_symbol: "D3D11OpenAdjust",
    close_symbol: "D3D11CloseAdjust",
    options: &FILTER_OPTION_SPECS,
    submodules: &[
        D3d11SubmoduleDescriptor {
            description: Some("Direct3D11 deinterlace filter"),
            kind: D3d11SubmoduleKind::DeinterlaceFilter,
            capability: "video filter",
            score: 0,
            subcategory: None,
            shortcut: None,
            open_symbol: "D3D11OpenDeinterlace",
            close_symbol: None,
        },
        D3d11SubmoduleDescriptor {
            description: None,
            kind: D3d11SubmoduleKind::VideoConverter,
            capability: "video converter",
            score: 10,
            subcategory: None,
            shortcut: None,
            open_symbol: "D3D11OpenConverter",
            close_symbol: None,
        },
        D3d11SubmoduleDescriptor {
            description: None,
            kind: D3d11SubmoduleKind::VideoConverter,
            capability: "video converter",
            score: 10,
            subcategory: None,
            shortcut: None,
            open_symbol: "D3D11OpenCPUConverter",
            close_symbol: None,
        },
        D3d11SubmoduleDescriptor {
            description: Some("Direct3D11"),
            kind: D3d11SubmoduleKind::DecoderDevice,
            capability: "decoder device",
            score: 20,
            subcategory: None,
            shortcut: None,
            open_symbol: "D3D11OpenDecoderDeviceW8",
            close_symbol: None,
        },
        D3d11SubmoduleDescriptor {
            description: Some("Direct3D11"),
            kind: D3d11SubmoduleKind::DecoderDevice,
            capability: "decoder device",
            score: 8,
            subcategory: None,
            shortcut: Some("d3d11"),
            open_symbol: "D3D11OpenDecoderDeviceAny",
            close_symbol: None,
        },
        D3d11SubmoduleDescriptor {
            description: None,
            kind: D3d11SubmoduleKind::VideoDecoder,
            capability: "video decoder",
            score: 90,
            subcategory: Some("SUBCAT_INPUT_VCODEC"),
            shortcut: None,
            open_symbol: "D3D11OpenBlockDecoder",
            close_symbol: Some("D3D11CloseBlockDecoder"),
        },
        D3d11SubmoduleDescriptor {
            description: None,
            kind: D3d11SubmoduleKind::ChromaConvProbe,
            capability: "chroma conv probe",
            score: 0,
            subcategory: None,
            shortcut: None,
            open_symbol: "ProbeChroma",
            close_symbol: None,
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_video_format() -> D3d11VideoFormat {
        D3d11VideoFormat {
            chroma: VLC_CODEC_D3D11_OPAQUE,
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
        }
    }

    fn sample_picture(resource_id: u64, pts: VlcTick) -> D3d11Picture {
        let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
        frame.pts = pts;
        frame.dts = pts - 10;
        frame.flags = 0x5;
        D3d11Picture::new(
            frame,
            sample_video_format(),
            Some(D3d11PictureSys {
                resource_id,
                slice_index: 3,
                processor_input: None,
            }),
        )
    }

    #[test]
    fn test_filter_level_init_and_set_scaling() {
        let range = D3d11VideoProcessorFilterRange {
            minimum: -50,
            maximum: 150,
            default: 10,
            multiplier: 1.0,
        };
        let mut level = FilterLevel::new(range);
        let cfg = FilterConfig::default().with_option("contrast", 1.5);
        level.init_level(&cfg, "contrast", 1.0);
        // (150 - 10) * (1.5 - 1.0) / (2.0 - 1.0) = 70 -> 10 + 70 = 80
        assert_eq!(level.load(), 80);

        level.set_level(0.5);
        // (-50 - 10) * (0.5 - 1.0) / (0.0 - 1.0) = -30 -> 10 - 30 = -20
        assert_eq!(level.load(), -20);

        level.set_level(1.0);
        assert!(level.is_default());
        assert_eq!(level.load(), 10);

        // Missing config option falls back to [0.0, 2.0] with default 1.0.
        level.init_level(&FilterConfig::default(), "unknown_opt", 1.0);
        assert_eq!(level.min, 0.0);
        assert_eq!(level.max, 2.0);
        assert_eq!(level.default_val, 1.0);
        assert_eq!(level.load(), 10);
    }

    #[test]
    fn test_open_adjust_validation_and_rollback() {
        let fmt = sample_video_format();
        let vctx = D3d11VideoContext {
            format: DxgiFormat::Nv12,
            secondary: false,
        };

        // Non-opaque chroma rejected.
        let mut bad_fmt = fmt.clone();
        bad_fmt.chroma = VLC_CODEC_NV12;
        assert!(D3d11AdjustFilter::open_adjust(
            SoftwareD3d11Backend::default(),
            &bad_fmt,
            &bad_fmt,
            Some(&vctx),
            &FilterConfig::default(),
        )
        .is_err());

        // Missing video context rejected.
        assert!(D3d11AdjustFilter::open_adjust(
            SoftwareD3d11Backend::default(),
            &fmt,
            &fmt,
            None,
            &FilterConfig::default(),
        )
        .is_err());

        // Partial view creation failure cleans up resources and unlocks device.
        let mut failing_backend = SoftwareD3d11Backend::default();
        failing_backend.fail_on_slice_output_view = Some(1);
        let err = D3d11AdjustFilter::open_adjust(
            failing_backend,
            &fmt,
            &fmt,
            Some(&vctx),
            &FilterConfig::default(),
        );
        assert!(err.is_err());
    }

    #[test]
    fn test_filter_ping_pong_and_passthrough() {
        let fmt = sample_video_format();
        let vctx = D3d11VideoContext {
            format: DxgiFormat::Nv12,
            secondary: false,
        };
        let mut filter = D3d11AdjustFilter::open_adjust(
            SoftwareD3d11Backend::default(),
            &fmt,
            &fmt,
            Some(&vctx),
            &FilterConfig::default(),
        )
        .expect("open_adjust should succeed");

        // All defaults -> passthrough copy directly from source picture.
        let out_pass = filter
            .filter_picture(sample_picture(42, vlc_tick_from_ms(100)))
            .expect("passthrough filter_picture should succeed");
        assert_eq!(out_pass.frame.pts, vlc_tick_from_ms(100));
        assert_eq!(out_pass.frame.flags, 0x5);
        assert_eq!(
            filter.backend.ops,
            vec![RecordedD3d11Op::CopySubresourceRegion {
                dst_resource_id: 100,
                dst_slice: 0,
                src: ProcessorSurfaceId::Picture(42),
                src_slice: 3,
            }]
        );

        // Enable 3 filters (contrast, hue, saturation) -> ping-pong across slices 0, 1, 0.
        filter.backend.ops.clear();
        filter
            .adjust_callback("contrast", &VlcValue::Float(1.5))
            .unwrap();
        filter
            .adjust_callback("hue", &VlcValue::Float(90.0))
            .unwrap();
        filter
            .adjust_callback("saturation", &VlcValue::Float(2.0))
            .unwrap();

        let _ = filter
            .filter_picture(sample_picture(77, vlc_tick_from_ms(200)))
            .expect("3-stage filter_picture should succeed");

        let blts: Vec<(ProcessorSurfaceId, usize)> = filter
            .backend
            .ops
            .iter()
            .filter_map(|op| match op {
                RecordedD3d11Op::VideoProcessorBlt {
                    input,
                    output_slice,
                } => Some((*input, *output_slice)),
                _ => None,
            })
            .collect();
        assert_eq!(
            blts,
            vec![
                (ProcessorSurfaceId::Picture(77), 0),
                (ProcessorSurfaceId::Slice(0), 1),
                (ProcessorSurfaceId::Slice(1), 0),
            ]
        );
        assert_eq!(
            filter.backend.ops.last(),
            Some(&RecordedD3d11Op::CopySubresourceRegion {
                dst_resource_id: 101,
                dst_slice: 0,
                src: ProcessorSurfaceId::Slice(0),
                src_slice: 0,
            })
        );
        assert_eq!(filter.backend.lock_depth, 0);

        // Enable all 4 filters (+ brightness) -> ping-pong across slices 0, 1, 0, 1.
        filter.backend.ops.clear();
        filter
            .adjust_callback("brightness", &VlcValue::Float(1.25))
            .unwrap();
        let _ = filter
            .filter_picture(sample_picture(88, vlc_tick_from_ms(300)))
            .expect("4-stage filter_picture should succeed");
        let blts_4: Vec<(ProcessorSurfaceId, usize)> = filter
            .backend
            .ops
            .iter()
            .filter_map(|op| match op {
                RecordedD3d11Op::VideoProcessorBlt {
                    input,
                    output_slice,
                } => Some((*input, *output_slice)),
                _ => None,
            })
            .collect();
        assert_eq!(
            blts_4,
            vec![
                (ProcessorSurfaceId::Picture(88), 0),
                (ProcessorSurfaceId::Slice(0), 1),
                (ProcessorSurfaceId::Slice(1), 0),
                (ProcessorSurfaceId::Slice(0), 1),
            ]
        );
        assert_eq!(
            filter.backend.ops.last(),
            Some(&RecordedD3d11Op::CopySubresourceRegion {
                dst_resource_id: 102,
                dst_slice: 0,
                src: ProcessorSurfaceId::Slice(1),
                src_slice: 0,
            })
        );
        assert_eq!(filter.backend.lock_depth, 0);

        let closed_backend = filter.close();
        assert!(!closed_backend.processor_created);
        assert_eq!(closed_backend.textures, [false, false]);
    }

    #[test]
    fn test_probe_chroma_and_module_descriptors() {
        let mut chromas = Vec::new();
        probe_chroma(&mut chromas);
        assert_eq!(chromas.len(), 9);
        assert!(chromas.iter().all(|c| (c.cost - 1.1).abs() < 1e-6));
        assert_eq!(chromas[0].in_chroma, VLC_CODEC_D3D11_OPAQUE);
        assert_eq!(
            chromas[0].out_chromas,
            vec![VLC_CODEC_I420, VLC_CODEC_YV12, VLC_CODEC_NV12]
        );
        assert_eq!(chromas[8].in_chroma, VLC_CODEC_P010);
        assert_eq!(
            chromas[8].out_chromas,
            vec![VLC_CODEC_D3D11_OPAQUE, VLC_CODEC_D3D11_OPAQUE_10B]
        );

        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_ALPHA));
        assert!(!is_d3d11_opaque(VLC_CODEC_NV12));
        assert_eq!(D3D11_FILTER_MODULE_DESCRIPTOR.submodules.len(), 7);
        assert_eq!(D3D11_FILTER_MODULE_DESCRIPTOR.options.len(), 5);
    }
}
