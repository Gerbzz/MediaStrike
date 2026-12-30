//! Pure-Rust port of `videolan/vlc` `modules/hw/vaapi/vlc_vaapi.c`.
//!
//! Original C source: `modules/hw/vaapi/vlc_vaapi.c` (~628 LOC)
//! Copyright (C) 2017 VLC authors, VideoLAN and VideoLabs
//! Authors: Thomas Guillem <thomas@gllm.fr>, Petri Hintukainen <phintuka@gmail.com>,
//!          Victorien Le Couviour--Tuffet <victorien.lecouviour.tuffet@gmail.com>
//! Licensed under LGPL-2.1-or-later (compatible with GPL-2.0-or-later).

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// VLC VAAPI opaque 4:2:0 8-bit chroma (`VLC_CODEC_VAAPI_420`).
pub const VLC_CODEC_VAAPI_420: VlcFourcc = VlcFourcc::from_bytes(*b"VAOP");
/// VLC VAAPI opaque 4:2:0 10-bit chroma (`VLC_CODEC_VAAPI_420_10BPP`).
pub const VLC_CODEC_VAAPI_420_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO0");
/// VLC VAAPI opaque 4:2:0 12-bit chroma (`VLC_CODEC_VAAPI_420_12BPP`).
pub const VLC_CODEC_VAAPI_420_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO2");
/// VLC VAAPI opaque 4:2:2 10-bit chroma (`VLC_CODEC_VAAPI_422_10BPP`).
pub const VLC_CODEC_VAAPI_422_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA20");
/// VLC VAAPI opaque 4:2:2 12-bit chroma (`VLC_CODEC_VAAPI_422_12BPP`).
pub const VLC_CODEC_VAAPI_422_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA22");
/// VLC VAAPI opaque 4:4:4 8-bit chroma (`VLC_CODEC_VAAPI_444`).
pub const VLC_CODEC_VAAPI_444: VlcFourcc = VlcFourcc::from_bytes(*b"VA4P");
/// VLC VAAPI opaque 4:4:4 10-bit chroma (`VLC_CODEC_VAAPI_444_10BPP`).
pub const VLC_CODEC_VAAPI_444_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA40");
/// VLC VAAPI opaque 4:4:4 12-bit chroma (`VLC_CODEC_VAAPI_444_12BPP`).
pub const VLC_CODEC_VAAPI_444_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA42");

/// VA-API render target format flags (`VA_RT_FORMAT_*`).
pub const VA_RT_FORMAT_YUV420: u32 = 0x0000_0001;
pub const VA_RT_FORMAT_YUV422: u32 = 0x0000_0002;
pub const VA_RT_FORMAT_YUV444: u32 = 0x0000_0004;
pub const VA_RT_FORMAT_YUV420_10BPP: u32 = 0x0000_0100;
pub const VA_RT_FORMAT_YUV422_10: u32 = 0x0000_0200;
pub const VA_RT_FORMAT_YUV444_10: u32 = 0x0000_0400;
pub const VA_RT_FORMAT_YUV420_12: u32 = 0x0000_1000;
pub const VA_RT_FORMAT_YUV422_12: u32 = 0x0000_2000;
pub const VA_RT_FORMAT_YUV444_12: u32 = 0x0000_4000;

/// VA-API pixel format FourCC constants (`VA_FOURCC_*`).
pub const VA_FOURCC_NV12: i32 = u32::from_le_bytes(*b"NV12") as i32;
pub const VA_FOURCC_P010: i32 = u32::from_le_bytes(*b"P010") as i32;
pub const VA_FOURCC_P012: i32 = u32::from_le_bytes(*b"P012") as i32;
pub const VA_FOURCC_Y210: i32 = u32::from_le_bytes(*b"Y210") as i32;
pub const VA_FOURCC_Y212: i32 = u32::from_le_bytes(*b"Y212") as i32;
pub const VA_FOURCC_XYUV: i32 = u32::from_le_bytes(*b"XYUV") as i32;
pub const VA_FOURCC_Y410: i32 = u32::from_le_bytes(*b"Y410") as i32;
pub const VA_FOURCC_Y412: i32 = u32::from_le_bytes(*b"Y412") as i32;

/// Sentinel invalid VA object ID (`VA_INVALID_ID`).
pub const VA_INVALID_ID: u32 = 0xFFFF_FFFF;
/// Sentinel invalid VA surface ID (`VA_INVALID_SURFACE`).
pub const VA_INVALID_SURFACE: u32 = VA_INVALID_ID;
/// Surface attribute settable flag (`VA_SURFACE_ATTRIB_SETTABLE`).
pub const VA_SURFACE_ATTRIB_SETTABLE: u32 = 0x0000_0002;
/// Maximum number of VA video processing filter types (`VAProcFilterCount`).
pub const VA_PROC_FILTER_COUNT: usize = 10;

/// VA-API status code (`VAStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VaStatus(pub i32);

impl VaStatus {
    pub const SUCCESS: Self = Self(0x0000_0000);
    pub const ERROR_OPERATION_FAILED: Self = Self(0x0000_0001);
    pub const ERROR_ALLOCATION_FAILED: Self = Self(0x0000_0002);
    pub const ERROR_INVALID_DISPLAY: Self = Self(0x0000_0003);
    pub const ERROR_INVALID_CONFIG: Self = Self(0x0000_0004);
    pub const ERROR_INVALID_CONTEXT: Self = Self(0x0000_0005);
    pub const ERROR_INVALID_SURFACE: Self = Self(0x0000_0006);
    pub const ERROR_INVALID_BUFFER: Self = Self(0x0000_0007);
    pub const ERROR_INVALID_IMAGE: Self = Self(0x0000_0008);
    pub const ERROR_INVALID_PARAMETER: Self = Self(0x0000_0012);
    pub const ERROR_UNSUPPORTED_PROFILE: Self = Self(0x0000_0013);
    pub const ERROR_UNSUPPORTED_ENTRYPOINT: Self = Self(0x0000_0014);
    pub const ERROR_UNSUPPORTED_RT_FORMAT: Self = Self(0x0000_0015);
    pub const ERROR_UNSUPPORTED_BUFFERTYPE: Self = Self(0x0000_0016);
    pub const ERROR_UNSUPPORTED_FILTER: Self = Self(0x0000_0020);
    pub const ERROR_UNIMPLEMENTED: Self = Self(0x0000_0024);

    pub fn is_success(self) -> bool {
        self == Self::SUCCESS
    }

    pub fn default_error_str(self) -> &'static str {
        match self {
            Self::SUCCESS => "success, no error",
            Self::ERROR_OPERATION_FAILED => "operation failed",
            Self::ERROR_ALLOCATION_FAILED => "resource allocation failed",
            Self::ERROR_INVALID_DISPLAY => "invalid VADisplay",
            Self::ERROR_INVALID_CONFIG => "invalid VAConfigID",
            Self::ERROR_INVALID_CONTEXT => "invalid VAContextID",
            Self::ERROR_INVALID_SURFACE => "invalid VASurfaceID",
            Self::ERROR_INVALID_BUFFER => "invalid VABufferID",
            Self::ERROR_INVALID_IMAGE => "invalid VAImageID",
            Self::ERROR_INVALID_PARAMETER => "invalid parameter",
            Self::ERROR_UNSUPPORTED_PROFILE => "the requested VAProfile is not supported",
            Self::ERROR_UNSUPPORTED_ENTRYPOINT => "the requested VAEntryPoint is not supported",
            Self::ERROR_UNSUPPORTED_RT_FORMAT => "the requested RT Format is not supported",
            Self::ERROR_UNSUPPORTED_BUFFERTYPE => "the requested VABufferType is not supported",
            Self::ERROR_UNSUPPORTED_FILTER => "the requested VAProcFilter is not supported",
            Self::ERROR_UNIMPLEMENTED => "the requested function is not implemented",
            _ => "unknown VA error",
        }
    }
}

impl fmt::Display for VaStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:x} {}", self.0, self.default_error_str())
    }
}

pub type VaConfigId = u32;
pub type VaContextId = u32;
pub type VaBufferId = u32;
pub type VaSurfaceId = u32;
pub type VaImageId = u32;

/// VA-API codec profile (`VAProfile`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaProfile {
    None,
    Mpeg2Simple,
    Mpeg2Main,
    Mpeg4Simple,
    Mpeg4AdvancedSimple,
    Mpeg4Main,
    H264Main,
    H264High,
    Vc1Simple,
    Vc1Main,
    Vc1Advanced,
    H263Baseline,
    JpegBaseline,
    H264ConstrainedBaseline,
    Vp8Version0_3,
    H264MultiviewHigh,
    H264StereoHigh,
    HevcMain,
    HevcMain10,
    Vp9Profile0,
    Vp9Profile1,
    Vp9Profile2,
    Vp9Profile3,
    Av1Profile0,
    Av1Profile1,
    Other(i32),
}

impl VaProfile {
    pub const fn as_raw(self) -> i32 {
        match self {
            Self::None => -1,
            Self::Mpeg2Simple => 0,
            Self::Mpeg2Main => 1,
            Self::Mpeg4Simple => 2,
            Self::Mpeg4AdvancedSimple => 3,
            Self::Mpeg4Main => 4,
            Self::H264Main => 6,
            Self::H264High => 7,
            Self::Vc1Simple => 8,
            Self::Vc1Main => 9,
            Self::Vc1Advanced => 10,
            Self::H263Baseline => 11,
            Self::JpegBaseline => 12,
            Self::H264ConstrainedBaseline => 13,
            Self::Vp8Version0_3 => 14,
            Self::H264MultiviewHigh => 15,
            Self::H264StereoHigh => 16,
            Self::HevcMain => 17,
            Self::HevcMain10 => 18,
            Self::Vp9Profile0 => 19,
            Self::Vp9Profile1 => 20,
            Self::Vp9Profile2 => 21,
            Self::Vp9Profile3 => 22,
            Self::Av1Profile0 => 32,
            Self::Av1Profile1 => 33,
            Self::Other(v) => v,
        }
    }
}

/// VA-API entrypoint (`VAEntrypoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaEntrypoint {
    Vld,
    Izzy,
    Idct,
    MoComp,
    Deblocking,
    EncSlice,
    EncPicture,
    EncSliceLp,
    VideoProc,
    Fei,
    Stats,
    Other(i32),
}

impl VaEntrypoint {
    pub const fn as_raw(self) -> i32 {
        match self {
            Self::Vld => 1,
            Self::Izzy => 2,
            Self::Idct => 3,
            Self::MoComp => 4,
            Self::Deblocking => 5,
            Self::EncSlice => 6,
            Self::EncPicture => 7,
            Self::EncSliceLp => 8,
            Self::VideoProc => 10,
            Self::Fei => 11,
            Self::Stats => 12,
            Self::Other(v) => v,
        }
    }
}

/// VA-API buffer type (`VABufferType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaBufferType {
    PictureParameter,
    IqMatrix,
    BitPlane,
    SliceGroupMap,
    SliceParameter,
    SliceData,
    MacroblockParameter,
    ResidualData,
    DeblockingParameter,
    Image,
    ProtectedSliceData,
    QMatrix,
    HuffmanTable,
    Probability,
    ProcPipelineParameter,
    ProcFilterParameter,
    Other(u32),
}

/// VA-API config attribute type (`VAConfigAttribType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaConfigAttribType {
    RtFormat,
    SpatialResidual,
    SpatialClipping,
    IntraResidual,
    Encryption,
    RateControl,
    DecSliceMode,
    MaxPictureWidth,
    MaxPictureHeight,
    Other(u32),
}

/// VA-API configuration attribute (`VAConfigAttrib`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VaConfigAttrib {
    pub attrib_type: VaConfigAttribType,
    pub value: u32,
}

/// VA-API surface attribute type (`VASurfaceAttribType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaSurfaceAttribType {
    None,
    PixelFormat,
    MinWidth,
    MaxWidth,
    MinHeight,
    MaxHeight,
    MemoryType,
    ExternalBufferDescriptor,
    UsageHint,
    Other(u32),
}

/// VA-API generic attribute value (`VAGenericValue`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum VaGenericValue {
    Integer(i32),
    Float(f32),
    Pointer(usize),
}

/// VA-API surface attribute (`VASurfaceAttrib`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VaSurfaceAttrib {
    pub attrib_type: VaSurfaceAttribType,
    pub flags: u32,
    pub value: VaGenericValue,
}

/// VA-API image format (`VAImageFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VaImageFormat {
    pub fourcc: u32,
    pub byte_order: u32,
    pub bits_per_pixel: u32,
    pub depth: u32,
    pub red_mask: u32,
    pub green_mask: u32,
    pub blue_mask: u32,
    pub alpha_mask: u32,
}

/// VA-API image (`VAImage`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VaImage {
    pub image_id: VaImageId,
    pub format: VaImageFormat,
    pub buf: VaBufferId,
    pub width: u16,
    pub height: u16,
    pub data_size: u32,
    pub num_planes: u32,
    pub pitches: [u32; 3],
    pub offsets: [u32; 3],
    pub num_palette_entries: i32,
    pub entry_bytes: i32,
    pub component_order: [i8; 4],
}

/// VA-API external buffer handle info (`VABufferInfo`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VaBufferInfo {
    pub handle: usize,
    pub buffer_type: u32,
    pub mem_type: u32,
    pub mem_size: usize,
}

/// VA-API video processing filter type (`VAProcFilterType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaProcFilterType {
    None,
    NoiseReduction,
    Deinterlacing,
    Sharpening,
    ColorBalance,
    SkinToneEnhancement,
    TotalColorCorrection,
    HvsDenoise,
    HighDynamicRangeToneMapping,
    ThreeDLut,
    Other(u32),
}

/// VA-API video processing filter capability entry (`VAProcFilterCap` / union payload).
#[derive(Debug, Clone, PartialEq)]
pub struct VaProcFilterCap {
    pub filter_type: VaProcFilterType,
    pub min_value: f32,
    pub max_value: f32,
    pub default_value: f32,
    pub step: f32,
    pub algorithm: u32,
}

/// VA-API video processing pipeline capabilities (`VAProcPipelineCaps`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VaProcPipelineCaps {
    pub pipeline_flags: u32,
    pub filter_flags: u32,
    pub num_forward_references: u32,
    pub num_backward_references: u32,
    pub input_color_standards: Vec<u32>,
    pub output_color_standards: Vec<u32>,
}

/// Exported DRM/PRIME surface descriptor (`VADRMPRIMESurfaceDescriptor` / generic descriptor).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VaSurfaceDescriptor {
    pub fourcc: u32,
    pub width: u32,
    pub height: u32,
    pub num_objects: u32,
    pub num_layers: u32,
    pub object_fds: Vec<i32>,
    pub object_sizes: Vec<u32>,
    pub object_modifiers: Vec<u64>,
}

/// Video format subset required by `vlc_vaapi_PoolNew` (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VaapiVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

/// Lightweight VLC object / diagnostic logger (`vlc_object_t`).
#[derive(Debug, Default, Clone)]
pub struct VlcObject {
    errors: Arc<Mutex<Vec<String>>>,
}

impl VlcObject {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn msg_err(&self, message: impl Into<String>) {
        if let Ok(mut guard) = self.errors.lock() {
            guard.push(message.into());
        }
    }

    pub fn errors(&self) -> Vec<String> {
        self.errors
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    pub fn clear_errors(&self) {
        if let Ok(mut guard) = self.errors.lock() {
            guard.clear();
        }
    }
}

/// Reference-counted VLC video context (`vlc_video_context`).
#[derive(Debug, Clone)]
pub struct VlcVideoContext {
    inner: Arc<VlcVideoContextInner>,
}

#[derive(Debug)]
struct VlcVideoContextInner {
    name: String,
    holds: AtomicUsize,
}

impl VlcVideoContext {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            inner: Arc::new(VlcVideoContextInner {
                name: name.into(),
                holds: AtomicUsize::new(1),
            }),
        }
    }

    pub fn name(&self) -> &str {
        &self.inner.name
    }

    pub fn hold(&self) -> Self {
        self.inner.holds.fetch_add(1, Ordering::AcqRel);
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    pub fn release(&self) -> usize {
        let prev = self.inner.holds.fetch_sub(1, Ordering::AcqRel);
        prev.saturating_sub(1)
    }

    pub fn hold_count(&self) -> usize {
        self.inner.holds.load(Ordering::Acquire)
    }
}

/// Trait representing a VA-API backend driver (`VADisplay` dispatch table).
pub trait VaDriver: Send + Sync + fmt::Debug {
    fn error_str(&self, status: VaStatus) -> &'static str {
        status.default_error_str()
    }

    fn create_context(
        &self,
        config_id: VaConfigId,
        pic_w: i32,
        pic_h: i32,
        flag: i32,
        render_targets: &[VaSurfaceId],
    ) -> Result<VaContextId, VaStatus>;

    fn create_buffer(
        &self,
        context: VaContextId,
        buf_type: VaBufferType,
        size: u32,
        num_elements: u32,
        data: Option<&[u8]>,
    ) -> Result<VaBufferId, VaStatus>;

    fn derive_image(&self, surface: VaSurfaceId) -> Result<VaImage, VaStatus>;

    fn create_image(
        &self,
        format: &VaImageFormat,
        width: i32,
        height: i32,
    ) -> Result<VaImage, VaStatus>;

    fn destroy_config(&self, config_id: VaConfigId) -> VaStatus;
    fn destroy_context(&self, context_id: VaContextId) -> VaStatus;
    fn destroy_buffer(&self, buffer_id: VaBufferId) -> VaStatus;
    fn destroy_image(&self, image_id: VaImageId) -> VaStatus;

    fn map_buffer(&self, buf_id: VaBufferId) -> Result<Vec<u8>, VaStatus>;
    fn unmap_buffer(&self, buf_id: VaBufferId, updated: Option<&[u8]>) -> VaStatus;
    fn acquire_buffer_handle(&self, buf_id: VaBufferId) -> Result<VaBufferInfo, VaStatus>;
    fn release_buffer_handle(&self, buf_id: VaBufferId) -> VaStatus;

    fn query_video_proc_filters(
        &self,
        ctx: VaContextId,
    ) -> Result<Vec<VaProcFilterType>, VaStatus>;

    fn query_video_proc_filter_caps(
        &self,
        ctx: VaContextId,
        filter: VaProcFilterType,
        max_caps: usize,
    ) -> Result<Vec<VaProcFilterCap>, VaStatus>;

    fn query_video_proc_pipeline_caps(
        &self,
        ctx: VaContextId,
        filters: &[VaBufferId],
    ) -> Result<VaProcPipelineCaps, VaStatus>;

    fn begin_picture(&self, ctx: VaContextId, surface: VaSurfaceId) -> VaStatus;
    fn render_picture(&self, ctx: VaContextId, buffers: &[VaBufferId]) -> VaStatus;
    fn end_picture(&self, ctx: VaContextId) -> VaStatus;

    fn max_num_profiles(&self) -> i32;
    fn query_config_profiles(&self) -> Result<Vec<VaProfile>, VaStatus>;

    fn max_num_entrypoints(&self) -> i32;
    fn query_config_entrypoints(&self, profile: VaProfile) -> Result<Vec<VaEntrypoint>, VaStatus>;

    fn get_config_attributes(
        &self,
        profile: VaProfile,
        entrypoint: VaEntrypoint,
        attrib_list: &mut [VaConfigAttrib],
    ) -> VaStatus;

    fn create_config(
        &self,
        profile: VaProfile,
        entrypoint: VaEntrypoint,
        attrib_list: &[VaConfigAttrib],
    ) -> Result<VaConfigId, VaStatus>;

    fn query_surface_attributes(
        &self,
        config: VaConfigId,
    ) -> Result<Vec<VaSurfaceAttrib>, VaStatus>;

    fn create_surfaces(
        &self,
        format: u32,
        width: u32,
        height: u32,
        num_surfaces: usize,
        attribs: &[VaSurfaceAttrib],
    ) -> Result<Vec<VaSurfaceId>, VaStatus>;

    fn destroy_surfaces(&self, surfaces: &[VaSurfaceId]) -> VaStatus;

    fn export_surface_handle(
        &self,
        surface: VaSurfaceId,
        mem_type: u32,
        flags: u32,
    ) -> Result<VaSurfaceDescriptor, VaStatus>;
}

/// Shared handle to a `VADisplay` driver.
#[derive(Clone, Debug)]
pub struct VaDisplay {
    driver: Arc<dyn VaDriver>,
}

impl VaDisplay {
    pub fn new(driver: Arc<dyn VaDriver>) -> Self {
        Self { driver }
    }

    pub fn driver(&self) -> &dyn VaDriver {
        self.driver.as_ref()
    }

    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.driver, &other.driver)
    }
}

/// Deterministic in-memory VA-API driver useful for tests and headless verification.
#[derive(Debug)]
pub struct InMemoryVaDriver {
    next_id: AtomicU32,
    state: Mutex<InMemoryVaState>,
}

#[derive(Debug, Default)]
struct InMemoryVaState {
    profiles: Vec<VaProfile>,
    entrypoints: HashMap<VaProfile, Vec<VaEntrypoint>>,
    rt_formats: u32,
    surface_pixel_formats: Vec<i32>,
    proc_filters: Vec<VaProcFilterType>,
    configs: HashMap<VaConfigId, (VaProfile, VaEntrypoint, Vec<VaConfigAttrib>)>,
    contexts: HashMap<VaContextId, (VaConfigId, i32, i32)>,
    surfaces: HashMap<VaSurfaceId, (u32, u32, u32)>,
    buffers: HashMap<VaBufferId, Vec<u8>>,
    acquired_buffers: HashMap<VaBufferId, bool>,
    images: HashMap<VaImageId, VaImage>,
    destroyed_surface_batches: Vec<Vec<VaSurfaceId>>,
    active_picture: Option<(VaContextId, VaSurfaceId)>,
    rendered_buffers: Vec<VaBufferId>,
}

impl Default for InMemoryVaDriver {
    fn default() -> Self {
        let mut entrypoints = HashMap::new();
        entrypoints.insert(VaProfile::H264High, vec![VaEntrypoint::Vld]);
        entrypoints.insert(VaProfile::HevcMain, vec![VaEntrypoint::Vld]);
        entrypoints.insert(VaProfile::HevcMain10, vec![VaEntrypoint::Vld]);
        entrypoints.insert(VaProfile::None, vec![VaEntrypoint::VideoProc]);

        Self {
            next_id: AtomicU32::new(1),
            state: Mutex::new(InMemoryVaState {
                profiles: vec![
                    VaProfile::H264High,
                    VaProfile::HevcMain,
                    VaProfile::HevcMain10,
                ],
                entrypoints,
                rt_formats: VA_RT_FORMAT_YUV420 | VA_RT_FORMAT_YUV420_10BPP,
                surface_pixel_formats: vec![VA_FOURCC_NV12, VA_FOURCC_P010],
                proc_filters: vec![
                    VaProcFilterType::Deinterlacing,
                    VaProcFilterType::NoiseReduction,
                    VaProcFilterType::ColorBalance,
                ],
                ..Default::default()
            }),
        }
    }
}

impl InMemoryVaDriver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_supported_rt_formats(&self, formats: u32) {
        if let Ok(mut st) = self.state.lock() {
            st.rt_formats = formats;
        }
    }

    pub fn set_surface_pixel_formats(&self, fourccs: Vec<i32>) {
        if let Ok(mut st) = self.state.lock() {
            st.surface_pixel_formats = fourccs;
        }
    }

    pub fn active_surface_count(&self) -> usize {
        self.state.lock().map(|s| s.surfaces.len()).unwrap_or(0)
    }

    pub fn destroyed_surface_batches(&self) -> Vec<Vec<VaSurfaceId>> {
        self.state
            .lock()
            .map(|s| s.destroyed_surface_batches.clone())
            .unwrap_or_default()
    }

    pub fn active_config_count(&self) -> usize {
        self.state.lock().map(|s| s.configs.len()).unwrap_or(0)
    }

    fn alloc_id(&self) -> u32 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }
}

impl VaDriver for InMemoryVaDriver {
    fn create_context(
        &self,
        config_id: VaConfigId,
        pic_w: i32,
        pic_h: i32,
        _flag: i32,
        _render_targets: &[VaSurfaceId],
    ) -> Result<VaContextId, VaStatus> {
        let mut st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        if !st.configs.contains_key(&config_id) {
            return Err(VaStatus::ERROR_INVALID_CONFIG);
        }
        let id = self.alloc_id();
        st.contexts.insert(id, (config_id, pic_w, pic_h));
        Ok(id)
    }

    fn create_buffer(
        &self,
        context: VaContextId,
        _buf_type: VaBufferType,
        size: u32,
        num_elements: u32,
        data: Option<&[u8]>,
    ) -> Result<VaBufferId, VaStatus> {
        let mut st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        if !st.contexts.contains_key(&context) {
            return Err(VaStatus::ERROR_INVALID_CONTEXT);
        }
        let total = (size as usize).saturating_mul(num_elements as usize);
        let mut buf = vec![0u8; total];
        if let Some(src) = data {
            let copy_len = src.len().min(total);
            buf[..copy_len].copy_from_slice(&src[..copy_len]);
        }
        let id = self.alloc_id();
        st.buffers.insert(id, buf);
        Ok(id)
    }

    fn derive_image(&self, surface: VaSurfaceId) -> Result<VaImage, VaStatus> {
        let mut st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        let &(_fmt, w, h) = st
            .surfaces
            .get(&surface)
            .ok_or(VaStatus::ERROR_INVALID_SURFACE)?;
        let image_id = self.alloc_id();
        let buf = self.alloc_id();
        st.buffers.insert(buf, vec![0u8; (w * h * 3 / 2) as usize]);
        let img = VaImage {
            image_id,
            format: VaImageFormat {
                fourcc: VA_FOURCC_NV12 as u32,
                bits_per_pixel: 12,
                ..Default::default()
            },
            buf,
            width: w as u16,
            height: h as u16,
            data_size: w * h * 3 / 2,
            num_planes: 2,
            pitches: [w, w, 0],
            offsets: [0, w * h, 0],
            ..Default::default()
        };
        st.images.insert(image_id, img.clone());
        Ok(img)
    }

    fn create_image(
        &self,
        format: &VaImageFormat,
        width: i32,
        height: i32,
    ) -> Result<VaImage, VaStatus> {
        if width <= 0 || height <= 0 {
            return Err(VaStatus::ERROR_INVALID_PARAMETER);
        }
        let mut st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        let image_id = self.alloc_id();
        let buf = self.alloc_id();
        let size = (width as u32) * (height as u32) * 2;
        st.buffers.insert(buf, vec![0u8; size as usize]);
        let img = VaImage {
            image_id,
            format: *format,
            buf,
            width: width as u16,
            height: height as u16,
            data_size: size,
            num_planes: 2,
            pitches: [width as u32, width as u32, 0],
            offsets: [0, (width * height) as u32, 0],
            ..Default::default()
        };
        st.images.insert(image_id, img.clone());
        Ok(img)
    }

    fn destroy_config(&self, config_id: VaConfigId) -> VaStatus {
        let Ok(mut st) = self.state.lock() else {
            return VaStatus::ERROR_OPERATION_FAILED;
        };
        if st.configs.remove(&config_id).is_some() {
            VaStatus::SUCCESS
        } else {
            VaStatus::ERROR_INVALID_CONFIG
        }
    }

    fn destroy_context(&self, context_id: VaContextId) -> VaStatus {
        let Ok(mut st) = self.state.lock() else {
            return VaStatus::ERROR_OPERATION_FAILED;
        };
        if st.contexts.remove(&context_id).is_some() {
            VaStatus::SUCCESS
        } else {
            VaStatus::ERROR_INVALID_CONTEXT
        }
    }

    fn destroy_buffer(&self, buffer_id: VaBufferId) -> VaStatus {
        let Ok(mut st) = self.state.lock() else {
            return VaStatus::ERROR_OPERATION_FAILED;
        };
        st.acquired_buffers.remove(&buffer_id);
        if st.buffers.remove(&buffer_id).is_some() {
            VaStatus::SUCCESS
        } else {
            VaStatus::ERROR_INVALID_BUFFER
        }
    }

    fn destroy_image(&self, image_id: VaImageId) -> VaStatus {
        let Ok(mut st) = self.state.lock() else {
            return VaStatus::ERROR_OPERATION_FAILED;
        };
        if let Some(img) = st.images.remove(&image_id) {
            st.buffers.remove(&img.buf);
            VaStatus::SUCCESS
        } else {
            VaStatus::ERROR_INVALID_IMAGE
        }
    }

    fn map_buffer(&self, buf_id: VaBufferId) -> Result<Vec<u8>, VaStatus> {
        let st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        st.buffers
            .get(&buf_id)
            .cloned()
            .ok_or(VaStatus::ERROR_INVALID_BUFFER)
    }

    fn unmap_buffer(&self, buf_id: VaBufferId, updated: Option<&[u8]>) -> VaStatus {
        let Ok(mut st) = self.state.lock() else {
            return VaStatus::ERROR_OPERATION_FAILED;
        };
        let Some(buf) = st.buffers.get_mut(&buf_id) else {
            return VaStatus::ERROR_INVALID_BUFFER;
        };
        if let Some(src) = updated {
            let n = buf.len().min(src.len());
            buf[..n].copy_from_slice(&src[..n]);
        }
        VaStatus::SUCCESS
    }

    fn acquire_buffer_handle(&self, buf_id: VaBufferId) -> Result<VaBufferInfo, VaStatus> {
        let mut st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        let len = st
            .buffers
            .get(&buf_id)
            .map(|b| b.len())
            .ok_or(VaStatus::ERROR_INVALID_BUFFER)?;
        st.acquired_buffers.insert(buf_id, true);
        Ok(VaBufferInfo {
            handle: buf_id as usize,
            buffer_type: 0,
            mem_type: 1,
            mem_size: len,
        })
    }

    fn release_buffer_handle(&self, buf_id: VaBufferId) -> VaStatus {
        let Ok(mut st) = self.state.lock() else {
            return VaStatus::ERROR_OPERATION_FAILED;
        };
        if st.acquired_buffers.remove(&buf_id).is_some() {
            VaStatus::SUCCESS
        } else {
            VaStatus::ERROR_INVALID_BUFFER
        }
    }

    fn query_video_proc_filters(
        &self,
        ctx: VaContextId,
    ) -> Result<Vec<VaProcFilterType>, VaStatus> {
        let st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        if !st.contexts.contains_key(&ctx) {
            return Err(VaStatus::ERROR_INVALID_CONTEXT);
        }
        Ok(st.proc_filters.clone())
    }

    fn query_video_proc_filter_caps(
        &self,
        ctx: VaContextId,
        filter: VaProcFilterType,
        max_caps: usize,
    ) -> Result<Vec<VaProcFilterCap>, VaStatus> {
        let st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        if !st.contexts.contains_key(&ctx) {
            return Err(VaStatus::ERROR_INVALID_CONTEXT);
        }
        if !st.proc_filters.contains(&filter) {
            return Err(VaStatus::ERROR_UNSUPPORTED_FILTER);
        }
        if max_caps == 0 {
            return Ok(Vec::new());
        }
        Ok(vec![VaProcFilterCap {
            filter_type: filter,
            min_value: 0.0,
            max_value: 1.0,
            default_value: 0.5,
            step: 0.1,
            algorithm: 0,
        }])
    }

    fn query_video_proc_pipeline_caps(
        &self,
        ctx: VaContextId,
        _filters: &[VaBufferId],
    ) -> Result<VaProcPipelineCaps, VaStatus> {
        let st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        if !st.contexts.contains_key(&ctx) {
            return Err(VaStatus::ERROR_INVALID_CONTEXT);
        }
        Ok(VaProcPipelineCaps::default())
    }

    fn begin_picture(&self, ctx: VaContextId, surface: VaSurfaceId) -> VaStatus {
        let Ok(mut st) = self.state.lock() else {
            return VaStatus::ERROR_OPERATION_FAILED;
        };
        if !st.contexts.contains_key(&ctx) {
            return VaStatus::ERROR_INVALID_CONTEXT;
        }
        if !st.surfaces.contains_key(&surface) {
            return VaStatus::ERROR_INVALID_SURFACE;
        }
        st.active_picture = Some((ctx, surface));
        st.rendered_buffers.clear();
        VaStatus::SUCCESS
    }

    fn render_picture(&self, ctx: VaContextId, buffers: &[VaBufferId]) -> VaStatus {
        let Ok(mut st) = self.state.lock() else {
            return VaStatus::ERROR_OPERATION_FAILED;
        };
        if !st.contexts.contains_key(&ctx) {
            return VaStatus::ERROR_INVALID_CONTEXT;
        }
        for &b in buffers {
            if !st.buffers.contains_key(&b) {
                return VaStatus::ERROR_INVALID_BUFFER;
            }
        }
        st.rendered_buffers.extend_from_slice(buffers);
        VaStatus::SUCCESS
    }

    fn end_picture(&self, ctx: VaContextId) -> VaStatus {
        let Ok(mut st) = self.state.lock() else {
            return VaStatus::ERROR_OPERATION_FAILED;
        };
        if !st.contexts.contains_key(&ctx) {
            return VaStatus::ERROR_INVALID_CONTEXT;
        }
        st.active_picture = None;
        VaStatus::SUCCESS
    }

    fn max_num_profiles(&self) -> i32 {
        self.state
            .lock()
            .map(|s| s.profiles.len() as i32)
            .unwrap_or(-1)
    }

    fn query_config_profiles(&self) -> Result<Vec<VaProfile>, VaStatus> {
        let st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        Ok(st.profiles.clone())
    }

    fn max_num_entrypoints(&self) -> i32 {
        self.state
            .lock()
            .map(|s| {
                s.entrypoints
                    .values()
                    .map(|v| v.len())
                    .max()
                    .unwrap_or(0) as i32
            })
            .unwrap_or(-1)
    }

    fn query_config_entrypoints(&self, profile: VaProfile) -> Result<Vec<VaEntrypoint>, VaStatus> {
        let st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        Ok(st.entrypoints.get(&profile).cloned().unwrap_or_default())
    }

    fn get_config_attributes(
        &self,
        profile: VaProfile,
        entrypoint: VaEntrypoint,
        attrib_list: &mut [VaConfigAttrib],
    ) -> VaStatus {
        let Ok(st) = self.state.lock() else {
            return VaStatus::ERROR_OPERATION_FAILED;
        };
        if profile != VaProfile::None && !st.profiles.contains(&profile) {
            return VaStatus::ERROR_UNSUPPORTED_PROFILE;
        }
        let has_ep = st
            .entrypoints
            .get(&profile)
            .is_some_and(|eps| eps.contains(&entrypoint));
        if !has_ep {
            return VaStatus::ERROR_UNSUPPORTED_ENTRYPOINT;
        }
        for attrib in attrib_list {
            if attrib.attrib_type == VaConfigAttribType::RtFormat {
                attrib.value = st.rt_formats;
            }
        }
        VaStatus::SUCCESS
    }

    fn create_config(
        &self,
        profile: VaProfile,
        entrypoint: VaEntrypoint,
        attrib_list: &[VaConfigAttrib],
    ) -> Result<VaConfigId, VaStatus> {
        let mut st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        let id = self.alloc_id();
        st.configs
            .insert(id, (profile, entrypoint, attrib_list.to_vec()));
        Ok(id)
    }

    fn query_surface_attributes(
        &self,
        config: VaConfigId,
    ) -> Result<Vec<VaSurfaceAttrib>, VaStatus> {
        let st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        if !st.configs.contains_key(&config) {
            return Err(VaStatus::ERROR_INVALID_CONFIG);
        }
        Ok(st
            .surface_pixel_formats
            .iter()
            .map(|&fourcc| VaSurfaceAttrib {
                attrib_type: VaSurfaceAttribType::PixelFormat,
                flags: VA_SURFACE_ATTRIB_SETTABLE,
                value: VaGenericValue::Integer(fourcc),
            })
            .collect())
    }

    fn create_surfaces(
        &self,
        format: u32,
        width: u32,
        height: u32,
        num_surfaces: usize,
        _attribs: &[VaSurfaceAttrib],
    ) -> Result<Vec<VaSurfaceId>, VaStatus> {
        if width == 0 || height == 0 || num_surfaces == 0 {
            return Err(VaStatus::ERROR_INVALID_PARAMETER);
        }
        let mut st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        let mut ids = Vec::with_capacity(num_surfaces);
        for _ in 0..num_surfaces {
            let id = self.alloc_id();
            st.surfaces.insert(id, (format, width, height));
            ids.push(id);
        }
        Ok(ids)
    }

    fn destroy_surfaces(&self, surfaces: &[VaSurfaceId]) -> VaStatus {
        let Ok(mut st) = self.state.lock() else {
            return VaStatus::ERROR_OPERATION_FAILED;
        };
        for &id in surfaces {
            st.surfaces.remove(&id);
        }
        st.destroyed_surface_batches.push(surfaces.to_vec());
        VaStatus::SUCCESS
    }

    fn export_surface_handle(
        &self,
        surface: VaSurfaceId,
        _mem_type: u32,
        _flags: u32,
    ) -> Result<VaSurfaceDescriptor, VaStatus> {
        let st = self
            .state
            .lock()
            .map_err(|_| VaStatus::ERROR_OPERATION_FAILED)?;
        let &(_fmt, width, height) = st
            .surfaces
            .get(&surface)
            .ok_or(VaStatus::ERROR_INVALID_SURFACE)?;
        Ok(VaSurfaceDescriptor {
            fourcc: VA_FOURCC_NV12 as u32,
            width,
            height,
            num_objects: 1,
            num_layers: 1,
            object_fds: vec![surface as i32],
            object_sizes: vec![width * height * 3 / 2],
            object_modifiers: vec![0],
        })
    }
}

/// Helper equivalent to `VA_CALL(o, f, ...)` macro from `vlc_vaapi.h`.
fn log_va_error(o: &VlcObject, dpy: &VaDisplay, fn_name: &str, status: VaStatus) {
    o.msg_err(format!(
        "{fn_name}: 0x{:x} {}",
        status.0,
        dpy.driver().error_str(status)
    ));
}

fn va_call_result<T>(
    o: &VlcObject,
    dpy: &VaDisplay,
    fn_name: &str,
    res: Result<T, VaStatus>,
) -> VlcResult<T> {
    res.map_err(|status| {
        log_va_error(o, dpy, fn_name, status);
        VlcError::Generic(format!("{fn_name} failed: {status}"))
    })
}

fn va_call_status(
    o: &VlcObject,
    dpy: &VaDisplay,
    fn_name: &str,
    status: VaStatus,
) -> VlcResult<()> {
    if status.is_success() {
        Ok(())
    } else {
        log_va_error(o, dpy, fn_name, status);
        Err(VlcError::Generic(format!("{fn_name} failed: {status}")))
    }
}

/// Returns `true` if `chroma` is one of VLC's opaque VA-API surface chromas (`vlc_vaapi_IsChromaOpaque`).
pub const fn vlc_vaapi_is_chroma_opaque(chroma: VlcFourcc) -> bool {
    matches!(
        chroma,
        VLC_CODEC_VAAPI_420
            | VLC_CODEC_VAAPI_420_10BPP
            | VLC_CODEC_VAAPI_420_12BPP
            | VLC_CODEC_VAAPI_422_10BPP
            | VLC_CODEC_VAAPI_422_12BPP
            | VLC_CODEC_VAAPI_444
            | VLC_CODEC_VAAPI_444_10BPP
            | VLC_CODEC_VAAPI_444_12BPP
    )
}

/// Maps a VLC opaque VA-API chroma to `(va_rt_format, va_fourcc)` (`vlc_chroma_to_vaapi`).
pub fn vlc_chroma_to_vaapi(vlc_chroma: VlcFourcc) -> VlcResult<(u32, i32)> {
    match vlc_chroma {
        VLC_CODEC_VAAPI_420 => Ok((VA_RT_FORMAT_YUV420, VA_FOURCC_NV12)),
        VLC_CODEC_VAAPI_420_10BPP => Ok((VA_RT_FORMAT_YUV420_10BPP, VA_FOURCC_P010)),
        VLC_CODEC_VAAPI_420_12BPP => Ok((VA_RT_FORMAT_YUV420_12, VA_FOURCC_P012)),
        VLC_CODEC_VAAPI_422_10BPP => Ok((VA_RT_FORMAT_YUV422_10, VA_FOURCC_Y210)),
        VLC_CODEC_VAAPI_422_12BPP => Ok((VA_RT_FORMAT_YUV422_12, VA_FOURCC_Y212)),
        VLC_CODEC_VAAPI_444 => Ok((VA_RT_FORMAT_YUV444, VA_FOURCC_XYUV)),
        VLC_CODEC_VAAPI_444_10BPP => Ok((VA_RT_FORMAT_YUV444_10, VA_FOURCC_Y410)),
        VLC_CODEC_VAAPI_444_12BPP => Ok((VA_RT_FORMAT_YUV444_12, VA_FOURCC_Y412)),
        other => Err(VlcError::InvalidArg(format!(
            "unsupported VAAPI chroma {other}"
        ))),
    }
}

/**************************
 * VAAPI create & destroy *
 **************************/

/// Creates a VA context (`vlc_vaapi_CreateContext`), returning `VA_INVALID_ID` on failure.
pub fn vlc_vaapi_create_context(
    o: &VlcObject,
    dpy: &VaDisplay,
    conf: VaConfigId,
    pic_w: i32,
    pic_h: i32,
    flag: i32,
    render_targets: &[VaSurfaceId],
) -> VaContextId {
    va_call_result(
        o,
        dpy,
        "vaCreateContext",
        dpy.driver()
            .create_context(conf, pic_w, pic_h, flag, render_targets),
    )
    .unwrap_or(VA_INVALID_ID)
}

/// Creates a VA buffer (`vlc_vaapi_CreateBuffer`), returning `VA_INVALID_ID` on failure.
pub fn vlc_vaapi_create_buffer(
    o: &VlcObject,
    dpy: &VaDisplay,
    ctx: VaContextId,
    buf_type: VaBufferType,
    size: u32,
    num_elements: u32,
    data: Option<&[u8]>,
) -> VaBufferId {
    va_call_result(
        o,
        dpy,
        "vaCreateBuffer",
        dpy.driver()
            .create_buffer(ctx, buf_type, size, num_elements, data),
    )
    .unwrap_or(VA_INVALID_ID)
}

/// Derives a VA image from a VA surface (`vlc_vaapi_DeriveImage`).
pub fn vlc_vaapi_derive_image(
    o: &VlcObject,
    dpy: &VaDisplay,
    surface: VaSurfaceId,
) -> VlcResult<VaImage> {
    va_call_result(o, dpy, "vaDeriveImage", dpy.driver().derive_image(surface))
}

/// Creates a VA image (`vlc_vaapi_CreateImage`).
pub fn vlc_vaapi_create_image(
    o: &VlcObject,
    dpy: &VaDisplay,
    format: &VaImageFormat,
    width: i32,
    height: i32,
) -> VlcResult<VaImage> {
    va_call_result(
        o,
        dpy,
        "vaCreateImage",
        dpy.driver().create_image(format, width, height),
    )
}

/// Destroys a VA configuration (`vlc_vaapi_DestroyConfig`).
pub fn vlc_vaapi_destroy_config(o: &VlcObject, dpy: &VaDisplay, conf: VaConfigId) -> VlcResult<()> {
    va_call_status(
        o,
        dpy,
        "vaDestroyConfig",
        dpy.driver().destroy_config(conf),
    )
}

/// Destroys a VA context (`vlc_vaapi_DestroyContext`).
pub fn vlc_vaapi_destroy_context(
    o: &VlcObject,
    dpy: &VaDisplay,
    ctx: VaContextId,
) -> VlcResult<()> {
    va_call_status(
        o,
        dpy,
        "vaDestroyContext",
        dpy.driver().destroy_context(ctx),
    )
}

/// Destroys a VA buffer (`vlc_vaapi_DestroyBuffer`).
pub fn vlc_vaapi_destroy_buffer(o: &VlcObject, dpy: &VaDisplay, buf: VaBufferId) -> VlcResult<()> {
    va_call_status(o, dpy, "vaDestroyBuffer", dpy.driver().destroy_buffer(buf))
}

/// Destroys a VA image (`vlc_vaapi_DestroyImage`).
pub fn vlc_vaapi_destroy_image(o: &VlcObject, dpy: &VaDisplay, image: VaImageId) -> VlcResult<()> {
    va_call_status(
        o,
        dpy,
        "vaDestroyImage",
        dpy.driver().destroy_image(image),
    )
}

/***********************
 * VAAPI buffer access *
 ***********************/

/// Maps a VA buffer into host-accessible memory (`vlc_vaapi_MapBuffer`).
pub fn vlc_vaapi_map_buffer(
    o: &VlcObject,
    dpy: &VaDisplay,
    buf_id: VaBufferId,
) -> VlcResult<Vec<u8>> {
    va_call_result(o, dpy, "vaMapBuffer", dpy.driver().map_buffer(buf_id))
}

/// Unmaps a VA buffer (`vlc_vaapi_UnmapBuffer`).
pub fn vlc_vaapi_unmap_buffer(
    o: &VlcObject,
    dpy: &VaDisplay,
    buf_id: VaBufferId,
    updated: Option<&[u8]>,
) -> VlcResult<()> {
    va_call_status(
        o,
        dpy,
        "vaUnmapBuffer",
        dpy.driver().unmap_buffer(buf_id, updated),
    )
}

/// Acquires an external buffer handle (`vlc_vaapi_AcquireBufferHandle`).
pub fn vlc_vaapi_acquire_buffer_handle(
    o: &VlcObject,
    dpy: &VaDisplay,
    buf_id: VaBufferId,
) -> VlcResult<VaBufferInfo> {
    va_call_result(
        o,
        dpy,
        "vaAcquireBufferHandle",
        dpy.driver().acquire_buffer_handle(buf_id),
    )
}

/// Releases an external buffer handle (`vlc_vaapi_ReleaseBufferHandle`).
pub fn vlc_vaapi_release_buffer_handle(
    o: &VlcObject,
    dpy: &VaDisplay,
    buf_id: VaBufferId,
) -> VlcResult<()> {
    va_call_status(
        o,
        dpy,
        "vaReleaseBufferHandle",
        dpy.driver().release_buffer_handle(buf_id),
    )
}

/*****************
 * VAAPI queries *
 *****************/

/// Checks if the specified video processing filter is available (`vlc_vaapi_IsVideoProcFilterAvailable`).
pub fn vlc_vaapi_is_video_proc_filter_available(
    o: &VlcObject,
    dpy: &VaDisplay,
    ctx: VaContextId,
    filter: VaProcFilterType,
) -> VlcResult<()> {
    let filters = va_call_result(
        o,
        dpy,
        "vaQueryVideoProcFilters",
        dpy.driver().query_video_proc_filters(ctx),
    )?;
    if filters
        .iter()
        .take(VA_PROC_FILTER_COUNT)
        .any(|&f| f == filter)
    {
        Ok(())
    } else {
        Err(VlcError::Generic("video proc filter not available".into()))
    }
}

/// Retrieves available capabilities for a video processing filter (`vlc_vaapi_QueryVideoProcFilterCaps`).
pub fn vlc_vaapi_query_video_proc_filter_caps(
    o: &VlcObject,
    dpy: &VaDisplay,
    ctx: VaContextId,
    filter: VaProcFilterType,
    max_caps: usize,
) -> VlcResult<Vec<VaProcFilterCap>> {
    va_call_result(
        o,
        dpy,
        "vaQueryVideoProcFilterCaps",
        dpy.driver()
            .query_video_proc_filter_caps(ctx, filter, max_caps),
    )
}

/// Retrieves video processing pipeline capabilities (`vlc_vaapi_QueryVideoProcPipelineCaps`).
pub fn vlc_vaapi_query_video_proc_pipeline_caps(
    o: &VlcObject,
    dpy: &VaDisplay,
    ctx: VaContextId,
    filters: &[VaBufferId],
) -> VlcResult<VaProcPipelineCaps> {
    va_call_result(
        o,
        dpy,
        "vaQueryVideoProcPipelineCaps",
        dpy.driver().query_video_proc_pipeline_caps(ctx, filters),
    )
}

/*******************
 * VAAPI rendering *
 *******************/

/// Begins rendering on a target surface (`vlc_vaapi_BeginPicture`).
pub fn vlc_vaapi_begin_picture(
    o: &VlcObject,
    dpy: &VaDisplay,
    ctx: VaContextId,
    surface: VaSurfaceId,
) -> VlcResult<()> {
    va_call_status(
        o,
        dpy,
        "vaBeginPicture",
        dpy.driver().begin_picture(ctx, surface),
    )
}

/// Submits parameter/slice buffers for the active picture (`vlc_vaapi_RenderPicture`).
pub fn vlc_vaapi_render_picture(
    o: &VlcObject,
    dpy: &VaDisplay,
    ctx: VaContextId,
    buffers: &[VaBufferId],
) -> VlcResult<()> {
    va_call_status(
        o,
        dpy,
        "vaRenderPicture",
        dpy.driver().render_picture(ctx, buffers),
    )
}

/// Commits all pending operations on the active surface (`vlc_vaapi_EndPicture`).
pub fn vlc_vaapi_end_picture(o: &VlcObject, dpy: &VaDisplay, ctx: VaContextId) -> VlcResult<()> {
    va_call_status(o, dpy, "vaEndPicture", dpy.driver().end_picture(ctx))
}

/*****************
 * VAAPI helpers *
 *****************/

fn is_va_profile_supported(dpy: &VaDisplay, profile: VaProfile) -> bool {
    if profile == VaProfile::None {
        return true;
    }
    let max_profiles = dpy.driver().max_num_profiles();
    if max_profiles < 0 {
        return false;
    }
    let Ok(profiles) = dpy.driver().query_config_profiles() else {
        return false;
    };
    profiles
        .into_iter()
        .take(max_profiles as usize)
        .any(|p| p == profile)
}

fn is_entrypoint_available(
    dpy: &VaDisplay,
    profile: VaProfile,
    entrypoint: VaEntrypoint,
) -> bool {
    let max_entrypoints = dpy.driver().max_num_entrypoints();
    if max_entrypoints <= 0 {
        return false;
    }
    let Ok(entrypoints) = dpy.driver().query_config_entrypoints(profile) else {
        return false;
    };
    entrypoints
        .into_iter()
        .take(max_entrypoints as usize)
        .any(|e| e == entrypoint)
}

/// Validates profile, entrypoint, RT format, and optional forced VLC chroma before
/// creating a `VAConfigID` (`vlc_vaapi_CreateConfigChecked`).
pub fn vlc_vaapi_create_config_checked(
    o: &VlcObject,
    dpy: &VaDisplay,
    profile: VaProfile,
    entrypoint: VaEntrypoint,
    force_vlc_chroma: Option<VlcFourcc>,
) -> VaConfigId {
    let mut va_force_fourcc = 0i32;
    if let Some(chroma) = force_vlc_chroma {
        match vlc_chroma_to_vaapi(chroma) {
            Ok((_rt, fourcc)) => va_force_fourcc = fourcc,
            Err(_) => {
                o.msg_err(format!("unsupported forced chroma {chroma}"));
                return VA_INVALID_ID;
            }
        }
    }

    if !is_va_profile_supported(dpy, profile) {
        o.msg_err(format!("profile({}) is not supported", profile.as_raw()));
        return VA_INVALID_ID;
    }
    if !is_entrypoint_available(dpy, profile, entrypoint) {
        o.msg_err(format!(
            "entrypoint({}) is not available",
            entrypoint.as_raw()
        ));
        return VA_INVALID_ID;
    }

    let mut attrib = [VaConfigAttrib {
        attrib_type: VaConfigAttribType::RtFormat,
        value: 0,
    }];
    if !dpy
        .driver()
        .get_config_attributes(profile, entrypoint, &mut attrib)
        .is_success()
    {
        o.msg_err("vaGetConfigAttributes failed");
        return VA_INVALID_ID;
    }

    if (attrib[0].value & (VA_RT_FORMAT_YUV420 | VA_RT_FORMAT_YUV420_10BPP)) == 0 {
        o.msg_err("config doesn't support VA_RT_FORMAT_YUV420*");
        return VA_INVALID_ID;
    }

    let Ok(va_config_id) = va_call_result(
        o,
        dpy,
        "vaCreateConfig",
        dpy.driver().create_config(profile, entrypoint, &attrib),
    ) else {
        return VA_INVALID_ID;
    };

    if va_force_fourcc == 0 {
        return va_config_id;
    }

    if let Ok(sattribs) = dpy.driver().query_surface_attributes(va_config_id) {
        for sattrib in sattribs {
            if sattrib.attrib_type == VaSurfaceAttribType::PixelFormat
                && (sattrib.flags & VA_SURFACE_ATTRIB_SETTABLE) != 0
                && matches!(sattrib.value, VaGenericValue::Integer(v) if v == va_force_fourcc)
            {
                return va_config_id;
            }
        }
    }

    if va_config_id != VA_INVALID_ID {
        o.msg_err("config doesn't support forced fourcc");
        let _ = vlc_vaapi_destroy_config(o, dpy, va_config_id);
    }
    VA_INVALID_ID
}

/// Public VAAPI picture context (`struct vaapi_pic_context` from `vlc_vaapi.h`).
#[derive(Clone, Debug)]
pub struct VaapiPicContext {
    pub vctx: VlcVideoContext,
    pub surface: VaSurfaceId,
    pub va_dpy: VaDisplay,
}

impl VaapiPicContext {
    pub fn new(vctx: VlcVideoContext, surface: VaSurfaceId, va_dpy: VaDisplay) -> Self {
        Self {
            vctx,
            surface,
            va_dpy,
        }
    }
}

/// Refcounted backing surface array shared by all pictures in a pool (`pic_sys_vaapi_instance`).
#[derive(Debug)]
struct PicSysVaapiInstance {
    pic_refcount: AtomicI32,
    render_targets: Vec<VaSurfaceId>,
    va_dpy: VaDisplay,
}

#[derive(Clone, Debug)]
enum PicRefHandle {
    None,
    Attached(Weak<VaapiPictureSlot>),
    Copied(Arc<VaapiPictureSlot>),
}

/// Internal per-picture VAAPI context (`struct vaapi_pic_ctx`).
#[derive(Clone, Debug)]
struct VaapiPicCtx {
    ctx: VaapiPicContext,
    picref: PicRefHandle,
    vctx_hold: Option<VlcVideoContext>,
}

impl VaapiPicCtx {
    fn copy_context(&self) -> Option<Self> {
        let strong_pic = match &self.picref {
            PicRefHandle::None => return None,
            PicRefHandle::Attached(w) => w.upgrade()?,
            PicRefHandle::Copied(arc) => Arc::clone(arc),
        };
        let vctx_hold = self.ctx.vctx.hold();
        Some(Self {
            ctx: self.ctx.clone(),
            picref: PicRefHandle::Copied(strong_pic),
            vctx_hold: Some(vctx_hold),
        })
    }
}

impl Drop for VaapiPicCtx {
    fn drop(&mut self) {
        if let Some(vctx) = self.vctx_hold.take() {
            vctx.release();
        }
    }
}

#[derive(Debug)]
struct VaapiPictureSys {
    instance: Arc<PicSysVaapiInstance>,
    ctx: VaapiPicCtx,
}

/// Handle stored in `picture->context`.
#[derive(Clone, Debug)]
pub struct VaapiPicContextHandle {
    inner: VaapiPicCtx,
}

impl VaapiPicContextHandle {
    /// Creates an external context handle without a pool back-reference.
    pub fn from_external(ctx: VaapiPicContext) -> Self {
        let vctx_hold = ctx.vctx.hold();
        Self {
            inner: VaapiPicCtx {
                ctx,
                picref: PicRefHandle::None,
                vctx_hold: Some(vctx_hold),
            },
        }
    }

    /// Copies the picture context (`pic_ctx_copy_cb`), holding both the `VlcVideoContext`
    /// and the underlying pool `VaapiPicture`.
    pub fn copy(&self) -> Option<Self> {
        self.inner
            .copy_context()
            .map(|inner| Self { inner })
    }

    pub fn surface(&self) -> VaSurfaceId {
        self.inner.ctx.surface
    }

    pub fn display(&self) -> &VaDisplay {
        &self.inner.ctx.va_dpy
    }

    pub fn video_context(&self) -> &VlcVideoContext {
        &self.inner.ctx.vctx
    }
}

#[derive(Debug)]
struct VaapiPictureState {
    context: Option<VaapiPicContextHandle>,
    p_sys: Option<VaapiPictureSys>,
}

#[derive(Debug)]
struct VaapiPictureSlot {
    format: VaapiVideoFormat,
    state: Mutex<VaapiPictureState>,
}

impl Drop for VaapiPictureSlot {
    fn drop(&mut self) {
        if let Ok(mut st) = self.state.lock() {
            st.context = None;
            if let Some(p_sys) = st.p_sys.take() {
                if p_sys.instance.pic_refcount.fetch_sub(1, Ordering::AcqRel) == 1 {
                    let _ = p_sys
                        .instance
                        .va_dpy
                        .driver()
                        .destroy_surfaces(&p_sys.instance.render_targets);
                }
            }
        }
    }
}

/// VAAPI-backed `picture_t` wrapper managing surface ownership and context attachment.
#[derive(Clone, Debug)]
pub struct VaapiPicture {
    slot: Arc<VaapiPictureSlot>,
}

impl VaapiPicture {
    pub fn format(&self) -> VaapiVideoFormat {
        self.slot.format
    }

    pub fn has_context(&self) -> bool {
        self.slot
            .state
            .lock()
            .map(|st| st.context.is_some())
            .unwrap_or(false)
    }

    /// Returns a cloned copy of the attached picture context (`pic_ctx_copy_cb`).
    pub fn copy_context(&self) -> Option<VaapiPicContextHandle> {
        let st = self.slot.state.lock().ok()?;
        st.context.as_ref().and_then(|c| c.copy())
    }

    /// Returns the strong reference count to this underlying picture slot.
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.slot)
    }
}

/// Pool of VAAPI-backed pictures (`picture_pool_t`).
#[derive(Debug)]
pub struct VaapiPicturePool {
    pictures: Mutex<Vec<VaapiPicture>>,
    capacity: usize,
}

impl VaapiPicturePool {
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn available(&self) -> usize {
        self.pictures.lock().map(|v| v.len()).unwrap_or(0)
    }

    /// Acquires a picture from the pool (`picture_pool_Get`).
    pub fn get(&self) -> Option<VaapiPicture> {
        self.pictures.lock().ok()?.pop()
    }

    /// Returns a picture to the pool.
    pub fn put(&self, pic: VaapiPicture) -> VlcResult<()> {
        let mut guard = self
            .pictures
            .lock()
            .map_err(|_| VlcError::Generic("pool mutex poisoned".into()))?;
        if guard.len() >= self.capacity {
            return Err(VlcError::Generic("picture pool is already full".into()));
        }
        guard.push(pic);
        Ok(())
    }
}

/// Creates a pool of `count` VA surfaces and wraps them in `VaapiPicture`s (`vlc_vaapi_PoolNew`).
///
/// The VA surfaces are automatically destroyed once both the pool and every acquired
/// picture (plus any copied contexts holding `picref`) are dropped.
pub fn vlc_vaapi_pool_new(
    o: &VlcObject,
    vctx: &VlcVideoContext,
    dpy: &VaDisplay,
    count: usize,
    fmt: &VaapiVideoFormat,
) -> VlcResult<(VaapiPicturePool, Vec<VaSurfaceId>)> {
    if count == 0 {
        return Err(VlcError::InvalidArg(
            "pool count must be greater than zero".into(),
        ));
    }

    let (va_rt_format, va_fourcc) = vlc_chroma_to_vaapi(fmt.chroma)?;

    let fourcc_attribs = [VaSurfaceAttrib {
        attrib_type: VaSurfaceAttribType::PixelFormat,
        flags: VA_SURFACE_ATTRIB_SETTABLE,
        value: VaGenericValue::Integer(va_fourcc),
    }];

    let render_targets = va_call_result(
        o,
        dpy,
        "vaCreateSurfaces",
        dpy.driver().create_surfaces(
            va_rt_format,
            fmt.width,
            fmt.height,
            count,
            &fourcc_attribs,
        ),
    )?;

    let instance = Arc::new(PicSysVaapiInstance {
        pic_refcount: AtomicI32::new(0),
        render_targets: render_targets.clone(),
        va_dpy: dpy.clone(),
    });

    let mut pics = Vec::with_capacity(count);
    for &surface in &render_targets {
        let p_sys = VaapiPictureSys {
            instance: Arc::clone(&instance),
            ctx: VaapiPicCtx {
                ctx: VaapiPicContext {
                    vctx: vctx.clone(),
                    surface,
                    va_dpy: dpy.clone(),
                },
                picref: PicRefHandle::None,
                vctx_hold: None,
            },
        };
        pics.push(VaapiPicture {
            slot: Arc::new(VaapiPictureSlot {
                format: *fmt,
                state: Mutex::new(VaapiPictureState {
                    context: None,
                    p_sys: Some(p_sys),
                }),
            }),
        });
    }

    instance
        .pic_refcount
        .store(count as i32, Ordering::Release);

    let pool = VaapiPicturePool {
        pictures: Mutex::new(pics),
        capacity: count,
    };

    Ok((pool, render_targets))
}

fn check_vaapi_chroma(pic: &VaapiPicture) -> VlcResult<()> {
    if vlc_vaapi_is_chroma_opaque(pic.slot.format.chroma) {
        Ok(())
    } else {
        Err(VlcError::InvalidArg(format!(
            "picture chroma {} is not an opaque VAAPI chroma",
            pic.slot.format.chroma
        )))
    }
}

/// Attaches an external `VaapiPicContext` to `pic` (`vlc_vaapi_PicSetContext`),
/// holding a reference on `vaapi_ctx.vctx`.
pub fn vlc_vaapi_pic_set_context(pic: &VaapiPicture, vaapi_ctx: VaapiPicContext) -> VlcResult<()> {
    check_vaapi_chroma(pic)?;
    let mut st = pic
        .slot
        .state
        .lock()
        .map_err(|_| VlcError::Generic("picture mutex poisoned".into()))?;
    if st.context.is_some() {
        return Err(VlcError::InvalidArg(
            "picture already has an attached VAAPI context".into(),
        ));
    }
    st.context = Some(VaapiPicContextHandle::from_external(vaapi_ctx));
    Ok(())
}

/// Attaches the pool picture's own `p_sys` surface context to `pic` (`vlc_vaapi_PicAttachContext`).
pub fn vlc_vaapi_pic_attach_context(pic: &VaapiPicture) -> VlcResult<()> {
    check_vaapi_chroma(pic)?;
    let mut st = pic
        .slot
        .state
        .lock()
        .map_err(|_| VlcError::Generic("picture mutex poisoned".into()))?;
    if st.context.is_some() {
        return Err(VlcError::InvalidArg(
            "picture already has an attached VAAPI context".into(),
        ));
    }
    let weak_self = Arc::downgrade(&pic.slot);
    let p_sys = st.p_sys.as_mut().ok_or_else(|| {
        VlcError::InvalidArg("picture has no VAAPI pool p_sys attached".into())
    })?;
    p_sys.ctx.picref = PicRefHandle::Attached(weak_self);
    let ctx_clone = p_sys.ctx.ctx.clone();
    let vctx_hold = ctx_clone.vctx.hold();
    st.context = Some(VaapiPicContextHandle {
        inner: VaapiPicCtx {
            ctx: ctx_clone,
            picref: p_sys.ctx.picref.clone(),
            vctx_hold: Some(vctx_hold),
        },
    });
    Ok(())
}

/// Returns the `VASurfaceID` attached to `pic` (`vlc_vaapi_PicGetSurface`).
pub fn vlc_vaapi_pic_get_surface(pic: &VaapiPicture) -> VlcResult<VaSurfaceId> {
    check_vaapi_chroma(pic)?;
    let st = pic
        .slot
        .state
        .lock()
        .map_err(|_| VlcError::Generic("picture mutex poisoned".into()))?;
    st.context
        .as_ref()
        .map(|ctx| ctx.surface())
        .ok_or_else(|| VlcError::InvalidArg("picture has no attached VAAPI context".into()))
}

/// Returns the `VADisplay` attached to `pic` (`vlc_vaapi_PicGetDisplay`).
pub fn vlc_vaapi_pic_get_display(pic: &VaapiPicture) -> VlcResult<VaDisplay> {
    check_vaapi_chroma(pic)?;
    let st = pic
        .slot
        .state
        .lock()
        .map_err(|_| VlcError::Generic("picture mutex poisoned".into()))?;
    st.context
        .as_ref()
        .map(|ctx| ctx.display().clone())
        .ok_or_else(|| VlcError::InvalidArg("picture has no attached VAAPI context".into()))
}

/// Exports a surface handle (`vlc_vaapi_ExportSurfaceHandle`).
pub fn vlc_vaapi_export_surface_handle(
    o: &VlcObject,
    dpy: &VaDisplay,
    surface: VaSurfaceId,
    mem_type: u32,
    flags: u32,
) -> VlcResult<VaSurfaceDescriptor> {
    va_call_result(
        o,
        dpy,
        "vaExportSurfaceHandle",
        dpy.driver().export_surface_handle(surface, mem_type, flags),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chroma_mapping_and_opaque_check() {
        assert!(vlc_vaapi_is_chroma_opaque(VLC_CODEC_VAAPI_420));
        assert!(vlc_vaapi_is_chroma_opaque(VLC_CODEC_VAAPI_444_12BPP));
        assert!(!vlc_vaapi_is_chroma_opaque(VlcFourcc::from_bytes(*b"I420")));

        assert_eq!(
            vlc_chroma_to_vaapi(VLC_CODEC_VAAPI_420).unwrap(),
            (VA_RT_FORMAT_YUV420, VA_FOURCC_NV12)
        );
        assert_eq!(
            vlc_chroma_to_vaapi(VLC_CODEC_VAAPI_420_10BPP).unwrap(),
            (VA_RT_FORMAT_YUV420_10BPP, VA_FOURCC_P010)
        );
        assert_eq!(
            vlc_chroma_to_vaapi(VLC_CODEC_VAAPI_444_12BPP).unwrap(),
            (VA_RT_FORMAT_YUV444_12, VA_FOURCC_Y412)
        );
        assert!(vlc_chroma_to_vaapi(VlcFourcc::from_bytes(*b"NV12")).is_err());
    }

    #[test]
    fn create_config_checked_validates_profile_rt_and_forced_chroma() {
        let obj = VlcObject::new();
        let drv = Arc::new(InMemoryVaDriver::new());
        let dpy = VaDisplay::new(drv.clone());

        let cfg = vlc_vaapi_create_config_checked(
            &obj,
            &dpy,
            VaProfile::H264High,
            VaEntrypoint::Vld,
            Some(VLC_CODEC_VAAPI_420),
        );
        assert_ne!(cfg, VA_INVALID_ID);
        assert_eq!(drv.active_config_count(), 1);
        assert!(vlc_vaapi_destroy_config(&obj, &dpy, cfg).is_ok());
        assert_eq!(drv.active_config_count(), 0);

        // Unsupported forced pixel format destroys temporary config and returns VA_INVALID_ID
        let bad_forced = vlc_vaapi_create_config_checked(
            &obj,
            &dpy,
            VaProfile::H264High,
            VaEntrypoint::Vld,
            Some(VLC_CODEC_VAAPI_444),
        );
        assert_eq!(bad_forced, VA_INVALID_ID);
        assert_eq!(drv.active_config_count(), 0);
        assert!(!obj.errors().is_empty());

        // Unsupported profile
        obj.clear_errors();
        let bad_profile = vlc_vaapi_create_config_checked(
            &obj,
            &dpy,
            VaProfile::Vc1Main,
            VaEntrypoint::Vld,
            None,
        );
        assert_eq!(bad_profile, VA_INVALID_ID);
    }

    #[test]
    fn pool_surface_lifecycle_and_context_copy() {
        let obj = VlcObject::new();
        let drv = Arc::new(InMemoryVaDriver::new());
        let dpy = VaDisplay::new(drv.clone());
        let vctx = VlcVideoContext::new("vaapi-test");
        let fmt = VaapiVideoFormat {
            chroma: VLC_CODEC_VAAPI_420,
            width: 1920,
            height: 1080,
        };

        let (pool, targets) = vlc_vaapi_pool_new(&obj, &vctx, &dpy, 3, &fmt).unwrap();
        assert_eq!(targets.len(), 3);
        assert_eq!(drv.active_surface_count(), 3);

        let pic0 = pool.get().unwrap();
        vlc_vaapi_pic_attach_context(&pic0).unwrap();
        let surf0 = vlc_vaapi_pic_get_surface(&pic0).unwrap();
        assert!(targets.contains(&surf0));
        assert!(vlc_vaapi_pic_get_display(&pic0).unwrap().ptr_eq(&dpy));

        // Copying context holds both vctx and pic0 until the copy is dropped.
        let initial_holds = vctx.hold_count();
        let copied = pic0.copy_context().unwrap();
        assert_eq!(copied.surface(), surf0);
        assert_eq!(vctx.hold_count(), initial_holds + 1);
        assert_eq!(pic0.strong_count(), 2);

        drop(pic0);
        assert_eq!(drv.active_surface_count(), 3);

        drop(copied);
        drop(pool);
        assert_eq!(drv.active_surface_count(), 0);
        assert_eq!(drv.destroyed_surface_batches().len(), 1);
    }

    #[test]
    fn render_buffer_and_video_proc_queries() {
        let obj = VlcObject::new();
        let drv = Arc::new(InMemoryVaDriver::new());
        let dpy = VaDisplay::new(drv);
        let cfg = vlc_vaapi_create_config_checked(
            &obj,
            &dpy,
            VaProfile::None,
            VaEntrypoint::VideoProc,
            None,
        );
        assert_ne!(cfg, VA_INVALID_ID);

        let vctx = VlcVideoContext::new("vaapi-vp");
        let fmt = VaapiVideoFormat {
            chroma: VLC_CODEC_VAAPI_420,
            width: 640,
            height: 360,
        };
        let (pool, targets) = vlc_vaapi_pool_new(&obj, &vctx, &dpy, 1, &fmt).unwrap();
        let ctx = vlc_vaapi_create_context(&obj, &dpy, cfg, 640, 360, 0, &targets);
        assert_ne!(ctx, VA_INVALID_ID);

        assert!(
            vlc_vaapi_is_video_proc_filter_available(
                &obj,
                &dpy,
                ctx,
                VaProcFilterType::Deinterlacing
            )
            .is_ok()
        );
        assert!(
            vlc_vaapi_is_video_proc_filter_available(&obj, &dpy, ctx, VaProcFilterType::ThreeDLut)
                .is_err()
        );

        let buf = vlc_vaapi_create_buffer(
            &obj,
            &dpy,
            ctx,
            VaBufferType::ProcPipelineParameter,
            16,
            1,
            Some(&[42u8; 16]),
        );
        assert_ne!(buf, VA_INVALID_ID);
        let mapped = vlc_vaapi_map_buffer(&obj, &dpy, buf).unwrap();
        assert_eq!(mapped, vec![42u8; 16]);
        vlc_vaapi_unmap_buffer(&obj, &dpy, buf, None).unwrap();

        let info = vlc_vaapi_acquire_buffer_handle(&obj, &dpy, buf).unwrap();
        assert_eq!(info.mem_size, 16);
        vlc_vaapi_release_buffer_handle(&obj, &dpy, buf).unwrap();

        vlc_vaapi_begin_picture(&obj, &dpy, ctx, targets[0]).unwrap();
        vlc_vaapi_render_picture(&obj, &dpy, ctx, &[buf]).unwrap();
        vlc_vaapi_end_picture(&obj, &dpy, ctx).unwrap();

        let desc = vlc_vaapi_export_surface_handle(&obj, &dpy, targets[0], 0, 0).unwrap();
        assert_eq!(desc.width, 640);
        assert_eq!(desc.height, 360);

        vlc_vaapi_destroy_buffer(&obj, &dpy, buf).unwrap();
        vlc_vaapi_destroy_context(&obj, &dpy, ctx).unwrap();
        vlc_vaapi_destroy_config(&obj, &dpy, cfg).unwrap();
        drop(pool);
    }
}
