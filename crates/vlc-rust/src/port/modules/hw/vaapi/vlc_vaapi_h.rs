//! Pure-Rust port of `videolan/vlc` `modules/hw/vaapi/vlc_vaapi.h`.
//!
//! Upstream provenance:
//! - File: `modules/hw/vaapi/vlc_vaapi.h`
//! - Copyright (C) 2017 VLC authors, VideoLAN and VideoLabs
//! - Authors: Thomas Guillem, Petri Hintukainen, Victorien Le Couviour--Tuffet
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides the pure-Rust VA-API helper interface declarations,
//! opaque chroma predicates, chroma-to-VAAPI format mappings, picture context
//! types, surface pool abstractions, and safe wrapper operations corresponding
//! to `vlc_vaapi.h`.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Fallback `VA_RT_FORMAT_YUV420_10BPP` constant defined when absent from `<va/va.h>`.
pub const VA_RT_FORMAT_YUV420_10BPP: u32 = 0x0000_0100;

/// Standard VA-API render target format constants (`VA_RT_FORMAT_*`).
pub const VA_RT_FORMAT_YUV420: u32 = 0x0000_0001;
pub const VA_RT_FORMAT_YUV422: u32 = 0x0000_0002;
pub const VA_RT_FORMAT_YUV444: u32 = 0x0000_0004;
pub const VA_RT_FORMAT_YUV420_10: u32 = VA_RT_FORMAT_YUV420_10BPP;
pub const VA_RT_FORMAT_YUV422_10: u32 = 0x0000_0200;
pub const VA_RT_FORMAT_YUV444_10: u32 = 0x0000_0400;
pub const VA_RT_FORMAT_YUV420_12: u32 = 0x0000_1000;
pub const VA_RT_FORMAT_YUV422_12: u32 = 0x0000_2000;
pub const VA_RT_FORMAT_YUV444_12: u32 = 0x0000_4000;

/// Fallback `VA_FOURCC_P010` constant defined when absent from `<va/va.h>`.
pub const VA_FOURCC_P010: u32 = 0x3031_3050;

/// Related VA-API surface pixel format fourccs (`VA_FOURCC_*`).
pub const VA_FOURCC_NV12: u32 = 0x3231_564E;
pub const VA_FOURCC_P012: u32 = 0x3231_3050;
pub const VA_FOURCC_Y210: u32 = 0x3031_3259;
pub const VA_FOURCC_Y212: u32 = 0x3231_3259;
pub const VA_FOURCC_XYUV: u32 = 0x5655_5958;
pub const VA_FOURCC_Y410: u32 = 0x3031_3459;
pub const VA_FOURCC_Y412: u32 = 0x3231_3459;

/// Sentinel invalid VA-API object ID (`VA_INVALID_ID`).
pub const VA_INVALID_ID: u32 = 0xFFFF_FFFF;

/// `VA_STATUS_SUCCESS`.
pub const VA_STATUS_SUCCESS: i32 = 0;

/// `VA_SURFACE_ATTRIB_SETTABLE`.
pub const VA_SURFACE_ATTRIB_SETTABLE: u32 = 0x0000_0002;

/// VLC opaque VAAPI chroma fourccs from `include/vlc_fourcc.h`.
pub const VLC_CODEC_VAAPI_420: VlcFourcc = VlcFourcc::from_bytes(*b"VAOP");
pub const VLC_CODEC_VAAPI_420_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO0");
pub const VLC_CODEC_VAAPI_420_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO2");
pub const VLC_CODEC_VAAPI_422_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA20");
pub const VLC_CODEC_VAAPI_422_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA22");
pub const VLC_CODEC_VAAPI_444: VlcFourcc = VlcFourcc::from_bytes(*b"VA4P");
pub const VLC_CODEC_VAAPI_444_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA40");
pub const VLC_CODEC_VAAPI_444_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA42");

/// Opaque VA-API display handle (`VADisplay`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VaDisplay(pub usize);

impl VaDisplay {
    pub const INVALID: Self = Self(0);

    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

/// VA-API configuration identifier (`VAConfigID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VaConfigId(pub u32);

impl Default for VaConfigId {
    fn default() -> Self {
        Self::INVALID
    }
}

impl VaConfigId {
    pub const INVALID: Self = Self(VA_INVALID_ID);

    pub const fn is_valid(self) -> bool {
        self.0 != VA_INVALID_ID
    }
}

/// VA-API context identifier (`VAContextID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VaContextId(pub u32);

impl Default for VaContextId {
    fn default() -> Self {
        Self::INVALID
    }
}

impl VaContextId {
    pub const INVALID: Self = Self(VA_INVALID_ID);

    pub const fn is_valid(self) -> bool {
        self.0 != VA_INVALID_ID
    }
}

/// VA-API surface identifier (`VASurfaceID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VaSurfaceId(pub u32);

impl Default for VaSurfaceId {
    fn default() -> Self {
        Self::INVALID
    }
}

impl VaSurfaceId {
    pub const INVALID: Self = Self(VA_INVALID_ID);

    pub const fn is_valid(self) -> bool {
        self.0 != VA_INVALID_ID
    }
}

/// VA-API buffer identifier (`VABufferID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VaBufferId(pub u32);

impl Default for VaBufferId {
    fn default() -> Self {
        Self::INVALID
    }
}

impl VaBufferId {
    pub const INVALID: Self = Self(VA_INVALID_ID);

    pub const fn is_valid(self) -> bool {
        self.0 != VA_INVALID_ID
    }
}

/// VA-API image identifier (`VAImageID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VaImageId(pub u32);

impl Default for VaImageId {
    fn default() -> Self {
        Self::INVALID
    }
}

impl VaImageId {
    pub const INVALID: Self = Self(VA_INVALID_ID);

    pub const fn is_valid(self) -> bool {
        self.0 != VA_INVALID_ID
    }
}

/// VA-API status code (`VAStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VaStatus(pub i32);

impl VaStatus {
    pub const SUCCESS: Self = Self(VA_STATUS_SUCCESS);
    pub const ERROR_OPERATION_FAILED: Self = Self(-1);
    pub const ERROR_ALLOCATION_FAILED: Self = Self(1);
    pub const ERROR_INVALID_DISPLAY: Self = Self(3);
    pub const ERROR_INVALID_CONFIG: Self = Self(4);
    pub const ERROR_INVALID_CONTEXT: Self = Self(5);
    pub const ERROR_INVALID_SURFACE: Self = Self(6);
    pub const ERROR_INVALID_BUFFER: Self = Self(7);
    pub const ERROR_INVALID_IMAGE: Self = Self(8);
    pub const ERROR_UNSUPPORTED_PROFILE: Self = Self(12);
    pub const ERROR_UNSUPPORTED_ENTRYPOINT: Self = Self(13);
    pub const ERROR_UNSUPPORTED_RT_FORMAT: Self = Self(14);
    pub const ERROR_UNIMPLEMENTED: Self = Self(23);

    pub const fn is_success(self) -> bool {
        self.0 == VA_STATUS_SUCCESS
    }

    /// Returns a human-readable description matching `vaErrorStr`.
    pub const fn error_str(self) -> &'static str {
        match self.0 {
            0 => "success, no error",
            1 => "resource allocation failed",
            3 => "invalid VADisplay",
            4 => "invalid VAConfigID",
            5 => "invalid VAContextID",
            6 => "invalid VASurfaceID",
            7 => "invalid VABufferID",
            8 => "invalid VAImageID",
            12 => "the requested VAProfile is not supported",
            13 => "the requested VAEntrypoint is not supported",
            14 => "the requested RT Format is not supported",
            23 => "the requested function is not implemented",
            -1 => "operation failed",
            _ => "unknown VA-API error",
        }
    }
}

impl fmt::Display for VaStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:x} {}", self.0, self.error_str())
    }
}

/// Converts a `VAStatus` from `op` into a `VlcResult<()>`, mirroring `VA_CALL`.
pub fn va_call_result(op: &str, status: VaStatus) -> VlcResult<()> {
    if status.is_success() {
        Ok(())
    } else {
        Err(VlcError::Generic(format!("{op}: {status}")))
    }
}

/// VA-API profile identifier (`VAProfile`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VaProfile(pub i32);

impl VaProfile {
    pub const NONE: Self = Self(-1);
}

/// VA-API entrypoint identifier (`VAEntrypoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VaEntrypoint(pub i32);

impl VaEntrypoint {
    pub const VLD: Self = Self(1);
    pub const VIDEO_PROC: Self = Self(10);
}

/// VA-API buffer type (`VABufferType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaBufferType {
    PictureParameter,
    IQMatrix,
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
    Custom(u32),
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
    HVSNoiseReduction,
    HighDynamicRangeToneMapping,
    Custom(u32),
}

/// VA-API image format descriptor (`VAImageFormat`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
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

/// VA-API image descriptor (`VAImage`).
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

/// External buffer handle metadata (`VABufferInfo`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VaBufferInfo {
    pub handle: usize,
    pub type_id: u32,
    pub mem_type: u32,
    pub mem_size: usize,
}

/// Exported DRM/PRIME surface handle descriptor (`VADRMPRIMESurfaceDescriptor` / opaque descriptor).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VaExportedSurfaceDescriptor {
    pub fourcc: u32,
    pub width: u32,
    pub height: u32,
    pub num_objects: u32,
    pub num_layers: u32,
    pub mem_type: u32,
    pub flags: u32,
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
    Custom(u32),
}

/// VA-API surface attribute (`VASurfaceAttrib`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VaSurfaceAttrib {
    pub attrib_type: VaSurfaceAttribType,
    pub flags: u32,
    pub value: i32,
}

/// VA-API configuration attribute (`VAConfigAttrib`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VaConfigAttrib {
    pub attrib_type: u32,
    pub value: u32,
}

impl VaConfigAttrib {
    pub const RT_FORMAT_TYPE: u32 = 0;

    pub const fn rt_format(value: u32) -> Self {
        Self {
            attrib_type: Self::RT_FORMAT_TYPE,
            value,
        }
    }
}

/// Video processing filter capabilities (`VAProcFilterCap*` generic container).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VaProcFilterCap {
    pub filter_type_id: u32,
    pub min_value: f32,
    pub max_value: f32,
    pub default_value: f32,
    pub step: f32,
}

/// Video processing pipeline capabilities (`VAProcPipelineCaps`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VaProcPipelineCaps {
    pub pipeline_flags: u32,
    pub filter_flags: u32,
    pub num_forward_references: u32,
    pub num_backward_references: u32,
    pub input_color_standards: Vec<u32>,
    pub output_color_standards: Vec<u32>,
}

/// Minimal video format descriptor (`video_format_t`) needed for VAAPI pool setup.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VaapiVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

/// Picture context attached to a VAAPI-backed picture (`struct vaapi_pic_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VaapiPicContext {
    /// Video context identifier (`picture_context_t.vctx`).
    pub vctx_id: Option<u64>,
    /// Underlying VA-API surface (`VASurfaceID surface`).
    pub surface: VaSurfaceId,
    /// Underlying VA-API display (`VADisplay va_dpy`).
    pub va_dpy: VaDisplay,
}

impl VaapiPicContext {
    pub const fn new(vctx_id: Option<u64>, surface: VaSurfaceId, va_dpy: VaDisplay) -> Self {
        Self {
            vctx_id,
            surface,
            va_dpy,
        }
    }
}

/// Internal pool instance metadata keeping render target lifetimes paired with pictures.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VaapiPoolInstance {
    pub va_dpy: VaDisplay,
    pub render_targets: Vec<VaSurfaceId>,
}

/// Pure-Rust representation of a VLC picture (`picture_t`) carrying an optional
/// VAAPI pool sys entry and/or attached `VaapiPicContext`.
#[derive(Debug, Clone, PartialEq)]
pub struct VaapiPicture {
    pub format: VaapiVideoFormat,
    pub context: Option<VaapiPicContext>,
    pub pool_sys_context: Option<VaapiPicContext>,
    pub pool_instance: Option<Arc<VaapiPoolInstance>>,
}

impl VaapiPicture {
    pub fn new(format: VaapiVideoFormat) -> Self {
        Self {
            format,
            context: None,
            pool_sys_context: None,
            pool_instance: None,
        }
    }
}

/// Picture pool backed by VAAPI surfaces (`picture_pool_t` from `vlc_vaapi_PoolNew`).
#[derive(Debug, Clone)]
pub struct VaapiPicturePool {
    pub instance: Arc<VaapiPoolInstance>,
    pub pictures: Vec<VaapiPicture>,
}

impl VaapiPicturePool {
    pub fn len(&self) -> usize {
        self.pictures.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pictures.is_empty()
    }

    pub fn render_targets(&self) -> &[VaSurfaceId] {
        &self.instance.render_targets
    }
}

/// Returns `true` if `vlc_chroma` is an opaque VAAPI surface chroma (`vlc_vaapi_IsChromaOpaque`).
pub const fn vlc_vaapi_is_chroma_opaque(vlc_chroma: VlcFourcc) -> bool {
    matches!(
        vlc_chroma,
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

/// Maps an opaque VLC VAAPI chroma (`i_vlc_chroma`) to `(va_rt_format, va_fourcc)`
/// (`vlc_chroma_to_vaapi`).
pub fn vlc_chroma_to_vaapi(vlc_chroma: VlcFourcc) -> VlcResult<(u32, u32)> {
    match vlc_chroma {
        VLC_CODEC_VAAPI_420 => Ok((VA_RT_FORMAT_YUV420, VA_FOURCC_NV12)),
        VLC_CODEC_VAAPI_420_10BPP => Ok((VA_RT_FORMAT_YUV420_10BPP, VA_FOURCC_P010)),
        VLC_CODEC_VAAPI_420_12BPP => Ok((VA_RT_FORMAT_YUV420_12, VA_FOURCC_P012)),
        VLC_CODEC_VAAPI_422_10BPP => Ok((VA_RT_FORMAT_YUV422_10, VA_FOURCC_Y210)),
        VLC_CODEC_VAAPI_422_12BPP => Ok((VA_RT_FORMAT_YUV422_12, VA_FOURCC_Y212)),
        VLC_CODEC_VAAPI_444 => Ok((VA_RT_FORMAT_YUV444, VA_FOURCC_XYUV)),
        VLC_CODEC_VAAPI_444_10BPP => Ok((VA_RT_FORMAT_YUV444_10, VA_FOURCC_Y410)),
        VLC_CODEC_VAAPI_444_12BPP => Ok((VA_RT_FORMAT_YUV444_12, VA_FOURCC_Y412)),
        _ => Err(VlcError::InvalidArg(format!(
            "unsupported VAAPI chroma: {vlc_chroma}"
        ))),
    }
}

/// Driver abstraction covering all libva operations invoked by `vlc_vaapi.h` helpers.
pub trait VaapiDriver {
    fn create_config(
        &mut self,
        dpy: VaDisplay,
        profile: VaProfile,
        entrypoint: VaEntrypoint,
        attribs: &[VaConfigAttrib],
    ) -> Result<VaConfigId, VaStatus>;

    fn destroy_config(&mut self, dpy: VaDisplay, conf: VaConfigId) -> VaStatus;

    fn query_config_profiles(&self, dpy: VaDisplay) -> Result<Vec<VaProfile>, VaStatus>;

    fn query_config_entrypoints(
        &self,
        dpy: VaDisplay,
        profile: VaProfile,
    ) -> Result<Vec<VaEntrypoint>, VaStatus>;

    fn get_config_attributes(
        &self,
        dpy: VaDisplay,
        profile: VaProfile,
        entrypoint: VaEntrypoint,
        attrib_types: &[u32],
    ) -> Result<Vec<VaConfigAttrib>, VaStatus>;

    fn query_surface_attributes(
        &self,
        dpy: VaDisplay,
        conf: VaConfigId,
    ) -> Result<Vec<VaSurfaceAttrib>, VaStatus>;

    fn create_surfaces(
        &mut self,
        dpy: VaDisplay,
        rt_format: u32,
        width: u32,
        height: u32,
        count: usize,
        attribs: &[VaSurfaceAttrib],
    ) -> Result<Vec<VaSurfaceId>, VaStatus>;

    fn destroy_surfaces(&mut self, dpy: VaDisplay, surfaces: &[VaSurfaceId]) -> VaStatus;

    fn create_context(
        &mut self,
        dpy: VaDisplay,
        conf: VaConfigId,
        pic_w: i32,
        pic_h: i32,
        flag: i32,
        render_targets: &[VaSurfaceId],
    ) -> Result<VaContextId, VaStatus>;

    fn destroy_context(&mut self, dpy: VaDisplay, ctx: VaContextId) -> VaStatus;

    fn create_buffer(
        &mut self,
        dpy: VaDisplay,
        ctx: VaContextId,
        buf_type: VaBufferType,
        size: u32,
        num_elements: u32,
        data: Option<&[u8]>,
    ) -> Result<VaBufferId, VaStatus>;

    fn destroy_buffer(&mut self, dpy: VaDisplay, buf: VaBufferId) -> VaStatus;

    fn map_buffer(&mut self, dpy: VaDisplay, buf_id: VaBufferId) -> Result<Vec<u8>, VaStatus>;

    fn unmap_buffer(
        &mut self,
        dpy: VaDisplay,
        buf_id: VaBufferId,
        updated: Option<&[u8]>,
    ) -> VaStatus;

    fn acquire_buffer_handle(
        &mut self,
        dpy: VaDisplay,
        buf_id: VaBufferId,
    ) -> Result<VaBufferInfo, VaStatus>;

    fn release_buffer_handle(&mut self, dpy: VaDisplay, buf_id: VaBufferId) -> VaStatus;

    fn derive_image(&mut self, dpy: VaDisplay, surface: VaSurfaceId) -> Result<VaImage, VaStatus>;

    fn create_image(
        &mut self,
        dpy: VaDisplay,
        format: &VaImageFormat,
        width: i32,
        height: i32,
    ) -> Result<VaImage, VaStatus>;

    fn destroy_image(&mut self, dpy: VaDisplay, image: VaImageId) -> VaStatus;

    fn query_video_proc_filters(
        &self,
        dpy: VaDisplay,
        ctx: VaContextId,
    ) -> Result<Vec<VaProcFilterType>, VaStatus>;

    fn query_video_proc_filter_caps(
        &self,
        dpy: VaDisplay,
        ctx: VaContextId,
        filter: VaProcFilterType,
    ) -> Result<Vec<VaProcFilterCap>, VaStatus>;

    fn query_video_proc_pipeline_caps(
        &self,
        dpy: VaDisplay,
        ctx: VaContextId,
        filters: &[VaBufferId],
    ) -> Result<VaProcPipelineCaps, VaStatus>;

    fn begin_picture(
        &mut self,
        dpy: VaDisplay,
        ctx: VaContextId,
        surface: VaSurfaceId,
    ) -> VaStatus;

    fn render_picture(
        &mut self,
        dpy: VaDisplay,
        ctx: VaContextId,
        buffers: &[VaBufferId],
    ) -> VaStatus;

    fn end_picture(&mut self, dpy: VaDisplay, ctx: VaContextId) -> VaStatus;

    fn export_surface_handle(
        &mut self,
        dpy: VaDisplay,
        surface: VaSurfaceId,
        mem_type: u32,
        flags: u32,
    ) -> Result<VaExportedSurfaceDescriptor, VaStatus>;
}

/// Pure-Rust in-memory mock/software VAAPI state table implementing [`VaapiDriver`]
/// for deterministic validation and unit testing without C FFI.
#[derive(Debug, Default)]
pub struct InMemoryVaapiDriver {
    next_id: u32,
    pub supported_profiles: Vec<VaProfile>,
    pub entrypoints_by_profile: HashMap<VaProfile, Vec<VaEntrypoint>>,
    pub rt_format_mask: u32,
    pub surface_pixel_formats: Vec<u32>,
    pub video_proc_filters: Vec<VaProcFilterType>,
    pub filter_caps: Vec<VaProcFilterCap>,
    pub configs: HashMap<u32, (VaProfile, VaEntrypoint)>,
    pub contexts: HashMap<u32, VaConfigId>,
    pub surfaces: HashMap<u32, (u32, u32, u32)>,
    pub buffers: HashMap<u32, Vec<u8>>,
    pub mapped_buffers: HashMap<u32, bool>,
    pub acquired_handles: HashMap<u32, bool>,
    pub images: HashMap<u32, VaImage>,
    pub active_surface_by_ctx: HashMap<u32, VaSurfaceId>,
    pub rendered_buffers_by_ctx: HashMap<u32, Vec<VaBufferId>>,
}

impl InMemoryVaapiDriver {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            supported_profiles: vec![VaProfile(0)],
            entrypoints_by_profile: HashMap::from([(
                VaProfile(0),
                vec![VaEntrypoint::VLD, VaEntrypoint::VIDEO_PROC],
            )]),
            rt_format_mask: VA_RT_FORMAT_YUV420 | VA_RT_FORMAT_YUV420_10BPP,
            surface_pixel_formats: vec![VA_FOURCC_NV12, VA_FOURCC_P010],
            video_proc_filters: vec![VaProcFilterType::Deinterlacing],
            filter_caps: vec![VaProcFilterCap {
                filter_type_id: 1,
                min_value: 0.0,
                max_value: 1.0,
                default_value: 0.5,
                step: 0.5,
            }],
            ..Self::default()
        }
    }

    fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    fn check_display(dpy: VaDisplay) -> Result<(), VaStatus> {
        if dpy.is_valid() {
            Ok(())
        } else {
            Err(VaStatus::ERROR_INVALID_DISPLAY)
        }
    }
}

impl VaapiDriver for InMemoryVaapiDriver {
    fn create_config(
        &mut self,
        dpy: VaDisplay,
        profile: VaProfile,
        entrypoint: VaEntrypoint,
        _attribs: &[VaConfigAttrib],
    ) -> Result<VaConfigId, VaStatus> {
        Self::check_display(dpy)?;
        let id = self.alloc_id();
        self.configs.insert(id, (profile, entrypoint));
        Ok(VaConfigId(id))
    }

    fn destroy_config(&mut self, dpy: VaDisplay, conf: VaConfigId) -> VaStatus {
        if let Err(s) = Self::check_display(dpy) {
            return s;
        }
        if self.configs.remove(&conf.0).is_some() {
            VaStatus::SUCCESS
        } else {
            VaStatus::ERROR_INVALID_CONFIG
        }
    }

    fn query_config_profiles(&self, dpy: VaDisplay) -> Result<Vec<VaProfile>, VaStatus> {
        Self::check_display(dpy)?;
        Ok(self.supported_profiles.clone())
    }

    fn query_config_entrypoints(
        &self,
        dpy: VaDisplay,
        profile: VaProfile,
    ) -> Result<Vec<VaEntrypoint>, VaStatus> {
        Self::check_display(dpy)?;
        Ok(self
            .entrypoints_by_profile
            .get(&profile)
            .cloned()
            .unwrap_or_default())
    }

    fn get_config_attributes(
        &self,
        dpy: VaDisplay,
        _profile: VaProfile,
        _entrypoint: VaEntrypoint,
        attrib_types: &[u32],
    ) -> Result<Vec<VaConfigAttrib>, VaStatus> {
        Self::check_display(dpy)?;
        Ok(attrib_types
            .iter()
            .map(|&t| VaConfigAttrib {
                attrib_type: t,
                value: if t == VaConfigAttrib::RT_FORMAT_TYPE {
                    self.rt_format_mask
                } else {
                    0
                },
            })
            .collect())
    }

    fn query_surface_attributes(
        &self,
        dpy: VaDisplay,
        conf: VaConfigId,
    ) -> Result<Vec<VaSurfaceAttrib>, VaStatus> {
        Self::check_display(dpy)?;
        if !self.configs.contains_key(&conf.0) {
            return Err(VaStatus::ERROR_INVALID_CONFIG);
        }
        Ok(self
            .surface_pixel_formats
            .iter()
            .map(|&fourcc| VaSurfaceAttrib {
                attrib_type: VaSurfaceAttribType::PixelFormat,
                flags: VA_SURFACE_ATTRIB_SETTABLE,
                value: fourcc as i32,
            })
            .collect())
    }

    fn create_surfaces(
        &mut self,
        dpy: VaDisplay,
        rt_format: u32,
        width: u32,
        height: u32,
        count: usize,
        _attribs: &[VaSurfaceAttrib],
    ) -> Result<Vec<VaSurfaceId>, VaStatus> {
        Self::check_display(dpy)?;
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            let id = self.alloc_id();
            self.surfaces.insert(id, (rt_format, width, height));
            out.push(VaSurfaceId(id));
        }
        Ok(out)
    }

    fn destroy_surfaces(&mut self, dpy: VaDisplay, surfaces: &[VaSurfaceId]) -> VaStatus {
        if let Err(s) = Self::check_display(dpy) {
            return s;
        }
        for s in surfaces {
            if self.surfaces.remove(&s.0).is_none() {
                return VaStatus::ERROR_INVALID_SURFACE;
            }
        }
        VaStatus::SUCCESS
    }

    fn create_context(
        &mut self,
        dpy: VaDisplay,
        conf: VaConfigId,
        _pic_w: i32,
        _pic_h: i32,
        _flag: i32,
        _render_targets: &[VaSurfaceId],
    ) -> Result<VaContextId, VaStatus> {
        Self::check_display(dpy)?;
        if !self.configs.contains_key(&conf.0) {
            return Err(VaStatus::ERROR_INVALID_CONFIG);
        }
        let id = self.alloc_id();
        self.contexts.insert(id, conf);
        Ok(VaContextId(id))
    }

    fn destroy_context(&mut self, dpy: VaDisplay, ctx: VaContextId) -> VaStatus {
        if let Err(s) = Self::check_display(dpy) {
            return s;
        }
        self.active_surface_by_ctx.remove(&ctx.0);
        self.rendered_buffers_by_ctx.remove(&ctx.0);
        if self.contexts.remove(&ctx.0).is_some() {
            VaStatus::SUCCESS
        } else {
            VaStatus::ERROR_INVALID_CONTEXT
        }
    }

    fn create_buffer(
        &mut self,
        dpy: VaDisplay,
        ctx: VaContextId,
        _buf_type: VaBufferType,
        size: u32,
        num_elements: u32,
        data: Option<&[u8]>,
    ) -> Result<VaBufferId, VaStatus> {
        Self::check_display(dpy)?;
        if !self.contexts.contains_key(&ctx.0) {
            return Err(VaStatus::ERROR_INVALID_CONTEXT);
        }
        let total = (size as usize).saturating_mul(num_elements as usize);
        let mut storage = vec![0u8; total];
        if let Some(src) = data {
            let copy_len = src.len().min(total);
            storage[..copy_len].copy_from_slice(&src[..copy_len]);
        }
        let id = self.alloc_id();
        self.buffers.insert(id, storage);
        Ok(VaBufferId(id))
    }

    fn destroy_buffer(&mut self, dpy: VaDisplay, buf: VaBufferId) -> VaStatus {
        if let Err(s) = Self::check_display(dpy) {
            return s;
        }
        self.mapped_buffers.remove(&buf.0);
        self.acquired_handles.remove(&buf.0);
        if self.buffers.remove(&buf.0).is_some() {
            VaStatus::SUCCESS
        } else {
            VaStatus::ERROR_INVALID_BUFFER
        }
    }

    fn map_buffer(&mut self, dpy: VaDisplay, buf_id: VaBufferId) -> Result<Vec<u8>, VaStatus> {
        Self::check_display(dpy)?;
        let data = self
            .buffers
            .get(&buf_id.0)
            .cloned()
            .ok_or(VaStatus::ERROR_INVALID_BUFFER)?;
        self.mapped_buffers.insert(buf_id.0, true);
        Ok(data)
    }

    fn unmap_buffer(
        &mut self,
        dpy: VaDisplay,
        buf_id: VaBufferId,
        updated: Option<&[u8]>,
    ) -> VaStatus {
        if let Err(s) = Self::check_display(dpy) {
            return s;
        }
        let Some(buf) = self.buffers.get_mut(&buf_id.0) else {
            return VaStatus::ERROR_INVALID_BUFFER;
        };
        if let Some(src) = updated {
            let copy_len = src.len().min(buf.len());
            buf[..copy_len].copy_from_slice(&src[..copy_len]);
        }
        self.mapped_buffers.insert(buf_id.0, false);
        VaStatus::SUCCESS
    }

    fn acquire_buffer_handle(
        &mut self,
        dpy: VaDisplay,
        buf_id: VaBufferId,
    ) -> Result<VaBufferInfo, VaStatus> {
        Self::check_display(dpy)?;
        let len = self
            .buffers
            .get(&buf_id.0)
            .map(|b| b.len())
            .ok_or(VaStatus::ERROR_INVALID_BUFFER)?;
        self.acquired_handles.insert(buf_id.0, true);
        Ok(VaBufferInfo {
            handle: buf_id.0 as usize,
            type_id: 0,
            mem_type: 0,
            mem_size: len,
        })
    }

    fn release_buffer_handle(&mut self, dpy: VaDisplay, buf_id: VaBufferId) -> VaStatus {
        if let Err(s) = Self::check_display(dpy) {
            return s;
        }
        if !self.buffers.contains_key(&buf_id.0) {
            return VaStatus::ERROR_INVALID_BUFFER;
        }
        self.acquired_handles.insert(buf_id.0, false);
        VaStatus::SUCCESS
    }

    fn derive_image(&mut self, dpy: VaDisplay, surface: VaSurfaceId) -> Result<VaImage, VaStatus> {
        Self::check_display(dpy)?;
        let &(rt_format, width, height) = self
            .surfaces
            .get(&surface.0)
            .ok_or(VaStatus::ERROR_INVALID_SURFACE)?;
        let img_id = VaImageId(self.alloc_id());
        let buf_id = VaBufferId(self.alloc_id());
        let fourcc = if rt_format == VA_RT_FORMAT_YUV420_10BPP {
            VA_FOURCC_P010
        } else {
            VA_FOURCC_NV12
        };
        let img = VaImage {
            image_id: img_id,
            format: VaImageFormat {
                fourcc,
                bits_per_pixel: 12,
                ..VaImageFormat::default()
            },
            buf: buf_id,
            width: width.min(u16::MAX as u32) as u16,
            height: height.min(u16::MAX as u32) as u16,
            data_size: width.saturating_mul(height).saturating_mul(3) / 2,
            num_planes: 2,
            pitches: [width, width, 0],
            offsets: [0, width.saturating_mul(height), 0],
            ..VaImage::default()
        };
        self.buffers.insert(buf_id.0, vec![0u8; img.data_size as usize]);
        self.images.insert(img_id.0, img.clone());
        Ok(img)
    }

    fn create_image(
        &mut self,
        dpy: VaDisplay,
        format: &VaImageFormat,
        width: i32,
        height: i32,
    ) -> Result<VaImage, VaStatus> {
        Self::check_display(dpy)?;
        if width <= 0 || height <= 0 {
            return Err(VlcVaapiStatusError::invalid_operation());
        }
        let w = width as u32;
        let h = height as u32;
        let img_id = VaImageId(self.alloc_id());
        let buf_id = VaBufferId(self.alloc_id());
        let data_size = w.saturating_mul(h).saturating_mul(3) / 2;
        let img = VaImage {
            image_id: img_id,
            format: format.clone(),
            buf: buf_id,
            width: w.min(u16::MAX as u32) as u16,
            height: h.min(u16::MAX as u32) as u16,
            data_size,
            num_planes: 2,
            pitches: [w, w, 0],
            offsets: [0, w.saturating_mul(h), 0],
            ..VaImage::default()
        };
        self.buffers.insert(buf_id.0, vec![0u8; data_size as usize]);
        self.images.insert(img_id.0, img.clone());
        Ok(img)
    }

    fn destroy_image(&mut self, dpy: VaDisplay, image: VaImageId) -> VaStatus {
        if let Err(s) = Self::check_display(dpy) {
            return s;
        }
        if let Some(img) = self.images.remove(&image.0) {
            self.buffers.remove(&img.buf.0);
            VaStatus::SUCCESS
        } else {
            VaStatus::ERROR_INVALID_IMAGE
        }
    }

    fn query_video_proc_filters(
        &self,
        dpy: VaDisplay,
        ctx: VaContextId,
    ) -> Result<Vec<VaProcFilterType>, VaStatus> {
        Self::check_display(dpy)?;
        if !self.contexts.contains_key(&ctx.0) {
            return Err(VaStatus::ERROR_INVALID_CONTEXT);
        }
        Ok(self.video_proc_filters.clone())
    }

    fn query_video_proc_filter_caps(
        &self,
        dpy: VaDisplay,
        ctx: VaContextId,
        _filter: VaProcFilterType,
    ) -> Result<Vec<VaProcFilterCap>, VaStatus> {
        Self::check_display(dpy)?;
        if !self.contexts.contains_key(&ctx.0) {
            return Err(VaStatus::ERROR_INVALID_CONTEXT);
        }
        Ok(self.filter_caps.clone())
    }

    fn query_video_proc_pipeline_caps(
        &self,
        dpy: VaDisplay,
        ctx: VaContextId,
        _filters: &[VaBufferId],
    ) -> Result<VaProcPipelineCaps, VaStatus> {
        Self::check_display(dpy)?;
        if !self.contexts.contains_key(&ctx.0) {
            return Err(VaStatus::ERROR_INVALID_CONTEXT);
        }
        Ok(VaProcPipelineCaps::default())
    }

    fn begin_picture(
        &mut self,
        dpy: VaDisplay,
        ctx: VaContextId,
        surface: VaSurfaceId,
    ) -> VaStatus {
        if let Err(s) = Self::check_display(dpy) {
            return s;
        }
        if !self.contexts.contains_key(&ctx.0) {
            return VaStatus::ERROR_INVALID_CONTEXT;
        }
        if !self.surfaces.contains_key(&surface.0) {
            return VaStatus::ERROR_INVALID_SURFACE;
        }
        self.active_surface_by_ctx.insert(ctx.0, surface);
        self.rendered_buffers_by_ctx.insert(ctx.0, Vec::new());
        VaStatus::SUCCESS
    }

    fn render_picture(
        &mut self,
        dpy: VaDisplay,
        ctx: VaContextId,
        buffers: &[VaBufferId],
    ) -> VaStatus {
        if let Err(s) = Self::check_display(dpy) {
            return s;
        }
        if !self.contexts.contains_key(&ctx.0) {
            return VaStatus::ERROR_INVALID_CONTEXT;
        }
        if !self.active_surface_by_ctx.contains_key(&ctx.0) {
            return VaStatus::ERROR_OPERATION_FAILED;
        }
        for b in buffers {
            if !self.buffers.contains_key(&b.0) {
                return VaStatus::ERROR_INVALID_BUFFER;
            }
        }
        self.rendered_buffers_by_ctx
            .entry(ctx.0)
            .or_default()
            .extend_from_slice(buffers);
        VaStatus::SUCCESS
    }

    fn end_picture(&mut self, dpy: VaDisplay, ctx: VaContextId) -> VaStatus {
        if let Err(s) = Self::check_display(dpy) {
            return s;
        }
        if !self.contexts.contains_key(&ctx.0) {
            return VaStatus::ERROR_INVALID_CONTEXT;
        }
        if self.active_surface_by_ctx.remove(&ctx.0).is_none() {
            return VaStatus::ERROR_OPERATION_FAILED;
        }
        if let Some(bufs) = self.rendered_buffers_by_ctx.remove(&ctx.0) {
            for b in bufs {
                self.buffers.remove(&b.0);
            }
        }
        VaStatus::SUCCESS
    }

    fn export_surface_handle(
        &mut self,
        dpy: VaDisplay,
        surface: VaSurfaceId,
        mem_type: u32,
        flags: u32,
    ) -> Result<VaExportedSurfaceDescriptor, VaStatus> {
        Self::check_display(dpy)?;
        let &(rt_format, width, height) = self
            .surfaces
            .get(&surface.0)
            .ok_or(VaStatus::ERROR_INVALID_SURFACE)?;
        let fourcc = if rt_format == VA_RT_FORMAT_YUV420_10BPP {
            VA_FOURCC_P010
        } else {
            VA_FOURCC_NV12
        };
        Ok(VaExportedSurfaceDescriptor {
            fourcc,
            width,
            height,
            num_objects: 1,
            num_layers: 2,
            mem_type,
            flags,
        })
    }
}

struct VlcVaapiStatusError;

impl VlcVaapiStatusError {
    const fn invalid_operation() -> VaStatus {
        VaStatus::ERROR_OPERATION_FAILED
    }
}

/// Creates a VA context (`vlc_vaapi_CreateContext`).
pub fn vlc_vaapi_create_context<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    conf: VaConfigId,
    pic_w: i32,
    pic_h: i32,
    flag: i32,
    render_targets: &[VaSurfaceId],
) -> VlcResult<VaContextId> {
    drv.create_context(dpy, conf, pic_w, pic_h, flag, render_targets)
        .map_err(|s| VlcError::Generic(format!("vaCreateContext: {s}")))
}

/// Creates a VA buffer (`vlc_vaapi_CreateBuffer`).
pub fn vlc_vaapi_create_buffer<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    ctx: VaContextId,
    buf_type: VaBufferType,
    size: u32,
    num_elements: u32,
    data: Option<&[u8]>,
) -> VlcResult<VaBufferId> {
    drv.create_buffer(dpy, ctx, buf_type, size, num_elements, data)
        .map_err(|s| VlcError::Generic(format!("vaCreateBuffer: {s}")))
}

/// Creates a VA image from a VA surface (`vlc_vaapi_DeriveImage`).
pub fn vlc_vaapi_derive_image<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    surface: VaSurfaceId,
) -> VlcResult<VaImage> {
    drv.derive_image(dpy, surface)
        .map_err(|s| VlcError::Generic(format!("vaDeriveImage: {s}")))
}

/// Creates a VA image (`vlc_vaapi_CreateImage`).
pub fn vlc_vaapi_create_image<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    format: &VaImageFormat,
    width: i32,
    height: i32,
) -> VlcResult<VaImage> {
    drv.create_image(dpy, format, width, height)
        .map_err(|s| VlcError::Generic(format!("vaCreateImage: {s}")))
}

/// Destroys a VA configuration (`vlc_vaapi_DestroyConfig`).
pub fn vlc_vaapi_destroy_config<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    conf: VaConfigId,
) -> VlcResult<()> {
    va_call_result("vaDestroyConfig", drv.destroy_config(dpy, conf))
}

/// Destroys a VA context (`vlc_vaapi_DestroyContext`).
pub fn vlc_vaapi_destroy_context<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    ctx: VaContextId,
) -> VlcResult<()> {
    va_call_result("vaDestroyContext", drv.destroy_context(dpy, ctx))
}

/// Destroys a VA buffer (`vlc_vaapi_DestroyBuffer`).
pub fn vlc_vaapi_destroy_buffer<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    buf: VaBufferId,
) -> VlcResult<()> {
    va_call_result("vaDestroyBuffer", drv.destroy_buffer(dpy, buf))
}

/// Destroys a VA image (`vlc_vaapi_DestroyImage`).
pub fn vlc_vaapi_destroy_image<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    image: VaImageId,
) -> VlcResult<()> {
    va_call_result("vaDestroyImage", drv.destroy_image(dpy, image))
}

/// Maps the specified buffer (`vlc_vaapi_MapBuffer`).
pub fn vlc_vaapi_map_buffer<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    buf_id: VaBufferId,
) -> VlcResult<Vec<u8>> {
    drv.map_buffer(dpy, buf_id)
        .map_err(|s| VlcError::Generic(format!("vaMapBuffer: {s}")))
}

/// Unmaps the specified buffer so the driver can read from it (`vlc_vaapi_UnmapBuffer`).
pub fn vlc_vaapi_unmap_buffer<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    buf_id: VaBufferId,
    updated: Option<&[u8]>,
) -> VlcResult<()> {
    va_call_result("vaUnmapBuffer", drv.unmap_buffer(dpy, buf_id, updated))
}

/// Acquires an external buffer handle (`vlc_vaapi_AcquireBufferHandle`).
pub fn vlc_vaapi_acquire_buffer_handle<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    buf_id: VaBufferId,
) -> VlcResult<VaBufferInfo> {
    drv.acquire_buffer_handle(dpy, buf_id)
        .map_err(|s| VlcError::Generic(format!("vaAcquireBufferHandle: {s}")))
}

/// Releases a previously acquired buffer handle (`vlc_vaapi_ReleaseBufferHandle`).
pub fn vlc_vaapi_release_buffer_handle<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    buf_id: VaBufferId,
) -> VlcResult<()> {
    va_call_result(
        "vaReleaseBufferHandle",
        drv.release_buffer_handle(dpy, buf_id),
    )
}

/// Checks if the specified video processing filter is available (`vlc_vaapi_IsVideoProcFilterAvailable`).
pub fn vlc_vaapi_is_video_proc_filter_available<D: VaapiDriver>(
    drv: &D,
    dpy: VaDisplay,
    ctx: VaContextId,
    filter: VaProcFilterType,
) -> VlcResult<bool> {
    let filters = drv
        .query_video_proc_filters(dpy, ctx)
        .map_err(|s| VlcError::Generic(format!("vaQueryVideoProcFilters: {s}")))?;
    Ok(filters.contains(&filter))
}

/// Retrieves available capabilities of a video processing filter (`vlc_vaapi_QueryVideoProcFilterCaps`).
pub fn vlc_vaapi_query_video_proc_filter_caps<D: VaapiDriver>(
    drv: &D,
    dpy: VaDisplay,
    ctx: VaContextId,
    filter: VaProcFilterType,
) -> VlcResult<Vec<VaProcFilterCap>> {
    drv.query_video_proc_filter_caps(dpy, ctx, filter)
        .map_err(|s| VlcError::Generic(format!("vaQueryVideoProcFilterCaps: {s}")))
}

/// Retrieves available capabilities of the video processing pipeline (`vlc_vaapi_QueryVideoProcPipelineCaps`).
pub fn vlc_vaapi_query_video_proc_pipeline_caps<D: VaapiDriver>(
    drv: &D,
    dpy: VaDisplay,
    ctx: VaContextId,
    filters: &[VaBufferId],
) -> VlcResult<VaProcPipelineCaps> {
    drv.query_video_proc_pipeline_caps(dpy, ctx, filters)
        .map_err(|s| VlcError::Generic(format!("vaQueryVideoProcPipelineCaps: {s}")))
}

/// Tells the driver the specified surface is the next surface to render (`vlc_vaapi_BeginPicture`).
pub fn vlc_vaapi_begin_picture<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    ctx: VaContextId,
    surface: VaSurfaceId,
) -> VlcResult<()> {
    va_call_result("vaBeginPicture", drv.begin_picture(dpy, ctx, surface))
}

/// Sends rendering operation buffers to the driver (`vlc_vaapi_RenderPicture`).
pub fn vlc_vaapi_render_picture<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    ctx: VaContextId,
    buffers: &[VaBufferId],
) -> VlcResult<()> {
    va_call_result("vaRenderPicture", drv.render_picture(dpy, ctx, buffers))
}

/// Tells the driver to process pending operations on the current surface (`vlc_vaapi_EndPicture`).
pub fn vlc_vaapi_end_picture<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    ctx: VaContextId,
) -> VlcResult<()> {
    va_call_result("vaEndPicture", drv.end_picture(dpy, ctx))
}

/// Validates profile, entrypoint, RT format, and optional forced chroma, then creates a `VaConfigId`
/// (`vlc_vaapi_CreateConfigChecked`).
pub fn vlc_vaapi_create_config_checked<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    profile: VaProfile,
    entrypoint: VaEntrypoint,
    force_vlc_chroma: Option<VlcFourcc>,
) -> VlcResult<VaConfigId> {
    let va_force_fourcc = match force_vlc_chroma {
        Some(chroma) => Some(vlc_chroma_to_vaapi(chroma)?.1),
        None => None,
    };

    if profile != VaProfile::NONE {
        let profiles = drv
            .query_config_profiles(dpy)
            .map_err(|s| VlcError::Generic(format!("vaQueryConfigProfiles: {s}")))?;
        if !profiles.contains(&profile) {
            return Err(VlcError::Unsupported(format!(
                "profile({}) is not supported",
                profile.0
            )));
        }
    }

    let entrypoints = drv
        .query_config_entrypoints(dpy, profile)
        .map_err(|s| VlcError::Generic(format!("vaQueryConfigEntrypoints: {s}")))?;
    if !entrypoints.contains(&entrypoint) {
        return Err(VlcError::Unsupported(format!(
            "entrypoint({}) is not available",
            entrypoint.0
        )));
    }

    let attribs = drv
        .get_config_attributes(dpy, profile, entrypoint, &[VaConfigAttrib::RT_FORMAT_TYPE])
        .map_err(|s| VlcError::Generic(format!("vaGetConfigAttributes: {s}")))?;

    let rt_attrib = attribs
        .first()
        .copied()
        .ok_or_else(|| VlcError::Generic("missing VAConfigAttribRTFormat".into()))?;

    if (rt_attrib.value & (VA_RT_FORMAT_YUV420 | VA_RT_FORMAT_YUV420_10BPP)) == 0 {
        return Err(VlcError::Unsupported(
            "config doesn't support VA_RT_FORMAT_YUV420*".into(),
        ));
    }

    let config_id = drv
        .create_config(dpy, profile, entrypoint, &[rt_attrib])
        .map_err(|s| VlcError::Generic(format!("vaCreateConfig: {s}")))?;

    if let Some(forced_fourcc) = va_force_fourcc {
        let s_attribs = drv.query_surface_attributes(dpy, config_id);
        let supported = match s_attribs {
            Ok(list) => list.iter().any(|a| {
                a.attrib_type == VaSurfaceAttribType::PixelFormat
                    && (a.flags & VA_SURFACE_ATTRIB_SETTABLE) != 0
                    && a.value == forced_fourcc as i32
            }),
            Err(_) => false,
        };
        if !supported {
            let _ = drv.destroy_config(dpy, config_id);
            return Err(VlcError::Unsupported(format!(
                "config doesn't support forced fourcc 0x{forced_fourcc:08x}"
            )));
        }
    }

    Ok(config_id)
}

/// Creates a picture pool backed by `VaSurfaceId` render targets (`vlc_vaapi_PoolNew`).
pub fn vlc_vaapi_pool_new<D: VaapiDriver>(
    drv: &mut D,
    vctx_id: Option<u64>,
    dpy: VaDisplay,
    count: usize,
    fmt: &VaapiVideoFormat,
) -> VlcResult<VaapiPicturePool> {
    if count == 0 {
        return Err(VlcError::InvalidArg("pool count must be > 0".into()));
    }
    let (va_rt_format, va_fourcc) = vlc_chroma_to_vaapi(fmt.chroma)?;
    let fourcc_attrib = [VaSurfaceAttrib {
        attrib_type: VaSurfaceAttribType::PixelFormat,
        flags: VA_SURFACE_ATTRIB_SETTABLE,
        value: va_fourcc as i32,
    }];

    let render_targets = drv
        .create_surfaces(dpy, va_rt_format, fmt.width, fmt.height, count, &fourcc_attrib)
        .map_err(|s| VlcError::Generic(format!("vaCreateSurfaces: {s}")))?;

    let instance = Arc::new(VaapiPoolInstance {
        va_dpy: dpy,
        render_targets: render_targets.clone(),
    });

    let mut pictures = Vec::with_capacity(count);
    for &surface in &render_targets {
        let mut pic = VaapiPicture::new(fmt.clone());
        pic.pool_sys_context = Some(VaapiPicContext::new(vctx_id, surface, dpy));
        pic.pool_instance = Some(Arc::clone(&instance));
        pictures.push(pic);
    }

    Ok(VaapiPicturePool { instance, pictures })
}

/// Attaches the pool's `VaSurfaceId` context to `pic` (`vlc_vaapi_PicSetContext`).
pub fn vlc_vaapi_pic_set_context(pic: &mut VaapiPicture, vaapi_ctx: VaapiPicContext) -> VlcResult<()> {
    if !vlc_vaapi_is_chroma_opaque(pic.format.chroma) {
        return Err(VlcError::InvalidArg(format!(
            "picture chroma {} is not opaque VAAPI",
            pic.format.chroma
        )));
    }
    if pic.context.is_some() {
        return Err(VlcError::InvalidArg(
            "picture already has an attached VAAPI context".into(),
        ));
    }
    pic.context = Some(vaapi_ctx);
    Ok(())
}

/// Attaches the pool-allocated surface context stored in `pic` (`vlc_vaapi_PicAttachContext`).
pub fn vlc_vaapi_pic_attach_context(pic: &mut VaapiPicture) -> VlcResult<()> {
    if !vlc_vaapi_is_chroma_opaque(pic.format.chroma) {
        return Err(VlcError::InvalidArg(format!(
            "picture chroma {} is not opaque VAAPI",
            pic.format.chroma
        )));
    }
    let ctx = pic
        .pool_sys_context
        .clone()
        .ok_or_else(|| VlcError::InvalidArg("picture has no VAAPI pool sys context".into()))?;
    vlc_vaapi_pic_set_context(pic, ctx)
}

/// Returns the `VaSurfaceId` attached to `pic` (`vlc_vaapi_PicGetSurface`).
pub fn vlc_vaapi_pic_get_surface(pic: &VaapiPicture) -> VlcResult<VaSurfaceId> {
    if !vlc_vaapi_is_chroma_opaque(pic.format.chroma) {
        return Err(VlcError::InvalidArg(format!(
            "picture chroma {} is not opaque VAAPI",
            pic.format.chroma
        )));
    }
    pic.context
        .as_ref()
        .map(|ctx| ctx.surface)
        .ok_or_else(|| VlcError::NotFound("picture has no attached VAAPI context".into()))
}

/// Returns the `VaDisplay` attached to `pic` (`vlc_vaapi_PicGetDisplay`).
pub fn vlc_vaapi_pic_get_display(pic: &VaapiPicture) -> VlcResult<VaDisplay> {
    if !vlc_vaapi_is_chroma_opaque(pic.format.chroma) {
        return Err(VlcError::InvalidArg(format!(
            "picture chroma {} is not opaque VAAPI",
            pic.format.chroma
        )));
    }
    pic.context
        .as_ref()
        .map(|ctx| ctx.va_dpy)
        .ok_or_else(|| VlcError::NotFound("picture has no attached VAAPI context".into()))
}

/// Exports a VAAPI surface handle (`vlc_vaapi_ExportSurfaceHandle`).
pub fn vlc_vaapi_export_surface_handle<D: VaapiDriver>(
    drv: &mut D,
    dpy: VaDisplay,
    surface: VaSurfaceId,
    mem_type: u32,
    flags: u32,
) -> VlcResult<VaExportedSurfaceDescriptor> {
    drv.export_surface_handle(dpy, surface, mem_type, flags)
        .map_err(|s| VlcError::Generic(format!("vaExportSurfaceHandle: {s}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vaapi_chroma_opaque_and_mapping() {
        assert!(vlc_vaapi_is_chroma_opaque(VLC_CODEC_VAAPI_420));
        assert!(vlc_vaapi_is_chroma_opaque(VLC_CODEC_VAAPI_420_10BPP));
        assert!(vlc_vaapi_is_chroma_opaque(VLC_CODEC_VAAPI_444_12BPP));
        assert!(!vlc_vaapi_is_chroma_opaque(VlcFourcc::from_bytes(*b"NV12")));

        assert_eq!(
            vlc_chroma_to_vaapi(VLC_CODEC_VAAPI_420).unwrap(),
            (VA_RT_FORMAT_YUV420, VA_FOURCC_NV12)
        );
        assert_eq!(
            vlc_chroma_to_vaapi(VLC_CODEC_VAAPI_420_10BPP).unwrap(),
            (VA_RT_FORMAT_YUV420_10BPP, VA_FOURCC_P010)
        );
        assert!(vlc_chroma_to_vaapi(VlcFourcc::from_bytes(*b"I420")).is_err());
    }

    #[test]
    fn test_config_checked_and_render_lifecycle() {
        let mut drv = InMemoryVaapiDriver::new();
        let dpy = VaDisplay(1);

        let conf = vlc_vaapi_create_config_checked(
            &mut drv,
            dpy,
            VaProfile(0),
            VaEntrypoint::VLD,
            Some(VLC_CODEC_VAAPI_420),
        )
        .expect("config should succeed");
        assert!(conf.is_valid());

        let fmt = VaapiVideoFormat {
            chroma: VLC_CODEC_VAAPI_420,
            width: 1920,
            height: 1080,
        };
        let mut pool = vlc_vaapi_pool_new(&mut drv, Some(42), dpy, 2, &fmt).unwrap();
        assert_eq!(pool.len(), 2);

        let pic = &mut pool.pictures[0];
        vlc_vaapi_pic_attach_context(pic).unwrap();
        let surf = vlc_vaapi_pic_get_surface(pic).unwrap();
        assert_eq!(vlc_vaapi_pic_get_display(pic).unwrap(), dpy);

        let ctx =
            vlc_vaapi_create_context(&mut drv, dpy, conf, 1920, 1080, 0, pool.render_targets())
                .unwrap();
        let buf = vlc_vaapi_create_buffer(
            &mut drv,
            dpy,
            ctx,
            VaBufferType::SliceData,
            4,
            1,
            Some(&[1, 2, 3, 4]),
        )
        .unwrap();

        vlc_vaapi_begin_picture(&mut drv, dpy, ctx, surf).unwrap();
        vlc_vaapi_render_picture(&mut drv, dpy, ctx, &[buf]).unwrap();
        vlc_vaapi_end_picture(&mut drv, dpy, ctx).unwrap();

        // Buffer is consumed/destroyed by EndPicture per vlc_vaapi.h contract.
        assert!(vlc_vaapi_destroy_buffer(&mut drv, dpy, buf).is_err());

        vlc_vaapi_destroy_context(&mut drv, dpy, ctx).unwrap();
        vlc_vaapi_destroy_config(&mut drv, dpy, conf).unwrap();
    }

    #[test]
    fn test_buffer_map_handle_and_image_export() {
        let mut drv = InMemoryVaapiDriver::new();
        let dpy = VaDisplay(7);

        let conf = vlc_vaapi_create_config_checked(
            &mut drv,
            dpy,
            VaProfile(0),
            VaEntrypoint::VIDEO_PROC,
            None,
        )
        .unwrap();
        let fmt = VaapiVideoFormat {
            chroma: VLC_CODEC_VAAPI_420_10BPP,
            width: 640,
            height: 360,
        };
        let pool = vlc_vaapi_pool_new(&mut drv, None, dpy, 1, &fmt).unwrap();
        let surf = pool.render_targets()[0];
        let ctx =
            vlc_vaapi_create_context(&mut drv, dpy, conf, 640, 360, 0, pool.render_targets())
                .unwrap();

        assert!(vlc_vaapi_is_video_proc_filter_available(
            &drv,
            dpy,
            ctx,
            VaProcFilterType::Deinterlacing
        )
        .unwrap());
        assert!(!vlc_vaapi_is_video_proc_filter_available(
            &drv,
            dpy,
            ctx,
            VaProcFilterType::Sharpening
        )
        .unwrap());

        let buf = vlc_vaapi_create_buffer(
            &mut drv,
            dpy,
            ctx,
            VaBufferType::PictureParameter,
            4,
            1,
            Some(&[10, 20, 30, 40]),
        )
        .unwrap();
        let mapped = vlc_vaapi_map_buffer(&mut drv, dpy, buf).unwrap();
        assert_eq!(mapped, vec![10, 20, 30, 40]);
        vlc_vaapi_unmap_buffer(&mut drv, dpy, buf, Some(&[99, 20, 30, 40])).unwrap();
        let info = vlc_vaapi_acquire_buffer_handle(&mut drv, dpy, buf).unwrap();
        assert_eq!(info.mem_size, 4);
        vlc_vaapi_release_buffer_handle(&mut drv, dpy, buf).unwrap();

        let derived = vlc_vaapi_derive_image(&mut drv, dpy, surf).unwrap();
        assert_eq!(derived.format.fourcc, VA_FOURCC_P010);
        vlc_vaapi_destroy_image(&mut drv, dpy, derived.image_id).unwrap();

        let exported = vlc_vaapi_export_surface_handle(&mut drv, dpy, surf, 1, 2).unwrap();
        assert_eq!(exported.fourcc, VA_FOURCC_P010);
        assert_eq!((exported.width, exported.height), (640, 360));
    }

    #[test]
    fn test_va_call_result_and_invalid_display() {
        assert!(va_call_result("vaEndPicture", VaStatus::SUCCESS).is_ok());
        let err = va_call_result("vaEndPicture", VaStatus::ERROR_INVALID_DISPLAY).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("vaEndPicture"));
        assert!(msg.contains("invalid VADisplay"));

        let mut drv = InMemoryVaapiDriver::new();
        assert!(vlc_vaapi_create_config_checked(
            &mut drv,
            VaDisplay::INVALID,
            VaProfile(0),
            VaEntrypoint::VLD,
            None,
        )
        .is_err());
    }
}
