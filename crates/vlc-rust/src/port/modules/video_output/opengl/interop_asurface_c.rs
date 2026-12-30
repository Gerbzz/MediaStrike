//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/interop_asurface.c`.
//!
//! Upstream provenance:
//! - Source: `modules/video_output/opengl/interop_asurface.c`
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! OpenGL Android `SurfaceTexture` interop converter (`glinterop` capability, priority 1,
//! `SUBCAT_VIDEO_VOUT`). Handles `VLC_CODEC_ANDROID_OPAQUE` (`ANOP`) frames backed by an
//! Android `AWindow` video context, binding them to `GL_TEXTURE_EXTERNAL_OES` and reducing
//! Android's 4x4 SurfaceTexture coordinate transform matrix into a 2x3 matrix.

use std::collections::HashSet;
use std::sync::Arc;

use crate::prelude::{VlcError, VlcFourcc, VlcResult};

/// Module metadata matching `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_DESCRIPTION: &str = "Android OpenGL SurfaceTexture converter";
pub const MODULE_CAPABILITY: &str = "glinterop";
pub const MODULE_SCORE: i32 = 1;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VOUT";

/// Android opaque hardware surface chroma (`VLC_CODEC_ANDROID_OPAQUE`, `"ANOP"`).
pub const VLC_CODEC_ANDROID_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"ANOP");
/// Packed YUV 4:4:4 chroma (`VLC_CODEC_V308`, `"v308"`).
pub const VLC_CODEC_V308: VlcFourcc = VlcFourcc::from_bytes(*b"v308");
/// Packed RGBA chroma (`VLC_CODEC_RGBA`, `"RGBA"`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// OpenGL constants used by Android SurfaceTexture interop.
pub const GL_TEXTURE_EXTERNAL_OES: u32 = 0x8D65;
pub const GL_TEXTURE0: u32 = 0x84C0;
pub const GL_RGBA: u32 = 0x1908;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;

/// Required OpenGL ES extension for `SurfaceTexture` external textures.
pub const GL_EXT_OES_EGL_IMAGE_EXTERNAL: &str = "GL_OES_EGL_image_external";
/// Optional OpenGL ES extension enabling direct YUV sampling on external textures.
pub const GL_EXT_YUV_TARGET: &str = "GL_EXT_YUV_target";

/// Video context private identifier for Android `AWindow` (`VLC_VIDEO_CONTEXT_AWINDOW`).
pub const VLC_VIDEO_CONTEXT_AWINDOW: &str = "android-awindow";

/// Color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
}

/// Transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt709,
    SmpteSt2084,
    Hlg,
}

/// Subset of `video_format_t` inspected and configured by `interop_asurface`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub space: ColorSpace,
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunc,
}

/// Texture configuration (`struct vlc_gl_tex_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GlTexCfg {
    pub w: [i32; 2],
    pub h: [i32; 2],
    pub internal: u32,
    pub format: u32,
    pub type_: u32,
}

impl Default for GlTexCfg {
    fn default() -> Self {
        Self {
            w: [0, 0],
            h: [0, 0],
            internal: 0,
            format: 0,
            type_: 0,
        }
    }
}

/// Abstraction over `struct vlc_asurfacetexture` and its `SurfaceTexture_*` operations.
pub trait SurfaceTexture {
    /// Attaches the `SurfaceTexture` to the given GL texture name (`SurfaceTexture_attachToGLContext`).
    fn attach_to_gl_context(&self, tex_name: u32) -> VlcResult<()>;

    /// Detaches the `SurfaceTexture` from the current GL context (`SurfaceTexture_detachFromGLContext`).
    fn detach_from_gl_context(&self);

    /// Releases the previously acquired texture image (`SurfaceTexture_releaseTexImage`).
    fn release_tex_image(&self);

    /// Updates the texture image and returns its column-major 4x4 transform matrix (`SurfaceTexture_updateTexImage`).
    fn update_tex_image(&self) -> VlcResult<[f32; 16]>;
}

/// Picture context (`struct picture_context_t`) carrying a reference to the video context.
pub trait PictureContext {
    /// Associated `vlc_video_context`.
    fn video_context(&self) -> Option<&VideoContext>;
}

/// Frame picture (`picture_t`) passed to `tc_anop_update`.
pub struct Picture {
    pub context: Option<Box<dyn PictureContext>>,
}

impl Picture {
    pub fn new(context: Option<Box<dyn PictureContext>>) -> Self {
        Self { context }
    }
}

/// Android video context callbacks (`android_video_context_t`).
pub trait AndroidVideoContext {
    /// Legacy static texture field (`avctx->texture`) if `get_texture` is not used.
    fn static_texture(&self) -> Option<Arc<dyn SurfaceTexture>> {
        None
    }

    /// Resolves the `vlc_asurfacetexture` associated with a picture context (`avctx->get_texture`).
    fn get_texture(&self, pic_ctx: &dyn PictureContext) -> Option<Arc<dyn SurfaceTexture>>;

    /// Optional render hook (`avctx->render`).
    ///
    /// Returning `Some(false)` indicates the frame was already rendered and `updateTexImage`
    /// should be skipped; `None` means no render hook is installed (proceed normally).
    fn render(&self, _pic_ctx: &dyn PictureContext) -> Option<bool> {
        None
    }
}

/// Video context (`struct vlc_video_context`) storing typed private data such as `VLC_VIDEO_CONTEXT_AWINDOW`.
#[derive(Clone)]
pub struct VideoContext {
    private_id: String,
    android_ctx: Option<Arc<dyn AndroidVideoContext>>,
}

impl VideoContext {
    /// Creates an Android `AWindow` video context (`VLC_VIDEO_CONTEXT_AWINDOW`).
    pub fn new_android_awindow(android_ctx: Arc<dyn AndroidVideoContext>) -> Self {
        Self {
            private_id: VLC_VIDEO_CONTEXT_AWINDOW.to_string(),
            android_ctx: Some(android_ctx),
        }
    }

    /// Creates a video context with a custom private identifier (for negative-path testing).
    pub fn with_private_id(private_id: impl Into<String>) -> Self {
        Self {
            private_id: private_id.into(),
            android_ctx: None,
        }
    }

    /// Equivalent of `vlc_video_context_GetPrivate(vctx, VLC_VIDEO_CONTEXT_AWINDOW)`.
    pub fn get_android_private(&self) -> Option<&Arc<dyn AndroidVideoContext>> {
        if self.private_id == VLC_VIDEO_CONTEXT_AWINDOW {
            self.android_ctx.as_ref()
        } else {
            None
        }
    }
}

/// OpenGL API & extension provider (`vlc_gl_t` subset needed by `interop_asurface`).
pub trait GlContext {
    /// Equivalent of `vlc_gl_HasExtension`.
    fn has_extension(&self, name: &str) -> bool;

    /// Checks whether a GL symbol (e.g. `"glActiveTexture"`) can be resolved via `vlc_gl_GetProcAddress`.
    fn has_proc(&self, symbol: &str) -> bool;

    /// `glActiveTexture(texture)`.
    fn active_texture(&self, texture: u32);

    /// `glBindTexture(target, texture)`.
    fn bind_texture(&self, target: u32, texture: u32);

    /// `glGenTextures(n, textures)` — writes newly generated non-zero texture names into `textures`.
    fn gen_textures(&self, textures: &mut [u32]);
}

/// Simple extension registry helper mirroring `vlc_gl_extension_vt`.
#[derive(Debug, Clone, Default)]
pub struct GlExtensions {
    supported: HashSet<String>,
}

impl GlExtensions {
    pub fn new<I, S>(exts: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            supported: exts.into_iter().map(Into::into).collect(),
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.supported.contains(name)
    }
}

/// Interop configuration (`struct vlc_gl_interop` fields read/written by `Open` and `update_textures`).
#[derive(Clone)]
pub struct GlInteropConfig {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx: Option<VideoContext>,
    pub tex_target: u32,
    pub tex_count: usize,
    pub texs: [GlTexCfg; 3],
}

impl GlInteropConfig {
    pub fn new(fmt_in: VideoFormat, vctx: Option<VideoContext>) -> Self {
        Self {
            fmt_in,
            fmt_out: VideoFormat::default(),
            vctx,
            tex_target: 0,
            tex_count: 0,
            texs: [GlTexCfg::default(); 3],
        }
    }
}

/// Reduces an Android 4x4 column-major transform matrix into a 2x3 column-major matrix.
///
/// The third column is unused because the input vector is `(s, t, 0, 1)`, and the third
/// row is unused because only the first two output coordinates `(s', t')` are kept:
///
/// ```text
///     mat_4x4         mat_2x3
///   / a b . c \
///   | d e . f |  -->  / a b c \
///   | . . . . |       \ d e f /
///   \ . . . . /
/// ```
#[inline]
pub fn reduct_matrix_into(mtx_2x3: &mut [f32; 6], mtx_4x4: &[f32; 16]) {
    #[inline(always)]
    const fn idx4(row: usize, col: usize) -> usize {
        col * 4 + row
    }
    #[inline(always)]
    const fn idx3(row: usize, col: usize) -> usize {
        col * 2 + row
    }

    mtx_2x3[idx3(0, 0)] = mtx_4x4[idx4(0, 0)]; // a
    mtx_2x3[idx3(0, 1)] = mtx_4x4[idx4(0, 1)]; // b
    mtx_2x3[idx3(0, 2)] = mtx_4x4[idx4(0, 3)]; // c
    mtx_2x3[idx3(1, 0)] = mtx_4x4[idx4(1, 0)]; // d
    mtx_2x3[idx3(1, 1)] = mtx_4x4[idx4(1, 1)]; // e
    mtx_2x3[idx3(1, 2)] = mtx_4x4[idx4(1, 3)]; // f
}

/// Pure value-returning wrapper around [`reduct_matrix_into`].
#[inline]
pub fn reduct_matrix(mtx_4x4: &[f32; 16]) -> [f32; 6] {
    let mut mtx_2x3 = [0.0f32; 6];
    reduct_matrix_into(&mut mtx_2x3, mtx_4x4);
    mtx_2x3
}

/// Internal state (`struct priv`) for the Android SurfaceTexture OpenGL interop instance.
pub struct InteropAsurface<G: GlContext> {
    gl: G,
    config: GlInteropConfig,
    mtx_2x3: [f32; 6],
    has_transform_mtx: bool,
    stex_attached: bool,
    previous_texture: Option<Arc<dyn SurfaceTexture>>,
    current_picture: Option<Arc<Picture>>,
    warnings: Vec<String>,
}

impl<G: GlContext> InteropAsurface<G> {
    /// Opens and configures the Android SurfaceTexture OpenGL interop (`Open`).
    pub fn open(gl: G, mut config: GlInteropConfig) -> VlcResult<Self> {
        if config.fmt_in.chroma != VLC_CODEC_ANDROID_OPAQUE || config.vctx.is_none() {
            return Err(VlcError::Generic(
                "interop_asurface requires VLC_CODEC_ANDROID_OPAQUE chroma and a valid video context"
                    .to_string(),
            ));
        }

        let mut warnings = Vec::new();
        if !gl.has_extension(GL_EXT_OES_EGL_IMAGE_EXTERNAL) {
            warnings.push(
                "GL_OES_EGL_image_external is not available, disabling android interop."
                    .to_string(),
            );
            return Err(VlcError::Unsupported(
                "GL_OES_EGL_image_external is not available".to_string(),
            ));
        }

        let vctx = config
            .vctx
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing video context".to_string()))?;

        let avctx = vctx.get_android_private().ok_or_else(|| {
            VlcError::Generic("missing VLC_VIDEO_CONTEXT_AWINDOW private data".to_string())
        })?;

        // Upstream checks `avctx->texture == NULL && avctx->get_texture == NULL`.
        // In this Rust abstraction `get_texture` is always part of the trait, and `static_texture`
        // may additionally be present; `avctx` is validated above.
        let _ = avctx;

        for sym in ["glActiveTexture", "glBindTexture", "glGenTextures"] {
            if !gl.has_proc(sym) {
                return Err(VlcError::NotFound(format!("missing OpenGL symbol {sym}")));
            }
        }

        config.tex_target = GL_TEXTURE_EXTERNAL_OES;
        if gl.has_extension(GL_EXT_YUV_TARGET) {
            warnings.push("GL_EXT_YUV_target is available, using it.".to_string());
            // Represent as Packed YUV 4:4:4 since there is a single texture target available.
            config.fmt_out.chroma = VLC_CODEC_V308;
            config.fmt_out.space = config.fmt_in.space;
            config.fmt_out.primaries = config.fmt_in.primaries;
            config.fmt_out.transfer = config.fmt_in.transfer;
        } else {
            config.fmt_out.chroma = VLC_CODEC_RGBA;
            config.fmt_out.space = ColorSpace::Undef;
        }

        config.tex_count = 1;
        config.texs[0] = GlTexCfg {
            w: [1, 1],
            h: [1, 1],
            internal: GL_RGBA,
            format: GL_RGBA,
            type_: GL_UNSIGNED_BYTE,
        };

        Ok(Self {
            gl,
            config,
            mtx_2x3: [0.0; 6],
            has_transform_mtx: false,
            stex_attached: false,
            previous_texture: None,
            current_picture: None,
            warnings,
        })
    }

    /// Returns the configured interop parameters (`fmt_out`, `tex_target`, `tex_count`, `texs`).
    pub fn config(&self) -> &GlInteropConfig {
        &self.config
    }

    /// Returns diagnostic warnings emitted during `open` (mirroring `msg_Warn`).
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Returns whether a `SurfaceTexture` is currently attached to the GL context.
    pub fn is_stex_attached(&self) -> bool {
        self.stex_attached
    }

    /// Texture allocation hook (`tc_anop_allocate_textures`).
    ///
    /// Expects `textures[0]` to be a pre-allocated non-zero GL texture name.
    pub fn allocate_textures(
        &self,
        textures: &[u32],
        _tex_width: &[i32],
        _tex_height: &[i32],
    ) -> VlcResult<()> {
        if textures.is_empty() || textures[0] == 0 {
            return Err(VlcError::InvalidArg(
                "textures[0] must be non-zero".to_string(),
            ));
        }
        Ok(())
    }

    /// Updates the GL texture from the incoming Android picture (`tc_anop_update`).
    pub fn update_textures(
        &mut self,
        textures: &mut [u32],
        _tex_width: &[i32],
        _tex_height: &[i32],
        pic: Arc<Picture>,
        plane_offset: Option<&[usize]>,
    ) -> VlcResult<()> {
        if textures.is_empty() || textures[0] == 0 {
            return Err(VlcError::InvalidArg(
                "textures[0] must be non-zero".to_string(),
            ));
        }
        let pic_ctx = pic
            .context
            .as_deref()
            .ok_or_else(|| VlcError::InvalidArg("picture has no context".to_string()))?;

        // Hold incoming picture and release previous picture when `_previous_picture` drops
        // on either success or error exit, matching upstream `picture_Hold`/`picture_Release`.
        let _previous_picture = self.current_picture.replace(Arc::clone(&pic));

        let vctx = pic_ctx
            .video_context()
            .ok_or_else(|| VlcError::Generic("picture context has no video context".to_string()))?;

        let avctx = vctx.get_android_private().ok_or_else(|| {
            VlcError::Generic("missing VLC_VIDEO_CONTEXT_AWINDOW private data".to_string())
        })?;

        if plane_offset.is_some() {
            return Err(VlcError::InvalidArg(
                "plane_offset must be None for Android opaque textures".to_string(),
            ));
        }

        let texture = avctx
            .get_texture(pic_ctx)
            .or_else(|| avctx.static_texture())
            .ok_or_else(|| {
                VlcError::Generic("avctx returned no SurfaceTexture for picture".to_string())
            })?;

        let previous_texture = self.previous_texture.clone();
        let texture_changed = match &previous_texture {
            Some(prev) => !Arc::ptr_eq(prev, &texture),
            None => true,
        };

        if texture_changed {
            if let Some(prev) = &previous_texture {
                prev.detach_from_gl_context();
                // SurfaceTexture_detachFromGLContext destroys the previous texture name,
                // so regenerate textures[0].
                self.gl.gen_textures(&mut textures[..1]);
            }

            texture.attach_to_gl_context(textures[0])?;

            self.stex_attached = true;
            self.previous_texture = Some(Arc::clone(&texture));
        }

        if let Some(false) = avctx.render(pic_ctx) {
            // Already rendered; skip updateTexImage and GL bind, while still releasing
            // `_previous_picture` on return.
            return Ok(());
        }

        // Release previous image after switching textures.
        if let Some(prev) = &previous_texture {
            if !Arc::ptr_eq(prev, &texture) {
                prev.release_tex_image();
            }
        }

        let mtx_4x4 = match texture.update_tex_image() {
            Ok(m) => m,
            Err(err) => {
                self.has_transform_mtx = false;
                return Err(err);
            }
        };

        reduct_matrix_into(&mut self.mtx_2x3, &mtx_4x4);
        self.has_transform_mtx = true;

        self.gl.active_texture(GL_TEXTURE0);
        self.gl.bind_texture(self.config.tex_target, textures[0]);

        Ok(())
    }

    /// Returns the 2x3 column-major texture transform matrix (`tc_get_transform_matrix`),
    /// or `None` if no frame has been updated yet or the last update failed.
    pub fn get_transform_matrix(&self) -> Option<&[f32; 6]> {
        if self.has_transform_mtx {
            Some(&self.mtx_2x3)
        } else {
            None
        }
    }

    /// Detaches and releases the active `SurfaceTexture` and releases any held picture (`Close`).
    pub fn close(&mut self) {
        if let Some(prev) = self.previous_texture.take() {
            prev.detach_from_gl_context();
            prev.release_tex_image();
        }
        self.current_picture = None;
        self.stex_attached = false;
        self.has_transform_mtx = false;
    }
}

impl<G: GlContext> Drop for InteropAsurface<G> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    #[derive(Default)]
    struct MockGl {
        extensions: HashSet<String>,
        missing_procs: HashSet<String>,
        next_tex_id: AtomicU32,
        calls: RefCell<Vec<String>>,
    }

    impl MockGl {
        fn with_extensions(exts: &[&str]) -> Self {
            Self {
                extensions: exts.iter().map(|s| (*s).to_string()).collect(),
                missing_procs: HashSet::new(),
                next_tex_id: AtomicU32::new(100),
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl GlContext for MockGl {
        fn has_extension(&self, name: &str) -> bool {
            self.extensions.contains(name)
        }

        fn has_proc(&self, symbol: &str) -> bool {
            !self.missing_procs.contains(symbol)
        }

        fn active_texture(&self, texture: u32) {
            self.calls
                .borrow_mut()
                .push(format!("active_texture(0x{texture:X})"));
        }

        fn bind_texture(&self, target: u32, texture: u32) {
            self.calls
                .borrow_mut()
                .push(format!("bind_texture(0x{target:X},{texture})"));
        }

        fn gen_textures(&self, textures: &mut [u32]) {
            for t in textures.iter_mut() {
                *t = self.next_tex_id.fetch_add(1, Ordering::Relaxed);
            }
            self.calls
                .borrow_mut()
                .push(format!("gen_textures({textures:?})"));
        }
    }

    struct MockSurfaceTexture {
        id: &'static str,
        matrix: [f32; 16],
        fail_update: AtomicBool,
        attach_count: AtomicU32,
        detach_count: AtomicU32,
        release_count: AtomicU32,
        update_count: AtomicU32,
        last_attached_tex: AtomicU32,
    }

    impl MockSurfaceTexture {
        fn new(id: &'static str, matrix: [f32; 16]) -> Arc<Self> {
            Arc::new(Self {
                id,
                matrix,
                fail_update: AtomicBool::new(false),
                attach_count: AtomicU32::new(0),
                detach_count: AtomicU32::new(0),
                release_count: AtomicU32::new(0),
                update_count: AtomicU32::new(0),
                last_attached_tex: AtomicU32::new(0),
            })
        }
    }

    impl SurfaceTexture for MockSurfaceTexture {
        fn attach_to_gl_context(&self, tex_name: u32) -> VlcResult<()> {
            self.attach_count.fetch_add(1, Ordering::Relaxed);
            self.last_attached_tex.store(tex_name, Ordering::Relaxed);
            Ok(())
        }

        fn detach_from_gl_context(&self) {
            self.detach_count.fetch_add(1, Ordering::Relaxed);
        }

        fn release_tex_image(&self) {
            self.release_count.fetch_add(1, Ordering::Relaxed);
        }

        fn update_tex_image(&self) -> VlcResult<[f32; 16]> {
            self.update_count.fetch_add(1, Ordering::Relaxed);
            if self.fail_update.load(Ordering::Relaxed) {
                return Err(VlcError::Generic(format!(
                    "update_tex_image failed for {}",
                    self.id
                )));
            }
            Ok(self.matrix)
        }
    }

    // Safety-free interior mutability wrapper using `std::sync::Mutex`.
    struct SyncAndroidCtx {
        render_result: AtomicU32, // 0 = None, 1 = Some(true), 2 = Some(false)
        tex: std::sync::Mutex<Option<Arc<dyn SurfaceTexture>>>,
    }

    impl SyncAndroidCtx {
        fn new(tex: Arc<dyn SurfaceTexture>, render_result: Option<bool>) -> Arc<Self> {
            let mode = match render_result {
                None => 0,
                Some(true) => 1,
                Some(false) => 2,
            };
            Arc::new(Self {
                render_result: AtomicU32::new(mode),
                tex: std::sync::Mutex::new(Some(tex)),
            })
        }

        fn set_texture(&self, tex: Arc<dyn SurfaceTexture>) {
            *self.tex.lock().unwrap() = Some(tex);
        }
    }

    impl AndroidVideoContext for SyncAndroidCtx {
        fn get_texture(&self, _pic_ctx: &dyn PictureContext) -> Option<Arc<dyn SurfaceTexture>> {
            self.tex.lock().unwrap().clone()
        }

        fn render(&self, _pic_ctx: &dyn PictureContext) -> Option<bool> {
            match self.render_result.load(Ordering::Relaxed) {
                1 => Some(true),
                2 => Some(false),
                _ => None,
            }
        }
    }

    struct SimplePicCtx {
        vctx: VideoContext,
    }

    impl PictureContext for SimplePicCtx {
        fn video_context(&self) -> Option<&VideoContext> {
            Some(&self.vctx)
        }
    }

    #[test]
    fn reduct_matrix_extracts_column_major_2x3() {
        // Column-major 4x4:
        // col 0: [a, d, 99, 98]
        // col 1: [b, e, 97, 96]
        // col 2: [95, 94, 93, 92]
        // col 3: [c, f, 91, 90]
        let mtx_4x4 = [
            1.0, 4.0, 99.0, 98.0, // col 0
            2.0, 5.0, 97.0, 96.0, // col 1
            95.0, 94.0, 93.0, 92.0, // col 2
            3.0, 6.0, 91.0, 90.0, // col 3
        ];
        // Expected column-major 2x3: [a, d, b, e, c, f]
        assert_eq!(reduct_matrix(&mtx_4x4), [1.0, 4.0, 2.0, 5.0, 3.0, 6.0]);
    }

    #[test]
    fn open_validates_chroma_extensions_and_yuv_target() {
        let tex = MockSurfaceTexture::new("t0", [0.0; 16]);
        let avctx = SyncAndroidCtx::new(tex, None);
        let vctx = VideoContext::new_android_awindow(avctx);

        // Rejects non-ANOP chroma
        let mut bad_fmt = VideoFormat::default();
        bad_fmt.chroma = VLC_CODEC_RGBA;
        assert!(InteropAsurface::open(
            MockGl::with_extensions(&[GL_EXT_OES_EGL_IMAGE_EXTERNAL]),
            GlInteropConfig::new(bad_fmt, Some(vctx.clone())),
        )
        .is_err());

        // Rejects missing GL_OES_EGL_image_external
        let in_fmt = VideoFormat {
            chroma: VLC_CODEC_ANDROID_OPAQUE,
            space: ColorSpace::Bt709,
            primaries: ColorPrimaries::Bt709,
            transfer: TransferFunc::Bt709,
        };
        assert!(InteropAsurface::open(
            MockGl::with_extensions(&[]),
            GlInteropConfig::new(in_fmt, Some(vctx.clone())),
        )
        .is_err());

        // Rejects missing required GL proc
        let mut missing_proc_gl = MockGl::with_extensions(&[GL_EXT_OES_EGL_IMAGE_EXTERNAL]);
        missing_proc_gl
            .missing_procs
            .insert("glGenTextures".to_string());
        assert!(
            InteropAsurface::open(
                missing_proc_gl,
                GlInteropConfig::new(in_fmt, Some(vctx.clone())),
            )
            .is_err()
        );

        // Without GL_EXT_YUV_target -> RGBA / ColorSpace::Undef
        let rgba_interop = InteropAsurface::open(
            MockGl::with_extensions(&[GL_EXT_OES_EGL_IMAGE_EXTERNAL]),
            GlInteropConfig::new(in_fmt, Some(vctx.clone())),
        )
        .unwrap();
        assert_eq!(rgba_interop.config().tex_target, GL_TEXTURE_EXTERNAL_OES);
        assert_eq!(rgba_interop.config().fmt_out.chroma, VLC_CODEC_RGBA);
        assert_eq!(rgba_interop.config().fmt_out.space, ColorSpace::Undef);
        assert_eq!(rgba_interop.config().tex_count, 1);
        assert_eq!(rgba_interop.config().texs[0].internal, GL_RGBA);

        // With GL_EXT_YUV_target -> V308 preserving color metadata
        let yuv_interop = InteropAsurface::open(
            MockGl::with_extensions(&[GL_EXT_OES_EGL_IMAGE_EXTERNAL, GL_EXT_YUV_TARGET]),
            GlInteropConfig::new(in_fmt, Some(vctx)),
        )
        .unwrap();
        assert_eq!(yuv_interop.config().fmt_out.chroma, VLC_CODEC_V308);
        assert_eq!(yuv_interop.config().fmt_out.space, ColorSpace::Bt709);
        assert_eq!(
            yuv_interop.config().fmt_out.primaries,
            ColorPrimaries::Bt709
        );
        assert_eq!(yuv_interop.config().fmt_out.transfer, TransferFunc::Bt709);
    }

    #[test]
    fn update_switches_textures_and_close_detaches() {
        let mtx1 = [
            1.0, 0.0, 0.0, 0.0, //
            0.0, -1.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 1.0, 0.0, 1.0, //
        ];
        let mtx2 = [
            0.5, 0.0, 0.0, 0.0, //
            0.0, 0.5, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.25, 0.25, 0.0, 1.0, //
        ];

        let tex1 = MockSurfaceTexture::new("tex1", mtx1);
        let tex2 = MockSurfaceTexture::new("tex2", mtx2);
        let avctx = SyncAndroidCtx::new(tex1.clone(), Some(true));
        let vctx = VideoContext::new_android_awindow(avctx.clone());

        let in_fmt = VideoFormat {
            chroma: VLC_CODEC_ANDROID_OPAQUE,
            ..Default::default()
        };
        let mut interop = InteropAsurface::open(
            MockGl::with_extensions(&[GL_EXT_OES_EGL_IMAGE_EXTERNAL]),
            GlInteropConfig::new(in_fmt, Some(vctx.clone())),
        )
        .unwrap();

        let mut textures = [7u32];
        interop.allocate_textures(&textures, &[1920], &[1080]).unwrap();
        assert!(interop.get_transform_matrix().is_none());

        let pic1 = Arc::new(Picture::new(Some(Box::new(SimplePicCtx {
            vctx: vctx.clone(),
        }))));
        interop
            .update_textures(&mut textures, &[1920], &[1080], pic1, None)
            .unwrap();
        assert_eq!(textures[0], 7);
        assert!(interop.is_stex_attached());
        assert_eq!(tex1.attach_count.load(Ordering::Relaxed), 1);
        assert_eq!(tex1.last_attached_tex.load(Ordering::Relaxed), 7);
        assert_eq!(tex1.update_count.load(Ordering::Relaxed), 1);
        assert_eq!(
            interop.get_transform_matrix(),
            Some(&[1.0, 0.0, 0.0, -1.0, 0.0, 1.0])
        );

        // Switch to tex2: detaches tex1, regenerates textures[0], attaches tex2, releases tex1.
        avctx.set_texture(tex2.clone());
        let pic2 = Arc::new(Picture::new(Some(Box::new(SimplePicCtx { vctx }))));
        interop
            .update_textures(&mut textures, &[1920], &[1080], pic2, None)
            .unwrap();
        assert_eq!(textures[0], 100);
        assert_eq!(tex1.detach_count.load(Ordering::Relaxed), 1);
        assert_eq!(tex1.release_count.load(Ordering::Relaxed), 1);
        assert_eq!(tex2.attach_count.load(Ordering::Relaxed), 1);
        assert_eq!(tex2.last_attached_tex.load(Ordering::Relaxed), 100);
        assert_eq!(
            interop.get_transform_matrix(),
            Some(&[0.5, 0.0, 0.0, 0.5, 0.25, 0.25])
        );

        // Close detaches and releases active texture (tex2).
        interop.close();
        assert!(!interop.is_stex_attached());
        assert!(interop.get_transform_matrix().is_none());
        assert_eq!(tex2.detach_count.load(Ordering::Relaxed), 1);
        assert_eq!(tex2.release_count.load(Ordering::Relaxed), 1);
        assert!(!interop.gl.calls.borrow().is_empty());
    }

    #[test]
    fn render_false_and_error_paths_behave_faithfully() {
        let tex = MockSurfaceTexture::new("tex", [1.0; 16]);
        let avctx = SyncAndroidCtx::new(tex.clone(), Some(false));
        let vctx = VideoContext::new_android_awindow(avctx.clone());
        let in_fmt = VideoFormat {
            chroma: VLC_CODEC_ANDROID_OPAQUE,
            ..Default::default()
        };
        let mut interop = InteropAsurface::open(
            MockGl::with_extensions(&[GL_EXT_OES_EGL_IMAGE_EXTERNAL]),
            GlInteropConfig::new(in_fmt, Some(vctx.clone())),
        )
        .unwrap();

        let mut textures = [9u32];
        let pic = Arc::new(Picture::new(Some(Box::new(SimplePicCtx {
            vctx: vctx.clone(),
        }))));
        // render == Some(false) attaches texture, then skips update_tex_image.
        interop
            .update_textures(&mut textures, &[640], &[480], pic.clone(), None)
            .unwrap();
        assert_eq!(tex.attach_count.load(Ordering::Relaxed), 1);
        assert_eq!(tex.update_count.load(Ordering::Relaxed), 0);
        assert!(interop.get_transform_matrix().is_none());

        // plane_offset.is_some() must fail.
        assert!(
            interop
                .update_textures(&mut textures, &[640], &[480], pic.clone(), Some(&[0]))
                .is_err()
        );

        // update_tex_image failure clears transform_mtx.
        avctx.render_result.store(1, Ordering::Relaxed);
        interop
            .update_textures(&mut textures, &[640], &[480], pic.clone(), None)
            .unwrap();
        assert!(interop.get_transform_matrix().is_some());

        tex.fail_update.store(true, Ordering::Relaxed);
        assert!(
            interop
                .update_textures(&mut textures, &[640], &[480], pic, None)
                .is_err()
        );
        assert!(interop.get_transform_matrix().is_none());
    }
}
