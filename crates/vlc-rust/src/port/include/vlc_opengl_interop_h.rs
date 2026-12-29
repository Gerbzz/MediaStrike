//! Pure-Rust port of `videolan/vlc` [`include/vlc_opengl_interop.h`](https://code.videolan.org/videolan/vlc/-/blob/master/include/vlc_opengl_interop.h):
//! VLC `picture_t` to OpenGL texture interop API.
//!
//! Copyright (C) 2019-2022 Videolabs
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Maximum number of planes for a picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Identity 2x3 column-major texture coordinate transform matrix.
pub const IDENTITY_TRANSFORM_MATRIX: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Applies a 2x3 column-major homogeneous transform matrix to normalized
/// texture coordinates `(s, t)` (`(s, t, 1)` -> `(s', t')`).
///
/// The matrix layout `[m0, m1, m2, m3, m4, m5]` stores columns `[m0, m1]`,
/// `[m2, m3]`, and `[m4, m5]`, yielding:
/// - `s' = m0 * s + m2 * t + m4`
/// - `t' = m1 * s + m3 * t + m5`
pub fn apply_transform_matrix(matrix: &[f32; 6], s: f32, t: f32) -> (f32, f32) {
    let sp = matrix[0] * s + matrix[2] * t + matrix[4];
    let tp = matrix[1] * s + matrix[3] * t + matrix[5];
    (sp, tp)
}

/// Lightweight VLC object header (`vlc_object_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcObject {
    pub type_name: String,
    pub id: u64,
    pub flags: u32,
}

/// Lightweight VLC module descriptor (`module_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcModule {
    pub name: String,
    pub capability: String,
    pub score: i32,
}

/// OpenGL API flavor for `vlc_gl_t`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum VlcGlApiType {
    #[default]
    OpenGl,
    OpenGlEs2,
}

/// Lightweight OpenGL context handle (`vlc_gl_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcGl {
    pub api_type: VlcGlApiType,
    pub ext: u32,
    pub width: u32,
    pub height: u32,
}

/// Hardware video decoder context type (`enum vlc_video_context_type`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum VlcVideoContextType {
    Vaapi = 1,
    Vdpau = 2,
    Dxva2 = 3,
    D3d11va = 4,
    AWindow = 5,
    Nvdec = 6,
    Cvpx = 7,
    Mmal = 8,
    GstDecode = 9,
}

/// Decoder video context (`struct vlc_video_context`).
#[derive(Debug)]
pub struct VlcVideoContext {
    pub context_type: VlcVideoContextType,
    pub private_data: Option<Box<dyn Any + Send + Sync>>,
}

impl VlcVideoContext {
    /// Creates a new video context with optional private backend payload.
    pub fn new(
        context_type: VlcVideoContextType,
        private_data: Option<Box<dyn Any + Send + Sync>>,
    ) -> Self {
        Self {
            context_type,
            private_data,
        }
    }

    /// Downcasts the typed private payload if present and matching `T`.
    pub fn private_as<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.private_data.as_deref()?.downcast_ref::<T>()
    }
}

/// Video picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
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

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Fcc1953 = 6,
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    SmpteSt2084 = 6,
    Smpte240 = 7,
    Hlg = 8,
}

/// Video YCbCr color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

/// Video chroma sample location (`video_chroma_location_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum VideoChromaLocation {
    #[default]
    Undef = 0,
    Left = 1,
    Center = 2,
    TopLeft = 3,
    TopCenter = 4,
    BottomLeft = 5,
    BottomCenter = 6,
}

/// Video color sample range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full = 1,
    Limited = 2,
}

/// Stereoscopic multiview mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum VideoMultiviewMode {
    #[default]
    Mode2d = 0,
    StereoSbs = 1,
    StereoTb = 2,
    StereoRow = 3,
    StereoCol = 4,
    StereoFrame = 5,
    StereoCheckerboard = 6,
}

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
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
    pub orientation: VideoOrientation,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub chroma_location: VideoChromaLocation,
    pub multiview_mode: VideoMultiviewMode,
    pub b_multiview_right_eye_first: bool,
    pub projection_mode: VideoProjectionMode,
    pub i_cubemap_padding: u32,
}

impl VideoFormat {
    /// Initializes a `VideoFormat` with the given chroma (`video_format_Init`).
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            i_chroma: chroma,
            ..Self::default()
        }
    }

    /// Returns the effective visible `(width, height)`, falling back to full
    /// coded dimensions when visible dimensions are zero.
    pub fn effective_visible_size(&self) -> (u32, u32) {
        let w = if self.i_visible_width > 0 {
            self.i_visible_width
        } else {
            self.i_width
        };
        let h = if self.i_visible_height > 0 {
            self.i_visible_height
        } else {
            self.i_height
        };
        (w, h)
    }
}

/// Planar graphic buffer (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub i_lines: usize,
    pub i_pitch: usize,
    pub i_pixel_pitch: usize,
    pub i_visible_lines: usize,
    pub i_visible_pitch: usize,
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_still: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u32,
    pub context: Option<Arc<dyn Any + Send + Sync>>,
}

impl Picture {
    /// Creates a new `Picture` with the specified `VideoFormat`.
    pub fn new(format: VideoFormat) -> Self {
        Self {
            format,
            planes: Vec::new(),
            date: VLC_TICK_INVALID,
            b_force: false,
            b_still: false,
            b_progressive: true,
            b_top_field_first: false,
            i_nb_fields: 2,
            context: None,
        }
    }
}

/// Per-plane OpenGL texture configuration (`struct vlc_gl_tex_cfg`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct VlcGlTexCfg {
    /// Texture horizontal scale factor (cannot be 0).
    /// In 4:2:0, `1/1` for the Y texture and `1/2` for the UV texture(s).
    pub w: VlcRational,
    /// Texture vertical scale factor (cannot be 0).
    /// In 4:2:0, `1/1` for the Y texture and `1/2` for the UV texture(s).
    pub h: VlcRational,
    /// OpenGL internal texture format (e.g. `GL_R8`, `GL_RG8`, `GL_RGBA8`).
    pub internal: i32,
    /// OpenGL pixel data format (e.g. `GL_RED`, `GL_RG`, `GL_RGBA`).
    pub format: u32,
    /// OpenGL pixel component type (`type` field in C, e.g. `GL_UNSIGNED_BYTE`).
    pub tex_type: u32,
}

impl Default for VlcGlTexCfg {
    fn default() -> Self {
        Self {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 1),
            internal: 0,
            format: 0,
            tex_type: 0,
        }
    }
}

impl VlcGlTexCfg {
    /// Creates a validated texture configuration, rejecting zero scale factors.
    pub fn new(
        w: VlcRational,
        h: VlcRational,
        internal: i32,
        format: u32,
        tex_type: u32,
    ) -> VlcResult<Self> {
        let cfg = Self {
            w,
            h,
            internal,
            format,
            tex_type,
        };
        if !cfg.has_valid_scale() {
            return Err(VlcError::InvalidArg(
                "texture scale factors w and h must be non-zero".into(),
            ));
        }
        Ok(cfg)
    }

    /// Returns `true` when both `w` and `h` rational scale factors are non-zero.
    pub fn has_valid_scale(&self) -> bool {
        self.w.num != 0 && self.w.den != 0 && self.h.num != 0 && self.h.den != 0
    }

    /// Scales picture `(width, height)` by `self.w` and `self.h`.
    pub fn scale_dimensions(&self, width: u32, height: u32) -> VlcResult<(i32, i32)> {
        if !self.has_valid_scale() {
            return Err(VlcError::InvalidArg(
                "cannot scale texture dimensions with zero rational factor".into(),
            ));
        }
        let tex_w = (u64::from(width) * u64::from(self.w.num)) / u64::from(self.w.den);
        let tex_h = (u64::from(height) * u64::from(self.h.num)) / u64::from(self.h.den);
        let tex_w_i32 = i32::try_from(tex_w)
            .map_err(|_| VlcError::InvalidArg("scaled texture width overflows i32".into()))?;
        let tex_h_i32 = i32::try_from(tex_h)
            .map_err(|_| VlcError::InvalidArg("scaled texture height overflows i32".into()))?;
        Ok((tex_w_i32, tex_h_i32))
    }
}

/// Operations implemented by an OpenGL picture-to-texture interop converter
/// (`struct vlc_gl_interop_ops`).
pub trait VlcGlInteropOps: Send + Sync {
    /// Allocates data for bound textures.
    ///
    /// Optional; software converters typically call `glTexImage2D()` here.
    /// Not invoked by [`VlcGlInterop::allocate_textures`] when
    /// `interop.handle_texs_gen` is `true`.
    fn allocate_textures(
        &self,
        _interop: &VlcGlInterop,
        _textures: &mut [u32],
        _tex_width: &[i32],
        _tex_height: &[i32],
    ) -> VlcResult<()> {
        Ok(())
    }

    /// Deallocates data for bound textures before deleting texture names.
    fn deallocate_textures(&self, _interop: &VlcGlInterop, _textures: &mut [u32]) {}

    /// Uploads every plane of `pic` into `textures` (mandatory in C; cannot be NULL).
    fn update_textures(
        &self,
        interop: &VlcGlInterop,
        textures: &[u32],
        tex_width: &[i32],
        tex_height: &[i32],
        pic: &mut Picture,
        plane_offsets: Option<&[usize]>,
    ) -> VlcResult<()>;

    /// Retrieves an optional 2x3 column-major texture coordinate transform matrix.
    fn get_transform_matrix(&self, _interop: &VlcGlInterop) -> Option<[f32; 6]> {
        None
    }

    /// Called before the interop instance is destroyed.
    fn close(&mut self, _interop: &mut VlcGlInterop) {}
}

pub type AllocateTexturesFn =
    Box<dyn Fn(&VlcGlInterop, &mut [u32], &[i32], &[i32]) -> VlcResult<()> + Send + Sync>;
pub type DeallocateTexturesFn = Box<dyn Fn(&VlcGlInterop, &mut [u32]) + Send + Sync>;
pub type UpdateTexturesFn = Box<
    dyn Fn(&VlcGlInterop, &[u32], &[i32], &[i32], &mut Picture, Option<&[usize]>) -> VlcResult<()>
        + Send
        + Sync,
>;
pub type GetTransformMatrixFn = Box<dyn Fn(&VlcGlInterop) -> Option<[f32; 6]> + Send + Sync>;
pub type CloseInteropFn = Box<dyn FnMut(&mut VlcGlInterop) + Send + Sync>;

/// Function-table adapter matching `struct vlc_gl_interop_ops` callback slots.
pub struct VlcGlInteropOpsTable {
    pub allocate_textures: Option<AllocateTexturesFn>,
    pub deallocate_textures: Option<DeallocateTexturesFn>,
    pub update_textures: UpdateTexturesFn,
    pub get_transform_matrix: Option<GetTransformMatrixFn>,
    pub close: Option<CloseInteropFn>,
}

impl fmt::Debug for VlcGlInteropOpsTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlInteropOpsTable")
            .field("has_allocate_textures", &self.allocate_textures.is_some())
            .field("has_deallocate_textures", &self.deallocate_textures.is_some())
            .field("has_update_textures", &true)
            .field("has_get_transform_matrix", &self.get_transform_matrix.is_some())
            .field("has_close", &self.close.is_some())
            .finish()
    }
}

impl VlcGlInteropOpsTable {
    /// Creates a minimal callback table with the required `update_textures` callback.
    pub fn new(update_textures: UpdateTexturesFn) -> Self {
        Self {
            allocate_textures: None,
            deallocate_textures: None,
            update_textures,
            get_transform_matrix: None,
            close: None,
        }
    }
}

impl VlcGlInteropOps for VlcGlInteropOpsTable {
    fn allocate_textures(
        &self,
        interop: &VlcGlInterop,
        textures: &mut [u32],
        tex_width: &[i32],
        tex_height: &[i32],
    ) -> VlcResult<()> {
        if let Some(cb) = &self.allocate_textures {
            cb(interop, textures, tex_width, tex_height)
        } else {
            Ok(())
        }
    }

    fn deallocate_textures(&self, interop: &VlcGlInterop, textures: &mut [u32]) {
        if let Some(cb) = &self.deallocate_textures {
            cb(interop, textures);
        }
    }

    fn update_textures(
        &self,
        interop: &VlcGlInterop,
        textures: &[u32],
        tex_width: &[i32],
        tex_height: &[i32],
        pic: &mut Picture,
        plane_offsets: Option<&[usize]>,
    ) -> VlcResult<()> {
        (self.update_textures)(interop, textures, tex_width, tex_height, pic, plane_offsets)
    }

    fn get_transform_matrix(&self, interop: &VlcGlInterop) -> Option<[f32; 6]> {
        self.get_transform_matrix
            .as_ref()
            .and_then(|cb| cb(interop))
    }

    fn close(&mut self, interop: &mut VlcGlInterop) {
        if let Some(cb) = &mut self.close {
            cb(interop);
        }
    }
}

/// Callback type for querying OpenGL texture format byte/component size
/// (`interop->get_tex_format_size`).
pub type GetTexFormatSizeFn =
    Arc<dyn Fn(&mut VlcGlInterop, u32, u32, i32, u32) -> VlcResult<i32> + Send + Sync>;

/// Activation function for OpenGL interop implementations (`vlc_gl_interop_probe`).
pub type VlcGlInteropProbe = fn(&mut VlcGlInterop) -> VlcResult<()>;

/// OpenGL picture-to-texture interop instance (`struct vlc_gl_interop`).
pub struct VlcGlInterop {
    pub obj: VlcObject,
    pub module: Option<VlcModule>,
    pub gl: Option<VlcGl>,
    pub tex_target: u32,

    /// Input format of pictures received from the core.
    /// May be modified during module open to request changes from the core.
    pub fmt_in: VideoFormat,

    /// Output format exposed by the interop to the sampler.
    pub fmt_out: VideoFormat,

    /// Optional decoder video context set by the caller.
    pub vctx: Option<Arc<VlcVideoContext>>,

    /// Set to `true` if textures are generated from `update_textures()`.
    pub handle_texs_gen: bool,

    /// Per-plane texture configurations initialized by the interop.
    pub texs: [VlcGlTexCfg; PICTURE_PLANE_MAX],

    /// Number of active entries in `texs` (must be `<= PICTURE_PLANE_MAX`).
    pub tex_count: usize,

    /// Optional converter-private state.
    pub priv_data: Option<Box<dyn Any + Send + Sync>>,

    /// Interop operations implementation.
    pub ops: Option<Box<dyn VlcGlInteropOps>>,

    /// Host-provided callback avoiding direct linking against `GetTexFormatSize()`.
    pub get_tex_format_size: Option<GetTexFormatSizeFn>,
}

impl fmt::Debug for VlcGlInterop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlInterop")
            .field("obj", &self.obj)
            .field("module", &self.module)
            .field("gl", &self.gl)
            .field("tex_target", &self.tex_target)
            .field("fmt_in", &self.fmt_in)
            .field("fmt_out", &self.fmt_out)
            .field("has_vctx", &self.vctx.is_some())
            .field("handle_texs_gen", &self.handle_texs_gen)
            .field("tex_count", &self.tex_count)
            .field("has_priv_data", &self.priv_data.is_some())
            .field("has_ops", &self.ops.is_some())
            .field("has_get_tex_format_size", &self.get_tex_format_size.is_some())
            .finish()
    }
}

impl VlcGlInterop {
    /// Creates a new `VlcGlInterop` with `fmt_in` and `fmt_out` initialized from `fmt_in`.
    pub fn new(tex_target: u32, fmt_in: VideoFormat) -> Self {
        Self {
            obj: VlcObject::default(),
            module: None,
            gl: None,
            tex_target,
            fmt_out: fmt_in.clone(),
            fmt_in,
            vctx: None,
            handle_texs_gen: false,
            texs: [VlcGlTexCfg::default(); PICTURE_PLANE_MAX],
            tex_count: 0,
            priv_data: None,
            ops: None,
            get_tex_format_size: None,
        }
    }

    /// Returns the active slice of configured texture descriptors (`&texs[..tex_count]`).
    pub fn active_texs(&self) -> VlcResult<&[VlcGlTexCfg]> {
        if self.tex_count > PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "tex_count ({}) exceeds PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})",
                self.tex_count
            )));
        }
        Ok(&self.texs[..self.tex_count])
    }

    /// Validates structural invariants required after interop initialization.
    pub fn validate(&self) -> VlcResult<()> {
        if self.ops.is_none() {
            return Err(VlcError::InvalidArg(
                "vlc_gl_interop ops must not be empty".into(),
            ));
        }
        let texs = self.active_texs()?;
        for (idx, tex) in texs.iter().enumerate() {
            if !tex.has_valid_scale() {
                return Err(VlcError::InvalidArg(format!(
                    "texs[{idx}] has zero scale factor"
                )));
            }
        }
        Ok(())
    }

    /// Computes scaled `(width, height)` for plane `tex_idx` from `fmt_out`.
    pub fn compute_texture_dimensions(&self, tex_idx: usize) -> VlcResult<(i32, i32)> {
        let texs = self.active_texs()?;
        let cfg = texs.get(tex_idx).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "texture index {tex_idx} out of bounds for tex_count {}",
                self.tex_count
            ))
        })?;
        let (vis_w, vis_h) = self.fmt_out.effective_visible_size();
        cfg.scale_dimensions(vis_w, vis_h)
    }

    /// Dispatches `ops.allocate_textures` unless `handle_texs_gen` is `true`.
    pub fn allocate_textures(
        &self,
        textures: &mut [u32],
        tex_width: &[i32],
        tex_height: &[i32],
    ) -> VlcResult<()> {
        if self.handle_texs_gen {
            return Ok(());
        }
        self.validate_plane_slices(textures.len(), tex_width.len(), tex_height.len(), None)?;
        if let Some(ops) = self.ops.as_deref() {
            ops.allocate_textures(self, textures, tex_width, tex_height)
        } else {
            Ok(())
        }
    }

    /// Dispatches `ops.deallocate_textures` if `ops` is present.
    pub fn deallocate_textures(&self, textures: &mut [u32]) {
        if let Some(ops) = self.ops.as_deref() {
            ops.deallocate_textures(self, textures);
        }
    }

    /// Dispatches `ops.update_textures` (mandatory callback).
    pub fn update_textures(
        &self,
        textures: &[u32],
        tex_width: &[i32],
        tex_height: &[i32],
        pic: &mut Picture,
        plane_offsets: Option<&[usize]>,
    ) -> VlcResult<()> {
        self.validate_plane_slices(
            textures.len(),
            tex_width.len(),
            tex_height.len(),
            plane_offsets.map(<[usize]>::len),
        )?;
        let ops = self.ops.as_deref().ok_or_else(|| {
            VlcError::InvalidArg("vlc_gl_interop ops (update_textures) must not be empty".into())
        })?;
        ops.update_textures(self, textures, tex_width, tex_height, pic, plane_offsets)
    }

    /// Returns the optional 2x3 column-major texture coordinate transform matrix.
    pub fn get_transform_matrix(&self) -> Option<[f32; 6]> {
        self.ops
            .as_deref()
            .and_then(|ops| ops.get_transform_matrix(self))
    }

    /// Invokes `ops.close` before destruction, taking ownership of `ops` so the
    /// callback receives `&mut VlcGlInterop` without aliasing.
    pub fn close(&mut self) {
        if let Some(mut ops) = self.ops.take() {
            ops.close(self);
        }
    }

    /// Invokes `get_tex_format_size` (`vlc_gl_interop_GetTexFormatSize`).
    pub fn get_tex_format_size(
        &mut self,
        target: u32,
        format: u32,
        internal: i32,
        tex_type: u32,
    ) -> VlcResult<i32> {
        let cb = self.get_tex_format_size.as_ref().cloned().ok_or_else(|| {
            VlcError::Unsupported("get_tex_format_size callback is not configured".into())
        })?;
        cb(self, target, format, internal, tex_type)
    }

    fn validate_plane_slices(
        &self,
        textures_len: usize,
        width_len: usize,
        height_len: usize,
        offsets_len: Option<usize>,
    ) -> VlcResult<()> {
        let _ = self.active_texs()?;
        if textures_len < self.tex_count
            || width_len < self.tex_count
            || height_len < self.tex_count
        {
            return Err(VlcError::InvalidArg(format!(
                "plane array lengths ({textures_len}, {width_len}, {height_len}) must be >= tex_count ({})",
                self.tex_count
            )));
        }
        if let Some(len) = offsets_len {
            if len < self.tex_count {
                return Err(VlcError::InvalidArg(format!(
                    "plane_offsets length ({len}) must be >= tex_count ({})",
                    self.tex_count
                )));
            }
        }
        Ok(())
    }
}

/// Inline wrapper mirroring `vlc_gl_interop_GetTexFormatSize` from `vlc_opengl_interop.h`.
pub fn vlc_gl_interop_get_tex_format_size(
    interop: &mut VlcGlInterop,
    target: u32,
    format: u32,
    internal: i32,
    tex_type: u32,
) -> VlcResult<i32> {
    interop.get_tex_format_size(target, format, internal, tex_type)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    struct DummyYuvInterop {
        allocated: Arc<AtomicUsize>,
        deallocated: Arc<AtomicUsize>,
        updated: Arc<AtomicUsize>,
        closed: Arc<AtomicBool>,
        transform: Option<[f32; 6]>,
    }

    impl VlcGlInteropOps for DummyYuvInterop {
        fn allocate_textures(
            &self,
            _interop: &VlcGlInterop,
            textures: &mut [u32],
            _tex_width: &[i32],
            _tex_height: &[i32],
        ) -> VlcResult<()> {
            self.allocated.fetch_add(textures.len(), Ordering::SeqCst);
            Ok(())
        }

        fn deallocate_textures(&self, _interop: &VlcGlInterop, textures: &mut [u32]) {
            self.deallocated.fetch_add(textures.len(), Ordering::SeqCst);
        }

        fn update_textures(
            &self,
            interop: &VlcGlInterop,
            textures: &[u32],
            _tex_width: &[i32],
            _tex_height: &[i32],
            pic: &mut Picture,
            _plane_offsets: Option<&[usize]>,
        ) -> VlcResult<()> {
            if textures.len() < interop.tex_count || pic.planes.len() < interop.tex_count {
                return Err(VlcError::InvalidArg("insufficient planes".into()));
            }
            self.updated.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn get_transform_matrix(&self, _interop: &VlcGlInterop) -> Option<[f32; 6]> {
            self.transform
        }

        fn close(&mut self, interop: &mut VlcGlInterop) {
            self.closed.store(true, Ordering::SeqCst);
            interop.priv_data = None;
        }
    }

    #[test]
    fn test_tex_cfg_scaling_and_zero_rejection() {
        let y_cfg = VlcGlTexCfg::new(
            VlcRational::new(1, 1),
            VlcRational::new(1, 1),
            0x8229, // GL_R8
            0x1903, // GL_RED
            0x1401, // GL_UNSIGNED_BYTE
        )
        .unwrap();
        let uv_cfg = VlcGlTexCfg::new(
            VlcRational::new(1, 2),
            VlcRational::new(1, 2),
            0x8229,
            0x1903,
            0x1401,
        )
        .unwrap();

        assert_eq!(y_cfg.scale_dimensions(1920, 1080).unwrap(), (1920, 1080));
        assert_eq!(uv_cfg.scale_dimensions(1920, 1080).unwrap(), (960, 540));

        let invalid = VlcGlTexCfg::new(
            VlcRational::new(0, 1),
            VlcRational::new(1, 1),
            0,
            0,
            0,
        );
        assert!(matches!(invalid, Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn test_transform_matrix_column_major_mapping() {
        // Identity mapping preserves coordinates.
        assert_eq!(
            apply_transform_matrix(&IDENTITY_TRANSFORM_MATRIX, 0.25, 0.75),
            (0.25, 0.75)
        );

        // Vertical flip in column-major 2x3: s' = s, t' = -t + 1.
        let vflip = [1.0, 0.0, 0.0, -1.0, 0.0, 1.0];
        assert_eq!(apply_transform_matrix(&vflip, 0.3, 0.2), (0.3, 0.8));
        assert_eq!(apply_transform_matrix(&vflip, 0.0, 1.0), (0.0, 0.0));
    }

    #[test]
    fn test_interop_lifecycle_and_handle_texs_gen() {
        let mut fmt = VideoFormat::init(VlcFourcc::from_bytes(*b"I420"));
        fmt.i_width = 1280;
        fmt.i_height = 720;
        fmt.i_visible_width = 1280;
        fmt.i_visible_height = 720;

        let allocated = Arc::new(AtomicUsize::new(0));
        let deallocated = Arc::new(AtomicUsize::new(0));
        let updated = Arc::new(AtomicUsize::new(0));
        let closed = Arc::new(AtomicBool::new(false));

        let mut interop = VlcGlInterop::new(0x0DE1, fmt.clone());
        interop.tex_count = 3;
        interop.texs[0] = VlcGlTexCfg::new(
            VlcRational::new(1, 1),
            VlcRational::new(1, 1),
            0x8229,
            0x1903,
            0x1401,
        )
        .unwrap();
        interop.texs[1] = VlcGlTexCfg::new(
            VlcRational::new(1, 2),
            VlcRational::new(1, 2),
            0x8229,
            0x1903,
            0x1401,
        )
        .unwrap();
        interop.texs[2] = interop.texs[1];
        interop.priv_data = Some(Box::new(42u32));
        interop.ops = Some(Box::new(DummyYuvInterop {
            allocated: Arc::clone(&allocated),
            deallocated: Arc::clone(&deallocated),
            updated: Arc::clone(&updated),
            closed: Arc::clone(&closed),
            transform: Some(IDENTITY_TRANSFORM_MATRIX),
        }));

        assert!(interop.validate().is_ok());
        assert_eq!(interop.compute_texture_dimensions(0).unwrap(), (1280, 720));
        assert_eq!(interop.compute_texture_dimensions(1).unwrap(), (640, 360));

        let mut textures = [1u32, 2, 3];
        let widths = [1280, 640, 640];
        let heights = [720, 360, 360];

        // When handle_texs_gen is true, allocate_textures must be skipped.
        interop.handle_texs_gen = true;
        interop
            .allocate_textures(&mut textures, &widths, &heights)
            .unwrap();
        assert_eq!(allocated.load(Ordering::SeqCst), 0);

        // When handle_texs_gen is false, allocate_textures delegates to ops.
        interop.handle_texs_gen = false;
        interop
            .allocate_textures(&mut textures, &widths, &heights)
            .unwrap();
        assert_eq!(allocated.load(Ordering::SeqCst), 3);

        let mut pic = Picture::new(fmt);
        pic.planes = vec![PicturePlane::default(); 3];
        interop
            .update_textures(&textures, &widths, &heights, &mut pic, None)
            .unwrap();
        assert_eq!(updated.load(Ordering::SeqCst), 1);
        assert_eq!(
            interop.get_transform_matrix(),
            Some(IDENTITY_TRANSFORM_MATRIX)
        );

        interop.deallocate_textures(&mut textures);
        assert_eq!(deallocated.load(Ordering::SeqCst), 3);

        interop.close();
        assert!(closed.load(Ordering::SeqCst));
        assert!(interop.priv_data.is_none());
        assert!(interop.ops.is_none());
    }

    #[test]
    fn test_get_tex_format_size_and_validation_errors() {
        let mut interop = VlcGlInterop::new(0x0DE1, VideoFormat::default());
        assert!(matches!(
            vlc_gl_interop_get_tex_format_size(&mut interop, 0x0DE1, 0x1908, 0x8058, 0x1401),
            Err(VlcError::Unsupported(_))
        ));

        interop.get_tex_format_size = Some(Arc::new(|_interop, _target, format, _internal, ty| {
            // Simulate RGBA + UNSIGNED_BYTE = 4 bytes per pixel.
            if format == 0x1908 && ty == 0x1401 {
                Ok(4)
            } else {
                Err(VlcError::Unsupported("unknown GL format".into()))
            }
        }));

        let sz = vlc_gl_interop_get_tex_format_size(&mut interop, 0x0DE1, 0x1908, 0x8058, 0x1401)
            .unwrap();
        assert_eq!(sz, 4);

        // Missing ops fails validation.
        assert!(matches!(interop.validate(), Err(VlcError::InvalidArg(_))));

        // Exceeding PICTURE_PLANE_MAX fails active_texs().
        interop.tex_count = PICTURE_PLANE_MAX + 1;
        assert!(matches!(interop.active_texs(), Err(VlcError::InvalidArg(_))));
    }
}
