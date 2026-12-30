//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/interop_vdpau.c`
//! (OpenGL VDPAU opaque surface converter).
//!
//! Upstream provenance:
//! - File: `modules/video_output/opengl/interop_vdpau.c`
//! - Copyright (C) 2017 VLC authors, VideoLAN and VideoLabs
//! - Author: Victorien Le Couviour--Tuffet <victorien.lecouviour.tuffet@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!   / GNU General Public License v2.0 or later (`GPL-2.0-or-later`) as part of VLC.
//!
//! Bridges VDPAU output surfaces (`VLC_CODEC_VDPAU_VIDEO` -> core-requested
//! `VLC_CODEC_VDPAU_OUTPUT`) into `GL_TEXTURE_2D` RGBA textures (`VLC_CODEC_RGBA`)
//! via the `GL_NV_vdpau_interop` OpenGL extension.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// OpenGL enumerant identifier (`GLenum`).
pub type GLenum = u32;
/// OpenGL signed integer parameter value (`GLint`).
pub type GLint = i32;
/// OpenGL size/count integer (`GLsizei`).
pub type GLsizei = i32;
/// OpenGL unsigned integer object/name handle (`GLuint`).
pub type GLuint = u32;
/// OpenGL boolean value (`GLboolean`).
pub type GLboolean = u8;
/// Opaque handle returned by `glVDPAURegisterOutputSurfaceNV` (`GLvdpauSurfaceNV`,
/// stored in `vlc_vdp_output_surface_t::gl_nv_surface` which is `ptrdiff_t`).
pub type GLvdpauSurfaceNV = isize;

/// VDPAU device handle (`VdpDevice`).
pub type VdpDevice = u32;
/// VDPAU output surface handle (`VdpOutputSurface`).
pub type VdpOutputSurface = u32;
/// VDPAU status code (`VdpStatus`).
pub type VdpStatus = i32;
/// VDPAU function identifier (`VdpFuncId`).
pub type VdpFuncId = u32;
/// Opaque handle representing the VDPAU `vdp_get_proc_address` entry point (`void *vdp_gpa`).
pub type VdpProcAddress = usize;

/// Upstream `static_assert(sizeof(gl_nv_surface) <= sizeof(p_sys->gl_nv_surface), "Type too small")`.
const _: () = assert!(std::mem::size_of::<GLvdpauSurfaceNV>() <= std::mem::size_of::<isize>());

/// OpenGL `GL_NO_ERROR`.
pub const GL_NO_ERROR: GLenum = 0;
/// OpenGL `GL_FALSE`.
pub const GL_FALSE: GLboolean = 0;
/// OpenGL `GL_TRUE`.
pub const GL_TRUE: GLboolean = 1;
/// OpenGL `GL_TEXTURE_2D`.
pub const GL_TEXTURE_2D: GLenum = 0x0DE1;
/// OpenGL `GL_UNSIGNED_BYTE`.
pub const GL_UNSIGNED_BYTE: GLenum = 0x1401;
/// OpenGL `GL_RGBA`.
pub const GL_RGBA: GLenum = 0x1908;
/// OpenGL `GL_READ_ONLY`.
pub const GL_READ_ONLY: GLenum = 0x88B8;

/// `GL_NV_vdpau_interop`: query surface state (`GL_SURFACE_STATE_NV`).
pub const GL_SURFACE_STATE_NV: GLenum = 0x86EB;
/// `GL_NV_vdpau_interop`: surface is registered (`GL_SURFACE_REGISTERED_NV`).
pub const GL_SURFACE_REGISTERED_NV: GLint = 0x86FD;
/// `GL_NV_vdpau_interop`: surface is mapped (`GL_SURFACE_MAPPED_NV`).
pub const GL_SURFACE_MAPPED_NV: GLint = 0x8700;
/// `GL_NV_vdpau_interop`: write-discard access mode (`GL_WRITE_DISCARD_NV`).
pub const GL_WRITE_DISCARD_NV: GLenum = 0x88BE;

/// Required OpenGL extension name checked during `Open`.
pub const GL_NV_VDPAU_INTEROP_EXTENSION: &str = "GL_NV_vdpau_interop";

/// VDPAU `VDP_STATUS_OK`.
pub const VDP_STATUS_OK: VdpStatus = 0;
/// VDPAU `VDP_FUNC_ID_GET_PROC_ADDRESS`.
pub const VDP_FUNC_ID_GET_PROC_ADDRESS: VdpFuncId = 0;

/// VLC FourCC for opaque VDPAU video surfaces (`VLC_CODEC_VDPAU_VIDEO` = `'V','D','V','Y'`).
pub const VLC_CODEC_VDPAU_VIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"VDVY");
/// VLC FourCC for opaque VDPAU output surfaces (`VLC_CODEC_VDPAU_OUTPUT` = `'V','D','O','R'`).
pub const VLC_CODEC_VDPAU_OUTPUT: VlcFourcc = VlcFourcc::from_bytes(*b"VDOR");
/// VLC FourCC for 32-bit RGBA (`VLC_CODEC_RGBA` = `'R','G','B','A'`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// Maximum plane count in `picture_t` / `vlc_gl_interop::texs` (`PICTURE_PLANE_MAX`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Module metadata matching `vlc_module_begin() ... vlc_module_end()`.
pub const MODULE_DESCRIPTION: &str = "VDPAU OpenGL surface converter";
pub const MODULE_CAPABILITY: &str = "glinterop";
pub const MODULE_PRIORITY: i32 = 2;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VOUT";
pub const MODULE_SHORTCUTS: &[&str] = &["vdpau"];

/// Descriptor summarizing the module registration metadata from `vlc_module_begin()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub priority: i32,
    pub subcategory: &'static str,
    pub shortcuts: &'static [&'static str],
}

/// Returns the static module descriptor for `interop_vdpau`.
pub const fn module_descriptor() -> VlcModuleDescriptor {
    VlcModuleDescriptor {
        description: MODULE_DESCRIPTION,
        capability: MODULE_CAPABILITY,
        priority: MODULE_PRIORITY,
        subcategory: MODULE_SUBCATEGORY,
        shortcuts: MODULE_SHORTCUTS,
    }
}

/// Picture orientation (`video_orientation_t` from `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

impl VideoOrientation {
    pub const NORMAL: Self = Self::TopLeft;
    pub const TRANSPOSED: Self = Self::LeftTop;
    pub const ANTI_TRANSPOSED: Self = Self::RightBottom;
    pub const HFLIPPED: Self = Self::TopRight;
    pub const VFLIPPED: Self = Self::BottomLeft;
    pub const ROTATED_180: Self = Self::BottomRight;
    pub const ROTATED_270: Self = Self::LeftBottom;
    pub const ROTATED_90: Self = Self::RightTop;

    /// Returns `true` when the orientation is mirrored (`ORIENT_IS_MIRROR`).
    pub const fn is_mirror(self) -> bool {
        ((self as u8).count_ones() & 1) != 0
    }

    /// Returns `true` when the orientation swaps width and height (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }
}

/// Video transform operation (`video_transform_t` from `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoTransform {
    #[default]
    Identity = 0,
    HFlip = 1,
    VFlip = 2,
    R180 = 3,
    Transpose = 4,
    R270 = 5,
    R90 = 6,
    AntiTranspose = 7,
}

impl VideoTransform {
    const fn basic_ops(self) -> (u32, bool) {
        let hflip = ((self as u8).count_ones() & 1) != 0;
        let angle = match self {
            Self::R90 | Self::Transpose => 90,
            Self::R180 | Self::VFlip => 180,
            Self::R270 | Self::AntiTranspose => 270,
            Self::HFlip | Self::Identity => 0,
        };
        (angle, hflip)
    }
}

/// Video color space (`video_color_space_t` from `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video elementary stream format (`video_format_t` subset needed by GL interop).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub orientation: VideoOrientation,
    pub space: VideoColorSpace,
}

/// Applies `transform` to `fmt` (`video_format_TransformBy` from `src/misc/es_format.c`).
pub fn video_format_transform_by(fmt: &mut VideoFormat, transform: VideoTransform) {
    let (angle1, hflip1) = transform.basic_ops();
    let current = VideoTransform::from_orientation(fmt.orientation);
    let (angle2, hflip2) = current.basic_ops();

    let angle = (angle2 + 360 - angle1) % 360;
    let hflip = hflip2 ^ hflip1;

    let dst_orient = if hflip {
        match angle {
            0 => VideoOrientation::HFLIPPED,
            90 => VideoOrientation::ANTI_TRANSPOSED,
            180 => VideoOrientation::VFLIPPED,
            270 => VideoOrientation::TRANSPOSED,
            _ => VideoOrientation::NORMAL,
        }
    } else {
        match angle {
            90 => VideoOrientation::ROTATED_90,
            180 => VideoOrientation::ROTATED_180,
            270 => VideoOrientation::ROTATED_270,
            _ => VideoOrientation::NORMAL,
        }
    };

    if fmt.orientation.is_swap() != dst_orient.is_swap() {
        std::mem::swap(&mut fmt.i_width, &mut fmt.i_height);
        std::mem::swap(&mut fmt.i_visible_width, &mut fmt.i_visible_height);
        std::mem::swap(&mut fmt.i_x_offset, &mut fmt.i_y_offset);
        std::mem::swap(&mut fmt.i_sar_num, &mut fmt.i_sar_den);
    }

    fmt.orientation = dst_orient;
}

impl VideoTransform {
    const fn from_orientation(orient: VideoOrientation) -> Self {
        match orient as u8 {
            0 => Self::Identity,
            1 => Self::HFlip,
            2 => Self::VFlip,
            3 => Self::R180,
            4 => Self::Transpose,
            5 => Self::R270,
            6 => Self::R90,
            _ => Self::AntiTranspose,
        }
    }
}

/// Decoder device backend type (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDecoderDeviceType {
    None,
    Vdpau,
    Vaapi,
    Dxva2,
    D3d11va,
    Nvdec,
    AWindow,
    Other(u32),
}

/// VDPAU driver abstraction providing `vdp_get_proc_address`.
pub trait VdpProvider: fmt::Debug + Send + Sync {
    /// Resolves a VDPAU function pointer handle (`vdp_get_proc_address`).
    fn get_proc_address(
        &self,
        device: VdpDevice,
        function_id: VdpFuncId,
    ) -> Result<VdpProcAddress, VdpStatus>;
}

/// Mirror of `vdpau_decoder_device_t` (`struct vlc_vdp_device` in `vlc_vdpau.h`).
#[derive(Debug, Clone)]
pub struct VdpauDecoderDevice {
    pub vdp: Arc<dyn VdpProvider>,
    pub device: VdpDevice,
}

/// Calls `vdp_get_proc_address(vdp, device, func_id, &vdp_gpa)`.
pub fn vdp_get_proc_address(
    vdp: &dyn VdpProvider,
    device: VdpDevice,
    function_id: VdpFuncId,
) -> Result<VdpProcAddress, VdpStatus> {
    vdp.get_proc_address(device, function_id)
}

/// Reference-counted VLC decoder device (`vlc_decoder_device`).
#[derive(Debug, Clone)]
pub struct VlcDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub vdpau: Option<VdpauDecoderDevice>,
    hold_count: Arc<AtomicUsize>,
}

impl VlcDecoderDevice {
    /// Creates a new decoder device with an initial reference count of 1.
    pub fn new(device_type: VlcDecoderDeviceType, vdpau: Option<VdpauDecoderDevice>) -> Self {
        Self {
            device_type,
            vdpau,
            hold_count: Arc::new(AtomicUsize::new(1)),
        }
    }

    /// Creates a `VLC_DECODER_DEVICE_VDPAU` decoder device with refcount 1.
    pub fn new_vdpau(vdp: Arc<dyn VdpProvider>, device: VdpDevice) -> Self {
        Self::new(
            VlcDecoderDeviceType::Vdpau,
            Some(VdpauDecoderDevice { vdp, device }),
        )
    }

    /// Returns the current reference count.
    pub fn ref_count(&self) -> usize {
        self.hold_count.load(Ordering::SeqCst)
    }

    fn hold(&self) -> Self {
        self.hold_count.fetch_add(1, Ordering::SeqCst);
        self.clone()
    }
}

/// Releases a held `VlcDecoderDevice` (`vlc_decoder_device_Release`).
pub fn vlc_decoder_device_release(device: VlcDecoderDevice) {
    let prev = device.hold_count.fetch_sub(1, Ordering::SeqCst);
    debug_assert!(prev > 0, "vlc_decoder_device_release underflow");
}

/// Extracts the VDPAU opaque device if `device` has type `VlcDecoderDeviceType::Vdpau`
/// (`GetVDPAUOpaqueDevice` from `vlc_vdpau.h`).
pub fn get_vdpau_opaque_device(device: Option<&VlcDecoderDevice>) -> Option<&VdpauDecoderDevice> {
    let dev = device?;
    if dev.device_type != VlcDecoderDeviceType::Vdpau {
        return None;
    }
    dev.vdpau.as_ref()
}

/// Video context holding a reference to a decoder device (`vlc_video_context`).
#[derive(Debug, Clone)]
pub struct VlcVideoContext {
    device: VlcDecoderDevice,
}

impl VlcVideoContext {
    /// Creates a video context bound to `device`.
    pub fn new(device: VlcDecoderDevice) -> Self {
        Self { device }
    }
}

/// Acquires a reference to the decoder device attached to `vctx` (`vlc_video_context_HoldDevice`).
pub fn vlc_video_context_hold_device(vctx: &VlcVideoContext) -> VlcDecoderDevice {
    vctx.device.hold()
}

/// Per-picture VDPAU output surface state (`vlc_vdp_output_surface_t` in `vlc_vdpau.h`).
#[derive(Debug, Clone)]
pub struct VlcVdpOutputSurface {
    pub surface: VdpOutputSurface,
    pub vctx: Option<VlcVideoContext>,
    pub gl_nv_surface: GLvdpauSurfaceNV,
}

impl VlcVdpOutputSurface {
    /// Creates an unregistered/unmapped VDPAU output surface wrapper.
    pub fn new(surface: VdpOutputSurface, vctx: Option<VlcVideoContext>) -> Self {
        Self {
            surface,
            vctx,
            gl_nv_surface: 0,
        }
    }
}

/// Picture passed to `tc_vdpau_gl_update` (`picture_t`).
#[derive(Debug, Clone, Default)]
pub struct VlcPicture {
    pub p_sys: Option<VlcVdpOutputSurface>,
}

/// Texture configuration entry (`struct vlc_gl_tex_cfg` in `vlc_opengl_interop.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlTexCfg {
    pub w: VlcRational,
    pub h: VlcRational,
    pub internal: GLint,
    pub format: GLenum,
    pub type_: GLenum,
}

/// Resolved OpenGL entry-point handle returned by `vlc_gl_GetProcAddress`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct GlProcHandle {
    pub name: &'static str,
}

/// Safe Rust abstraction over `vlc_gl_t`, `vlc_gl_extension_vt`, `vlc_gl_GetProcAddress`,
/// and the `GL_NV_vdpau_interop` entry points.
pub trait VlcGlContext {
    /// Loads supported OpenGL extension strings (`vlc_gl_LoadExtensionFunctions`).
    fn load_extensions(&self) -> Vec<String>;

    /// Checks whether `name` is present in `extensions` (`vlc_gl_HasExtension`).
    fn has_extension(&self, extensions: &[String], name: &str) -> bool {
        extensions.iter().any(|ext| ext == name)
    }

    /// Resolves an OpenGL entry point (`vlc_gl_GetProcAddress`).
    fn get_proc_address(&self, name: &'static str) -> Option<GlProcHandle>;

    /// Logs an error message on the OpenGL object (`msg_Err(interop->gl, ...)`).
    fn msg_err(&mut self, msg: &str);

    /// `glGetError`.
    fn gl_get_error(&mut self) -> GLenum;

    /// `glVDPAUInitNV(vdpDevice, getProcAddress)`.
    fn gl_vdpau_init_nv(&mut self, vdp_device: VdpDevice, get_proc_address: VdpProcAddress);

    /// `glVDPAUFiniNV()`.
    fn gl_vdpau_fini_nv(&mut self);

    /// `glVDPAURegisterOutputSurfaceNV(vdpSurface, target, numTextureNames, textureNames)`.
    fn gl_vdpau_register_output_surface_nv(
        &mut self,
        vdp_surface: VdpOutputSurface,
        target: GLenum,
        textures: &[GLuint],
    ) -> GLvdpauSurfaceNV;

    /// `glVDPAUIsSurfaceNV(surface)`.
    fn gl_vdpau_is_surface_nv(&mut self, surface: GLvdpauSurfaceNV) -> GLboolean;

    /// `glVDPAUUnregisterSurfaceNV(surface)`.
    fn gl_vdpau_unregister_surface_nv(&mut self, surface: GLvdpauSurfaceNV);

    /// `glVDPAUGetSurfaceivNV(surface, pname, count, &length, values)`.
    fn gl_vdpau_get_surface_iv_nv(
        &mut self,
        surface: GLvdpauSurfaceNV,
        pname: GLenum,
        values: &mut [GLint],
    ) -> GLsizei;

    /// `glVDPAUSurfaceAccessNV(surface, access)`.
    fn gl_vdpau_surface_access_nv(&mut self, surface: GLvdpauSurfaceNV, access: GLenum);

    /// `glVDPAUMapSurfacesNV(numSurfaces, surfaces)`.
    fn gl_vdpau_map_surfaces_nv(&mut self, surfaces: &[GLvdpauSurfaceNV]);

    /// `glVDPAUUnmapSurfacesNV(numSurfaces, surfaces)`.
    fn gl_vdpau_unmap_surfaces_nv(&mut self, surfaces: &[GLvdpauSurfaceNV]);
}

/// Resolved GL function handles stored in `converter_sys_t::gl`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VdpauGlProcs {
    pub get_error: GlProcHandle,
    pub vdpau_init_nv: GlProcHandle,
    pub vdpau_fini_nv: GlProcHandle,
    pub vdpau_register_output_surface_nv: GlProcHandle,
    pub vdpau_is_surface_nv: GlProcHandle,
    pub vdpau_unregister_surface_nv: GlProcHandle,
    pub vdpau_get_surface_iv_nv: GlProcHandle,
    pub vdpau_surface_access_nv: GlProcHandle,
    pub vdpau_map_surfaces_nv: GlProcHandle,
    pub vdpau_unmap_surfaces_nv: GlProcHandle,
}

/// Private state for the VDPAU GL interop converter (`converter_sys_t`).
#[derive(Debug, Clone)]
pub struct ConverterSys {
    pub dec_device: VlcDecoderDevice,
    pub gl: VdpauGlProcs,
}

/// Callback signatures matching `struct vlc_gl_interop_ops`.
pub type UpdateTexturesFn = fn(
    interop: &VlcGlInterop,
    textures: &[GLuint],
    tex_widths: &[i32],
    tex_heights: &[i32],
    pic: &mut VlcPicture,
    plane_offsets: &[usize],
    gl: &mut dyn VlcGlContext,
) -> VlcResult<()>;

pub type CloseInteropFn = fn(interop: &mut VlcGlInterop, gl: &mut dyn VlcGlContext) -> VlcResult<()>;

/// Operations vtable (`struct vlc_gl_interop_ops` in `vlc_opengl_interop.h`).
#[derive(Copy, Clone, Default)]
pub struct VlcGlInteropOps {
    pub update_textures: Option<UpdateTexturesFn>,
    pub close: Option<CloseInteropFn>,
}

impl fmt::Debug for VlcGlInteropOps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlInteropOps")
            .field("has_update_textures", &self.update_textures.is_some())
            .field("has_close", &self.close.is_some())
            .finish()
    }
}

/// OpenGL interop instance (`struct vlc_gl_interop` in `vlc_opengl_interop.h`).
#[derive(Debug, Clone)]
pub struct VlcGlInterop {
    pub tex_target: GLenum,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx: Option<VlcVideoContext>,
    pub handle_texs_gen: bool,
    pub texs: [VlcGlTexCfg; PICTURE_PLANE_MAX],
    pub tex_count: u32,
    pub priv_data: Option<ConverterSys>,
    pub ops: Option<VlcGlInteropOps>,
}

impl VlcGlInterop {
    /// Creates an interop instance initialized with input/output formats and optional video context.
    pub fn new(fmt_in: VideoFormat, fmt_out: VideoFormat, vctx: Option<VlcVideoContext>) -> Self {
        Self {
            tex_target: 0,
            fmt_in,
            fmt_out,
            vctx,
            handle_texs_gen: false,
            texs: [VlcGlTexCfg::default(); PICTURE_PLANE_MAX],
            tex_count: 0,
            priv_data: None,
            ops: None,
        }
    }
}

/// Executes a GL interop call and checks `glGetError()` afterwards (mirroring `INTEROP_CALL`).
fn check_gl_error(gl: &mut dyn VlcGlContext, fct_name: &str) -> VlcResult<()> {
    let ret = gl.gl_get_error();
    if ret != GL_NO_ERROR {
        let msg = format!("{fct_name} failed: 0x{ret:x}");
        gl.msg_err(&msg);
        return Err(VlcError::Generic(msg));
    }
    Ok(())
}

/// Resolves a required GL proc address or releases `dec_device` on failure (`SAFE_GPA`).
fn safe_gpa(
    gl: &dyn VlcGlContext,
    name: &'static str,
    dec_device: &mut Option<VlcDecoderDevice>,
) -> VlcResult<GlProcHandle> {
    if let Some(handle) = gl.get_proc_address(name) {
        Ok(handle)
    } else {
        if let Some(dev) = dec_device.take() {
            vlc_decoder_device_release(dev);
        }
        Err(VlcError::Generic(format!("missing OpenGL procedure: {name}")))
    }
}

/// Updates the bound OpenGL texture(s) from a VDPAU output surface picture (`tc_vdpau_gl_update`).
pub fn tc_vdpau_gl_update(
    interop: &VlcGlInterop,
    textures: &[GLuint],
    tex_widths: &[i32],
    tex_heights: &[i32],
    pic: &mut VlcPicture,
    plane_offsets: &[usize],
    gl: &mut dyn VlcGlContext,
) -> VlcResult<()> {
    let _ = (tex_widths, tex_heights, plane_offsets);

    let _convsys = interop
        .priv_data
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("VDPAU GL interop is not initialized".into()))?;

    let tex_count = interop.tex_count as usize;
    if textures.len() < tex_count {
        return Err(VlcError::InvalidArg(format!(
            "expected at least {tex_count} texture handles, got {}",
            textures.len()
        )));
    }

    let p_sys = pic
        .p_sys
        .as_mut()
        .ok_or_else(|| VlcError::InvalidArg("picture has no VDPAU output surface".into()))?;

    let mut gl_nv_surface = p_sys.gl_nv_surface;

    if gl_nv_surface != 0 {
        if gl.gl_vdpau_is_surface_nv(gl_nv_surface) != GL_TRUE {
            let msg = format!("VDPAU GL surface {gl_nv_surface} is no longer valid");
            gl.msg_err(&msg);
            return Err(VlcError::Generic(msg));
        }

        let mut state: [GLint; 1] = [0];
        let num_val = gl.gl_vdpau_get_surface_iv_nv(gl_nv_surface, GL_SURFACE_STATE_NV, &mut state);
        check_gl_error(gl, "VDPAUGetSurfaceivNV")?;
        if num_val != 1 || state[0] != GL_SURFACE_MAPPED_NV {
            let msg = format!(
                "unexpected VDPAU GL surface state: count={num_val}, state=0x{:x}",
                state[0]
            );
            gl.msg_err(&msg);
            return Err(VlcError::Generic(msg));
        }

        gl.gl_vdpau_unmap_surfaces_nv(&[gl_nv_surface]);
        check_gl_error(gl, "VDPAUUnmapSurfacesNV")?;

        gl.gl_vdpau_unregister_surface_nv(gl_nv_surface);
        check_gl_error(gl, "VDPAUUnregisterSurfaceNV")?;
    }

    gl_nv_surface = gl.gl_vdpau_register_output_surface_nv(
        p_sys.surface,
        GL_TEXTURE_2D,
        &textures[..tex_count],
    );
    check_gl_error(gl, "VDPAURegisterOutputSurfaceNV")?;

    gl.gl_vdpau_surface_access_nv(gl_nv_surface, GL_READ_ONLY);
    check_gl_error(gl, "VDPAUSurfaceAccessNV")?;

    gl.gl_vdpau_map_surfaces_nv(&[gl_nv_surface]);
    check_gl_error(gl, "VDPAUMapSurfacesNV")?;

    p_sys.gl_nv_surface = gl_nv_surface;
    Ok(())
}

/// Tears down the VDPAU GL interop converter and releases the decoder device (`Close`).
pub fn close(interop: &mut VlcGlInterop, gl: &mut dyn VlcGlContext) -> VlcResult<()> {
    let Some(sys) = interop.priv_data.take() else {
        return Ok(());
    };

    gl.gl_vdpau_fini_nv();
    let err = gl.gl_get_error();
    vlc_decoder_device_release(sys.dec_device);

    if err != GL_NO_ERROR {
        let msg = format!("VDPAUFiniNV failed: 0x{err:x}");
        gl.msg_err(&msg);
        return Err(VlcError::Generic(msg));
    }

    interop.ops = None;
    Ok(())
}

/// Probes and opens the VDPAU OpenGL interop converter (`Open`).
pub fn open(interop: &mut VlcGlInterop, gl: &mut dyn VlcGlContext) -> VlcResult<()> {
    let Some(vctx) = interop.vctx.as_ref() else {
        return Err(VlcError::Generic("missing video context".into()));
    };

    let extensions = gl.load_extensions();
    let dec_device = vlc_video_context_hold_device(vctx);

    let Some((vdp, device)) = get_vdpau_opaque_device(Some(&dec_device))
        .map(|vdpau_dev| (Arc::clone(&vdpau_dev.vdp), vdpau_dev.device))
    else {
        vlc_decoder_device_release(dec_device);
        return Err(VlcError::Generic(
            "VDPAU GL interop requirements not met".into(),
        ));
    };

    if interop.fmt_in.i_chroma != VLC_CODEC_VDPAU_VIDEO
        || !gl.has_extension(&extensions, GL_NV_VDPAU_INTEROP_EXTENSION)
    {
        vlc_decoder_device_release(dec_device);
        return Err(VlcError::Generic(
            "VDPAU GL interop requirements not met".into(),
        ));
    }

    let Some(get_error_proc) = gl.get_proc_address("glGetError") else {
        vlc_decoder_device_release(dec_device);
        return Err(VlcError::Generic("missing glGetError procedure".into()));
    };

    /* Request to change the input chroma to the core */
    interop.fmt_in.i_chroma = VLC_CODEC_VDPAU_OUTPUT;

    let Ok(vdp_gpa) = vdp_get_proc_address(&*vdp, device, VDP_FUNC_ID_GET_PROC_ADDRESS) else {
        vlc_decoder_device_release(dec_device);
        return Err(VlcError::Generic("vdp_get_proc_address failed".into()));
    };

    let mut held_device = Some(dec_device);
    let gl_procs = VdpauGlProcs {
        get_error: get_error_proc,
        vdpau_init_nv: safe_gpa(gl, "glVDPAUInitNV", &mut held_device)?,
        vdpau_fini_nv: safe_gpa(gl, "glVDPAUFiniNV", &mut held_device)?,
        vdpau_register_output_surface_nv: safe_gpa(
            gl,
            "glVDPAURegisterOutputSurfaceNV",
            &mut held_device,
        )?,
        vdpau_is_surface_nv: safe_gpa(gl, "glVDPAUIsSurfaceNV", &mut held_device)?,
        vdpau_unregister_surface_nv: safe_gpa(gl, "glVDPAUUnregisterSurfaceNV", &mut held_device)?,
        vdpau_get_surface_iv_nv: safe_gpa(gl, "glVDPAUGetSurfaceivNV", &mut held_device)?,
        vdpau_surface_access_nv: safe_gpa(gl, "glVDPAUSurfaceAccessNV", &mut held_device)?,
        vdpau_map_surfaces_nv: safe_gpa(gl, "glVDPAUMapSurfacesNV", &mut held_device)?,
        vdpau_unmap_surfaces_nv: safe_gpa(gl, "glVDPAUUnmapSurfacesNV", &mut held_device)?,
    };

    let dec_device = held_device.expect("device remains held after safe_gpa");

    gl.gl_vdpau_init_nv(device, vdp_gpa);
    let ret = gl.gl_get_error();
    if ret != GL_NO_ERROR {
        gl.msg_err(&format!("VDPAUInitNV failed: 0x{ret:x}"));
        vlc_decoder_device_release(dec_device);
        return Err(VlcError::Generic(format!("VDPAUInitNV failed: 0x{ret:x}")));
    }

    /* The pictures are uploaded upside-down */
    video_format_transform_by(&mut interop.fmt_out, VideoTransform::VFlip);

    interop.tex_target = GL_TEXTURE_2D;
    interop.fmt_out.i_chroma = VLC_CODEC_RGBA;
    interop.fmt_out.space = VideoColorSpace::Undef;

    interop.tex_count = 1;
    interop.texs[0] = VlcGlTexCfg {
        w: VlcRational::new(1, 1),
        h: VlcRational::new(1, 1),
        internal: GL_RGBA as GLint,
        format: GL_RGBA,
        type_: GL_UNSIGNED_BYTE,
    };

    interop.ops = Some(VlcGlInteropOps {
        update_textures: Some(tc_vdpau_gl_update),
        close: Some(close),
    });
    interop.priv_data = Some(ConverterSys {
        dec_device,
        gl: gl_procs,
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    const GL_INVALID_OPERATION: GLenum = 0x0502;
    const VDP_STATUS_ERROR: VdpStatus = 1;

    #[derive(Debug)]
    struct MockVdp {
        fail_gpa: bool,
        gpa_handle: VdpProcAddress,
    }

    impl VdpProvider for MockVdp {
        fn get_proc_address(
            &self,
            _device: VdpDevice,
            function_id: VdpFuncId,
        ) -> Result<VdpProcAddress, VdpStatus> {
            if self.fail_gpa || function_id != VDP_FUNC_ID_GET_PROC_ADDRESS {
                Err(VDP_STATUS_ERROR)
            } else {
                Ok(self.gpa_handle)
            }
        }
    }

    #[derive(Debug, Clone)]
    struct SurfaceEntry {
        vdp_surface: VdpOutputSurface,
        state: GLint,
        access: Option<GLenum>,
        textures: Vec<GLuint>,
    }

    struct MockGl {
        extensions: Vec<String>,
        missing_procs: HashSet<&'static str>,
        pending_error: GLenum,
        error_on_call: HashMap<&'static str, GLenum>,
        initialized_with: Option<(VdpDevice, VdpProcAddress)>,
        fini_called: bool,
        next_handle: GLvdpauSurfaceNV,
        surfaces: HashMap<GLvdpauSurfaceNV, SurfaceEntry>,
        errors_logged: Vec<String>,
        calls: Vec<&'static str>,
    }

    impl MockGl {
        fn new_full() -> Self {
            Self {
                extensions: vec![GL_NV_VDPAU_INTEROP_EXTENSION.to_string()],
                missing_procs: HashSet::new(),
                pending_error: GL_NO_ERROR,
                error_on_call: HashMap::new(),
                initialized_with: None,
                fini_called: false,
                next_handle: 100,
                surfaces: HashMap::new(),
                errors_logged: Vec::new(),
                calls: Vec::new(),
            }
        }

        fn record_call(&mut self, name: &'static str) {
            self.calls.push(name);
            if let Some(&err) = self.error_on_call.get(name) {
                self.pending_error = err;
            }
        }
    }

    impl VlcGlContext for MockGl {
        fn load_extensions(&self) -> Vec<String> {
            self.extensions.clone()
        }

        fn get_proc_address(&self, name: &'static str) -> Option<GlProcHandle> {
            if self.missing_procs.contains(name) {
                None
            } else {
                Some(GlProcHandle { name })
            }
        }

        fn msg_err(&mut self, msg: &str) {
            self.errors_logged.push(msg.to_string());
        }

        fn gl_get_error(&mut self) -> GLenum {
            let err = self.pending_error;
            self.pending_error = GL_NO_ERROR;
            err
        }

        fn gl_vdpau_init_nv(&mut self, vdp_device: VdpDevice, get_proc_address: VdpProcAddress) {
            self.initialized_with = Some((vdp_device, get_proc_address));
            self.record_call("VDPAUInitNV");
        }

        fn gl_vdpau_fini_nv(&mut self) {
            self.fini_called = true;
            self.record_call("VDPAUFiniNV");
        }

        fn gl_vdpau_register_output_surface_nv(
            &mut self,
            vdp_surface: VdpOutputSurface,
            target: GLenum,
            textures: &[GLuint],
        ) -> GLvdpauSurfaceNV {
            assert_eq!(target, GL_TEXTURE_2D);
            self.record_call("VDPAURegisterOutputSurfaceNV");
            let handle = self.next_handle;
            self.next_handle += 1;
            self.surfaces.insert(
                handle,
                SurfaceEntry {
                    vdp_surface,
                    state: GL_SURFACE_REGISTERED_NV,
                    access: None,
                    textures: textures.to_vec(),
                },
            );
            handle
        }

        fn gl_vdpau_is_surface_nv(&mut self, surface: GLvdpauSurfaceNV) -> GLboolean {
            self.record_call("VDPAUIsSurfaceNV");
            if self.surfaces.contains_key(&surface) {
                GL_TRUE
            } else {
                GL_FALSE
            }
        }

        fn gl_vdpau_unregister_surface_nv(&mut self, surface: GLvdpauSurfaceNV) {
            self.surfaces.remove(&surface);
            self.record_call("VDPAUUnregisterSurfaceNV");
        }

        fn gl_vdpau_get_surface_iv_nv(
            &mut self,
            surface: GLvdpauSurfaceNV,
            pname: GLenum,
            values: &mut [GLint],
        ) -> GLsizei {
            self.record_call("VDPAUGetSurfaceivNV");
            if pname == GL_SURFACE_STATE_NV {
                if let Some(entry) = self.surfaces.get(&surface) {
                    if !values.is_empty() {
                        values[0] = entry.state;
                        return 1;
                    }
                }
            }
            0
        }

        fn gl_vdpau_surface_access_nv(&mut self, surface: GLvdpauSurfaceNV, access: GLenum) {
            if let Some(entry) = self.surfaces.get_mut(&surface) {
                entry.access = Some(access);
            }
            self.record_call("VDPAUSurfaceAccessNV");
        }

        fn gl_vdpau_map_surfaces_nv(&mut self, surfaces: &[GLvdpauSurfaceNV]) {
            for &s in surfaces {
                if let Some(entry) = self.surfaces.get_mut(&s) {
                    entry.state = GL_SURFACE_MAPPED_NV;
                }
            }
            self.record_call("VDPAUMapSurfacesNV");
        }

        fn gl_vdpau_unmap_surfaces_nv(&mut self, surfaces: &[GLvdpauSurfaceNV]) {
            for &s in surfaces {
                if let Some(entry) = self.surfaces.get_mut(&s) {
                    entry.state = GL_SURFACE_REGISTERED_NV;
                }
            }
            self.record_call("VDPAUUnmapSurfacesNV");
        }
    }

    fn make_vdpau_context(fail_gpa: bool) -> (VlcDecoderDevice, VlcVideoContext) {
        let vdp = Arc::new(MockVdp {
            fail_gpa,
            gpa_handle: 0xDEAD_BEEF,
        });
        let dev = VlcDecoderDevice::new_vdpau(vdp, 7);
        let vctx = VlcVideoContext::new(dev.clone());
        (dev, vctx)
    }

    fn base_video_format(chroma: VlcFourcc) -> VideoFormat {
        VideoFormat {
            i_chroma: chroma,
            i_width: 1920,
            i_height: 1080,
            i_visible_width: 1920,
            i_visible_height: 1080,
            i_x_offset: 0,
            i_y_offset: 0,
            i_sar_num: 1,
            i_sar_den: 1,
            orientation: VideoOrientation::NORMAL,
            space: VideoColorSpace::Bt709,
        }
    }

    #[test]
    fn open_configures_vdpau_interop_and_close_releases_device() {
        let (dev, vctx) = make_vdpau_context(false);
        assert_eq!(dev.ref_count(), 1);

        let mut interop = VlcGlInterop::new(
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            Some(vctx),
        );
        let mut gl = MockGl::new_full();

        open(&mut interop, &mut gl).expect("open should succeed");

        assert_eq!(dev.ref_count(), 2);
        assert_eq!(interop.fmt_in.i_chroma, VLC_CODEC_VDPAU_OUTPUT);
        assert_eq!(interop.tex_target, GL_TEXTURE_2D);
        assert_eq!(interop.fmt_out.i_chroma, VLC_CODEC_RGBA);
        assert_eq!(interop.fmt_out.space, VideoColorSpace::Undef);
        assert_eq!(interop.fmt_out.orientation, VideoOrientation::VFLIPPED);
        assert_eq!(interop.tex_count, 1);
        assert_eq!(
            interop.texs[0],
            VlcGlTexCfg {
                w: VlcRational::new(1, 1),
                h: VlcRational::new(1, 1),
                internal: GL_RGBA as GLint,
                format: GL_RGBA,
                type_: GL_UNSIGNED_BYTE,
            }
        );
        assert_eq!(gl.initialized_with, Some((7, 0xDEAD_BEEF)));
        assert!(interop.ops.and_then(|o| o.update_textures).is_some());
        assert!(interop.ops.and_then(|o| o.close).is_some());
        assert_eq!(module_descriptor().capability, "glinterop");
        assert_eq!(module_descriptor().priority, 2);
        assert_eq!(module_descriptor().shortcuts, &["vdpau"]);

        close(&mut interop, &mut gl).expect("close should succeed");
        assert!(gl.fini_called);
        assert!(interop.priv_data.is_none());
        assert!(interop.ops.is_none());
        assert_eq!(dev.ref_count(), 1);
    }

    #[test]
    fn tc_vdpau_gl_update_registers_maps_and_remaps_surfaces() {
        let (_dev, vctx) = make_vdpau_context(false);
        let mut interop = VlcGlInterop::new(
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            Some(vctx.clone()),
        );
        let mut gl = MockGl::new_full();
        open(&mut interop, &mut gl).unwrap();
        gl.calls.clear();

        let mut pic = VlcPicture {
            p_sys: Some(VlcVdpOutputSurface::new(42, Some(vctx))),
        };
        tc_vdpau_gl_update(&interop, &[9], &[], &[], &mut pic, &[], &mut gl)
            .expect("first update should register and map");

        let first_handle = pic.p_sys.as_ref().unwrap().gl_nv_surface;
        assert_eq!(first_handle, 100);
        let entry = gl.surfaces.get(&first_handle).unwrap();
        assert_eq!(entry.vdp_surface, 42);
        assert_eq!(entry.state, GL_SURFACE_MAPPED_NV);
        assert_eq!(entry.access, Some(GL_READ_ONLY));
        assert_eq!(entry.textures, vec![9]);
        assert_eq!(
            gl.calls,
            vec![
                "VDPAURegisterOutputSurfaceNV",
                "VDPAUSurfaceAccessNV",
                "VDPAUMapSurfacesNV"
            ]
        );

        gl.calls.clear();
        pic.p_sys.as_mut().unwrap().surface = 43;
        tc_vdpau_gl_update(&interop, &[9], &[], &[], &mut pic, &[], &mut gl)
            .expect("second update should unmap, unregister, and remap");

        let second_handle = pic.p_sys.as_ref().unwrap().gl_nv_surface;
        assert_eq!(second_handle, 101);
        assert!(!gl.surfaces.contains_key(&first_handle));
        assert_eq!(gl.surfaces.get(&second_handle).unwrap().vdp_surface, 43);
        assert_eq!(
            gl.calls,
            vec![
                "VDPAUIsSurfaceNV",
                "VDPAUGetSurfaceivNV",
                "VDPAUUnmapSurfacesNV",
                "VDPAUUnregisterSurfaceNV",
                "VDPAURegisterOutputSurfaceNV",
                "VDPAUSurfaceAccessNV",
                "VDPAUMapSurfacesNV",
            ]
        );

        close(&mut interop, &mut gl).unwrap();
    }

    #[test]
    fn open_failure_paths_always_release_decoder_device() {
        let mut gl = MockGl::new_full();

        // 1. Missing video context.
        let mut no_vctx = VlcGlInterop::new(
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            None,
        );
        assert!(open(&mut no_vctx, &mut gl).is_err());

        // 2. Wrong input chroma.
        let (dev, vctx) = make_vdpau_context(false);
        let mut bad_chroma = VlcGlInterop::new(
            base_video_format(VLC_CODEC_RGBA),
            base_video_format(VLC_CODEC_RGBA),
            Some(vctx),
        );
        assert!(open(&mut bad_chroma, &mut gl).is_err());
        assert_eq!(dev.ref_count(), 1);

        // 3. Missing GL_NV_vdpau_interop extension.
        let (dev, vctx) = make_vdpau_context(false);
        let mut no_ext_gl = MockGl::new_full();
        no_ext_gl.extensions.clear();
        let mut interop = VlcGlInterop::new(
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            Some(vctx),
        );
        assert!(open(&mut interop, &mut no_ext_gl).is_err());
        assert_eq!(dev.ref_count(), 1);

        // 4. vdp_get_proc_address failure.
        let (dev, vctx) = make_vdpau_context(true);
        let mut interop = VlcGlInterop::new(
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            Some(vctx),
        );
        assert!(open(&mut interop, &mut gl).is_err());
        assert_eq!(dev.ref_count(), 1);

        // 5. Missing GL proc via SAFE_GPA.
        let (dev, vctx) = make_vdpau_context(false);
        let mut missing_gpa_gl = MockGl::new_full();
        missing_gpa_gl.missing_procs.insert("glVDPAUMapSurfacesNV");
        let mut interop = VlcGlInterop::new(
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            Some(vctx),
        );
        assert!(open(&mut interop, &mut missing_gpa_gl).is_err());
        assert_eq!(dev.ref_count(), 1);

        // 6. VDPAUInitNV GL error.
        let (dev, vctx) = make_vdpau_context(false);
        let mut err_init_gl = MockGl::new_full();
        err_init_gl
            .error_on_call
            .insert("VDPAUInitNV", GL_INVALID_OPERATION);
        let mut interop = VlcGlInterop::new(
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            Some(vctx),
        );
        assert!(open(&mut interop, &mut err_init_gl).is_err());
        assert_eq!(dev.ref_count(), 1);
        assert_eq!(err_init_gl.errors_logged, vec!["VDPAUInitNV failed: 0x502"]);
    }

    #[test]
    fn interop_call_logs_and_returns_error_on_gl_failure() {
        let (_dev, vctx) = make_vdpau_context(false);
        let mut interop = VlcGlInterop::new(
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            base_video_format(VLC_CODEC_VDPAU_VIDEO),
            Some(vctx.clone()),
        );
        let mut gl = MockGl::new_full();
        open(&mut interop, &mut gl).unwrap();

        gl.error_on_call
            .insert("VDPAUMapSurfacesNV", GL_INVALID_OPERATION);

        let mut pic = VlcPicture {
            p_sys: Some(VlcVdpOutputSurface::new(55, Some(vctx))),
        };
        let res = tc_vdpau_gl_update(&interop, &[3], &[], &[], &mut pic, &[], &mut gl);
        assert!(res.is_err());
        assert_eq!(
            gl.errors_logged,
            vec!["VDPAUMapSurfacesNV failed: 0x502"]
        );

        close(&mut interop, &mut gl).unwrap();
    }
}
