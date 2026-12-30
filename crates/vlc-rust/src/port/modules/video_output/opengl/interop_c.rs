//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/interop.c`.
//!
//! Copyright (C) 2019 Videolabs (upstream VLC `modules/video_output/opengl/interop.c`
//! and `interop.h` / `include/vlc_opengl_interop.h`).
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).

use crate::prelude::*;

/// Maximum number of picture planes supported by `VlcGlInterop`.
pub const PICTURE_PLANE_MAX: usize = 5;

/// Standard OpenGL constants used by `interop.c`.
pub const GL_NO_ERROR: u32 = 0;
pub const GL_LINEAR: i32 = 0x2601;
pub const GL_TEXTURE_2D: u32 = 0x0DE1;
pub const GL_TEXTURE_RECTANGLE: u32 = 0x84F5;
pub const GL_TEXTURE_EXTERNAL_OES: u32 = 0x8D65;
pub const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
pub const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
pub const GL_TEXTURE_WRAP_S: u32 = 0x2802;
pub const GL_TEXTURE_WRAP_T: u32 = 0x2803;
pub const GL_CLAMP_TO_EDGE: i32 = 0x812F;
pub const GL_RED: u32 = 0x1903;
pub const GL_RGBA: u32 = 0x1908;
pub const GL_LUMINANCE: u32 = 0x1909;
pub const GL_LUMINANCE_ALPHA: u32 = 0x190A;
pub const GL_BGRA: u32 = 0x80E1;
pub const GL_RG: u32 = 0x8227;
pub const GL_RED_INTEGER: u32 = 0x8D94;
pub const GL_TEXTURE_RED_SIZE: u32 = 0x805C;
pub const GL_TEXTURE_LUMINANCE_SIZE: u32 = 0x8060;

/// FourCC for 32-bit RGBA subpicture/video format (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// OpenGL scalar aliases matching `<GL/gl.h>`.
pub type GlEnum = u32;
pub type GlInt = i32;
pub type GlSizei = i32;
pub type GlUint = u32;
pub type GlFloat = f32;

/// Video format subset required by OpenGL interop (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub has_palette: bool,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self::init(VlcFourcc::default())
    }
}

impl VideoFormat {
    /// Initializes a `VideoFormat` for the given chroma (`video_format_Init`).
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            has_palette: false,
        }
    }
}

/// Chroma description metadata (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct VlcChromaDescription {
    pub plane_count: u32,
}

impl VlcChromaDescription {
    /// Returns `true` when the chroma represents an opaque hardware surface (`plane_count == 0`).
    pub const fn is_opaque(self) -> bool {
        self.plane_count == 0
    }
}

/// Video decoder context handle (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcVideoContext {
    pub id: u64,
    pub ref_count: u32,
}

impl VlcVideoContext {
    pub fn new(id: u64) -> Self {
        Self { id, ref_count: 1 }
    }

    /// Increments the reference count (`vlc_video_context_Hold`).
    pub fn hold(&mut self) {
        self.ref_count = self.ref_count.saturating_add(1);
    }

    /// Decrements the reference count (`vlc_video_context_Release`).
    pub fn release(&mut self) {
        self.ref_count = self.ref_count.saturating_sub(1);
    }
}

/// Per-plane texture configuration initialized by an interop module (`struct vlc_gl_tex_cfg`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct VlcGlTexCfg {
    pub w: VlcRational,
    pub h: VlcRational,
    pub internal: GlInt,
    pub format: GlEnum,
    pub tex_type: GlEnum,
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

/// Module probe request derived from chroma opacity or subpicture mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcGlModuleRequest {
    pub capability: &'static str,
    pub name: Option<String>,
    pub forced: bool,
}

/// OpenGL function table mirroring `OPENGL_VTABLE_F` in `struct vlc_gl_interop_private`.
pub trait VlcGlInteropVtable {
    fn delete_textures(&mut self, textures: &[GlUint]);
    fn gen_textures(&mut self, textures: &mut [GlUint]);
    fn bind_texture(&mut self, target: GlEnum, texture: GlUint);
    fn tex_image_2d(
        &mut self,
        target: GlEnum,
        level: GlInt,
        internal_format: GlInt,
        width: GlSizei,
        height: GlSizei,
        border: GlInt,
        format: GlEnum,
        tex_type: GlEnum,
    );
    fn tex_env_f(&mut self, target: GlEnum, pname: GlEnum, param: GlFloat);
    fn tex_parameter_f(&mut self, target: GlEnum, pname: GlEnum, param: GlFloat);
    fn tex_parameter_i(&mut self, target: GlEnum, pname: GlEnum, param: GlInt);
    fn get_error(&mut self) -> GlEnum;
    fn get_tex_level_parameter_iv(
        &mut self,
        target: GlEnum,
        level: GlInt,
        pname: GlEnum,
    ) -> Option<GlInt>;

    /// Returns `false` when `glGetTexLevelParameteriv` is unavailable (e.g., GLES2).
    fn has_get_tex_level_parameter_iv(&self) -> bool {
        true
    }
}

/// Operations implemented by an OpenGL interop backend (`struct vlc_gl_interop_ops`).
pub trait VlcGlInteropOps {
    /// Optional hook to allocate storage for bound textures (`allocate_textures`).
    fn allocate_textures(
        &mut self,
        _interop: &VlcGlInteropInfo,
        _textures: &[GlUint],
        _tex_width: &[GlSizei],
        _tex_height: &[GlSizei],
    ) -> VlcResult<()> {
        Ok(())
    }

    /// Optional hook called prior to `glDeleteTextures` (`deallocate_textures`).
    fn deallocate_textures(&mut self, _interop: &VlcGlInteropInfo, _textures: &[GlUint]) {}

    /// Uploads picture planes to OpenGL textures (`update_textures`).
    fn update_textures(
        &mut self,
        interop: &VlcGlInteropInfo,
        textures: &[GlUint],
        tex_width: &[GlSizei],
        tex_height: &[GlSizei],
        pic: &VlcFrame,
        plane_offsets: Option<&[usize]>,
    ) -> VlcResult<()>;

    /// Optional 2x3 column-major texture coordinate transform matrix (`get_transform_matrix`).
    fn get_transform_matrix(&self) -> Option<[f32; 6]> {
        None
    }

    /// Optional cleanup hook called before destroying the interop (`close`).
    fn close(&mut self) {}
}

/// Public interop state visible to backend operations (`struct vlc_gl_interop`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcGlInteropInfo {
    pub tex_target: GlEnum,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx: Option<VlcVideoContext>,
    pub handle_texs_gen: bool,
    pub texs: [VlcGlTexCfg; PICTURE_PLANE_MAX],
    pub tex_count: usize,
    pub loaded_module: Option<String>,
}

impl Default for VlcGlInteropInfo {
    fn default() -> Self {
        Self {
            tex_target: GL_TEXTURE_2D,
            fmt_in: VideoFormat::default(),
            fmt_out: VideoFormat::default(),
            vctx: None,
            handle_texs_gen: false,
            texs: [VlcGlTexCfg::default(); PICTURE_PLANE_MAX],
            tex_count: 0,
            loaded_module: None,
        }
    }
}

/// Pure-Rust OpenGL picture interop instance combining `struct vlc_gl_interop`
/// and `struct vlc_gl_interop_private`.
pub struct VlcGlInterop {
    pub info: VlcGlInteropInfo,
    gl: Box<dyn VlcGlInteropVtable>,
    ops: Option<Box<dyn VlcGlInteropOps>>,
    closed: bool,
}

impl VlcGlInterop {
    /// Creates a new OpenGL interop instance (`vlc_gl_interop_New`).
    ///
    /// Probes `"glinterop"` (forced, using `glinterop_name` and holding `context`)
    /// when `chroma_desc.plane_count == 0`, or `"opengl sw interop"` (non-forced)
    /// for software chromas.
    pub fn new<F>(
        gl: Box<dyn VlcGlInteropVtable>,
        context: Option<VlcVideoContext>,
        fmt: &VideoFormat,
        chroma_desc: Option<VlcChromaDescription>,
        glinterop_name: Option<&str>,
        probe: F,
    ) -> VlcResult<Self>
    where
        F: FnOnce(
            &mut Self,
            &VlcGlModuleRequest,
        ) -> VlcResult<(String, Box<dyn VlcGlInteropOps>)>,
    {
        let desc = chroma_desc.ok_or_else(|| {
            VlcError::Unsupported(format!("unknown chroma description for {}", fmt.chroma))
        })?;

        let mut fmt_in = fmt.clone();
        fmt_in.has_palette = false;
        let fmt_out = fmt_in.clone();

        let (vctx, req) = if desc.is_opaque() {
            let mut held_ctx = context.ok_or_else(|| {
                VlcError::InvalidArg(
                    "opaque chroma requires a valid VlcVideoContext".to_string(),
                )
            })?;
            held_ctx.hold();
            (
                Some(held_ctx),
                VlcGlModuleRequest {
                    capability: "glinterop",
                    name: glinterop_name.map(ToOwned::to_owned),
                    forced: true,
                },
            )
        } else {
            (
                None,
                VlcGlModuleRequest {
                    capability: "opengl sw interop",
                    name: None,
                    forced: false,
                },
            )
        };

        let mut interop = Self {
            info: VlcGlInteropInfo {
                fmt_in,
                fmt_out,
                vctx,
                ..VlcGlInteropInfo::default()
            },
            gl,
            ops: None,
            closed: false,
        };

        match probe(&mut interop, &req) {
            Ok((module_name, ops)) => {
                interop.info.loaded_module = Some(module_name);
                interop.ops = Some(ops);
                Ok(interop)
            }
            Err(err) => {
                if let Some(ctx) = interop.info.vctx.as_mut() {
                    ctx.release();
                }
                interop.info.vctx = None;
                interop.closed = true;
                Err(err)
            }
        }
    }

    /// Creates a software RGBA OpenGL interop instance for subpictures
    /// (`vlc_gl_interop_NewForSubpictures`).
    pub fn new_for_subpictures<F>(gl: Box<dyn VlcGlInteropVtable>, probe: F) -> VlcResult<Self>
    where
        F: FnOnce(
            &mut Self,
            &VlcGlModuleRequest,
        ) -> VlcResult<(String, Box<dyn VlcGlInteropOps>)>,
    {
        let fmt_in = VideoFormat::init(VLC_CODEC_RGBA);
        let fmt_out = fmt_in.clone();
        let req = VlcGlModuleRequest {
            capability: "opengl sw interop",
            name: Some("sw".to_string()),
            forced: true,
        };

        let mut interop = Self {
            info: VlcGlInteropInfo {
                fmt_in,
                fmt_out,
                ..VlcGlInteropInfo::default()
            },
            gl,
            ops: None,
            closed: false,
        };

        match probe(&mut interop, &req) {
            Ok((module_name, ops)) => {
                interop.info.loaded_module = Some(module_name);
                interop.ops = Some(ops);
                Ok(interop)
            }
            Err(err) => {
                interop.closed = true;
                Err(err)
            }
        }
    }

    /// Generates and configures OpenGL textures for each interop plane
    /// (`vlc_gl_interop_GenerateTextures`).
    ///
    /// If `ops.allocate_textures` fails, all generated textures are deleted
    /// and `textures` entries are zeroed before returning the error.
    pub fn generate_textures(
        &mut self,
        tex_width: &[GlSizei],
        tex_height: &[GlSizei],
        textures: &mut [GlUint],
    ) -> VlcResult<()> {
        let count = self.info.tex_count;
        if count > PICTURE_PLANE_MAX
            || textures.len() < count
            || tex_width.len() < count
            || tex_height.len() < count
        {
            return Err(VlcError::InvalidArg(format!(
                "invalid texture slice lengths for tex_count={count}"
            )));
        }

        let target = self.info.tex_target;
        self.gl.gen_textures(&mut textures[..count]);

        for &tex in &textures[..count] {
            self.gl.bind_texture(target, tex);
            self.gl
                .tex_parameter_i(target, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            self.gl
                .tex_parameter_i(target, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            self.gl
                .tex_parameter_i(target, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            self.gl
                .tex_parameter_i(target, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        }
        debug_assert_eq!(self.gl.get_error(), GL_NO_ERROR);

        if let Some(ops) = self.ops.as_mut() {
            if let Err(err) = ops.allocate_textures(
                &self.info,
                &textures[..count],
                &tex_width[..count],
                &tex_height[..count],
            ) {
                self.gl.delete_textures(&textures[..count]);
                textures[..count].fill(0);
                return Err(err);
            }
        }

        Ok(())
    }

    /// Deallocates and deletes OpenGL textures (`vlc_gl_interop_DeleteTextures`).
    pub fn delete_textures(&mut self, textures: &mut [GlUint]) {
        let count = self.info.tex_count.min(textures.len());
        if let Some(ops) = self.ops.as_mut() {
            ops.deallocate_textures(&self.info, &textures[..count]);
        }
        self.gl.delete_textures(&textures[..count]);
        textures[..count].fill(0);
    }

    /// Queries the effective bit depth for a texture format (`GetTexFormatSize` /
    /// `vlc_gl_interop_GetTexFormatSize`).
    ///
    /// Returns `-1` when `glGetTexLevelParameteriv` is unsupported, the format
    /// is unrecognized, or OpenGL reports an error.
    pub fn get_tex_format_size(
        &mut self,
        target: GlEnum,
        tex_format: GlEnum,
        tex_internal: GlInt,
        tex_type: GlEnum,
    ) -> i32 {
        debug_assert_eq!(self.gl.get_error(), GL_NO_ERROR);

        if !self.gl.has_get_tex_level_parameter_iv() {
            return -1;
        }

        let (tex_param_size, mul) = match tex_format {
            GL_BGRA => (GL_TEXTURE_RED_SIZE, 4),
            GL_RED | GL_RED_INTEGER | GL_RG | GL_RGBA => (GL_TEXTURE_RED_SIZE, 1),
            GL_LUMINANCE | GL_LUMINANCE_ALPHA => (GL_TEXTURE_LUMINANCE_SIZE, 1),
            _ => return -1,
        };

        let mut texture = [0u32; 1];
        self.gl.gen_textures(&mut texture);
        self.gl.bind_texture(target, texture[0]);
        self.gl
            .tex_image_2d(target, 0, tex_internal, 64, 64, 0, tex_format, tex_type);
        let size = self
            .gl
            .get_tex_level_parameter_iv(target, 0, tex_param_size);
        self.gl.delete_textures(&texture);

        let mut has_error = false;
        while self.gl.get_error() != GL_NO_ERROR {
            has_error = true;
        }

        if has_error {
            return -1;
        }

        match size {
            Some(s) if s > 0 => s * mul,
            Some(s) => s,
            None => -1,
        }
    }

    /// Updates textures from a decoded frame via `ops.update_textures`.
    pub fn update_textures(
        &mut self,
        textures: &[GlUint],
        tex_width: &[GlSizei],
        tex_height: &[GlSizei],
        pic: &VlcFrame,
        plane_offsets: Option<&[usize]>,
    ) -> VlcResult<()> {
        let ops = self
            .ops
            .as_mut()
            .ok_or_else(|| VlcError::NoObj)?;
        ops.update_textures(
            &self.info,
            textures,
            tex_width,
            tex_height,
            pic,
            plane_offsets,
        )
    }

    /// Returns the optional 2x3 column-major texture coordinate transform matrix.
    pub fn get_transform_matrix(&self) -> Option<[f32; 6]> {
        self.ops.as_ref().and_then(|ops| ops.get_transform_matrix())
    }

    /// Returns immutable access to the underlying OpenGL vtable.
    pub fn gl(&self) -> &dyn VlcGlInteropVtable {
        self.gl.as_ref()
    }

    /// Destroys the interop, invoking `ops.close()`, releasing `vctx`, and
    /// unloading the module (`vlc_gl_interop_Delete`).
    pub fn delete(mut self) {
        self.cleanup();
    }

    fn cleanup(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if let Some(mut ops) = self.ops.take() {
            ops.close();
        }
        if let Some(ctx) = self.info.vctx.as_mut() {
            ctx.release();
        }
        self.info.vctx = None;
        self.info.loaded_module = None;
    }
}

impl Drop for VlcGlInterop {
    fn drop(&mut self) {
        self.cleanup();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockGlState {
        next_tex_id: GlUint,
        allocated_ids: Vec<GlUint>,
        deleted_ids: Vec<GlUint>,
        bound: Vec<(GlEnum, GlUint)>,
        tex_params: Vec<(GlEnum, GlEnum, GlInt)>,
        errors: VecDeque<GlEnum>,
        inject_error_on_tex_image: Option<GlEnum>,
        has_tex_level_param: bool,
        tex_level_size: Option<GlInt>,
    }

    impl MockGlState {
        fn new() -> Self {
            Self {
                next_tex_id: 100,
                has_tex_level_param: true,
                tex_level_size: Some(8),
                ..Self::default()
            }
        }
    }

    struct MockGl {
        state: Rc<RefCell<MockGlState>>,
    }

    impl VlcGlInteropVtable for MockGl {
        fn delete_textures(&mut self, textures: &[GlUint]) {
            self.state.borrow_mut().deleted_ids.extend_from_slice(textures);
        }

        fn gen_textures(&mut self, textures: &mut [GlUint]) {
            let mut st = self.state.borrow_mut();
            for slot in textures.iter_mut() {
                st.next_tex_id += 1;
                let id = st.next_tex_id;
                *slot = id;
                st.allocated_ids.push(id);
            }
        }

        fn bind_texture(&mut self, target: GlEnum, texture: GlUint) {
            self.state.borrow_mut().bound.push((target, texture));
        }

        fn tex_image_2d(
            &mut self,
            _target: GlEnum,
            _level: GlInt,
            _internal_format: GlInt,
            _width: GlSizei,
            _height: GlSizei,
            _border: GlInt,
            _format: GlEnum,
            _tex_type: GlEnum,
        ) {
            let mut st = self.state.borrow_mut();
            if let Some(err) = st.inject_error_on_tex_image.take() {
                st.errors.push_back(err);
            }
        }

        fn tex_env_f(&mut self, _target: GlEnum, _pname: GlEnum, _param: GlFloat) {}

        fn tex_parameter_f(&mut self, _target: GlEnum, _pname: GlEnum, _param: GlFloat) {}

        fn tex_parameter_i(&mut self, target: GlEnum, pname: GlEnum, param: GlInt) {
            self.state.borrow_mut().tex_params.push((target, pname, param));
        }

        fn get_error(&mut self) -> GlEnum {
            self.state
                .borrow_mut()
                .errors
                .pop_front()
                .unwrap_or(GL_NO_ERROR)
        }

        fn get_tex_level_parameter_iv(
            &mut self,
            _target: GlEnum,
            _level: GlInt,
            _pname: GlEnum,
        ) -> Option<GlInt> {
            self.state.borrow().tex_level_size
        }

        fn has_get_tex_level_parameter_iv(&self) -> bool {
            self.state.borrow().has_tex_level_param
        }
    }

    #[derive(Default)]
    struct MockOpsLog {
        deallocated: Vec<GlUint>,
        closed: bool,
    }

    struct MockOps {
        fail_allocate: bool,
        log: Rc<RefCell<MockOpsLog>>,
    }

    impl VlcGlInteropOps for MockOps {
        fn allocate_textures(
            &mut self,
            _interop: &VlcGlInteropInfo,
            _textures: &[GlUint],
            _tex_width: &[GlSizei],
            _tex_height: &[GlSizei],
        ) -> VlcResult<()> {
            if self.fail_allocate {
                Err(VlcError::NoMem)
            } else {
                Ok(())
            }
        }

        fn deallocate_textures(&mut self, _interop: &VlcGlInteropInfo, textures: &[GlUint]) {
            self.log.borrow_mut().deallocated.extend_from_slice(textures);
        }

        fn update_textures(
            &mut self,
            _interop: &VlcGlInteropInfo,
            _textures: &[GlUint],
            _tex_width: &[GlSizei],
            _tex_height: &[GlSizei],
            _pic: &VlcFrame,
            _plane_offsets: Option<&[usize]>,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn close(&mut self) {
            self.log.borrow_mut().closed = true;
        }
    }

    #[test]
    fn new_routes_opaque_vs_sw_and_subpictures() {
        let gl_state = Rc::new(RefCell::new(MockGlState::new()));
        let mut fmt = VideoFormat::init(VlcFourcc::from_bytes(*b"VAOP"));
        fmt.has_palette = true;
        let ctx = VlcVideoContext::new(42);
        let ops_log = Rc::new(RefCell::new(MockOpsLog::default()));

        let interop = VlcGlInterop::new(
            Box::new(MockGl {
                state: Rc::clone(&gl_state),
            }),
            Some(ctx),
            &fmt,
            Some(VlcChromaDescription { plane_count: 0 }),
            Some("vaapi"),
            |_interop, req| {
                assert_eq!(req.capability, "glinterop");
                assert_eq!(req.name.as_deref(), Some("vaapi"));
                assert!(req.forced);
                Ok((
                    "vaapi".to_string(),
                    Box::new(MockOps {
                        fail_allocate: false,
                        log: Rc::clone(&ops_log),
                    }),
                ))
            },
        )
        .expect("opaque interop creation should succeed");

        assert!(!interop.info.fmt_in.has_palette);
        assert!(!interop.info.fmt_out.has_palette);
        assert_eq!(interop.info.vctx.as_ref().map(|c| c.ref_count), Some(2));
        interop.delete();
        assert!(ops_log.borrow().closed);

        let sub_ops_log = Rc::new(RefCell::new(MockOpsLog::default()));
        let sub_interop = VlcGlInterop::new_for_subpictures(
            Box::new(MockGl {
                state: Rc::clone(&gl_state),
            }),
            |_interop, req| {
                assert_eq!(req.capability, "opengl sw interop");
                assert_eq!(req.name.as_deref(), Some("sw"));
                assert!(req.forced);
                Ok((
                    "sw".to_string(),
                    Box::new(MockOps {
                        fail_allocate: false,
                        log: Rc::clone(&sub_ops_log),
                    }),
                ))
            },
        )
        .expect("subpicture interop creation should succeed");

        assert_eq!(sub_interop.info.fmt_in.chroma, VLC_CODEC_RGBA);
        assert_eq!(sub_interop.info.fmt_out.chroma, VLC_CODEC_RGBA);
        assert!(sub_interop.info.vctx.is_none());
    }

    #[test]
    fn generate_and_delete_textures_and_rollback_on_error() {
        let gl_state = Rc::new(RefCell::new(MockGlState::new()));
        let ops_log = Rc::new(RefCell::new(MockOpsLog::default()));
        let fmt = VideoFormat::init(VlcFourcc::from_bytes(*b"I420"));

        let mut interop = VlcGlInterop::new(
            Box::new(MockGl {
                state: Rc::clone(&gl_state),
            }),
            None,
            &fmt,
            Some(VlcChromaDescription { plane_count: 3 }),
            None,
            |interop, req| {
                assert_eq!(req.capability, "opengl sw interop");
                assert!(!req.forced);
                interop.info.tex_count = 3;
                Ok((
                    "sw".to_string(),
                    Box::new(MockOps {
                        fail_allocate: false,
                        log: Rc::clone(&ops_log),
                    }),
                ))
            },
        )
        .unwrap();

        let widths = [1920, 960, 960];
        let heights = [1080, 540, 540];
        let mut textures = [0u32; 3];
        interop
            .generate_textures(&widths, &heights, &mut textures)
            .expect("texture generation should succeed");
        assert_eq!(textures, [101, 102, 103]);
        assert_eq!(gl_state.borrow().allocated_ids, vec![101, 102, 103]);
        assert_eq!(gl_state.borrow().bound.len(), 3);
        assert_eq!(gl_state.borrow().tex_params.len(), 12);

        interop.delete_textures(&mut textures);
        assert_eq!(textures, [0, 0, 0]);
        assert_eq!(ops_log.borrow().deallocated, vec![101, 102, 103]);
        assert_eq!(gl_state.borrow().deleted_ids, vec![101, 102, 103]);

        // Verify rollback when allocate_textures fails.
        let fail_log = Rc::new(RefCell::new(MockOpsLog::default()));
        let mut fail_interop = VlcGlInterop::new(
            Box::new(MockGl {
                state: Rc::clone(&gl_state),
            }),
            None,
            &fmt,
            Some(VlcChromaDescription { plane_count: 2 }),
            None,
            |interop, _| {
                interop.info.tex_count = 2;
                Ok((
                    "sw".to_string(),
                    Box::new(MockOps {
                        fail_allocate: true,
                        log: Rc::clone(&fail_log),
                    }),
                ))
            },
        )
        .unwrap();

        let mut fail_tex = [0u32; 2];
        let err = fail_interop
            .generate_textures(&[640, 320], &[480, 240], &mut fail_tex)
            .unwrap_err();
        assert_eq!(err, VlcError::NoMem);
        assert_eq!(fail_tex, [0, 0]);
        assert_eq!(
            gl_state.borrow().deleted_ids,
            vec![101, 102, 103, 104, 105]
        );
    }

    #[test]
    fn get_tex_format_size_handles_bgra_luminance_and_errors() {
        let gl_state = Rc::new(RefCell::new(MockGlState::new()));
        let ops_log = Rc::new(RefCell::new(MockOpsLog::default()));
        let mut interop = VlcGlInterop::new_for_subpictures(
            Box::new(MockGl {
                state: Rc::clone(&gl_state),
            }),
            |_interop, _| {
                Ok((
                    "sw".to_string(),
                    Box::new(MockOps {
                        fail_allocate: false,
                        log: Rc::clone(&ops_log),
                    }),
                ))
            },
        )
        .unwrap();

        // BGRA multiplies GL_TEXTURE_RED_SIZE by 4 -> 8 * 4 = 32.
        assert_eq!(
            interop.get_tex_format_size(GL_TEXTURE_2D, GL_BGRA, GL_RGBA as i32, 0x1401),
            32
        );
        // Luminance returns size * 1 -> 8.
        assert_eq!(
            interop.get_tex_format_size(GL_TEXTURE_2D, GL_LUMINANCE, GL_LUMINANCE as i32, 0x1401),
            8
        );
        // Unsupported format returns -1.
        assert_eq!(
            interop.get_tex_format_size(GL_TEXTURE_2D, 0xDEAD, 0, 0),
            -1
        );

        // GL error after upload returns -1 in both debug and release builds.
        gl_state.borrow_mut().inject_error_on_tex_image = Some(0x0501);
        assert_eq!(
            interop.get_tex_format_size(GL_TEXTURE_2D, GL_RED, GL_RED as i32, 0x1401),
            -1
        );

        // Missing glGetTexLevelParameteriv returns -1.
        gl_state.borrow_mut().has_tex_level_param = false;
        assert_eq!(
            interop.get_tex_format_size(GL_TEXTURE_2D, GL_RGBA, GL_RGBA as i32, 0x1401),
            -1
        );
    }
}
