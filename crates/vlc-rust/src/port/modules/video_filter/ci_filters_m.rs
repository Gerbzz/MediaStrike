//! Pure-Rust port of `videolan/vlc` `modules/video_filter/ci_filters.m`.
//!
//! Core Image hardware video filter pipeline for macOS/iOS CVPX surfaces.
//!
//! # Upstream Provenance
//! - File: `modules/video_filter/ci_filters.m` (~814 LOC)
//! - Copyright © 2017 VLC authors, VideoLAN and VideoLabs
//! - Author: Victorien Le Couviour--Tuffet
//! - License: LGPL-2.1-or-later

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Maximum number of parameters per Core Image filter entry.
pub const NUM_FILTER_PARAM_MAX: usize = 4;

/// Maximum number of equivalent Core Image filters triggered by one VLC filter name
/// (e.g., `"adjust"` maps to Hue + ColorControls + Gamma).
pub const NUM_MAX_EQUIVALENT_VLC_FILTERS: usize = 3;

/// Number of concrete filter entries in [`FILTER_DESC_TABLE`].
pub const NUM_FILTERS: usize = 9;

/// Default kaleidoscope segment count for the psychedelic filter.
pub const PSYCHEDELIC_COUNT_DEFAULT: u32 = 5;
/// Minimum kaleidoscope segment count for the psychedelic filter.
pub const PSYCHEDELIC_COUNT_MIN: u32 = 3;
/// Maximum kaleidoscope segment count for the psychedelic filter.
pub const PSYCHEDELIC_COUNT_MAX: u32 = 40;

/// VLC variable name used by the `"custom"` / `"ci"` filter submodule.
pub const CI_CUSTOM_FILTER_VAR: &str = "ci-filter";
/// Default Core Image filter name for the custom filter submodule.
pub const CI_CUSTOM_FILTER_DEFAULT: &str = "CIComicEffect";
/// Option label for `ci-filter`.
pub const CI_CUSTOM_FILTER_TEXT: &str = "Use a specific Core Image Filter";
/// Option help text for `ci-filter`.
pub const CI_CUSTOM_FILTER_LONGTEXT: &str =
    "Example: 'CICrystallize', 'CIBumpDistortion', 'CIThermal', 'CIComicEffect'";

/// CVPX NV12 fourcc (`VLC_CODEC_CVPX_NV12`).
pub const VLC_CODEC_CVPX_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"CVPN");
/// CVPX P010 fourcc (`VLC_CODEC_CVPX_P010`).
pub const VLC_CODEC_CVPX_P010: VlcFourcc = VlcFourcc::from_bytes(*b"CVPP");
/// CVPX UYVY fourcc (`VLC_CODEC_CVPX_UYVY`).
pub const VLC_CODEC_CVPX_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"CVPU");
/// CVPX I420 fourcc (`VLC_CODEC_CVPX_I420`).
pub const VLC_CODEC_CVPX_I420: VlcFourcc = VlcFourcc::from_bytes(*b"CVPI");
/// CVPX BGRA fourcc (`VLC_CODEC_CVPX_BGRA`).
pub const VLC_CODEC_CVPX_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"CVPB");

/// Core Image filter types (`enum filter_type`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FilterType {
    None = -1,
    AdjustHue = 0,
    AdjustColorControls = 1,
    AdjustGamma = 2,
    Invert = 3,
    Posterize = 4,
    Sepia = 5,
    Sharpen = 6,
    Psychedelic = 7,
    Custom = 8,
}

impl FilterType {
    /// Converts a table index (`0..NUM_FILTERS`) to its [`FilterType`].
    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::AdjustHue),
            1 => Some(Self::AdjustColorControls),
            2 => Some(Self::AdjustGamma),
            3 => Some(Self::Invert),
            4 => Some(Self::Posterize),
            5 => Some(Self::Sepia),
            6 => Some(Self::Sharpen),
            7 => Some(Self::Psychedelic),
            8 => Some(Self::Custom),
            _ => None,
        }
    }

    /// Returns the table index if this is an active filter, or `None` for [`FilterType::None`].
    pub const fn as_index(self) -> Option<usize> {
        match self {
            Self::None => None,
            Self::AdjustHue => Some(0),
            Self::AdjustColorControls => Some(1),
            Self::AdjustGamma => Some(2),
            Self::Invert => Some(3),
            Self::Posterize => Some(4),
            Self::Sepia => Some(5),
            Self::Sharpen => Some(6),
            Self::Psychedelic => Some(7),
            Self::Custom => Some(8),
        }
    }
}

/// VLC variable type expected by a filter parameter descriptor.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVarType {
    Float,
    Integer,
}

/// Inclusive numeric range (`struct range`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Range {
    pub min: f32,
    pub max: f32,
}

impl Range {
    pub const EMPTY: Self = Self { min: 0.0, max: 0.0 };

    pub const fn new(min: f32, max: f32) -> Self {
        Self { min, max }
    }
}

/// Linear mapping between a VLC parameter range and a Core Image parameter range.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ParamRangeMapping {
    pub vlc: Range,
    pub ci: Range,
}

impl ParamRangeMapping {
    pub const EMPTY: Self = Self {
        vlc: Range::EMPTY,
        ci: Range::EMPTY,
    };

    pub const fn new(vlc: Range, ci: Range) -> Self {
        Self { vlc, ci }
    }
}

/// Parameter descriptor (`struct filter_param_desc`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct FilterParamDesc {
    pub vlc: &'static str,
    pub ci: &'static str,
    pub ranges: [ParamRangeMapping; 2],
    pub vlc_type: VlcVarType,
}

/// Filter name pair (`name_desc`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FilterNameDesc {
    pub vlc: &'static str,
    pub ci: Option<&'static str>,
}

/// Optional per-filter lifecycle hook kind (`pf_init` / `pf_control`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FilterHook {
    None,
    Psychedelic,
}

/// Static descriptor entry in [`FILTER_DESC_TABLE`] (`struct filter_desc`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct FilterDesc {
    pub filter_type: FilterType,
    pub name_desc: FilterNameDesc,
    pub param_descs: &'static [FilterParamDesc],
    pub hook: FilterHook,
}

const HUE_PARAMS: &[FilterParamDesc] = &[FilterParamDesc {
    vlc: "hue",
    ci: "inputAngle",
    ranges: [
        ParamRangeMapping::new(Range::new(-180.0, 180.0), Range::new(3.0, -3.0)),
        ParamRangeMapping::EMPTY,
    ],
    vlc_type: VlcVarType::Float,
}];

const COLOR_CONTROLS_PARAMS: &[FilterParamDesc] = &[
    FilterParamDesc {
        vlc: "contrast",
        ci: "inputContrast",
        ranges: [
            ParamRangeMapping::new(Range::new(0.0, 2.0), Range::new(0.0, 2.0)),
            ParamRangeMapping::EMPTY,
        ],
        vlc_type: VlcVarType::Float,
    },
    FilterParamDesc {
        vlc: "brightness",
        ci: "inputBrightness",
        ranges: [
            ParamRangeMapping::new(Range::new(0.0, 2.0), Range::new(-1.0, 1.0)),
            ParamRangeMapping::EMPTY,
        ],
        vlc_type: VlcVarType::Float,
    },
    FilterParamDesc {
        vlc: "saturation",
        ci: "inputSaturation",
        ranges: [
            ParamRangeMapping::new(Range::new(0.0, 3.0), Range::new(0.0, 2.7)),
            ParamRangeMapping::EMPTY,
        ],
        vlc_type: VlcVarType::Float,
    },
];

const GAMMA_PARAMS: &[FilterParamDesc] = &[FilterParamDesc {
    vlc: "gamma",
    ci: "inputPower",
    ranges: [
        ParamRangeMapping::new(Range::new(0.01, 1.0), Range::new(10.0, 1.0)),
        ParamRangeMapping::new(Range::new(1.0, 10.0), Range::new(1.0, 0.01)),
    ],
    vlc_type: VlcVarType::Float,
}];

const POSTERIZE_PARAMS: &[FilterParamDesc] = &[FilterParamDesc {
    vlc: "posterize-level",
    ci: "inputLevels",
    ranges: [
        ParamRangeMapping::new(Range::new(2.0, 256.0), Range::new(2.0, 256.0)),
        ParamRangeMapping::EMPTY,
    ],
    vlc_type: VlcVarType::Integer,
}];

const SEPIA_PARAMS: &[FilterParamDesc] = &[FilterParamDesc {
    vlc: "sepia-intensity",
    ci: "inputIntensity",
    ranges: [
        ParamRangeMapping::new(Range::new(0.0, 255.0), Range::new(0.0, 1.0)),
        ParamRangeMapping::EMPTY,
    ],
    vlc_type: VlcVarType::Integer,
}];

const SHARPEN_PARAMS: &[FilterParamDesc] = &[FilterParamDesc {
    vlc: "sharpen-sigma",
    ci: "inputSharpness",
    ranges: [
        ParamRangeMapping::new(Range::new(0.0, 2.0), Range::new(0.0, 5.0)),
        ParamRangeMapping::EMPTY,
    ],
    vlc_type: VlcVarType::Float,
}];

/// Upstream `filter_desc_table` mapping VLC video filter names & parameters to Core Image.
pub static FILTER_DESC_TABLE: [FilterDesc; NUM_FILTERS] = [
    FilterDesc {
        filter_type: FilterType::AdjustHue,
        name_desc: FilterNameDesc {
            vlc: "adjust",
            ci: Some("CIHueAdjust"),
        },
        param_descs: HUE_PARAMS,
        hook: FilterHook::None,
    },
    FilterDesc {
        filter_type: FilterType::AdjustColorControls,
        name_desc: FilterNameDesc {
            vlc: "adjust",
            ci: Some("CIColorControls"),
        },
        param_descs: COLOR_CONTROLS_PARAMS,
        hook: FilterHook::None,
    },
    FilterDesc {
        filter_type: FilterType::AdjustGamma,
        name_desc: FilterNameDesc {
            vlc: "adjust",
            ci: Some("CIGammaAdjust"),
        },
        param_descs: GAMMA_PARAMS,
        hook: FilterHook::None,
    },
    FilterDesc {
        filter_type: FilterType::Invert,
        name_desc: FilterNameDesc {
            vlc: "invert",
            ci: Some("CIColorInvert"),
        },
        param_descs: &[],
        hook: FilterHook::None,
    },
    FilterDesc {
        filter_type: FilterType::Posterize,
        name_desc: FilterNameDesc {
            vlc: "posterize",
            ci: Some("CIColorPosterize"),
        },
        param_descs: POSTERIZE_PARAMS,
        hook: FilterHook::None,
    },
    FilterDesc {
        filter_type: FilterType::Sepia,
        name_desc: FilterNameDesc {
            vlc: "sepia",
            ci: Some("CISepiaTone"),
        },
        param_descs: SEPIA_PARAMS,
        hook: FilterHook::None,
    },
    FilterDesc {
        filter_type: FilterType::Sharpen,
        name_desc: FilterNameDesc {
            vlc: "sharpen",
            ci: Some("CISharpenLuminance"),
        },
        param_descs: SHARPEN_PARAMS,
        hook: FilterHook::None,
    },
    FilterDesc {
        filter_type: FilterType::Psychedelic,
        name_desc: FilterNameDesc {
            vlc: "psychedelic",
            ci: Some("CIKaleidoscope"),
        },
        param_descs: &[],
        hook: FilterHook::Psychedelic,
    },
    FilterDesc {
        filter_type: FilterType::Custom,
        name_desc: FilterNameDesc {
            vlc: "custom",
            ci: None,
        },
        param_descs: &[],
        hook: FilterHook::Psychedelic,
    },
];

/// Submodule metadata mirroring `vlc_module_begin()` / `vlc_module_end()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SubmoduleDescriptor {
    pub shortcut: &'static str,
    pub filter_name: &'static str,
    pub priority: i32,
}

/// All 7 video-filter submodules registered by `ci_filters.m`.
pub const SUBMODULES: [SubmoduleDescriptor; 7] = [
    SubmoduleDescriptor {
        shortcut: "adjust",
        filter_name: "adjust",
        priority: 2,
    },
    SubmoduleDescriptor {
        shortcut: "invert",
        filter_name: "invert",
        priority: 2,
    },
    SubmoduleDescriptor {
        shortcut: "posterize",
        filter_name: "posterize",
        priority: 2,
    },
    SubmoduleDescriptor {
        shortcut: "sepia",
        filter_name: "sepia",
        priority: 2,
    },
    SubmoduleDescriptor {
        shortcut: "sharpen",
        filter_name: "sharpen",
        priority: 2,
    },
    SubmoduleDescriptor {
        shortcut: "psychedelic",
        filter_name: "psychedelic",
        priority: 2,
    },
    SubmoduleDescriptor {
        shortcut: "ci",
        filter_name: "custom",
        priority: 2,
    },
];

/// Linearly maps `vlc_value` from `vlc_range` into `ci_range` (`GET_CI_VALUE`).
pub fn get_ci_value(vlc_value: f32, vlc_range: Range, ci_range: Range) -> f32 {
    let span = vlc_range.max - vlc_range.min;
    if span == 0.0 {
        return ci_range.min;
    }
    (vlc_value - vlc_range.min) * (ci_range.max - ci_range.min) / span + ci_range.min
}

/// Clips and converts a VLC parameter value to its Core Image equivalent (`filter_ConvertParam`).
pub fn filter_convert_param(f_vlc_val: f32, param_desc: &FilterParamDesc) -> f32 {
    let clip_min = param_desc.ranges[0].vlc.min;
    let clip_max = if param_desc.ranges[1].vlc.max != 0.0 {
        param_desc.ranges[1].vlc.max
    } else {
        param_desc.ranges[0].vlc.max
    };
    let clipped = f_vlc_val.clamp(clip_min, clip_max);

    let mut chosen = &param_desc.ranges[0];
    for r in &param_desc.ranges {
        if clipped >= r.vlc.min && clipped <= r.vlc.max {
            chosen = r;
            break;
        }
    }

    get_ci_value(clipped, chosen.vlc, chosen.ci)
}

/// Resolves all equivalent [`FilterType`] entries for a VLC filter name
/// (`filter_desc_table_GetFilterTypes`).
pub fn filter_desc_table_get_filter_types(
    vlc_filter_name: &str,
) -> VlcResult<[FilterType; NUM_MAX_EQUIVALENT_VLC_FILTERS]> {
    let mut out = [FilterType::None; NUM_MAX_EQUIVALENT_VLC_FILTERS];
    let mut j = 0usize;

    for desc in &FILTER_DESC_TABLE {
        if desc.name_desc.vlc == vlc_filter_name {
            if j >= NUM_MAX_EQUIVALENT_VLC_FILTERS {
                return Err(VlcError::Generic(format!(
                    "too many equivalent filters for '{vlc_filter_name}'"
                )));
            }
            out[j] = desc.filter_type;
            j += 1;
        }
    }

    if j == 0 {
        return Err(VlcError::NotFound(format!(
            "unknown Core Image VLC filter '{vlc_filter_name}'"
        )));
    }

    Ok(out)
}

/// Returns the static Core Image filter name for `filter_type`, or `None` for [`FilterType::Custom`]
/// (`filter_desc_table_GetFilterName`).
pub fn filter_desc_table_get_filter_name(filter_type: FilterType) -> Option<&'static str> {
    let idx = filter_type.as_index()?;
    FILTER_DESC_TABLE[idx].name_desc.ci
}

/// Returns `true` if `chroma` is one of the 5 CVPX pixel formats accepted by `Open`.
pub fn is_supported_cvpx_chroma(chroma: VlcFourcc) -> bool {
    matches!(
        chroma,
        VLC_CODEC_CVPX_NV12
            | VLC_CODEC_CVPX_P010
            | VLC_CODEC_CVPX_UYVY
            | VLC_CODEC_CVPX_I420
            | VLC_CODEC_CVPX_BGRA
    )
}

/// Returns `true` if `chroma` requires CVPX -> BGRA -> CVPX conversion around Core Image rendering.
pub fn needs_bgra_conversion(chroma: VlcFourcc) -> bool {
    chroma != VLC_CODEC_CVPX_NV12 && chroma != VLC_CODEC_CVPX_BGRA
}

/// Video format subset used by `ci_filters.m`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub codec: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            codec: chroma,
            width,
            height,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Mouse state mirrored from `vlc_mouse_t`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct MouseState {
    pub x: i32,
    pub y: i32,
    pub pressed: u32,
}

/// Psychedelic / kaleidoscope interactive state inside `struct filter_chain`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PsychedelicState {
    pub x: i32,
    pub y: i32,
    pub count: u32,
}

impl Default for PsychedelicState {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            count: PSYCHEDELIC_COUNT_DEFAULT,
        }
    }
}

/// Value stored in a Core Image filter key-value dictionary (`CIFilter setValue:forKey:`).
#[derive(Debug, Clone, PartialEq)]
pub enum CiFilterValue {
    Float(f32),
    Vector2 { x: f32, y: f32 },
}

/// Pure-Rust representation of an Objective-C `CIFilter` instance.
#[derive(Debug, Clone, PartialEq)]
pub struct CiFilterInstance {
    pub name: String,
    pub params: HashMap<String, CiFilterValue>,
}

impl CiFilterInstance {
    /// Creates a `CIFilter` by name, validating non-empty Core Image filter names.
    pub fn with_name(name: impl Into<String>) -> Option<Self> {
        let name = name.into();
        if name.trim().is_empty() {
            return None;
        }
        Some(Self {
            name,
            params: HashMap::new(),
        })
    }

    pub fn set_float(&mut self, key: impl Into<String>, value: f32) {
        self.params.insert(key.into(), CiFilterValue::Float(value));
    }

    pub fn set_vector2(&mut self, key: impl Into<String>, x: f32, y: f32) {
        self.params
            .insert(key.into(), CiFilterValue::Vector2 { x, y });
    }

    pub fn get_float(&self, key: &str) -> Option<f32> {
        match self.params.get(key) {
            Some(CiFilterValue::Float(v)) => Some(*v),
            _ => None,
        }
    }
}

/// Node in the shared Core Image filter chain (`struct filter_chain`).
#[derive(Debug)]
pub struct FilterChainNode {
    pub filter: FilterType,
    pub ci_filter: CiFilterInstance,
    pub ci_params: Arc<[AtomicU32; NUM_FILTER_PARAM_MAX]>,
    pub psychedelic: PsychedelicState,
}

impl FilterChainNode {
    pub fn new(filter: FilterType, ci_filter: CiFilterInstance) -> Self {
        Self {
            filter,
            ci_filter,
            ci_params: Arc::new([
                AtomicU32::new(0.0f32.to_bits()),
                AtomicU32::new(0.0f32.to_bits()),
                AtomicU32::new(0.0f32.to_bits()),
                AtomicU32::new(0.0f32.to_bits()),
            ]),
            psychedelic: PsychedelicState::default(),
        }
    }

    /// Reads atomic float parameter `idx`.
    pub fn load_param(&self, idx: usize) -> f32 {
        f32::from_bits(self.ci_params[idx].load(Ordering::Relaxed))
    }

    /// Stores atomic float parameter `idx`.
    pub fn store_param(&self, idx: usize, val: f32) {
        self.ci_params[idx].store(val.to_bits(), Ordering::Relaxed);
    }
}

/// Appends a filter node to `fchain` (`filter_chain_AddFilter`).
pub fn filter_chain_add_filter(
    fchain: &mut Vec<FilterChainNode>,
    filter: FilterType,
    ci_filter: CiFilterInstance,
) -> usize {
    fchain.push(FilterChainNode::new(filter, ci_filter));
    fchain.len() - 1
}

/// Removes the first node matching `filter` from `fchain` (`filter_chain_RemoveFilter`).
pub fn filter_chain_remove_filter(fchain: &mut Vec<FilterChainNode>, filter: FilterType) -> bool {
    if let Some(pos) = fchain.iter().position(|n| n.filter == filter) {
        fchain.remove(pos);
        true
    } else {
        false
    }
}

/// Updates an atomic parameter slot on a [`FilterChainNode`] when a VLC variable changes
/// (`ParamsCallback`).
pub fn params_callback(
    filter: FilterType,
    ci_params: &[AtomicU32; NUM_FILTER_PARAM_MAX],
    psz_var: &str,
    newval: &VlcValue,
) -> VlcResult<()> {
    let idx = filter
        .as_index()
        .ok_or_else(|| VlcError::BadVar)?;
    let param_descs = FILTER_DESC_TABLE[idx].param_descs;

    let mut found = None;
    for (i, desc) in param_descs.iter().enumerate() {
        if i < NUM_FILTER_PARAM_MAX && desc.vlc == psz_var {
            found = Some((i, desc));
            break;
        }
    }
    let (param_idx, param_desc) = found.ok_or(VlcError::NoVar)?;

    let new_vlc_val = match (param_desc.vlc_type, newval) {
        (VlcVarType::Float, VlcValue::Float(v)) => *v,
        (VlcVarType::Integer, VlcValue::Int(v)) => *v as f32,
        _ => return Err(VlcError::BadVar),
    };

    let converted = filter_convert_param(new_vlc_val, param_desc);
    ci_params[param_idx].store(converted.to_bits(), Ordering::Relaxed);
    Ok(())
}

/// Initializes psychedelic center and segment count (`filter_PsychedelicInit`).
pub fn filter_psychedelic_init(fmt_in: &VideoFormat, fchain: &mut FilterChainNode) {
    fchain.psychedelic.x = (fmt_in.width / 2) as i32;
    fchain.psychedelic.y = (fmt_in.height / 2) as i32;
    fchain.psychedelic.count = PSYCHEDELIC_COUNT_DEFAULT;
}

/// Updates psychedelic center and count from mouse state and applies Core Image keys
/// (`filter_PsychedelicControl`).
pub fn filter_psychedelic_control(
    fmt_in: &VideoFormat,
    mouse_moved: bool,
    mouse: &MouseState,
    fchain: &mut FilterChainNode,
) {
    if mouse_moved {
        fchain.psychedelic.x = mouse.x;
        fchain.psychedelic.y = fmt_in.height as i32 - mouse.y - 1;

        if mouse.pressed != 0 {
            fchain.psychedelic.count += 1;
            if fchain.psychedelic.count > PSYCHEDELIC_COUNT_MAX {
                fchain.psychedelic.count = PSYCHEDELIC_COUNT_MIN;
            }
        }
    }

    // Mirrors @try/@catch for filters that may not support inputCenter / inputCount.
    fchain.ci_filter.set_vector2(
        "inputCenter",
        fchain.psychedelic.x as f32,
        fchain.psychedelic.y as f32,
    );
    fchain
        .ci_filter
        .set_float("inputCount", fchain.psychedelic.count as f32);
}

/// Picture passed through the Core Image filter pipeline (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct CiPicture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
    pub meta: VlcMeta,
    pub has_chained_pics: bool,
}

impl CiPicture {
    pub fn new(format: VideoFormat, data: Vec<u8>) -> Self {
        Self {
            format,
            frame: VlcFrame::new(data),
            meta: VlcMeta::new(),
            has_chained_pics: false,
        }
    }

    /// Copies picture timing/frame metadata from `src` (`CopyInfoAndRelease`).
    pub fn copy_info_from(&mut self, src: &Self) {
        self.frame.pts = src.frame.pts;
        self.frame.dts = src.frame.dts;
        self.frame.length = src.frame.length;
        self.frame.flags = src.frame.flags;
        self.frame.nb_samples = src.frame.nb_samples;
        self.meta = src.meta.clone();
    }
}

/// CVPX pixel buffer pool (`CVPixelBufferPoolRef`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CvpxPool {
    pub format: VideoFormat,
    pub capacity: usize,
    pub allocated_count: u64,
}

impl CvpxPool {
    pub fn create(format: VideoFormat, capacity: usize) -> Self {
        Self {
            format,
            capacity,
            allocated_count: 0,
        }
    }

    pub fn new_picture(&mut self) -> CiPicture {
        self.allocated_count += 1;
        let byte_len = (self.format.width as usize)
            .saturating_mul(self.format.height as usize)
            .saturating_mul(4);
        CiPicture::new(self.format.clone(), vec![0u8; byte_len])
    }
}

/// CVPX-to-CVPX converter configuration (`CVPX_to_CVPX_converter_Create`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CvpxConverter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub to_rgba: bool,
}

impl CvpxConverter {
    pub fn create(fmt_out: &VideoFormat, to_rgba: bool) -> Self {
        let mut fmt_in_conv = fmt_out.clone();
        let mut fmt_out_conv = fmt_out.clone();
        if to_rgba {
            fmt_out_conv.chroma = VLC_CODEC_CVPX_BGRA;
            fmt_out_conv.codec = VLC_CODEC_CVPX_BGRA;
        } else {
            fmt_in_conv.chroma = VLC_CODEC_CVPX_BGRA;
            fmt_in_conv.codec = VLC_CODEC_CVPX_BGRA;
        }
        Self {
            fmt_in: fmt_in_conv,
            fmt_out: fmt_out_conv,
            to_rgba,
        }
    }

    /// Converts picture format metadata (preserving pixel payload if packed).
    pub fn convert(&self, mut pic: CiPicture) -> VlcResult<CiPicture> {
        if pic.has_chained_pics {
            return Err(VlcError::Generic(
                "chained pictures are not supported by CVPX converter".to_string(),
            ));
        }
        pic.format = self.fmt_out.clone();
        Ok(pic)
    }
}

/// Video context category (`vlc_video_context`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VideoContextType {
    Other,
    Cvpx,
}

/// Video context carrying optional shared `CVPX_VIDEO_CONTEXT_CIFILTERS` private state.
#[derive(Debug, Clone)]
pub struct VideoContext {
    pub kind: VideoContextType,
    pub has_decoder_device: bool,
    pub ci_filters_ctx: Option<Arc<Mutex<CiFiltersCtx>>>,
}

impl VideoContext {
    pub fn new_cvpx(has_decoder_device: bool) -> Self {
        Self {
            kind: VideoContextType::Cvpx,
            has_decoder_device,
            ci_filters_ctx: None,
        }
    }
}

/// Core Image rendering backend (`CIContext`).
///
/// Executes pure-Rust software equivalents for the built-in Core Image filters on
/// BGRA8 buffers while keeping exact filter parameter snapshots on every pass.
#[derive(Debug, Default)]
pub struct CiContext {
    pub renders_count: u64,
}

impl CiContext {
    pub fn new() -> Self {
        Self::default()
    }

    /// Renders `fchain` over `src` into `dst`.
    pub fn render(
        &mut self,
        fmt_in: &VideoFormat,
        mouse_moved: bool,
        mouse: &MouseState,
        fchain: &mut [FilterChainNode],
        src: &CiPicture,
        dst: &mut CiPicture,
    ) -> VlcResult<()> {
        self.renders_count += 1;

        let width = src.format.width as usize;
        let height = src.format.height as usize;
        let expected_bgra_len = width.saturating_mul(height).saturating_mul(4);

        let mut work = if src.frame.data.len() == expected_bgra_len && expected_bgra_len > 0 {
            src.frame.data.clone()
        } else {
            dst.frame.data = src.frame.data.clone();
            Vec::new()
        };

        let mut applied_names = Vec::with_capacity(fchain.len());

        for node in fchain.iter_mut() {
            let idx = node
                .filter
                .as_index()
                .ok_or_else(|| VlcError::Generic("invalid filter type in chain".to_string()))?;
            let desc = &FILTER_DESC_TABLE[idx];

            for (i, param_desc) in desc.param_descs.iter().enumerate() {
                let val = node.load_param(i);
                node.ci_filter.set_float(param_desc.ci, val);
            }

            if desc.hook == FilterHook::Psychedelic {
                filter_psychedelic_control(fmt_in, mouse_moved, mouse, node);
            }

            applied_names.push(node.ci_filter.name.clone());

            if !work.is_empty() {
                apply_ci_filter_bgra(node, width, height, &mut work);
            }
        }

        if !work.is_empty() {
            dst.frame.data = work;
        }
        dst.copy_info_from(src);
        dst.meta.set("ci-filters-applied", applied_names.join(","));
        Ok(())
    }
}

fn apply_ci_filter_bgra(node: &FilterChainNode, width: usize, height: usize, buf: &mut [u8]) {
    match node.filter {
        FilterType::AdjustHue => {
            let angle = node.ci_filter.get_float("inputAngle").unwrap_or(0.0);
            if angle.abs() < f32::EPSILON {
                return;
            }
            let cos_a = angle.cos();
            let sin_a = angle.sin();
            let one_third = 1.0f32 / 3.0;
            let sq_one_third = one_third.sqrt();
            for px in buf.chunks_exact_mut(4) {
                let b = px[0] as f32 / 255.0;
                let g = px[1] as f32 / 255.0;
                let r = px[2] as f32 / 255.0;

                let dot = (r + g + b) * one_third;
                // Rodrigues rotation around (1,1,1)/sqrt(3)
                let cr = (g - b) * sq_one_third;
                let cg = (b - r) * sq_one_third;
                let cb = (r - g) * sq_one_third;

                let nr = r * cos_a + cr * sin_a + dot * (1.0 - cos_a);
                let ng = g * cos_a + cg * sin_a + dot * (1.0 - cos_a);
                let nb = b * cos_a + cb * sin_a + dot * (1.0 - cos_a);

                px[0] = (nb.clamp(0.0, 1.0) * 255.0).round() as u8;
                px[1] = (ng.clamp(0.0, 1.0) * 255.0).round() as u8;
                px[2] = (nr.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        FilterType::AdjustColorControls => {
            let contrast = node.ci_filter.get_float("inputContrast").unwrap_or(1.0);
            let brightness = node.ci_filter.get_float("inputBrightness").unwrap_or(0.0);
            let saturation = node.ci_filter.get_float("inputSaturation").unwrap_or(1.0);
            for px in buf.chunks_exact_mut(4) {
                let b = px[0] as f32 / 255.0;
                let g = px[1] as f32 / 255.0;
                let r = px[2] as f32 / 255.0;

                let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                let sr = luma + (r - luma) * saturation;
                let sg = luma + (g - luma) * saturation;
                let sb = luma + (b - luma) * saturation;

                let cr = (sr - 0.5) * contrast + 0.5 + brightness;
                let cg = (sg - 0.5) * contrast + 0.5 + brightness;
                let cb = (sb - 0.5) * contrast + 0.5 + brightness;

                px[0] = (cb.clamp(0.0, 1.0) * 255.0).round() as u8;
                px[1] = (cg.clamp(0.0, 1.0) * 255.0).round() as u8;
                px[2] = (cr.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        FilterType::AdjustGamma => {
            let power = node.ci_filter.get_float("inputPower").unwrap_or(1.0);
            if (power - 1.0).abs() < f32::EPSILON {
                return;
            }
            for px in buf.chunks_exact_mut(4) {
                for ch in &mut px[..3] {
                    let c = (*ch as f32 / 255.0).clamp(0.0, 1.0).powf(power);
                    *ch = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
        }
        FilterType::Invert => {
            for px in buf.chunks_exact_mut(4) {
                px[0] = 255 - px[0];
                px[1] = 255 - px[1];
                px[2] = 255 - px[2];
            }
        }
        FilterType::Posterize => {
            let levels = node
                .ci_filter
                .get_float("inputLevels")
                .unwrap_or(6.0)
                .max(2.0);
            let denom = levels - 1.0;
            for px in buf.chunks_exact_mut(4) {
                for ch in &mut px[..3] {
                    let c = *ch as f32 / 255.0;
                    let q = (c * denom).round() / denom;
                    *ch = (q.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
        }
        FilterType::Sepia => {
            let intensity = node
                .ci_filter
                .get_float("inputIntensity")
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);
            for px in buf.chunks_exact_mut(4) {
                let b = px[0] as f32 / 255.0;
                let g = px[1] as f32 / 255.0;
                let r = px[2] as f32 / 255.0;

                let sr = (0.393 * r + 0.769 * g + 0.189 * b).min(1.0);
                let sg = (0.349 * r + 0.686 * g + 0.168 * b).min(1.0);
                let sb = (0.272 * r + 0.534 * g + 0.131 * b).min(1.0);

                let nr = r + (sr - r) * intensity;
                let ng = g + (sg - g) * intensity;
                let nb = b + (sb - b) * intensity;

                px[0] = (nb.clamp(0.0, 1.0) * 255.0).round() as u8;
                px[1] = (ng.clamp(0.0, 1.0) * 255.0).round() as u8;
                px[2] = (nr.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        FilterType::Sharpen => {
            let sharpness = node.ci_filter.get_float("inputSharpness").unwrap_or(0.4);
            if sharpness.abs() < f32::EPSILON || width < 3 || height < 3 {
                return;
            }
            let src = buf.to_vec();
            let stride = width * 4;
            for y in 1..(height - 1) {
                for x in 1..(width - 1) {
                    let center = y * stride + x * 4;
                    let up = (y - 1) * stride + x * 4;
                    let down = (y + 1) * stride + x * 4;
                    let left = y * stride + (x - 1) * 4;
                    let right = y * stride + (x + 1) * 4;
                    for c in 0..3 {
                        let lap = 4.0 * src[center + c] as f32
                            - src[up + c] as f32
                            - src[down + c] as f32
                            - src[left + c] as f32
                            - src[right + c] as f32;
                        let v = (src[center + c] as f32 + sharpness * lap).clamp(0.0, 255.0);
                        buf[center + c] = v.round() as u8;
                    }
                }
            }
        }
        FilterType::Psychedelic => {
            let count = node.psychedelic.count.max(PSYCHEDELIC_COUNT_MIN) as f32;
            let cx = node.psychedelic.x as f32;
            let cy = node.psychedelic.y as f32;
            let sector = std::f32::consts::TAU / count;
            let src = buf.to_vec();
            for y in 0..height {
                for x in 0..width {
                    let dx = x as f32 - cx;
                    let dy = y as f32 - cy;
                    let r = (dx * dx + dy * dy).sqrt();
                    let mut theta = dy.atan2(dx).rem_euclid(std::f32::consts::TAU);
                    let sector_idx = (theta / sector).floor();
                    theta -= sector_idx * sector;
                    if (sector_idx as u32) % 2 == 1 {
                        theta = sector - theta;
                    }
                    let sx = (cx + r * theta.cos()).round() as isize;
                    let sy = (cy + r * theta.sin()).round() as isize;
                    let sx = sx.clamp(0, width as isize - 1) as usize;
                    let sy = sy.clamp(0, height as isize - 1) as usize;

                    let dst_i = (y * width + x) * 4;
                    let src_i = (sy * width + sx) * 4;
                    buf[dst_i..dst_i + 4].copy_from_slice(&src[src_i..src_i + 4]);
                }
            }
        }
        FilterType::Custom | FilterType::None => {}
    }
}

/// Shared Core Image filters context (`struct ci_filters_ctx`).
#[derive(Debug)]
pub struct CiFiltersCtx {
    pub cvpx_pool: CvpxPool,
    pub cvpx_pool_fmt: VideoFormat,
    pub ci_ctx: CiContext,
    pub fchain: Vec<FilterChainNode>,
    pub src_converter: Option<CvpxConverter>,
    pub dst_converter: Option<CvpxConverter>,
}

/// Active Core Image video filter instance (`filter_t` + `filter_sys_t`).
#[derive(Debug)]
pub struct CiFilterSys {
    pub psz_filter: &'static str,
    pub mouse_moved: bool,
    pub old_mouse: MouseState,
    pub mouse: MouseState,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx_out: VideoContext,
    pub ctx: Arc<Mutex<CiFiltersCtx>>,
    pub vars: HashMap<String, VlcValue>,
}

fn default_var_value(vlc_type: VlcVarType) -> VlcValue {
    match vlc_type {
        VlcVarType::Float => VlcValue::Float(1.0),
        VlcVarType::Integer => VlcValue::Int(0),
    }
}

fn open_filter_init(
    fmt_in: &VideoFormat,
    vars: &HashMap<String, VlcValue>,
    node: &mut FilterChainNode,
) -> VlcResult<()> {
    let idx = node
        .filter
        .as_index()
        .ok_or_else(|| VlcError::Generic("invalid filter type".to_string()))?;
    let desc = &FILTER_DESC_TABLE[idx];

    for (i, param_desc) in desc.param_descs.iter().enumerate() {
        let val = vars
            .get(param_desc.vlc)
            .cloned()
            .unwrap_or_else(|| default_var_value(param_desc.vlc_type));
        let vlc_param_val = match (param_desc.vlc_type, &val) {
            (VlcVarType::Float, VlcValue::Float(v)) => *v,
            (VlcVarType::Integer, VlcValue::Int(v)) => *v as f32,
            _ => return Err(VlcError::BadVar),
        };
        node.store_param(i, filter_convert_param(vlc_param_val, param_desc));
    }

    if desc.hook == FilterHook::Psychedelic {
        filter_psychedelic_init(fmt_in, node);
    }

    Ok(())
}

fn resolve_ci_filter_name(
    filter_type: FilterType,
    vars: &HashMap<String, VlcValue>,
) -> VlcResult<String> {
    if let Some(name) = filter_desc_table_get_filter_name(filter_type) {
        return Ok(name.to_string());
    }
    match vars.get(CI_CUSTOM_FILTER_VAR) {
        Some(VlcValue::String(s)) => Ok(s.clone()),
        None => Ok(CI_CUSTOM_FILTER_DEFAULT.to_string()),
        Some(_) => Err(VlcError::BadVar),
    }
}

fn open_create_filters(
    fmt_in: &VideoFormat,
    vars: &HashMap<String, VlcValue>,
    fchain: &mut Vec<FilterChainNode>,
    filter_types: &[FilterType; NUM_MAX_EQUIVALENT_VLC_FILTERS],
) -> VlcResult<()> {
    let initial_len = fchain.len();

    for &ft in filter_types {
        if ft == FilterType::None {
            break;
        }
        let ci_name = resolve_ci_filter_name(ft, vars)?;
        let Some(ci_filter) = CiFilterInstance::with_name(ci_name) else {
            fchain.truncate(initial_len);
            return Err(VlcError::Generic(
                "Core Image filter could not be created".to_string(),
            ));
        };

        let pos = filter_chain_add_filter(fchain, ft, ci_filter);
        if let Err(err) = open_filter_init(fmt_in, vars, &mut fchain[pos]) {
            fchain.truncate(initial_len);
            return Err(err);
        }
    }

    Ok(())
}

impl CiFilterSys {
    /// Opens a Core Image filter module instance (`Open`).
    pub fn open(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        vctx_in: &VideoContext,
        vars: HashMap<String, VlcValue>,
        psz_filter: &'static str,
    ) -> VlcResult<Self> {
        if !is_supported_cvpx_chroma(fmt_in.chroma) {
            return Err(VlcError::Generic(format!(
                "unsupported chroma {} for Core Image filter",
                fmt_in.chroma
            )));
        }

        if vctx_in.kind != VideoContextType::Cvpx {
            return Err(VlcError::Generic(
                "input video context must be CVPX".to_string(),
            ));
        }

        let filter_types = filter_desc_table_get_filter_types(psz_filter)?;

        let (ctx_arc, mut vctx_out) = if let Some(existing) = &vctx_in.ci_filters_ctx {
            (Arc::clone(existing), vctx_in.clone())
        } else {
            if !vctx_in.has_decoder_device {
                return Err(VlcError::Generic("Missing decoder device".to_string()));
            }
            let mut cvpx_pool_fmt = fmt_out.clone();
            let (src_converter, dst_converter) = if needs_bgra_conversion(fmt_in.chroma) {
                let src_c = CvpxConverter::create(&fmt_out, true);
                let dst_c = CvpxConverter::create(&fmt_out, false);
                cvpx_pool_fmt.chroma = VLC_CODEC_CVPX_BGRA;
                cvpx_pool_fmt.codec = VLC_CODEC_CVPX_BGRA;
                (Some(src_c), Some(dst_c))
            } else {
                (None, None)
            };

            let ctx = Arc::new(Mutex::new(CiFiltersCtx {
                cvpx_pool: CvpxPool::create(cvpx_pool_fmt.clone(), 2),
                cvpx_pool_fmt,
                ci_ctx: CiContext::new(),
                fchain: Vec::new(),
                src_converter,
                dst_converter,
            }));

            let mut out = VideoContext::new_cvpx(true);
            out.ci_filters_ctx = Some(Arc::clone(&ctx));
            (ctx, out)
        };

        {
            let mut guard = ctx_arc
                .lock()
                .map_err(|_| VlcError::Generic("ci_filters context poisoned".to_string()))?;
            open_create_filters(&fmt_in, &vars, &mut guard.fchain, &filter_types)?;
        }

        vctx_out.ci_filters_ctx = Some(Arc::clone(&ctx_arc));

        Ok(Self {
            psz_filter,
            mouse_moved: false,
            old_mouse: MouseState::default(),
            mouse: MouseState::default(),
            fmt_in,
            fmt_out,
            vctx_out,
            ctx: ctx_arc,
            vars,
        })
    }

    pub fn open_adjust(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        vctx_in: &VideoContext,
        vars: HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        Self::open(fmt_in, fmt_out, vctx_in, vars, "adjust")
    }

    pub fn open_invert(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        vctx_in: &VideoContext,
        vars: HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        Self::open(fmt_in, fmt_out, vctx_in, vars, "invert")
    }

    pub fn open_posterize(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        vctx_in: &VideoContext,
        vars: HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        Self::open(fmt_in, fmt_out, vctx_in, vars, "posterize")
    }

    pub fn open_sepia(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        vctx_in: &VideoContext,
        vars: HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        Self::open(fmt_in, fmt_out, vctx_in, vars, "sepia")
    }

    pub fn open_sharpen(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        vctx_in: &VideoContext,
        vars: HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        Self::open(fmt_in, fmt_out, vctx_in, vars, "sharpen")
    }

    pub fn open_psychedelic(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        vctx_in: &VideoContext,
        vars: HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        Self::open(fmt_in, fmt_out, vctx_in, vars, "psychedelic")
    }

    pub fn open_custom(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        vctx_in: &VideoContext,
        vars: HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        Self::open(fmt_in, fmt_out, vctx_in, vars, "custom")
    }

    /// Updates a live VLC variable and triggers [`params_callback`] on matching filter nodes.
    pub fn set_var(&mut self, psz_var: &str, newval: VlcValue) -> VlcResult<()> {
        let filter_types = filter_desc_table_get_filter_types(self.psz_filter)?;
        let guard = self
            .ctx
            .lock()
            .map_err(|_| VlcError::Generic("ci_filters context poisoned".to_string()))?;

        let mut updated = false;
        for node in &guard.fchain {
            if filter_types.contains(&node.filter) {
                match params_callback(node.filter, &node.ci_params, psz_var, &newval) {
                    Ok(()) => updated = true,
                    Err(VlcError::NoVar) => {}
                    Err(e) => return Err(e),
                }
            }
        }

        if !updated {
            return Err(VlcError::NoVar);
        }
        self.vars.insert(psz_var.to_string(), newval);
        Ok(())
    }

    /// Records a mouse event for interactive filters (`Mouse`).
    pub fn mouse(&mut self, new_mouse: MouseState, old_mouse: MouseState) -> VlcResult<()> {
        self.old_mouse = old_mouse;
        self.mouse = new_mouse;
        self.mouse_moved = true;
        Ok(())
    }

    /// Filters a video picture through the shared Core Image chain (`Filter`).
    pub fn filter(&mut self, mut src: CiPicture) -> VlcResult<CiPicture> {
        let filter_types = filter_desc_table_get_filter_types(self.psz_filter)?;

        let mut guard = self
            .ctx
            .lock()
            .map_err(|_| VlcError::Generic("ci_filters context poisoned".to_string()))?;

        let Some(head) = guard.fchain.first() else {
            return Ok(src);
        };
        if head.filter != filter_types[0] {
            return Ok(src);
        }

        if let Some(src_conv) = &guard.src_converter {
            src = src_conv.convert(src)?;
        }

        let mut dst = guard.cvpx_pool.new_picture();
        let CiFiltersCtx {
            ci_ctx,
            fchain,
            dst_converter,
            ..
        } = &mut *guard;

        let render_res = ci_ctx.render(
            &self.fmt_in,
            self.mouse_moved,
            &self.mouse,
            fchain,
            &src,
            &mut dst,
        );
        self.mouse_moved = false;
        render_res?;

        if let Some(dst_conv) = dst_converter {
            dst = dst_conv.convert(dst)?;
        }

        Ok(dst)
    }

    /// Removes this filter instance's nodes from the shared chain (`Close`).
    pub fn close(self) -> VlcResult<()> {
        let filter_types = filter_desc_table_get_filter_types(self.psz_filter)?;
        let mut guard = self
            .ctx
            .lock()
            .map_err(|_| VlcError::Generic("ci_filters context poisoned".to_string()))?;

        for &ft in &filter_types {
            if ft == FilterType::None {
                break;
            }
            filter_chain_remove_filter(&mut guard.fchain, ft);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn param_conversion_linear_and_piecewise_gamma() {
        // Hue: [-180, +180] -> [+3, -3]
        let hue_desc = &FILTER_DESC_TABLE[FilterType::AdjustHue.as_index().unwrap()].param_descs[0];
        assert!((filter_convert_param(-180.0, hue_desc) - 3.0).abs() < 1e-5);
        assert!((filter_convert_param(0.0, hue_desc) - 0.0).abs() < 1e-5);
        assert!((filter_convert_param(180.0, hue_desc) - (-3.0)).abs() < 1e-5);
        // Clipping beyond bounds
        assert!((filter_convert_param(360.0, hue_desc) - (-3.0)).abs() < 1e-5);

        // Gamma piecewise: [0.01, 1.0] -> [10.0, 1.0], [1.0, 10.0] -> [1.0, 0.01]
        let gamma_desc =
            &FILTER_DESC_TABLE[FilterType::AdjustGamma.as_index().unwrap()].param_descs[0];
        assert!((filter_convert_param(0.01, gamma_desc) - 10.0).abs() < 1e-4);
        assert!((filter_convert_param(1.0, gamma_desc) - 1.0).abs() < 1e-4);
        assert!((filter_convert_param(10.0, gamma_desc) - 0.01).abs() < 1e-4);
        assert!((filter_convert_param(5.5, gamma_desc) - 0.505).abs() < 1e-3);
    }

    #[test]
    fn filter_types_lookup_and_chain_lifecycle() {
        let adjust = filter_desc_table_get_filter_types("adjust").unwrap();
        assert_eq!(
            adjust,
            [
                FilterType::AdjustHue,
                FilterType::AdjustColorControls,
                FilterType::AdjustGamma
            ]
        );

        let sepia = filter_desc_table_get_filter_types("sepia").unwrap();
        assert_eq!(sepia, [FilterType::Sepia, FilterType::None, FilterType::None]);
        assert!(filter_desc_table_get_filter_types("nonexistent").is_err());
        assert_eq!(filter_desc_table_get_filter_name(FilterType::Custom), None);
        assert_eq!(
            filter_desc_table_get_filter_name(FilterType::Invert),
            Some("CIColorInvert")
        );
    }

    #[test]
    fn shared_context_chained_filters_render_and_close() {
        let fmt = VideoFormat::new(VLC_CODEC_CVPX_UYVY, 2, 2);
        let vctx_in = VideoContext::new_cvpx(true);

        let mut invert = CiFilterSys::open_invert(fmt.clone(), fmt.clone(), &vctx_in, HashMap::new())
            .expect("invert open should succeed");

        let mut sepia_vars = HashMap::new();
        sepia_vars.insert("sepia-intensity".to_string(), VlcValue::Int(255));
        let mut sepia =
            CiFilterSys::open_sepia(fmt.clone(), fmt.clone(), &invert.vctx_out, sepia_vars)
                .expect("sepia open should reuse shared context");

        // Verify UYVY triggered BGRA converter pair
        {
            let ctx_guard = invert.ctx.lock().unwrap();
            assert!(ctx_guard.src_converter.is_some());
            assert!(ctx_guard.dst_converter.is_some());
            assert_eq!(ctx_guard.fchain.len(), 2);
        }

        let mut src = CiPicture::new(
            fmt.clone(),
            vec![
                10, 20, 30, 255, //
                40, 50, 60, 255, //
                70, 80, 90, 255, //
                100, 110, 120, 255,
            ],
        );
        src.frame.pts = VLC_TICK_0 + 42_000;

        // Non-head filter passes frame through without running chain twice
        let passthrough = sepia.filter(src.clone()).unwrap();
        assert_eq!(passthrough.frame.data, src.frame.data);

        // Head filter executes the full chain (invert + sepia)
        let out = invert.filter(src).unwrap();
        assert_eq!(out.frame.pts, VLC_TICK_0 + 42_000);
        assert_eq!(
            out.meta.get("ci-filters-applied"),
            Some("CIColorInvert,CISepiaTone")
        );
        assert_eq!(out.format.chroma, VLC_CODEC_CVPX_UYVY);

        let ctx_ref = Arc::clone(&invert.ctx);
        invert.close().unwrap();
        assert_eq!(ctx_ref.lock().unwrap().fchain.len(), 1);
        sepia.close().unwrap();
        assert_eq!(ctx_ref.lock().unwrap().fchain.len(), 0);
    }

    #[test]
    fn psychedelic_mouse_updates_center_and_wraps_count() {
        let fmt = VideoFormat::new(VLC_CODEC_CVPX_BGRA, 100, 80);
        let vctx_in = VideoContext::new_cvpx(true);
        let mut sys =
            CiFilterSys::open_psychedelic(fmt.clone(), fmt.clone(), &vctx_in, HashMap::new())
                .unwrap();

        let src = CiPicture::new(fmt.clone(), vec![128u8; 100 * 80 * 4]);
        sys.mouse(
            MouseState {
                x: 25,
                y: 10,
                pressed: 1,
            },
            MouseState::default(),
        )
        .unwrap();

        let _ = sys.filter(src).unwrap();
        let guard = sys.ctx.lock().unwrap();
        let node = &guard.fchain[0];
        assert_eq!(node.psychedelic.x, 25);
        assert_eq!(node.psychedelic.y, 80 - 10 - 1);
        assert_eq!(node.psychedelic.count, PSYCHEDELIC_COUNT_DEFAULT + 1);
    }
}
