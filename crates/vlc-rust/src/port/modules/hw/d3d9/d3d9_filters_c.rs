//! Pure-Rust port of `videolan/vlc` `modules/hw/d3d9/d3d9_filters.c`.
//!
//! Direct3D9 / DXVA2 hardware video adjustment filter callbacks, ProcAmp level
//! mapping, surface allocation/blitting pipeline, chroma conversion probe table,
//! and module/submodule descriptors.
//!
//! Upstream provenance:
//! - File: `modules/hw/d3d9/d3d9_filters.c`
//! - Copyright (C) 2017 VLC authors, VideoLAN and VideoLabs
//! - Authors: Steve Lhomme <robux4@gmail.com>
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Upstream VLC FourCC chroma codes used by D3D9 filters
// ---------------------------------------------------------------------------

pub const VLC_CODEC_D3D9_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DXA9");
pub const VLC_CODEC_D3D9_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DXA0");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");

// ---------------------------------------------------------------------------
// Option labels and help strings
// ---------------------------------------------------------------------------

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

pub const PPSZ_FILTER_OPTIONS: &[&str] = &["contrast", "brightness", "hue", "saturation", "gamma"];

// ---------------------------------------------------------------------------
// DXVA2 / D3D9 constants and data types
// ---------------------------------------------------------------------------

pub const DXVA2_PROCAMP_NONE: u32 = 0x0000;
pub const DXVA2_PROCAMP_BRIGHTNESS: u32 = 0x0001;
pub const DXVA2_PROCAMP_CONTRAST: u32 = 0x0002;
pub const DXVA2_PROCAMP_HUE: u32 = 0x0004;
pub const DXVA2_PROCAMP_SATURATION: u32 = 0x0008;
pub const DXVA2_PROCAMP_MASK: u32 =
    DXVA2_PROCAMP_BRIGHTNESS | DXVA2_PROCAMP_CONTRAST | DXVA2_PROCAMP_HUE | DXVA2_PROCAMP_SATURATION;

/// 128-bit GUID representation for DXVA2 video processor device identifiers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Dxva2Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Dxva2Guid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self { data1, data2, data3, data4 }
    }
}

/// 16.16 fixed-point representation (`DXVA2_Fixed32`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2Fixed32 {
    pub ll: i32,
}

impl Dxva2Fixed32 {
    pub const fn from_raw(ll: i32) -> Self {
        Self { ll }
    }

    pub const fn from_parts(value: i16, fraction: u16) -> Self {
        Self { ll: ((value as i32) << 16) | (fraction as i32) }
    }

    pub const fn value(self) -> i16 {
        (self.ll >> 16) as i16
    }

    pub const fn fraction(self) -> u16 {
        self.ll as u16
    }

    /// Mirrors `DXVA2_Fixed32OpaqueAlpha()` (`{ Value = 1, Fraction = 0 }`).
    pub const fn opaque_alpha() -> Self {
        Self::from_parts(1, 0)
    }

    pub fn from_f32(v: f32) -> Self {
        Self { ll: (v * 65536.0) as i32 }
    }

    pub fn to_f32(self) -> f32 {
        self.ll as f32 / 65536.0
    }
}

/// DXVA2 ProcAmp value range (`DXVA2_ValueRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2ValueRange {
    pub min_value: Dxva2Fixed32,
    pub max_value: Dxva2Fixed32,
    pub default_value: Dxva2Fixed32,
    pub step_size: Dxva2Fixed32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum Dxva2SampleFormat {
    #[default]
    Unknown = 0,
    ProgressiveFrame = 2,
    FieldInterleavedEvenFirst = 3,
    FieldInterleavedOddFirst = 4,
    FieldSingleEven = 5,
    FieldSingleOdd = 6,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2ExtendedFormat {
    pub sample_format: Dxva2SampleFormat,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3dRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3dFormat {
    #[default]
    Unknown,
    X8R8G8B8,
    A8R8G8B8,
    Nv12,
    P010,
    Custom(u32),
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3dPool {
    #[default]
    Default,
    Managed,
    SystemMem,
    Scratch,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3dTextureFilterType {
    #[default]
    None,
    Point,
    Linear,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Dxva2SurfaceType {
    DecoderRenderTarget = 0,
    #[default]
    VideoProcessorRenderTarget = 1,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3dSurfaceDesc {
    pub width: u32,
    pub height: u32,
    pub format: D3dFormat,
    pub pool: D3dPool,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2AyuvSample16 {
    pub cr: u16,
    pub cb: u16,
    pub y: u16,
    pub alpha: u16,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2ProcAmpValues {
    pub brightness: Dxva2Fixed32,
    pub contrast: Dxva2Fixed32,
    pub hue: Dxva2Fixed32,
    pub saturation: Dxva2Fixed32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2VideoDesc {
    pub sample_width: u32,
    pub sample_height: u32,
    pub sample_format: Dxva2ExtendedFormat,
    pub format: D3dFormat,
    pub input_sample_freq: VlcRational,
    pub output_frame_freq: VlcRational,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2VideoProcessorCaps {
    pub proc_amp_control_caps: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Dxva2VideoSample {
    pub start: i64,
    pub end: i64,
    pub sample_format: Dxva2ExtendedFormat,
    pub src_surface_id: u64,
    pub src_rect: D3dRect,
    pub dst_rect: D3dRect,
    pub planar_alpha: Dxva2Fixed32,
    pub sample_data: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Dxva2VideoProcessBltParams {
    pub target_frame: i64,
    pub target_rect: D3dRect,
    pub background_color: Dxva2AyuvSample16,
    pub dest_format: Dxva2ExtendedFormat,
    pub proc_amp_values: Dxva2ProcAmpValues,
    pub alpha: Dxva2Fixed32,
    pub dest_data: u32,
}

// ---------------------------------------------------------------------------
// Safe D3D9 / DXVA2 device & surface abstractions
// ---------------------------------------------------------------------------

pub trait D3d9Surface: Send {
    fn id(&self) -> u64;
    fn desc(&self) -> VlcResult<D3dSurfaceDesc>;
}

pub trait D3d9VideoProcessor: Send {
    fn video_process_blt(
        &mut self,
        render_target: &dyn D3d9Surface,
        params: &Dxva2VideoProcessBltParams,
        samples: &[Dxva2VideoSample],
    ) -> VlcResult<()>;
}

pub trait D3d9VideoProcessorService: Send {
    fn get_video_processor_device_guids(
        &self,
        desc: &Dxva2VideoDesc,
    ) -> VlcResult<Vec<Dxva2Guid>>;

    fn get_video_processor_caps(
        &self,
        guid: &Dxva2Guid,
        desc: &Dxva2VideoDesc,
        format: D3dFormat,
    ) -> VlcResult<Dxva2VideoProcessorCaps>;

    fn get_proc_amp_range(
        &self,
        guid: &Dxva2Guid,
        desc: &Dxva2VideoDesc,
        format: D3dFormat,
        proc_amp_cap: u32,
    ) -> VlcResult<Dxva2ValueRange>;

    fn create_video_processor(
        &mut self,
        guid: &Dxva2Guid,
        desc: &Dxva2VideoDesc,
        format: D3dFormat,
        max_sub_streams: u32,
    ) -> VlcResult<Box<dyn D3d9VideoProcessor>>;

    #[allow(clippy::too_many_arguments)]
    fn create_surface(
        &mut self,
        width: u32,
        height: u32,
        back_buffers: u32,
        format: D3dFormat,
        pool: D3dPool,
        usage: u32,
        surface_type: Dxva2SurfaceType,
    ) -> VlcResult<Box<dyn D3d9Surface>>;
}

pub trait D3d9Device: Send {
    fn create_offscreen_plain_surface(
        &mut self,
        width: u32,
        height: u32,
        format: D3dFormat,
        pool: D3dPool,
    ) -> VlcResult<Box<dyn D3d9Surface>>;

    fn stretch_rect(
        &mut self,
        src: &dyn D3d9Surface,
        src_rect: Option<&D3dRect>,
        dst: &dyn D3d9Surface,
        dst_rect: Option<&D3dRect>,
        filter: D3dTextureFilterType,
    ) -> VlcResult<()>;

    fn create_video_processor_service(&mut self) -> VlcResult<Box<dyn D3d9VideoProcessorService>>;
}

// ---------------------------------------------------------------------------
// Video format, context, and picture types
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

impl VideoFormat {
    /// Mirrors `video_format_IsSimilar` for the fields inspected by the D3D9 adjust filter.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.chroma == other.chroma && self.width == other.width && self.height == other.height
    }
}

#[derive(Clone)]
pub struct D3d9VideoContext {
    pub format: D3dFormat,
    pub device: Arc<Mutex<Box<dyn D3d9Device>>>,
}

pub struct D3d9Picture {
    pub frame: VlcFrame,
    pub format: VideoFormat,
    pub surface: Option<Box<dyn D3d9Surface>>,
    pub vctx: Option<D3d9VideoContext>,
}

impl D3d9Picture {
    pub fn new(format: VideoFormat) -> Self {
        Self {
            frame: VlcFrame::new(Vec::new()),
            format,
            surface: None,
            vctx: None,
        }
    }

    /// Mirrors `picture_CopyProperties`.
    pub fn copy_properties(&mut self, src: &Self) {
        self.frame.pts = src.frame.pts;
        self.frame.dts = src.frame.dts;
        self.frame.length = src.frame.length;
        self.frame.flags = src.frame.flags;
        self.frame.nb_samples = src.frame.nb_samples;
    }
}

// ---------------------------------------------------------------------------
// ProcAmp FilterLevel state & scaling logic
// ---------------------------------------------------------------------------

/// Port of `struct filter_level` with atomic level updates.
pub struct FilterLevel {
    pub level: AtomicI32,
    pub default_val: f32,
    pub min: f32,
    pub max: f32,
    pub range: Dxva2ValueRange,
}

impl FilterLevel {
    pub fn new(default_val: f32, min: f32, max: f32, range: Dxva2ValueRange) -> Self {
        Self {
            level: AtomicI32::new(range.default_value.ll),
            default_val,
            min,
            max,
            range,
        }
    }

    pub fn load(&self) -> i32 {
        self.level.load(Ordering::Relaxed)
    }

    pub fn set(&self, val: f32) {
        let mapped = store_level(self, &self.range, val);
        self.level.store(mapped, Ordering::Relaxed);
    }

    pub fn init(&mut self, name: &str, def: f32, options: &HashMap<String, f32>) {
        let (min, max) = option_bounds(name).unwrap_or((0.0, 2.0));
        self.min = min;
        self.max = max;
        self.default_val = def;

        let val = options.get(name).copied().unwrap_or(def);
        let mapped = store_level(self, &self.range, val);
        self.level = AtomicI32::new(mapped);
    }
}

/// Port of `StoreLevel`: maps a VLC user-facing float value (`min..max`, centered
/// at `default_val`) into a DXVA2 `LONG` fixed-point value within `dxva_range`.
pub fn store_level(range: &FilterLevel, dxva_range: &Dxva2ValueRange, val: f32) -> i32 {
    let level = if val > range.default_val {
        let denom = (range.max - range.default_val) as f64;
        if denom == 0.0 {
            0
        } else {
            let num = (dxva_range.max_value.ll as f64 - dxva_range.default_value.ll as f64)
                * (val as f64 - range.default_val as f64);
            (num / denom) as i32
        }
    } else if val < range.default_val {
        let denom = (range.min - range.default_val) as f64;
        if denom == 0.0 {
            0
        } else {
            let num = (dxva_range.min_value.ll as f64 - dxva_range.default_value.ll as f64)
                * (val as f64 - range.default_val as f64);
            (num / denom) as i32
        }
    } else {
        0
    };

    level.saturating_add(dxva_range.default_value.ll)
}

/// Port of `FillSample`.
pub fn fill_sample(
    sample: &mut Dxva2VideoSample,
    pic: &D3d9Picture,
    area: &D3dRect,
) -> VlcResult<()> {
    let src_surface = pic
        .surface
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("missing source D3D9 surface".to_string()))?;

    sample.src_surface_id = src_surface.id();
    sample.sample_format.sample_format = Dxva2SampleFormat::ProgressiveFrame;
    sample.start = 0;
    sample.end = 0;
    sample.sample_data = 0;
    sample.dst_rect = *area;
    sample.src_rect = *area;
    sample.planar_alpha = Dxva2Fixed32::opaque_alpha();
    Ok(())
}

// ---------------------------------------------------------------------------
// D3D9 Adjust Filter (`D3D9OpenAdjust`, `Filter`, `AdjustCallback`, `D3D9CloseAdjust`)
// ---------------------------------------------------------------------------

pub struct D3d9FilterConfig {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx_in: Option<D3d9VideoContext>,
    pub options: HashMap<String, f32>,
}

/// Port of `filter_sys_t` + owning filter state (`filter_t` callbacks).
pub struct D3d9AdjustFilter {
    pub processor: Box<dyn D3d9VideoProcessor>,
    pub hw_surface: Box<dyn D3d9Surface>,
    pub brightness: FilterLevel,
    pub contrast: FilterLevel,
    pub hue: FilterLevel,
    pub saturation: FilterLevel,
    pub fmt_out: VideoFormat,
    pub vctx_out: D3d9VideoContext,
}

impl D3d9AdjustFilter {
    /// Port of `D3D9OpenAdjust`.
    pub fn open(config: D3d9FilterConfig) -> VlcResult<Self> {
        if config.fmt_in.chroma != VLC_CODEC_D3D9_OPAQUE
            && config.fmt_in.chroma != VLC_CODEC_D3D9_OPAQUE_10B
        {
            return Err(VlcError::Unsupported(format!(
                "unsupported input chroma: {}",
                config.fmt_in.chroma
            )));
        }

        let vctx_in = config
            .vctx_in
            .ok_or_else(|| VlcError::Generic("missing D3D9 video context".to_string()))?;

        if !config.fmt_in.is_similar(&config.fmt_out) {
            return Err(VlcError::Generic(
                "input and output video formats are not similar".to_string(),
            ));
        }

        let format = vctx_in.format;

        let mut service = {
            let mut dev = vctx_in
                .device
                .lock()
                .map_err(|_| VlcError::Generic("D3D9 device lock poisoned".to_string()))?;
            dev.create_video_processor_service()?
        };

        let mut dsc = Dxva2VideoDesc {
            sample_width: config.fmt_in.width,
            sample_height: config.fmt_in.height,
            format,
            ..Default::default()
        };
        if config.fmt_in.frame_rate != 0 && config.fmt_in.frame_rate_base != 0 {
            dsc.input_sample_freq =
                VlcRational::new(config.fmt_in.frame_rate, config.fmt_in.frame_rate_base);
        } else {
            dsc.input_sample_freq = VlcRational::new(0, 0);
        }
        dsc.output_frame_freq = dsc.input_sample_freq;
        dsc.sample_format.sample_format = Dxva2SampleFormat::ProgressiveFrame;

        let processor_guids = service.get_video_processor_device_guids(&dsc)?;

        let needed_caps = DXVA2_PROCAMP_MASK;
        let mut best_score: u32 = 0;
        let mut selected_guid: Option<Dxva2Guid> = None;

        for guid in &processor_guids {
            let Ok(caps) = service.get_video_processor_caps(guid, &dsc, dsc.format) else {
                continue;
            };
            if caps.proc_amp_control_caps == 0 {
                continue;
            }
            let score = if (caps.proc_amp_control_caps & needed_caps) != 0 {
                10
            } else {
                1
            };
            if best_score < score {
                best_score = score;
                selected_guid = Some(*guid);
            }
        }

        let processor_guid = selected_guid.ok_or_else(|| {
            VlcError::NotFound("could not find a filter to output the required format".to_string())
        })?;

        let brightness_range =
            service.get_proc_amp_range(&processor_guid, &dsc, format, DXVA2_PROCAMP_BRIGHTNESS)?;
        let contrast_range =
            service.get_proc_amp_range(&processor_guid, &dsc, format, DXVA2_PROCAMP_CONTRAST)?;
        let hue_range =
            service.get_proc_amp_range(&processor_guid, &dsc, format, DXVA2_PROCAMP_HUE)?;
        let saturation_range =
            service.get_proc_amp_range(&processor_guid, &dsc, format, DXVA2_PROCAMP_SATURATION)?;

        let mut brightness = FilterLevel::new(1.0, 0.0, 2.0, brightness_range);
        let mut contrast = FilterLevel::new(1.0, 0.0, 2.0, contrast_range);
        let mut hue = FilterLevel::new(0.0, -180.0, 180.0, hue_range);
        let mut saturation = FilterLevel::new(1.0, 0.0, 3.0, saturation_range);

        contrast.init("contrast", 1.0, &config.options);
        brightness.init("brightness", 1.0, &config.options);
        hue.init("hue", 0.0, &config.options);
        saturation.init("saturation", 1.0, &config.options);

        let processor =
            service.create_video_processor(&processor_guid, &dsc, dsc.format, 1)?;
        let hw_surface = service.create_surface(
            config.fmt_out.width,
            config.fmt_out.height,
            0,
            format,
            D3dPool::Default,
            0,
            Dxva2SurfaceType::VideoProcessorRenderTarget,
        )?;

        Ok(Self {
            processor,
            hw_surface,
            brightness,
            contrast,
            hue,
            saturation,
            fmt_out: config.fmt_out,
            vctx_out: vctx_in,
        })
    }

    /// Port of `AllocPicture`.
    pub fn alloc_picture(&self) -> VlcResult<D3d9Picture> {
        let mut pic = D3d9Picture::new(self.fmt_out);
        let surface = {
            let mut dev = self
                .vctx_out
                .device
                .lock()
                .map_err(|_| VlcError::Generic("D3D9 device lock poisoned".to_string()))?;
            dev.create_offscreen_plain_surface(
                self.fmt_out.width,
                self.fmt_out.height,
                self.vctx_out.format,
                D3dPool::Default,
            )?
        };
        pic.surface = Some(surface);
        pic.vctx = Some(self.vctx_out.clone());
        Ok(pic)
    }

    /// Port of `Filter`. Consumes `pic` (mirroring `picture_Release(p_pic)`).
    pub fn filter(&mut self, pic: D3d9Picture) -> VlcResult<D3d9Picture> {
        let src_surface = pic
            .surface
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("input picture has no D3D9 surface".to_string()))?;

        let mut out_pic = self.alloc_picture()?;
        out_pic.copy_properties(&pic);

        let src_desc = src_surface.desc()?;
        let dst_desc = self.hw_surface.desc()?;

        let area = D3dRect {
            left: 0,
            top: 0,
            bottom: src_desc.height.min(dst_desc.height) as i32,
            right: src_desc.width.min(dst_desc.width) as i32,
        };

        let mut sample = Dxva2VideoSample::default();
        fill_sample(&mut sample, &pic, &area)?;

        let params = Dxva2VideoProcessBltParams {
            target_frame: 0,
            target_rect: area,
            dest_data: 0,
            alpha: Dxva2Fixed32::opaque_alpha(),
            dest_format: Dxva2ExtendedFormat {
                sample_format: Dxva2SampleFormat::ProgressiveFrame,
            },
            background_color: Dxva2AyuvSample16 {
                alpha: 0xFFFF,
                ..Default::default()
            },
            proc_amp_values: Dxva2ProcAmpValues {
                brightness: Dxva2Fixed32::from_raw(self.brightness.load()),
                contrast: Dxva2Fixed32::from_raw(self.contrast.load()),
                hue: Dxva2Fixed32::from_raw(self.hue.load()),
                saturation: Dxva2Fixed32::from_raw(self.saturation.load()),
            },
        };

        self.processor
            .video_process_blt(self.hw_surface.as_ref(), &params, &[sample])?;

        {
            let out_surface = out_pic
                .surface
                .as_ref()
                .ok_or_else(|| VlcError::Generic("allocated picture missing surface".to_string()))?;
            let mut dev = self
                .vctx_out
                .device
                .lock()
                .map_err(|_| VlcError::Generic("D3D9 device lock poisoned".to_string()))?;
            dev.stretch_rect(
                self.hw_surface.as_ref(),
                None,
                out_surface.as_ref(),
                None,
                D3dTextureFilterType::None,
            )?;
        }

        drop(pic);
        Ok(out_pic)
    }

    /// Port of `AdjustCallback`.
    pub fn adjust_callback(
        &self,
        var_name: &str,
        _old_val: &VlcValue,
        new_val: &VlcValue,
    ) -> VlcResult<()> {
        let val = match *new_val {
            VlcValue::Float(f) => f,
            _ => return Err(VlcError::BadVar),
        };

        match var_name {
            "contrast" => self.contrast.set(val),
            "brightness" => self.brightness.set(val),
            "hue" => self.hue.set(val),
            "saturation" => self.saturation.set(val),
            // Upstream registers callback for "gamma" too, without modifying DXVA2 ProcAmp.
            "gamma" => {}
            _ => {}
        }

        Ok(())
    }

    /// Port of `D3D9CloseAdjust`.
    pub fn close(self) {
        drop(self);
    }
}

// ---------------------------------------------------------------------------
// Chroma conversion probe (`ProbeChroma`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct ChromaConvEntry {
    pub cost: f32,
    pub src: VlcFourcc,
    pub dsts: Vec<VlcFourcc>,
}

/// Port of `ProbeChroma(vlc_chroma_conv_vec *vec)`.
pub fn probe_chroma(vec: &mut Vec<ChromaConvEntry>) {
    let out_gpu_chromas = vec![VLC_CODEC_D3D9_OPAQUE, VLC_CODEC_D3D9_OPAQUE_10B];

    vec.push(ChromaConvEntry {
        cost: 1.1,
        src: VLC_CODEC_D3D9_OPAQUE,
        dsts: vec![VLC_CODEC_I420, VLC_CODEC_YV12, VLC_CODEC_NV12],
    });
    vec.push(ChromaConvEntry {
        cost: 1.1,
        src: VLC_CODEC_D3D9_OPAQUE_10B,
        dsts: vec![VLC_CODEC_I420_10L, VLC_CODEC_P010],
    });

    for src in [
        VLC_CODEC_I420,
        VLC_CODEC_YV12,
        VLC_CODEC_I420_10L,
        VLC_CODEC_P010,
    ] {
        vec.push(ChromaConvEntry {
            cost: 1.1,
            src,
            dsts: out_gpu_chromas.clone(),
        });
    }
}

// ---------------------------------------------------------------------------
// Module & submodule descriptors (`vlc_module_begin` .. `vlc_module_end`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct FloatOptionSpec {
    pub name: &'static str,
    pub default_value: f32,
    pub min_value: f32,
    pub max_value: f32,
    pub text: &'static str,
    pub long_text: &'static str,
    pub safe: bool,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SubmoduleKind {
    DeinterlaceFilter,
    VideoConverter,
    CpuVideoConverter,
    DecoderDevice,
    ChromaConvProbe,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubmoduleSpec {
    pub description: Option<&'static str>,
    pub kind: SubmoduleKind,
    pub score: i32,
    pub shortcut: Option<&'static str>,
    pub callback_symbol: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct D3d9ModuleDescriptor {
    pub description: &'static str,
    pub subcategory: &'static str,
    pub shortcut: &'static str,
    pub callback_symbol: &'static str,
    pub options: &'static [FloatOptionSpec],
    pub submodules: &'static [SubmoduleSpec],
}

pub const FILTER_OPTION_SPECS: &[FloatOptionSpec] = &[
    FloatOptionSpec {
        name: "contrast",
        default_value: 1.0,
        min_value: 0.0,
        max_value: 2.0,
        text: CONT_TEXT,
        long_text: CONT_LONGTEXT,
        safe: true,
    },
    FloatOptionSpec {
        name: "brightness",
        default_value: 1.0,
        min_value: 0.0,
        max_value: 2.0,
        text: LUM_TEXT,
        long_text: LUM_LONGTEXT,
        safe: true,
    },
    FloatOptionSpec {
        name: "hue",
        default_value: 0.0,
        min_value: -180.0,
        max_value: 180.0,
        text: HUE_TEXT,
        long_text: HUE_LONGTEXT,
        safe: true,
    },
    FloatOptionSpec {
        name: "saturation",
        default_value: 1.0,
        min_value: 0.0,
        max_value: 3.0,
        text: SAT_TEXT,
        long_text: SAT_LONGTEXT,
        safe: true,
    },
    FloatOptionSpec {
        name: "gamma",
        default_value: 1.0,
        min_value: 0.01,
        max_value: 10.0,
        text: GAMMA_TEXT,
        long_text: GAMMA_LONGTEXT,
        safe: true,
    },
];

pub const D3D9_SUBMODULES: &[SubmoduleSpec] = &[
    SubmoduleSpec {
        description: Some("Direct3D9 deinterlace filter"),
        kind: SubmoduleKind::DeinterlaceFilter,
        score: 0,
        shortcut: None,
        callback_symbol: "D3D9OpenDeinterlace",
    },
    SubmoduleSpec {
        description: None,
        kind: SubmoduleKind::VideoConverter,
        score: 10,
        shortcut: None,
        callback_symbol: "D3D9OpenConverter",
    },
    SubmoduleSpec {
        description: None,
        kind: SubmoduleKind::CpuVideoConverter,
        score: 10,
        shortcut: None,
        callback_symbol: "D3D9OpenCPUConverter",
    },
    SubmoduleSpec {
        description: Some("Direct3D9"),
        kind: SubmoduleKind::DecoderDevice,
        score: 10,
        shortcut: Some("dxva2"),
        callback_symbol: "D3D9OpenDecoderDevice",
    },
    SubmoduleSpec {
        description: None,
        kind: SubmoduleKind::ChromaConvProbe,
        score: 0,
        shortcut: None,
        callback_symbol: "ProbeChroma",
    },
];

pub const fn d3d9_module_descriptor() -> D3d9ModuleDescriptor {
    D3d9ModuleDescriptor {
        description: "Direct3D9 adjust filter",
        subcategory: "SUBCAT_VIDEO_VFILTER",
        shortcut: "adjust",
        callback_symbol: "D3D9OpenAdjust",
        options: FILTER_OPTION_SPECS,
        submodules: D3D9_SUBMODULES,
    }
}

pub fn option_bounds(name: &str) -> Option<(f32, f32)> {
    FILTER_OPTION_SPECS
        .iter()
        .find(|spec| spec.name == name)
        .map(|spec| (spec.min_value, spec.max_value))
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

    struct MockSurface {
        id: u64,
        desc: D3dSurfaceDesc,
    }

    impl D3d9Surface for MockSurface {
        fn id(&self) -> u64 {
            self.id
        }

        fn desc(&self) -> VlcResult<D3dSurfaceDesc> {
            Ok(self.desc)
        }
    }

    #[derive(Clone)]
    struct BltRecord {
        target_id: u64,
        params: Dxva2VideoProcessBltParams,
        samples: Vec<Dxva2VideoSample>,
    }

    struct MockVideoProcessor {
        log: Arc<Mutex<Vec<BltRecord>>>,
    }

    impl D3d9VideoProcessor for MockVideoProcessor {
        fn video_process_blt(
            &mut self,
            render_target: &dyn D3d9Surface,
            params: &Dxva2VideoProcessBltParams,
            samples: &[Dxva2VideoSample],
        ) -> VlcResult<()> {
            let mut guard = self.log.lock().expect("mock lock");
            guard.push(BltRecord {
                target_id: render_target.id(),
                params: params.clone(),
                samples: samples.to_vec(),
            });
            Ok(())
        }
    }

    struct MockService {
        next_id: Arc<AtomicU64>,
        blt_log: Arc<Mutex<Vec<BltRecord>>>,
        guids: Vec<Dxva2Guid>,
        caps_by_guid: Vec<(Dxva2Guid, u32)>,
    }

    impl D3d9VideoProcessorService for MockService {
        fn get_video_processor_device_guids(
            &self,
            _desc: &Dxva2VideoDesc,
        ) -> VlcResult<Vec<Dxva2Guid>> {
            Ok(self.guids.clone())
        }

        fn get_video_processor_caps(
            &self,
            guid: &Dxva2Guid,
            _desc: &Dxva2VideoDesc,
            _format: D3dFormat,
        ) -> VlcResult<Dxva2VideoProcessorCaps> {
            let caps = self
                .caps_by_guid
                .iter()
                .find(|(g, _)| g == guid)
                .map(|(_, c)| *c)
                .unwrap_or(0);
            Ok(Dxva2VideoProcessorCaps {
                proc_amp_control_caps: caps,
            })
        }

        fn get_proc_amp_range(
            &self,
            _guid: &Dxva2Guid,
            _desc: &Dxva2VideoDesc,
            _format: D3dFormat,
            proc_amp_cap: u32,
        ) -> VlcResult<Dxva2ValueRange> {
            let (min, def, max) = match proc_amp_cap {
                DXVA2_PROCAMP_BRIGHTNESS => (-100.0, 0.0, 100.0),
                DXVA2_PROCAMP_CONTRAST => (0.0, 1.0, 10.0),
                DXVA2_PROCAMP_HUE => (-180.0, 0.0, 180.0),
                DXVA2_PROCAMP_SATURATION => (0.0, 1.0, 10.0),
                _ => return Err(VlcError::InvalidArg("unknown procamp cap".to_string())),
            };
            Ok(Dxva2ValueRange {
                min_value: Dxva2Fixed32::from_f32(min),
                default_value: Dxva2Fixed32::from_f32(def),
                max_value: Dxva2Fixed32::from_f32(max),
                step_size: Dxva2Fixed32::from_f32(0.1),
            })
        }

        fn create_video_processor(
            &mut self,
            _guid: &Dxva2Guid,
            _desc: &Dxva2VideoDesc,
            _format: D3dFormat,
            _max_sub_streams: u32,
        ) -> VlcResult<Box<dyn D3d9VideoProcessor>> {
            Ok(Box::new(MockVideoProcessor {
                log: self.blt_log.clone(),
            }))
        }

        fn create_surface(
            &mut self,
            width: u32,
            height: u32,
            _back_buffers: u32,
            format: D3dFormat,
            pool: D3dPool,
            _usage: u32,
            _surface_type: Dxva2SurfaceType,
        ) -> VlcResult<Box<dyn D3d9Surface>> {
            let id = self.next_id.fetch_add(1, AtomicOrdering::Relaxed);
            Ok(Box::new(MockSurface {
                id,
                desc: D3dSurfaceDesc { width, height, format, pool },
            }))
        }
    }

    struct MockD3d9Device {
        next_id: Arc<AtomicU64>,
        blt_log: Arc<Mutex<Vec<BltRecord>>>,
        stretch_calls: Vec<(u64, u64)>,
    }

    impl D3d9Device for MockD3d9Device {
        fn create_offscreen_plain_surface(
            &mut self,
            width: u32,
            height: u32,
            format: D3dFormat,
            pool: D3dPool,
        ) -> VlcResult<Box<dyn D3d9Surface>> {
            let id = self.next_id.fetch_add(1, AtomicOrdering::Relaxed);
            Ok(Box::new(MockSurface {
                id,
                desc: D3dSurfaceDesc { width, height, format, pool },
            }))
        }

        fn stretch_rect(
            &mut self,
            src: &dyn D3d9Surface,
            _src_rect: Option<&D3dRect>,
            dst: &dyn D3d9Surface,
            _dst_rect: Option<&D3dRect>,
            _filter: D3dTextureFilterType,
        ) -> VlcResult<()> {
            self.stretch_calls.push((src.id(), dst.id()));
            Ok(())
        }

        fn create_video_processor_service(
            &mut self,
        ) -> VlcResult<Box<dyn D3d9VideoProcessorService>> {
            let g1 = Dxva2Guid::new(1, 0, 0, [0; 8]);
            let g2 = Dxva2Guid::new(2, 0, 0, [0; 8]);
            Ok(Box::new(MockService {
                next_id: self.next_id.clone(),
                blt_log: self.blt_log.clone(),
                guids: vec![g1, g2],
                caps_by_guid: vec![(g1, 0x1000), (g2, DXVA2_PROCAMP_MASK)],
            }))
        }
    }

    #[test]
    fn test_store_level_mapping_and_bounds() {
        let range = Dxva2ValueRange {
            min_value: Dxva2Fixed32::from_f32(-100.0),
            default_value: Dxva2Fixed32::from_f32(0.0),
            max_value: Dxva2Fixed32::from_f32(100.0),
            step_size: Dxva2Fixed32::from_f32(1.0),
        };
        let fl = FilterLevel::new(1.0, 0.0, 2.0, range);

        assert_eq!(store_level(&fl, &range, 1.0), 0);
        assert_eq!(store_level(&fl, &range, 2.0), Dxva2Fixed32::from_f32(100.0).ll);
        assert_eq!(store_level(&fl, &range, 0.0), Dxva2Fixed32::from_f32(-100.0).ll);
        assert_eq!(store_level(&fl, &range, 1.5), Dxva2Fixed32::from_f32(50.0).ll);
        assert_eq!(store_level(&fl, &range, 0.5), Dxva2Fixed32::from_f32(-50.0).ll);
    }

    #[test]
    fn test_open_adjust_callback_and_filter_pipeline() {
        let blt_log = Arc::new(Mutex::new(Vec::new()));
        let dev: Box<dyn D3d9Device> = Box::new(MockD3d9Device {
            next_id: Arc::new(AtomicU64::new(1)),
            blt_log: blt_log.clone(),
            stretch_calls: Vec::new(),
        });
        let vctx = D3d9VideoContext {
            format: D3dFormat::Nv12,
            device: Arc::new(Mutex::new(dev)),
        };

        let fmt = VideoFormat {
            chroma: VLC_CODEC_D3D9_OPAQUE,
            width: 1920,
            height: 1080,
            frame_rate: 60000,
            frame_rate_base: 1001,
        };
        let mut options = HashMap::new();
        options.insert("brightness".to_string(), 1.5);

        let mut filter = D3d9AdjustFilter::open(D3d9FilterConfig {
            fmt_in: fmt,
            fmt_out: fmt,
            vctx_in: Some(vctx),
            options,
        })
        .expect("open adjust filter");

        // Update contrast via callback; gamma is accepted as a no-op; non-float errors.
        filter
            .adjust_callback("contrast", &VlcValue::Void, &VlcValue::Float(2.0))
            .expect("contrast callback");
        filter
            .adjust_callback("gamma", &VlcValue::Void, &VlcValue::Float(1.8))
            .expect("gamma callback");
        assert_eq!(
            filter.adjust_callback("hue", &VlcValue::Void, &VlcValue::Int(10)),
            Err(VlcError::BadVar)
        );

        let mut src_pic = D3d9Picture::new(fmt);
        src_pic.frame.pts = vlc_tick_from_sec(2);
        src_pic.frame.flags = 0x42;
        src_pic.surface = Some(Box::new(MockSurface {
            id: 99,
            desc: D3dSurfaceDesc {
                width: 1280,
                height: 720,
                format: D3dFormat::Nv12,
                pool: D3dPool::Default,
            },
        }));

        let out_pic = filter.filter(src_pic).expect("filter frame");
        assert_eq!(out_pic.frame.pts, vlc_tick_from_sec(2));
        assert_eq!(out_pic.frame.flags, 0x42);
        assert!(out_pic.surface.is_some());

        let log = blt_log.lock().expect("blt log");
        assert_eq!(log.len(), 1);
        assert!(log[0].target_id > 0);
        assert_eq!(log[0].samples[0].src_surface_id, 99);
        assert_eq!(log[0].params.target_rect, D3dRect { left: 0, top: 0, right: 1280, bottom: 720 });
        assert_eq!(log[0].params.alpha, Dxva2Fixed32::opaque_alpha());
        assert_eq!(log[0].params.background_color.alpha, 0xFFFF);
        assert_eq!(
            log[0].params.proc_amp_values.brightness,
            Dxva2Fixed32::from_f32(50.0)
        );
        assert_eq!(
            log[0].params.proc_amp_values.contrast,
            Dxva2Fixed32::from_f32(10.0)
        );
    }

    #[test]
    fn test_open_rejects_unsupported_chroma_or_mismatched_format() {
        let blt_log = Arc::new(Mutex::new(Vec::new()));
        let dev: Box<dyn D3d9Device> = Box::new(MockD3d9Device {
            next_id: Arc::new(AtomicU64::new(1)),
            blt_log,
            stretch_calls: Vec::new(),
        });
        let vctx = D3d9VideoContext {
            format: D3dFormat::Nv12,
            device: Arc::new(Mutex::new(dev)),
        };

        let bad_fmt = VideoFormat {
            chroma: VLC_CODEC_I420,
            width: 640,
            height: 480,
            frame_rate: 30,
            frame_rate_base: 1,
        };
        assert!(D3d9AdjustFilter::open(D3d9FilterConfig {
            fmt_in: bad_fmt,
            fmt_out: bad_fmt,
            vctx_in: Some(vctx.clone()),
            options: HashMap::new(),
        })
        .is_err());

        let fmt_in = VideoFormat {
            chroma: VLC_CODEC_D3D9_OPAQUE_10B,
            width: 1920,
            height: 1080,
            frame_rate: 24,
            frame_rate_base: 1,
        };
        let fmt_out = VideoFormat {
            width: 1280,
            height: 720,
            ..fmt_in
        };
        assert!(D3d9AdjustFilter::open(D3d9FilterConfig {
            fmt_in,
            fmt_out,
            vctx_in: Some(vctx),
            options: HashMap::new(),
        })
        .is_err());
    }

    #[test]
    fn test_probe_chroma_and_module_descriptor() {
        let mut vec = Vec::new();
        probe_chroma(&mut vec);
        assert_eq!(vec.len(), 6);
        assert_eq!(vec[0].src, VLC_CODEC_D3D9_OPAQUE);
        assert_eq!(vec[0].dsts, vec![VLC_CODEC_I420, VLC_CODEC_YV12, VLC_CODEC_NV12]);
        assert_eq!(vec[1].src, VLC_CODEC_D3D9_OPAQUE_10B);
        assert_eq!(vec[1].dsts, vec![VLC_CODEC_I420_10L, VLC_CODEC_P010]);
        for entry in &vec[2..] {
            assert_eq!(entry.dsts, vec![VLC_CODEC_D3D9_OPAQUE, VLC_CODEC_D3D9_OPAQUE_10B]);
        }

        let desc = d3d9_module_descriptor();
        assert_eq!(desc.shortcut, "adjust");
        assert_eq!(desc.options.len(), PPSZ_FILTER_OPTIONS.len());
        assert_eq!(desc.submodules.len(), 5);
        assert_eq!(desc.submodules[3].shortcut, Some("dxva2"));
    }
}
