//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/interop_dxva2.c`.
//!
//! Upstream provenance:
//! - Source: `modules/video_output/opengl/interop_dxva2.c` (DXVA2 / D3D9Ex <-> OpenGL
//!   `WGL_NV_DX_interop` surface converter with optional DXVA-HD color range processor).
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   matching upstream VLC authors (Martell Malone, Damien Fouilleul, Sasha Koruga,
//!   Felix Abecassis).

use std::fmt;

use crate::prelude::*;

/// Upstream VLC module metadata for `interop_dxva2`.
pub const MODULE_SHORTNAME: &str = "dxva2";
pub const MODULE_DESCRIPTION: &str = "DXVA2 surface converter";
pub const MODULE_CAPABILITY: &str = "glinterop";
pub const MODULE_SCORE: i32 = 1;
pub const OPT_DIRECT3D9_DXVAHD: &str = "direct3d9-dxvahd";
pub const OPT_DIRECT3D9_DXVAHD_DEFAULT: bool = true;

/// VLC FourCC chroma codes used by D3D9/DXVA2 OpenGL interop.
pub const VLC_CODEC_D3D9_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DXA9");
pub const VLC_CODEC_D3D9_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DXA0");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");

/// OpenGL constants used by texture configuration and registration.
pub const GL_TEXTURE_2D: u32 = 0x0DE1;
pub const GL_RGBA: u32 = 0x1908;
pub const GL_BGRA: u32 = 0x80E1;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;

/// `WGL_NV_DX_interop` extension token and access flags.
pub const WGL_NV_DX_INTEROP_EXT: &str = "WGL_NV_DX_interop";
pub const WGL_ACCESS_WRITE_DISCARD_NV: u32 = 0x0002;

/// Direct3D9 / DXVA-HD / PCI vendor constants.
pub const D3DDEVTYPE_HAL: u32 = 1;
pub const D3DMULTISAMPLE_NONE: u32 = 0;
pub const D3DPRESENT_INTERVAL_IMMEDIATE: u32 = 0x8000_0000;
pub const D3DTEXF_NONE: u32 = 0;
pub const GPU_MANUFACTURER_NVIDIA: u32 = 0x10DE;

/// Opaque native handle representation (`HANDLE`, `HGLRC`, `HDC`, surface/object IDs).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct NativeHandle(pub u64);

/// Direct3D9 surface format (`D3DFORMAT`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct D3dFormat(pub u32);

impl D3dFormat {
    pub const UNKNOWN: Self = Self(0);
    pub const A8R8G8B8: Self = Self(21);
    pub const X8R8G8B8: Self = Self(22);

    pub const fn from_fourcc(bytes: [u8; 4]) -> Self {
        Self(u32::from_le_bytes(bytes))
    }

    pub const fn to_bytes(self) -> [u8; 4] {
        self.0.to_le_bytes()
    }
}

impl fmt::Debug for D3dFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let b = self.to_bytes();
        let printable = b.iter().all(|c| c.is_ascii_graphic() || *c == b' ');
        if printable {
            let s: String = b.iter().map(|&c| c as char).collect();
            write!(f, "D3dFormat({s:?} / {})", self.0)
        } else {
            write!(f, "D3dFormat({})", self.0)
        }
    }
}

impl fmt::Display for D3dFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let b = self.to_bytes();
        if b.iter().all(|c| c.is_ascii_graphic() || *c == b' ') {
            for c in b {
                write!(f, "{}", c as char)?;
            }
            Ok(())
        } else {
            write!(f, "{}", self.0)
        }
    }
}

/// Win32 `RECT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video orientation / transform (`video_transform_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransform {
    #[default]
    Identity,
    VFlip,
    HFlip,
    Rot90,
    Rot180,
    Rot270,
}

/// Subset of `video_format_t` needed by the DXVA2 OpenGL interop converter.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub color_range: ColorRange,
    pub space: ColorSpace,
    pub vflip: bool,
}

impl VideoFormat {
    /// Mirrors `video_format_TransformBy(&fmt, TRANSFORM_VFLIP)`.
    pub fn transform_by(&mut self, transform: VideoTransform) {
        if transform == VideoTransform::VFlip {
            self.vflip = !self.vflip;
        }
    }
}

/// Direct3D9 surface descriptor (`D3DSURFACE_DESC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3dSurfaceDesc {
    pub format: D3dFormat,
    pub width: u32,
    pub height: u32,
}

/// `DXVAHD_RATIONAL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DxvahdRational {
    pub numerator: u32,
    pub denominator: u32,
}

/// `DXVAHD_FRAME_FORMAT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxvahdFrameFormat {
    #[default]
    Progressive = 0,
    InterlacedTopFieldFirst = 1,
    InterlacedBottomFieldFirst = 2,
}

/// `DXVAHD_DEVICE_USAGE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxvahdDeviceUsage {
    #[default]
    PlaybackNormal = 0,
    OptimalSpeed = 1,
    OptimalQuality = 2,
}

/// `DXVAHD_CONTENT_DESC`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DxvahdContentDesc {
    pub input_frame_format: DxvahdFrameFormat,
    pub input_frame_rate: DxvahdRational,
    pub input_width: u32,
    pub input_height: u32,
    pub output_frame_rate: DxvahdRational,
    pub output_width: u32,
    pub output_height: u32,
}

/// `DXVAHD_VPDEVCAPS`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DxvahdVpDevCaps {
    pub input_format_count: u32,
    pub output_format_count: u32,
    pub video_processor_count: u32,
}

/// `DXVAHD_VPCAPS`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DxvahdVpCaps {
    pub vp_guid: [u8; 16],
}

/// `DXVAHD_STREAM_STATE_INPUT_COLOR_SPACE_DATA`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DxvahdStreamStateInputColorSpaceData {
    pub data_type: u32,
    pub rgb_range: u32,
    pub ycbcr_xvycc: u32,
    pub ycbcr_matrix: u32,
}

/// `DXVAHD_BLT_STATE_OUTPUT_COLOR_SPACE_DATA`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DxvahdBltStateOutputColorSpaceData {
    pub usage: u32,
    pub rgb_range: u32,
    pub ycbcr_xvycc: u32,
    pub ycbcr_matrix: u32,
}

/// `DXVAHD_STREAM_STATE_SOURCE_RECT_DATA`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DxvahdStreamStateSourceRectData {
    pub enable: bool,
    pub source_rect: Rect,
}

/// `DXVAHD_BLT_STATE_TARGET_RECT_DATA`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DxvahdBltStateTargetRectData {
    pub enable: bool,
    pub target_rect: Rect,
}

/// `DXVAHD_STREAM_STATE` payload variants used by `SetupProcessorInput`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DxvahdStreamState {
    D3dFormat(D3dFormat),
    FrameFormat(DxvahdFrameFormat),
    InputColorSpace(DxvahdStreamStateInputColorSpaceData),
    SourceRect(DxvahdStreamStateSourceRectData),
}

/// `DXVAHD_BLT_STATE` payload variants used by `SetupProcessorInput` & `InitRangeProcessor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DxvahdBltState {
    TargetRect(DxvahdBltStateTargetRectData),
    OutputColorSpace(DxvahdBltStateOutputColorSpaceData),
}

/// `DXVAHD_STREAM_DATA`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DxvahdStreamData {
    pub enable: bool,
    pub input_surface: NativeHandle,
}

/// OpenGL texture plane configuration (`struct vlc_gl_tex_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GlTexCfg {
    pub w: [u32; 2],
    pub h: [u32; 2],
    pub internal: u32,
    pub format: u32,
    pub tex_type: u32,
}

/// Decoder device / video context information (`d3d9_video_context_t` + `d3d9_decoder_device_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d9ContextInfo {
    pub surface_format: D3dFormat,
    pub use_ex: bool,
    pub adapter_id: u32,
    pub vendor_id: u32,
    pub devex: NativeHandle,
}

/// Picture system handle (`picture_sys_d3d9_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d9PictureSys {
    pub surface: NativeHandle,
}

/// Input picture passed to `GLConvUpdate`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture<'a> {
    pub format: &'a VideoFormat,
    pub sys: Option<D3d9PictureSys>,
}

/// Availability flags for the WGL extensions/functions (`struct wgl_vt`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WglVtCapabilities {
    pub has_get_extensions_string_ext: bool,
    pub has_get_extensions_string_arb: bool,
    pub has_dx_set_resource_share_handle_nv: bool,
    pub has_dx_open_device_nv: bool,
    pub has_dx_close_device_nv: bool,
    pub has_dx_register_object_nv: bool,
    pub has_dx_unregister_object_nv: bool,
    pub has_dx_lock_objects_nv: bool,
    pub has_dx_unlock_objects_nv: bool,
}

impl WglVtCapabilities {
    pub const fn all() -> Self {
        Self {
            has_get_extensions_string_ext: true,
            has_get_extensions_string_arb: true,
            has_dx_set_resource_share_handle_nv: true,
            has_dx_open_device_nv: true,
            has_dx_close_device_nv: true,
            has_dx_register_object_nv: true,
            has_dx_unregister_object_nv: true,
            has_dx_lock_objects_nv: true,
            has_dx_unlock_objects_nv: true,
        }
    }
}

/// Safe abstraction over WGL, Direct3D9Ex, and DXVA-HD platform calls.
pub trait Dxva2Platform {
    fn wgl_capabilities(&self) -> WglVtCapabilities;
    fn wgl_get_current_context(&self) -> Option<NativeHandle>;
    fn wgl_get_current_dc(&self) -> Option<NativeHandle>;
    fn wgl_get_extensions_string_ext(&self) -> Option<String>;
    fn wgl_get_extensions_string_arb(&self, hdc: NativeHandle) -> Option<String>;

    fn dx_set_resource_share_handle_nv(
        &mut self,
        dx_resource: NativeHandle,
        share_handle: NativeHandle,
    ) -> bool;
    fn dx_open_device_nv(&mut self, dx_device: NativeHandle) -> Option<NativeHandle>;
    fn dx_close_device_nv(&mut self, device_handle: NativeHandle) -> bool;
    fn dx_register_object_nv(
        &mut self,
        device_handle: NativeHandle,
        dx_object: NativeHandle,
        gl_name: u32,
        gl_type: u32,
        access: u32,
    ) -> Option<NativeHandle>;
    fn dx_unregister_object_nv(
        &mut self,
        device_handle: NativeHandle,
        object_handle: NativeHandle,
    ) -> bool;
    fn dx_lock_objects_nv(
        &mut self,
        device_handle: NativeHandle,
        object_handles: &[NativeHandle],
    ) -> bool;
    fn dx_unlock_objects_nv(
        &mut self,
        device_handle: NativeHandle,
        object_handles: &[NativeHandle],
    ) -> bool;

    fn d3d9_check_device_format_conversion(
        &self,
        adapter_id: u32,
        device_type: u32,
        source_format: D3dFormat,
        target_format: D3dFormat,
    ) -> VlcResult<()>;

    /// Returns `(render_target_surface, optional_shared_handle)`.
    fn d3d9_create_render_target(
        &mut self,
        devex: NativeHandle,
        width: u32,
        height: u32,
        format: D3dFormat,
        multisample: u32,
        multisample_quality: u32,
        lockable: bool,
    ) -> VlcResult<(NativeHandle, Option<NativeHandle>)>;

    fn d3d9_release_surface(&mut self, surface: NativeHandle);
    fn d3d9_get_surface_desc(&self, surface: NativeHandle) -> VlcResult<D3dSurfaceDesc>;

    fn d3d9_stretch_rect(
        &mut self,
        devex: NativeHandle,
        src_surface: NativeHandle,
        src_rect: Option<Rect>,
        dst_surface: NativeHandle,
        dst_rect: Option<Rect>,
        filter: u32,
    ) -> VlcResult<()>;

    fn d3d9_present_ex(
        &mut self,
        devex: NativeHandle,
        flags: u32,
    ) -> VlcResult<()>;

    fn dxvahd_create_device(
        &mut self,
        devex: NativeHandle,
        desc: &DxvahdContentDesc,
        usage: DxvahdDeviceUsage,
    ) -> VlcResult<NativeHandle>;
    fn dxvahd_release_device(&mut self, hd_device: NativeHandle);
    fn dxvahd_get_device_caps(&self, hd_device: NativeHandle) -> VlcResult<DxvahdVpDevCaps>;
    fn dxvahd_get_input_formats(
        &self,
        hd_device: NativeHandle,
        count: u32,
    ) -> VlcResult<Vec<D3dFormat>>;
    fn dxvahd_get_output_formats(
        &self,
        hd_device: NativeHandle,
        count: u32,
    ) -> VlcResult<Vec<D3dFormat>>;
    fn dxvahd_get_vp_caps(
        &self,
        hd_device: NativeHandle,
        count: u32,
    ) -> VlcResult<Vec<DxvahdVpCaps>>;
    fn dxvahd_create_video_processor(
        &mut self,
        hd_device: NativeHandle,
        vp_guid: &[u8; 16],
    ) -> VlcResult<NativeHandle>;
    fn dxvahd_release_video_processor(&mut self, proc_handle: NativeHandle);
    fn dxvahd_set_stream_state(
        &mut self,
        proc_handle: NativeHandle,
        stream_number: u32,
        state: DxvahdStreamState,
    ) -> VlcResult<()>;
    fn dxvahd_set_blt_state(
        &mut self,
        proc_handle: NativeHandle,
        state: DxvahdBltState,
    ) -> VlcResult<()>;
    fn dxvahd_video_process_blt_hd(
        &mut self,
        proc_handle: NativeHandle,
        output_surface: NativeHandle,
        output_frame: u32,
        streams: &[DxvahdStreamData],
    ) -> VlcResult<()>;
}

/// Private state for the DXVA2 OpenGL interop converter (`struct glpriv`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GlPriv {
    pub gl_handle_d3d: Option<NativeHandle>,
    pub gl_render: Option<NativeHandle>,
    pub dx_render: Option<NativeHandle>,
    pub output_format: D3dFormat,
    pub processor_proc: Option<NativeHandle>,
}

impl Default for GlPriv {
    fn default() -> Self {
        Self {
            gl_handle_d3d: None,
            gl_render: None,
            dx_render: None,
            output_format: D3dFormat::A8R8G8B8,
            processor_proc: None,
        }
    }
}

/// OpenGL interop instance (`struct vlc_gl_interop` state and output configuration).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Dxva2GlInterop {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub d3d9: D3d9ContextInfo,
    pub tex_target: u32,
    pub tex_count: usize,
    pub texs: [GlTexCfg; 4],
    pub priv_state: GlPriv,
    pub logs: Vec<String>,
}

impl Dxva2GlInterop {
    pub fn new(fmt_in: VideoFormat, d3d9: D3d9ContextInfo) -> Self {
        let fmt_out = fmt_in.clone();
        Self {
            fmt_in,
            fmt_out,
            d3d9,
            tex_target: 0,
            tex_count: 0,
            texs: [GlTexCfg::default(); 4],
            priv_state: GlPriv::default(),
            logs: Vec::new(),
        }
    }
}

/// Checks whether a whitespace-delimited extension string contains `token`
/// (`vlc_gl_StrHasToken`).
pub fn vlc_gl_str_has_token(extensions: &str, token: &str) -> bool {
    !token.is_empty() && extensions.split_whitespace().any(|t| t == token)
}

/// Extracts a `DXVAHD_RATIONAL` frame rate from `VideoFormat` (`GetFrameRate`).
pub fn get_frame_rate(fmt: &VideoFormat) -> DxvahdRational {
    if fmt.frame_rate != 0 && fmt.frame_rate_base != 0 {
        DxvahdRational {
            numerator: fmt.frame_rate,
            denominator: fmt.frame_rate_base,
        }
    } else {
        DxvahdRational {
            numerator: 0,
            denominator: 0,
        }
    }
}

/// Configures DXVA-HD input stream and target rectangle (`SetupProcessorInput`).
pub fn setup_processor_input(
    platform: &mut dyn Dxva2Platform,
    proc_handle: NativeHandle,
    fmt_in: &VideoFormat,
    src_format: D3dFormat,
) -> VlcResult<()> {
    platform.dxvahd_set_stream_state(proc_handle, 0, DxvahdStreamState::D3dFormat(src_format))?;
    platform.dxvahd_set_stream_state(
        proc_handle,
        0,
        DxvahdStreamState::FrameFormat(DxvahdFrameFormat::Progressive),
    )?;

    let is_full = fmt_in.color_range == ColorRange::Full;
    let is_bt601 = fmt_in.space == ColorSpace::Bt601;
    let colorspace = DxvahdStreamStateInputColorSpaceData {
        data_type: 0, // video, not graphics
        rgb_range: if is_full { 0 } else { 1 },
        ycbcr_xvycc: if is_full { 1 } else { 0 },
        ycbcr_matrix: if is_bt601 { 0 } else { 1 },
    };
    platform.dxvahd_set_stream_state(
        proc_handle,
        0,
        DxvahdStreamState::InputColorSpace(colorspace),
    )?;

    let x = fmt_in.x_offset as i32;
    let y = fmt_in.y_offset as i32;
    let w = fmt_in.visible_width as i32;
    let h = fmt_in.visible_height as i32;

    let src_rect = DxvahdStreamStateSourceRectData {
        enable: true,
        source_rect: Rect {
            left: x,
            top: y,
            right: x.saturating_add(w),
            bottom: y.saturating_add(h),
        },
    };
    platform.dxvahd_set_stream_state(proc_handle, 0, DxvahdStreamState::SourceRect(src_rect))?;

    let dst_rect = DxvahdBltStateTargetRectData {
        enable: true,
        target_rect: Rect {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        },
    };
    platform.dxvahd_set_blt_state(proc_handle, DxvahdBltState::TargetRect(dst_rect))?;

    Ok(())
}

/// Initializes the DXVA-HD color-range conversion processor (`InitRangeProcessor`).
pub fn init_range_processor(
    interop: &mut Dxva2GlInterop,
    platform: &mut dyn Dxva2Platform,
    src_format: D3dFormat,
) -> VlcResult<()> {
    let frame_rate = get_frame_rate(&interop.fmt_in);
    let desc = DxvahdContentDesc {
        input_frame_format: DxvahdFrameFormat::Progressive,
        input_frame_rate: frame_rate,
        input_width: interop.fmt_in.visible_width,
        input_height: interop.fmt_in.visible_height,
        output_frame_rate: frame_rate,
        output_width: interop.fmt_in.visible_width,
        output_height: interop.fmt_in.visible_height,
    };

    let hd_device = platform.dxvahd_create_device(
        interop.d3d9.devex,
        &desc,
        DxvahdDeviceUsage::PlaybackNormal,
    )?;

    let result = (|| -> VlcResult<NativeHandle> {
        let devcaps = platform.dxvahd_get_device_caps(hd_device)?;
        if devcaps.video_processor_count == 0 {
            interop
                .logs
                .push("No good video processor found for range conversion".to_string());
            return Err(VlcError::Unsupported(
                "no DXVA-HD video processor available".to_string(),
            ));
        }

        let input_formats = platform.dxvahd_get_input_formats(hd_device, devcaps.input_format_count)?;
        if !input_formats.contains(&src_format) {
            interop.logs.push(format!(
                "Input format {src_format} not supported for range conversion"
            ));
            return Err(VlcError::Unsupported(format!(
                "input format {src_format} not supported"
            )));
        }

        let output_formats =
            platform.dxvahd_get_output_formats(hd_device, devcaps.output_format_count)?;
        if !output_formats.contains(&interop.priv_state.output_format) {
            interop.logs.push(format!(
                "Output format {} not supported for range conversion",
                interop.priv_state.output_format
            ));
            return Err(VlcError::Unsupported(format!(
                "output format {} not supported",
                interop.priv_state.output_format
            )));
        }

        let caps_list = platform.dxvahd_get_vp_caps(hd_device, devcaps.video_processor_count)?;
        let first_caps = caps_list.first().ok_or_else(|| {
            VlcError::Unsupported("empty DXVA-HD video processor caps list".to_string())
        })?;

        platform.dxvahd_create_video_processor(hd_device, &first_caps.vp_guid)
    })();

    platform.dxvahd_release_device(hd_device);

    let proc_handle = result?;
    interop.priv_state.processor_proc = Some(proc_handle);

    setup_processor_input(platform, proc_handle, &interop.fmt_in, src_format)?;

    let out_colorspace = DxvahdBltStateOutputColorSpaceData {
        usage: 0,       // playback
        rgb_range: 0,   // full range
        ycbcr_xvycc: 1, // full range
        ycbcr_matrix: 1,
    };
    platform.dxvahd_set_blt_state(
        proc_handle,
        DxvahdBltState::OutputColorSpace(out_colorspace),
    )?;

    Ok(())
}

/// Opens and initializes the DXVA2 <-> OpenGL interop instance (`GLConvOpen`).
pub fn gl_conv_open(
    fmt_in: VideoFormat,
    d3d9: D3d9ContextInfo,
    force_dxva_hd_opt: bool,
    platform: &mut dyn Dxva2Platform,
) -> VlcResult<Dxva2GlInterop> {
    if fmt_in.chroma != VLC_CODEC_D3D9_OPAQUE && fmt_in.chroma != VLC_CODEC_D3D9_OPAQUE_10B {
        return Err(VlcError::Unsupported(format!(
            "unsupported input chroma {}",
            fmt_in.chroma
        )));
    }

    if !d3d9.use_ex {
        return Err(VlcError::Unsupported(
            "DX/GL interop only working on d3d9x".to_string(),
        ));
    }

    if platform.wgl_get_current_context().is_none() {
        return Err(VlcError::Generic("no current WGL context".to_string()));
    }

    let caps = platform.wgl_capabilities();
    if !caps.has_get_extensions_string_ext || !caps.has_get_extensions_string_arb {
        return Err(VlcError::Generic(
            "wglGetExtensionsStringEXT/ARB could not be loaded".to_string(),
        ));
    }

    let wgl_ext = if let Some(ext) = platform.wgl_get_extensions_string_ext() {
        ext
    } else {
        let hdc = platform
            .wgl_get_current_dc()
            .ok_or_else(|| VlcError::Generic("no current WGL DC".to_string()))?;
        platform
            .wgl_get_extensions_string_arb(hdc)
            .ok_or_else(|| VlcError::Generic("wglGetExtensionsStringARB failed".to_string()))?
    };

    if !vlc_gl_str_has_token(&wgl_ext, WGL_NV_DX_INTEROP_EXT) {
        return Err(VlcError::Unsupported(
            "WGL_NV_DX_interop extension unavailable".to_string(),
        ));
    }

    if !caps.has_dx_set_resource_share_handle_nv
        || !caps.has_dx_open_device_nv
        || !caps.has_dx_close_device_nv
        || !caps.has_dx_register_object_nv
        || !caps.has_dx_unregister_object_nv
        || !caps.has_dx_lock_objects_nv
        || !caps.has_dx_unlock_objects_nv
    {
        return Err(VlcError::Generic(
            "required WGL_NV_DX_interop entrypoints could not be loaded".to_string(),
        ));
    }

    let mut interop = Dxva2GlInterop::new(fmt_in, d3d9);
    interop.priv_state.output_format = D3dFormat::A8R8G8B8;

    let mut use_dxva_hd = force_dxva_hd_opt;
    let is_nvidia_limited = interop.fmt_in.color_range != ColorRange::Full
        && interop.d3d9.vendor_id == GPU_MANUFACTURER_NVIDIA;

    if use_dxva_hd || is_nvidia_limited {
        let surface_format = interop.d3d9.surface_format;
        interop.logs.push(format!(
            "init DXVA-HD processor from {} to RGB",
            surface_format
        ));
        use_dxva_hd = true;
        if init_range_processor(&mut interop, platform, surface_format).is_err() {
            if let Some(proc_handle) = interop.priv_state.processor_proc.take() {
                platform.dxvahd_release_video_processor(proc_handle);
            }
            use_dxva_hd = false;
        }
    }

    if !use_dxva_hd {
        if let Err(err) = platform.d3d9_check_device_format_conversion(
            interop.d3d9.adapter_id,
            D3DDEVTYPE_HAL,
            interop.d3d9.surface_format,
            interop.priv_state.output_format,
        ) {
            interop.logs.push(format!(
                "Unsupported conversion from {} to RGB",
                interop.d3d9.surface_format
            ));
            gl_conv_close(&mut interop, platform);
            return Err(err);
        }
        interop.logs.push(format!(
            "using StretchRect from {} to RGB",
            interop.d3d9.surface_format
        ));
    }

    let (dx_render, shared_handle) = match platform.d3d9_create_render_target(
        interop.d3d9.devex,
        interop.fmt_in.visible_width,
        interop.fmt_in.visible_height,
        interop.priv_state.output_format,
        D3DMULTISAMPLE_NONE,
        0,
        false,
    ) {
        Ok(res) => res,
        Err(err) => {
            interop
                .logs
                .push("IDirect3DDevice9Ex_CreateRenderTarget failed".to_string());
            gl_conv_close(&mut interop, platform);
            return Err(err);
        }
    };
    interop.priv_state.dx_render = Some(dx_render);

    if let Some(shared) = shared_handle {
        platform.dx_set_resource_share_handle_nv(dx_render, shared);
    }

    let gl_handle_d3d = match platform.dx_open_device_nv(interop.d3d9.devex) {
        Some(handle) => handle,
        None => {
            interop.logs.push("DXOpenDeviceNV failed".to_string());
            gl_conv_close(&mut interop, platform);
            return Err(VlcError::Generic("DXOpenDeviceNV failed".to_string()));
        }
    };
    interop.priv_state.gl_handle_d3d = Some(gl_handle_d3d);

    // Pictures are uploaded upside-down.
    interop.fmt_out.transform_by(VideoTransform::VFlip);
    interop.tex_target = GL_TEXTURE_2D;
    interop.fmt_out.chroma = VLC_CODEC_BGRA;
    interop.fmt_out.space = ColorSpace::Undef;

    interop.tex_count = 1;
    interop.texs[0] = GlTexCfg {
        w: [1, 1],
        h: [1, 1],
        internal: GL_RGBA,
        format: GL_BGRA,
        tex_type: GL_UNSIGNED_BYTE,
    };

    Ok(interop)
}

/// Registers and locks the D3D9 render target with the OpenGL texture (`GLConvAllocateTextures`).
pub fn gl_conv_allocate_textures(
    interop: &mut Dxva2GlInterop,
    platform: &mut dyn Dxva2Platform,
    textures: &[u32],
) -> VlcResult<()> {
    let tex0 = *textures
        .first()
        .ok_or_else(|| VlcError::InvalidArg("missing OpenGL texture name".to_string()))?;
    let gl_handle_d3d = interop
        .priv_state
        .gl_handle_d3d
        .ok_or_else(|| VlcError::Generic("missing gl_handle_d3d".to_string()))?;
    let dx_render = interop
        .priv_state
        .dx_render
        .ok_or_else(|| VlcError::Generic("missing dx_render".to_string()))?;

    let gl_render = platform
        .dx_register_object_nv(
            gl_handle_d3d,
            dx_render,
            tex0,
            GL_TEXTURE_2D,
            WGL_ACCESS_WRITE_DISCARD_NV,
        )
        .ok_or_else(|| {
            interop.logs.push("DXRegisterObjectNV failed".to_string());
            VlcError::Generic("DXRegisterObjectNV failed".to_string())
        })?;
    interop.priv_state.gl_render = Some(gl_render);

    if !platform.dx_lock_objects_nv(gl_handle_d3d, &[gl_render]) {
        interop.logs.push("DXLockObjectsNV failed".to_string());
        platform.dx_unregister_object_nv(gl_handle_d3d, gl_render);
        interop.priv_state.gl_render = None;
        return Err(VlcError::Generic("DXLockObjectsNV failed".to_string()));
    }

    Ok(())
}

/// Unlocks and unregisters the shared D3D9/OpenGL texture object (`GLConvDeallocateTextures`).
pub fn gl_conv_deallocate_textures(
    interop: &mut Dxva2GlInterop,
    platform: &mut dyn Dxva2Platform,
) {
    if let (Some(gl_handle_d3d), Some(gl_render)) = (
        interop.priv_state.gl_handle_d3d,
        interop.priv_state.gl_render.take(),
    ) {
        platform.dx_unlock_objects_nv(gl_handle_d3d, &[gl_render]);
        platform.dx_unregister_object_nv(gl_handle_d3d, gl_render);
    }
}

/// Copies/converts the decoded D3D9 picture surface into the shared OpenGL texture (`GLConvUpdate`).
pub fn gl_conv_update(
    interop: &mut Dxva2GlInterop,
    platform: &mut dyn Dxva2Platform,
    pic: &Picture<'_>,
) -> VlcResult<()> {
    let picsys = pic
        .sys
        .ok_or_else(|| VlcError::Generic("missing active D3D9 picture_sys".to_string()))?;
    let gl_handle_d3d = interop
        .priv_state
        .gl_handle_d3d
        .ok_or_else(|| VlcError::Generic("missing gl_handle_d3d".to_string()))?;
    let gl_render = interop
        .priv_state
        .gl_render
        .ok_or_else(|| VlcError::Generic("missing gl_render".to_string()))?;
    let dx_render = interop
        .priv_state
        .dx_render
        .ok_or_else(|| VlcError::Generic("missing dx_render".to_string()))?;

    if !platform.dx_unlock_objects_nv(gl_handle_d3d, &[gl_render]) {
        interop.logs.push("DXUnlockObjectsNV failed".to_string());
        return Err(VlcError::Generic("DXUnlockObjectsNV failed".to_string()));
    }

    if let Some(proc_handle) = interop.priv_state.processor_proc {
        let stream = [DxvahdStreamData {
            enable: true,
            input_surface: picsys.surface,
        }];
        if let Err(err) = platform.dxvahd_video_process_blt_hd(proc_handle, dx_render, 0, &stream) {
            let src_desc = platform.d3d9_get_surface_desc(picsys.surface).ok();
            let dst_desc = platform.d3d9_get_surface_desc(dx_render).ok();
            if let (Some(src), Some(dst)) = (src_desc, dst_desc) {
                interop.logs.push(format!(
                    "Failed VideoProcessBltHD src:{} ({}) dst:{} ({})",
                    src.format, src.format.0, dst.format, dst.format.0
                ));
            }
            return Err(err);
        }

        if let Err(err) =
            platform.d3d9_present_ex(interop.d3d9.devex, D3DPRESENT_INTERVAL_IMMEDIATE)
        {
            interop
                .logs
                .push("IDirect3DDevice9Ex_PresentEx failed".to_string());
            return Err(err);
        }
    } else {
        let rect = Rect {
            left: 0,
            top: 0,
            right: pic.format.visible_width as i32,
            bottom: pic.format.visible_height as i32,
        };
        if let Err(err) = platform.d3d9_stretch_rect(
            interop.d3d9.devex,
            picsys.surface,
            Some(rect),
            dx_render,
            None,
            D3DTEXF_NONE,
        ) {
            interop
                .logs
                .push("IDirect3DDevice9Ex_StretchRect failed".to_string());
            return Err(err);
        }
    }

    if !platform.dx_lock_objects_nv(gl_handle_d3d, &[gl_render]) {
        interop.logs.push("DXLockObjectsNV failed".to_string());
        platform.dx_unregister_object_nv(gl_handle_d3d, gl_render);
        interop.priv_state.gl_render = None;
        return Err(VlcError::Generic("DXLockObjectsNV failed".to_string()));
    }

    Ok(())
}

/// Releases WGL/D3D9/DXVA-HD resources (`GLConvClose`).
pub fn gl_conv_close(interop: &mut Dxva2GlInterop, platform: &mut dyn Dxva2Platform) {
    if let Some(gl_handle_d3d) = interop.priv_state.gl_handle_d3d.take() {
        platform.dx_close_device_nv(gl_handle_d3d);
    }
    if let Some(proc_handle) = interop.priv_state.processor_proc.take() {
        platform.dxvahd_release_video_processor(proc_handle);
    }
    if let Some(dx_render) = interop.priv_state.dx_render.take() {
        platform.d3d9_release_surface(dx_render);
    }
    interop.priv_state.gl_render = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockPlatform {
        caps: WglVtCapabilities,
        has_gl_ctx: bool,
        ext_string: Option<String>,
        arb_ext_string: Option<String>,
        share_handle_returned: Option<NativeHandle>,
        allow_dxvahd_create: bool,
        dxvahd_input_formats: Vec<D3dFormat>,
        dxvahd_output_formats: Vec<D3dFormat>,
        allow_format_conversion: bool,
        fail_lock_on_call: Option<usize>,
        lock_calls: usize,
        unlock_calls: usize,
        stretch_rects: Vec<Rect>,
        blt_hd_calls: usize,
        present_ex_calls: usize,
        stream_states: Vec<DxvahdStreamState>,
        blt_states: Vec<DxvahdBltState>,
        unregistered_objects: Vec<NativeHandle>,
        closed_devices: Vec<NativeHandle>,
        released_surfaces: Vec<NativeHandle>,
        released_processors: Vec<NativeHandle>,
    }

    impl MockPlatform {
        fn standard() -> Self {
            Self {
                caps: WglVtCapabilities::all(),
                has_gl_ctx: true,
                ext_string: Some("WGL_ARB_extensions_string WGL_NV_DX_interop".to_string()),
                arb_ext_string: None,
                share_handle_returned: Some(NativeHandle(0xABCD)),
                allow_dxvahd_create: true,
                dxvahd_input_formats: vec![D3dFormat::from_fourcc(*b"NV12")],
                dxvahd_output_formats: vec![D3dFormat::A8R8G8B8],
                allow_format_conversion: true,
                ..Self::default()
            }
        }
    }

    impl Dxva2Platform for MockPlatform {
        fn wgl_capabilities(&self) -> WglVtCapabilities {
            self.caps
        }

        fn wgl_get_current_context(&self) -> Option<NativeHandle> {
            self.has_gl_ctx.then_some(NativeHandle(1))
        }

        fn wgl_get_current_dc(&self) -> Option<NativeHandle> {
            self.has_gl_ctx.then_some(NativeHandle(2))
        }

        fn wgl_get_extensions_string_ext(&self) -> Option<String> {
            self.ext_string.clone()
        }

        fn wgl_get_extensions_string_arb(&self, _hdc: NativeHandle) -> Option<String> {
            self.arb_ext_string.clone()
        }

        fn dx_set_resource_share_handle_nv(
            &mut self,
            _dx_resource: NativeHandle,
            _share_handle: NativeHandle,
        ) -> bool {
            true
        }

        fn dx_open_device_nv(&mut self, _dx_device: NativeHandle) -> Option<NativeHandle> {
            Some(NativeHandle(0xD3D0))
        }

        fn dx_close_device_nv(&mut self, device_handle: NativeHandle) -> bool {
            self.closed_devices.push(device_handle);
            true
        }

        fn dx_register_object_nv(
            &mut self,
            _device_handle: NativeHandle,
            _dx_object: NativeHandle,
            _gl_name: u32,
            _gl_type: u32,
            _access: u32,
        ) -> Option<NativeHandle> {
            Some(NativeHandle(0x6100))
        }

        fn dx_unregister_object_nv(
            &mut self,
            _device_handle: NativeHandle,
            object_handle: NativeHandle,
        ) -> bool {
            self.unregistered_objects.push(object_handle);
            true
        }

        fn dx_lock_objects_nv(
            &mut self,
            _device_handle: NativeHandle,
            _object_handles: &[NativeHandle],
        ) -> bool {
            self.lock_calls += 1;
            self.fail_lock_on_call != Some(self.lock_calls)
        }

        fn dx_unlock_objects_nv(
            &mut self,
            _device_handle: NativeHandle,
            _object_handles: &[NativeHandle],
        ) -> bool {
            self.unlock_calls += 1;
            true
        }

        fn d3d9_check_device_format_conversion(
            &self,
            _adapter_id: u32,
            _device_type: u32,
            _source_format: D3dFormat,
            _target_format: D3dFormat,
        ) -> VlcResult<()> {
            if self.allow_format_conversion {
                Ok(())
            } else {
                Err(VlcError::Unsupported("conversion unsupported".to_string()))
            }
        }

        fn d3d9_create_render_target(
            &mut self,
            _devex: NativeHandle,
            _width: u32,
            _height: u32,
            _format: D3dFormat,
            _multisample: u32,
            _multisample_quality: u32,
            _lockable: bool,
        ) -> VlcResult<(NativeHandle, Option<NativeHandle>)> {
            Ok((NativeHandle(0x5000), self.share_handle_returned))
        }

        fn d3d9_release_surface(&mut self, surface: NativeHandle) {
            self.released_surfaces.push(surface);
        }

        fn d3d9_get_surface_desc(&self, _surface: NativeHandle) -> VlcResult<D3dSurfaceDesc> {
            Ok(D3dSurfaceDesc {
                format: D3dFormat::A8R8G8B8,
                width: 1920,
                height: 1080,
            })
        }

        fn d3d9_stretch_rect(
            &mut self,
            _devex: NativeHandle,
            _src_surface: NativeHandle,
            src_rect: Option<Rect>,
            _dst_surface: NativeHandle,
            _dst_rect: Option<Rect>,
            _filter: u32,
        ) -> VlcResult<()> {
            if let Some(r) = src_rect {
                self.stretch_rects.push(r);
            }
            Ok(())
        }

        fn d3d9_present_ex(&mut self, _devex: NativeHandle, _flags: u32) -> VlcResult<()> {
            self.present_ex_calls += 1;
            Ok(())
        }

        fn dxvahd_create_device(
            &mut self,
            _devex: NativeHandle,
            _desc: &DxvahdContentDesc,
            _usage: DxvahdDeviceUsage,
        ) -> VlcResult<NativeHandle> {
            if self.allow_dxvahd_create {
                Ok(NativeHandle(0x7000))
            } else {
                Err(VlcError::Unsupported("dxvahd unavailable".to_string()))
            }
        }

        fn dxvahd_release_device(&mut self, _hd_device: NativeHandle) {}

        fn dxvahd_get_device_caps(&self, _hd_device: NativeHandle) -> VlcResult<DxvahdVpDevCaps> {
            Ok(DxvahdVpDevCaps {
                input_format_count: self.dxvahd_input_formats.len() as u32,
                output_format_count: self.dxvahd_output_formats.len() as u32,
                video_processor_count: 1,
            })
        }

        fn dxvahd_get_input_formats(
            &self,
            _hd_device: NativeHandle,
            _count: u32,
        ) -> VlcResult<Vec<D3dFormat>> {
            Ok(self.dxvahd_input_formats.clone())
        }

        fn dxvahd_get_output_formats(
            &self,
            _hd_device: NativeHandle,
            _count: u32,
        ) -> VlcResult<Vec<D3dFormat>> {
            Ok(self.dxvahd_output_formats.clone())
        }

        fn dxvahd_get_vp_caps(
            &self,
            _hd_device: NativeHandle,
            _count: u32,
        ) -> VlcResult<Vec<DxvahdVpCaps>> {
            Ok(vec![DxvahdVpCaps { vp_guid: [1; 16] }])
        }

        fn dxvahd_create_video_processor(
            &mut self,
            _hd_device: NativeHandle,
            _vp_guid: &[u8; 16],
        ) -> VlcResult<NativeHandle> {
            Ok(NativeHandle(0x8000))
        }

        fn dxvahd_release_video_processor(&mut self, proc_handle: NativeHandle) {
            self.released_processors.push(proc_handle);
        }

        fn dxvahd_set_stream_state(
            &mut self,
            _proc_handle: NativeHandle,
            _stream_number: u32,
            state: DxvahdStreamState,
        ) -> VlcResult<()> {
            self.stream_states.push(state);
            Ok(())
        }

        fn dxvahd_set_blt_state(
            &mut self,
            _proc_handle: NativeHandle,
            state: DxvahdBltState,
        ) -> VlcResult<()> {
            self.blt_states.push(state);
            Ok(())
        }

        fn dxvahd_video_process_blt_hd(
            &mut self,
            _proc_handle: NativeHandle,
            _output_surface: NativeHandle,
            _output_frame: u32,
            _streams: &[DxvahdStreamData],
        ) -> VlcResult<()> {
            self.blt_hd_calls += 1;
            Ok(())
        }
    }

    fn sample_fmt() -> VideoFormat {
        VideoFormat {
            chroma: VLC_CODEC_D3D9_OPAQUE,
            x_offset: 16,
            y_offset: 8,
            visible_width: 1920,
            visible_height: 1080,
            frame_rate: 60000,
            frame_rate_base: 1001,
            color_range: ColorRange::Limited,
            space: ColorSpace::Bt709,
            vflip: false,
        }
    }

    fn sample_d3d9(vendor_id: u32) -> D3d9ContextInfo {
        D3d9ContextInfo {
            surface_format: D3dFormat::from_fourcc(*b"NV12"),
            use_ex: true,
            adapter_id: 0,
            vendor_id,
            devex: NativeHandle(0x9999),
        }
    }

    #[test]
    fn token_and_framerate_helpers() {
        assert!(vlc_gl_str_has_token(
            "WGL_EXT_swap_control WGL_NV_DX_interop WGL_ARB_pixel_format",
            WGL_NV_DX_INTEROP_EXT
        ));
        assert!(!vlc_gl_str_has_token("WGL_NV_DX_interop2", WGL_NV_DX_INTEROP_EXT));
        assert!(!vlc_gl_str_has_token("WGL_NV_DX_interop", ""));

        let fmt = sample_fmt();
        assert_eq!(
            get_frame_rate(&fmt),
            DxvahdRational {
                numerator: 60000,
                denominator: 1001,
            }
        );

        let mut zero_fmt = fmt;
        zero_fmt.frame_rate_base = 0;
        assert_eq!(get_frame_rate(&zero_fmt), DxvahdRational::default());
    }

    #[test]
    fn stretch_rect_lifecycle_and_outputs() {
        let mut platform = MockPlatform::standard();
        let fmt_in = sample_fmt();
        let d3d9 = sample_d3d9(0x8086);

        let mut interop = gl_conv_open(fmt_in.clone(), d3d9, false, &mut platform)
            .expect("open without dxvahd");
        assert!(interop.priv_state.processor_proc.is_none());
        assert_eq!(interop.tex_target, GL_TEXTURE_2D);
        assert_eq!(interop.tex_count, 1);
        assert_eq!(interop.fmt_out.chroma, VLC_CODEC_BGRA);
        assert_eq!(interop.fmt_out.space, ColorSpace::Undef);
        assert!(interop.fmt_out.vflip);
        assert_eq!(interop.texs[0].internal, GL_RGBA);
        assert_eq!(interop.texs[0].format, GL_BGRA);

        gl_conv_allocate_textures(&mut interop, &mut platform, &[42])
            .expect("allocate textures");
        let pic = Picture {
            format: &fmt_in,
            sys: Some(D3d9PictureSys {
                surface: NativeHandle(0x1111),
            }),
        };
        gl_conv_update(&mut interop, &mut platform, &pic).expect("update via StretchRect");
        assert_eq!(
            platform.stretch_rects,
            vec![Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            }]
        );
        assert_eq!(platform.blt_hd_calls, 0);
        assert_eq!(platform.unlock_calls, 1);
        assert_eq!(platform.lock_calls, 2);

        gl_conv_deallocate_textures(&mut interop, &mut platform);
        assert_eq!(platform.unregistered_objects, vec![NativeHandle(0x6100)]);
        gl_conv_close(&mut interop, &mut platform);
        assert_eq!(platform.closed_devices, vec![NativeHandle(0xD3D0)]);
        assert_eq!(platform.released_surfaces, vec![NativeHandle(0x5000)]);
    }

    #[test]
    fn nvidia_limited_range_enables_dxvahd_processor() {
        let mut platform = MockPlatform::standard();
        let fmt_in = sample_fmt();
        let d3d9 = sample_d3d9(GPU_MANUFACTURER_NVIDIA);

        let mut interop =
            gl_conv_open(fmt_in.clone(), d3d9, false, &mut platform).expect("open with dxvahd");
        assert_eq!(interop.priv_state.processor_proc, Some(NativeHandle(0x8000)));
        assert!(platform.stream_states.contains(&DxvahdStreamState::InputColorSpace(
            DxvahdStreamStateInputColorSpaceData {
                data_type: 0,
                rgb_range: 1,
                ycbcr_xvycc: 0,
                ycbcr_matrix: 1,
            }
        )));
        assert!(platform.stream_states.contains(&DxvahdStreamState::SourceRect(
            DxvahdStreamStateSourceRectData {
                enable: true,
                source_rect: Rect {
                    left: 16,
                    top: 8,
                    right: 1936,
                    bottom: 1088,
                },
            }
        )));

        gl_conv_allocate_textures(&mut interop, &mut platform, &[7]).expect("alloc");
        let pic = Picture {
            format: &fmt_in,
            sys: Some(D3d9PictureSys {
                surface: NativeHandle(0x2222),
            }),
        };
        gl_conv_update(&mut interop, &mut platform, &pic).expect("update via DXVA-HD");
        assert_eq!(platform.blt_hd_calls, 1);
        assert_eq!(platform.present_ex_calls, 1);

        gl_conv_close(&mut interop, &mut platform);
        assert_eq!(platform.released_processors, vec![NativeHandle(0x8000)]);
    }

    #[test]
    fn errors_fallback_and_relock_cleanup() {
        let mut platform = MockPlatform::standard();
        let mut bad_fmt = sample_fmt();
        bad_fmt.chroma = VLC_CODEC_BGRA;
        assert!(gl_conv_open(bad_fmt, sample_d3d9(0x8086), false, &mut platform).is_err());

        platform.allow_dxvahd_create = false;
        let fmt_in = sample_fmt();
        let mut interop = gl_conv_open(fmt_in.clone(), sample_d3d9(GPU_MANUFACTURER_NVIDIA), true, &mut platform)
            .expect("fallback to StretchRect when DXVA-HD fails");
        assert!(interop.priv_state.processor_proc.is_none());

        platform.fail_lock_on_call = Some(2);
        gl_conv_allocate_textures(&mut interop, &mut platform, &[9]).expect("initial lock");
        let pic = Picture {
            format: &fmt_in,
            sys: Some(D3d9PictureSys {
                surface: NativeHandle(0x3333),
            }),
        };
        assert!(gl_conv_update(&mut interop, &mut platform, &pic).is_err());
        assert!(interop.priv_state.gl_render.is_none());
        assert_eq!(platform.unregistered_objects, vec![NativeHandle(0x6100)]);
    }
}
