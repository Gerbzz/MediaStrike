//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/display.c`.
//!
//! Original C module: OpenGL / OpenGL ES 2 video output display plugin (`gl` / `gles2`).
//! Copyright © 2010-2011 Rémi Denis-Courmont (videolan/vlc).
//! Licensed under LGPL-2.1-or-later (compatible with GPL-2.0-or-later).

use crate::prelude::*;

/// Module option text for desktop OpenGL extension selection (`GL_TEXT`).
pub const GL_TEXT: &str = "OpenGL extension";
/// Module option text for OpenGL ES 2 extension selection (`GLES2_TEXT`).
pub const GLES2_TEXT: &str = "OpenGL ES 2 extension";
/// Long description for the OpenGL extension provider option (`PROVIDER_LONGTEXT`).
pub const PROVIDER_LONGTEXT: &str =
    "Extension through which to use the Open Graphics Library (OpenGL).";

/// `VLC_CODEC_CVPX_P010` fourcc (`'C','V','P','0'`).
pub const VLC_CODEC_CVPX_P010: VlcFourcc = VlcFourcc::from_bytes(*b"CVP0");
/// `VLC_CODEC_VDPAU_VIDEO` fourcc (`'V','D','V','P'`).
pub const VLC_CODEC_VDPAU_VIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"VDVP");
/// `VLC_CODEC_NVDEC_OPAQUE` fourcc (`'N','V','D','8'`).
pub const VLC_CODEC_NVDEC_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"NVD8");
/// `VLC_CODEC_NVDEC_OPAQUE_10B` fourcc (`'N','V','D','0'`).
pub const VLC_CODEC_NVDEC_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"NVD0");
/// `VLC_CODEC_NVDEC_OPAQUE_16B` fourcc (`'N','V','D','6'`).
pub const VLC_CODEC_NVDEC_OPAQUE_16B: VlcFourcc = VlcFourcc::from_bytes(*b"NVD6");
/// `VLC_CODEC_NVDEC_OPAQUE_444` fourcc (`'N','V','4','8'`).
pub const VLC_CODEC_NVDEC_OPAQUE_444: VlcFourcc = VlcFourcc::from_bytes(*b"NV48");
/// `VLC_CODEC_NVDEC_OPAQUE_444_16B` fourcc (`'N','V','4','6'`).
pub const VLC_CODEC_NVDEC_OPAQUE_444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"NV46");

/// OpenGL API flavor selected by build/module configuration (`VLC_OPENGL` vs `VLC_OPENGL_ES2`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OpenGlApi {
    #[default]
    OpenGl,
    OpenGlEs2,
}

/// Static VLC module descriptor matching the `vlc_module_begin() ... vlc_module_end()` block.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GlModuleDescriptor {
    pub api: OpenGlApi,
    pub module_varname: &'static str,
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub priority: u32,
    pub shortcuts: &'static [&'static str],
    pub provider_capability: &'static str,
    pub provider_default: &'static str,
    pub provider_text: &'static str,
    pub provider_longtext: &'static str,
}

/// Desktop OpenGL module descriptor (`#ifndef USE_OPENGL_ES2`).
pub const OPENGL_MODULE: GlModuleDescriptor = GlModuleDescriptor {
    api: OpenGlApi::OpenGl,
    module_varname: "gl",
    shortname: "OpenGL",
    description: "OpenGL video output",
    capability: "vout display",
    priority: 270,
    shortcuts: &["opengl", "gl"],
    provider_capability: "opengl",
    provider_default: "any",
    provider_text: GL_TEXT,
    provider_longtext: PROVIDER_LONGTEXT,
};

/// OpenGL ES 2 module descriptor (`#ifdef USE_OPENGL_ES2`).
pub const OPENGLES2_MODULE: GlModuleDescriptor = GlModuleDescriptor {
    api: OpenGlApi::OpenGlEs2,
    module_varname: "gles2",
    shortname: "OpenGL ES2",
    description: "OpenGL for Embedded Systems 2 video output",
    capability: "vout display",
    priority: 265,
    shortcuts: &["opengles2", "gles2"],
    provider_capability: "opengl es2",
    provider_default: "any",
    provider_text: GLES2_TEXT,
    provider_longtext: PROVIDER_LONGTEXT,
};

/// Window surface type (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    Dummy,
    Xid,
    Win32,
    NsObject,
    Wayland,
    AndroidNative,
}

/// Video orientation / transform (`video_transform_t` / `video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransform {
    #[default]
    Normal,
    HFlip,
    VFlip,
    R180,
    Transpose,
    R90,
    R270,
    AntiTranspose,
}

impl VideoTransform {
    /// Mirrors `ORIENT_IS_SWAP(transform)` in `vlc_es.h`.
    pub const fn is_swap(self) -> bool {
        matches!(
            self,
            Self::Transpose | Self::R90 | Self::R270 | Self::AntiTranspose
        )
    }

    /// Mirrors `transform_Inverse(transform)` in `vlc_es.h`.
    pub const fn inverse(self) -> Self {
        match self {
            Self::R90 => Self::R270,
            Self::R270 => Self::R90,
            other => other,
        }
    }
}

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

/// Stereoscopic display mode (`vlc_stereoscopic_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcStereoscopicMode {
    #[default]
    Auto,
    Stereo,
    LeftOnly,
    RightOnly,
    Original,
    Anaglyph,
}

/// Camera viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 80.0,
        }
    }
}

/// Video format subset used by `display.c` (`video_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub orientation: VideoTransform,
    pub projection_mode: VideoProjectionMode,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
            orientation: VideoTransform::Normal,
            projection_mode: VideoProjectionMode::Rectangular,
        }
    }
}

impl VideoFormat {
    /// Mirrors `video_format_TransformBy(&fmt, transform)`.
    pub fn transform_by(&mut self, transform: VideoTransform) {
        let orig = self.clone();
        if transform.is_swap() {
            self.width = orig.height;
            self.height = orig.width;
            self.visible_width = orig.visible_height;
            self.visible_height = orig.visible_width;
            self.sar_num = orig.sar_den;
            self.sar_den = orig.sar_num;
        }
        match transform {
            VideoTransform::Normal => {}
            VideoTransform::HFlip => {
                self.x_offset = orig
                    .width
                    .saturating_sub(orig.x_offset.saturating_add(orig.visible_width));
            }
            VideoTransform::VFlip => {
                self.y_offset = orig
                    .height
                    .saturating_sub(orig.y_offset.saturating_add(orig.visible_height));
            }
            VideoTransform::R180 => {
                self.x_offset = orig
                    .width
                    .saturating_sub(orig.x_offset.saturating_add(orig.visible_width));
                self.y_offset = orig
                    .height
                    .saturating_sub(orig.y_offset.saturating_add(orig.visible_height));
            }
            VideoTransform::Transpose => {
                self.x_offset = orig.y_offset;
                self.y_offset = orig.x_offset;
            }
            VideoTransform::R90 => {
                self.x_offset = orig
                    .height
                    .saturating_sub(orig.y_offset.saturating_add(orig.visible_height));
                self.y_offset = orig.x_offset;
            }
            VideoTransform::R270 => {
                self.x_offset = orig.y_offset;
                self.y_offset = orig
                    .width
                    .saturating_sub(orig.x_offset.saturating_add(orig.visible_width));
            }
            VideoTransform::AntiTranspose => {
                self.x_offset = orig
                    .height
                    .saturating_sub(orig.y_offset.saturating_add(orig.visible_height));
                self.y_offset = orig
                    .width
                    .saturating_sub(orig.x_offset.saturating_add(orig.visible_width));
            }
        }
        self.orientation = transform;
    }
}

/// Picture placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Display placement configuration (`struct vout_display_placement`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VoutDisplayPlacement {
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
}

impl Default for VoutDisplayPlacement {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Display configuration passed to `Open` (`vout_display_cfg_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplayCfg {
    pub window_type: WindowType,
    pub gl_provider: Option<String>,
    pub gles2_provider: Option<String>,
    pub display: VoutDisplayPlacement,
    pub viewpoint: VlcViewpoint,
    pub projection: VideoProjectionMode,
    pub is_iphone_target: bool,
}

impl Default for VoutDisplayCfg {
    fn default() -> Self {
        Self {
            window_type: WindowType::Dummy,
            gl_provider: None,
            gles2_provider: None,
            display: VoutDisplayPlacement::default(),
            viewpoint: VlcViewpoint::default(),
            projection: VideoProjectionMode::Rectangular,
            is_iphone_target: false,
        }
    }
}

/// Display capabilities populated on `Open` (`vd->info`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VoutDisplayInfo {
    pub subpicture_chromas: Vec<VlcFourcc>,
}

/// Picture frame passed to `PictureRender` / `PictureDisplay` (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPicture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
}

/// Rendered subpicture overlay (`vlc_render_subpicture`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcRenderSubpicture {
    pub region_count: usize,
}

/// Video decoder hardware context (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcVideoContext {
    pub kind: String,
}

/// Pure-Rust mirror of `vout_display_PlacePicture`.
pub fn vout_display_place_picture(
    source: &VideoFormat,
    dp: &VoutDisplayPlacement,
) -> VoutDisplayPlace {
    if dp.width == 0 || dp.height == 0 {
        return VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        };
    }

    let src_w = if source.visible_width > 0 {
        source.visible_width
    } else {
        source.width
    };
    let src_h = if source.visible_height > 0 {
        source.visible_height
    } else {
        source.height
    };
    if src_w == 0 || src_h == 0 {
        return VoutDisplayPlace {
            x: 0,
            y: 0,
            width: dp.width,
            height: dp.height,
        };
    }

    let src_sar_num = u128::from(source.sar_num.max(1));
    let src_sar_den = u128::from(source.sar_den.max(1));
    let dst_sar_num = u128::from(dp.sar.num.max(1));
    let dst_sar_den = u128::from(dp.sar.den.max(1));

    let num = u128::from(src_w) * src_sar_num * dst_sar_den;
    let den = u128::from(src_h) * src_sar_den * dst_sar_num;

    let w_at_full_h = (u128::from(dp.height) * num) / den;
    let (fit_w, fit_h) = if w_at_full_h <= u128::from(dp.width) {
        (w_at_full_h as u32, dp.height)
    } else {
        let h_at_full_w = (u128::from(dp.width) * den) / num;
        (dp.width, (h_at_full_w as u32).min(dp.height))
    };

    let x = ((dp.width - fit_w) / 2) as i32;
    let y = ((dp.height - fit_h) / 2) as i32;
    VoutDisplayPlace {
        x,
        y,
        width: fit_w,
        height: fit_h,
    }
}

/// Returns `true` if `chroma` requires GLX on X11 when using desktop OpenGL (VDPAU / NVDEC).
pub fn requires_x11_glx_interop(chroma: VlcFourcc) -> bool {
    matches!(
        chroma,
        VLC_CODEC_VDPAU_VIDEO
            | VLC_CODEC_NVDEC_OPAQUE
            | VLC_CODEC_NVDEC_OPAQUE_10B
            | VLC_CODEC_NVDEC_OPAQUE_16B
            | VLC_CODEC_NVDEC_OPAQUE_444
            | VLC_CODEC_NVDEC_OPAQUE_444_16B
    )
}

/// Resolves the GL provider name passed to `vlc_gl_Create`, applying the X11 VDPAU/NVDEC GLX override.
pub fn resolve_gl_provider_name(
    api: OpenGlApi,
    window_type: WindowType,
    source_chroma: VlcFourcc,
    inherited: Option<&str>,
) -> Option<String> {
    let mut gl_name = inherited.map(str::to_owned);

    if api == OpenGlApi::OpenGl
        && window_type == WindowType::Xid
        && requires_x11_glx_interop(source_chroma)
    {
        let should_force_glx = match gl_name.as_deref() {
            None | Some("") | Some("any") => true,
            Some(_) => false,
        };
        if should_force_glx {
            gl_name = Some("glx".to_owned());
        }
    }

    gl_name
}

/// Abstract OpenGL surface/context (`vlc_gl_t` + `vlc_gl_Create` operations).
pub trait VlcGlContext {
    fn orientation(&self) -> VideoTransform;
    fn make_current(&mut self) -> VlcResult<()>;
    fn release_current(&mut self);
    fn resize(&mut self, width: u32, height: u32);
    fn swap(&mut self);
    fn has_proc_address(&self, name: &str) -> bool;
    fn flush(&mut self);
}

/// Factory creating a `VlcGlContext` (`vlc_gl_Create`).
pub trait VlcGlFactory {
    type Gl: VlcGlContext;

    fn create(
        &mut self,
        cfg: &VoutDisplayCfg,
        api: OpenGlApi,
        name: Option<&str>,
    ) -> VlcResult<Self::Gl>;
}

/// Abstract OpenGL video renderer (`vout_display_opengl_t`).
pub trait VoutDisplayOpenGl {
    fn set_viewpoint(&mut self, vp: &VlcViewpoint) -> VlcResult<()>;
    fn update_format(
        &mut self,
        fmt: &VideoFormat,
        vctx: Option<&VlcVideoContext>,
    ) -> VlcResult<()>;
    fn change_stereo_mode(&mut self, mode: VlcStereoscopicMode);
    fn change_projection(&mut self, projection: VideoProjectionMode);
    fn set_output_size(&mut self, width: u32, height: u32);
    fn viewport(&mut self, x: i32, y: i32, width: u32, height: u32);
    fn prepare(&mut self, pic: &VlcPicture, subpicture: Option<&VlcRenderSubpicture>);
    fn display(&mut self);
}

/// Factory creating a `VoutDisplayOpenGl` renderer (`vout_display_opengl_New`).
pub trait VoutDisplayOpenGlFactory<Gl: VlcGlContext> {
    type Renderer: VoutDisplayOpenGl;

    fn create(
        &mut self,
        fmt: &mut VideoFormat,
        gl: &mut Gl,
        viewpoint: &VlcViewpoint,
        context: Option<&VlcVideoContext>,
    ) -> VlcResult<(Self::Renderer, Vec<VlcFourcc>)>;
}

/// Stereoscopic pending-change state inside `vout_display_sys_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct StereoState {
    pub mode: VlcStereoscopicMode,
    pub changed: bool,
}

/// OpenGL video output display instance (`vout_display_t` + `vout_display_sys_t`).
#[derive(Debug)]
pub struct OpenGlDisplay<Gl, R> {
    pub gl: Gl,
    pub vgl: R,
    pub source: VideoFormat,
    pub cfg: VoutDisplayCfg,
    pub info: VoutDisplayInfo,
    pub place: VoutDisplayPlace,
    pub place_changed: bool,
    pub is_dirty: bool,
    pub restart_renderer: bool,
    pub stereo: StereoState,
    pub viewpoint: VlcViewpoint,
    pub has_flush: bool,
}

impl<Gl: VlcGlContext, R: VoutDisplayOpenGl> OpenGlDisplay<Gl, R> {
    /// Port of `Open(vout_display_t *vd, video_format_t *fmt, vlc_video_context *context)`.
    pub fn open<GF, RF>(
        api: OpenGlApi,
        source: VideoFormat,
        cfg: VoutDisplayCfg,
        fmt: &mut VideoFormat,
        context: Option<&VlcVideoContext>,
        gl_factory: &mut GF,
        renderer_factory: &mut RF,
    ) -> VlcResult<Self>
    where
        GF: VlcGlFactory<Gl = Gl>,
        RF: VoutDisplayOpenGlFactory<Gl, Renderer = R>,
    {
        if cfg.is_iphone_target && fmt.chroma == VLC_CODEC_CVPX_P010 {
            return Err(VlcError::Generic(
                "VLC_CODEC_CVPX_P010 is unsupported on iOS/iPhone OpenGL".to_owned(),
            ));
        }

        let inherited = match api {
            OpenGlApi::OpenGl => cfg.gl_provider.as_deref(),
            OpenGlApi::OpenGlEs2 => cfg.gles2_provider.as_deref(),
        };
        let gl_name = resolve_gl_provider_name(api, cfg.window_type, source.chroma, inherited);

        let mut gl = gl_factory.create(&cfg, api, gl_name.as_deref())?;

        let place = compute_gl_place(&source, gl.orientation(), cfg.display);
        let place_changed = true;
        gl.resize(cfg.display.width, cfg.display.height);

        gl.make_current()?;

        let has_flush = gl.has_proc_address("glFlush");
        if !has_flush {
            gl.release_current();
            return Err(VlcError::Generic(
                "missing required OpenGL procedure glFlush".to_owned(),
            ));
        }

        let vgl_res = renderer_factory.create(fmt, &mut gl, &cfg.viewpoint, context);
        gl.release_current();

        let (vgl, spu_chromas) = vgl_res?;
        let viewpoint = cfg.viewpoint;

        Ok(Self {
            gl,
            vgl,
            source,
            cfg,
            info: VoutDisplayInfo {
                subpicture_chromas: spu_chromas,
            },
            place,
            place_changed,
            is_dirty: false,
            restart_renderer: false,
            stereo: StereoState {
                mode: VlcStereoscopicMode::default(),
                changed: false,
            },
            viewpoint,
            has_flush,
        })
    }

    /// Port of `PlacePicture(vout_display_t *vd, vout_display_place_t *place, struct vout_display_placement dp)`.
    pub fn place_picture(&mut self, dp: VoutDisplayPlacement) {
        self.place = compute_gl_place(&self.source, self.gl.orientation(), dp);
        self.place_changed = true;
    }

    /// Port of `SetViewpoint`.
    pub fn set_viewpoint(&mut self, vp: &VlcViewpoint) -> VlcResult<()> {
        self.vgl.set_viewpoint(vp)?;
        self.viewpoint = *vp;
        Ok(())
    }

    /// Port of `UpdateFormat`.
    pub fn update_format(
        &mut self,
        fmt: &VideoFormat,
        vctx: Option<&VlcVideoContext>,
    ) -> VlcResult<()> {
        self.gl.make_current()?;
        let ret = self.vgl.update_format(fmt, vctx);
        self.place_changed = true;
        self.gl.release_current();
        ret
    }

    /// Port of `SetDisplaySize`.
    pub fn set_display_size(&mut self, width: u32, height: u32) -> VlcResult<()> {
        self.cfg.display.width = width;
        self.cfg.display.height = height;
        let dp = self.cfg.display;
        self.place_picture(dp);
        self.gl.resize(width, height);
        Ok(())
    }

    /// Port of `ChangeSourceProjection`.
    pub fn change_source_projection(
        &mut self,
        projection: VideoProjectionMode,
    ) -> VlcResult<()> {
        self.cfg.projection = projection;
        let dp = self.cfg.display;
        self.place_picture(dp);
        self.restart_renderer = true;
        Ok(())
    }

    /// Port of `SetStereoMode`.
    pub fn set_stereo_mode(&mut self, mode: VlcStereoscopicMode) -> VlcResult<()> {
        let dp = self.cfg.display;
        self.place_picture(dp);
        self.stereo.mode = mode;
        self.stereo.changed = true;
        Ok(())
    }

    /// Port of `PlacementChanged`.
    pub fn placement_changed(&mut self, _place: Option<&VoutDisplayPlace>) -> VlcResult<()> {
        let dp = self.cfg.display;
        self.place_picture(dp);
        Ok(())
    }

    /// Port of `AspectChanged`.
    pub fn aspect_changed(&mut self, source: Option<&VideoFormat>) -> VlcResult<()> {
        if let Some(src) = source {
            self.source = src.clone();
        }
        self.placement_changed(None)
    }

    /// Port of `PictureRender` (`ops.prepare`).
    pub fn prepare(
        &mut self,
        pic: &VlcPicture,
        subpicture: Option<&VlcRenderSubpicture>,
        _date: VlcTick,
    ) {
        if self.gl.make_current().is_ok() {
            if self.stereo.changed {
                self.vgl.change_stereo_mode(self.stereo.mode);
                self.stereo.changed = false;
            }

            if self.restart_renderer {
                self.vgl.change_projection(self.cfg.projection);
                self.restart_renderer = false;
            }

            if self.place_changed {
                self.vgl
                    .set_output_size(self.cfg.display.width, self.cfg.display.height);
                self.vgl.viewport(
                    self.place.x,
                    self.place.y,
                    self.place.width,
                    self.place.height,
                );
                self.place_changed = false;
            }

            self.vgl.prepare(pic, subpicture);
            self.vgl.display();

            if self.has_flush {
                self.gl.flush();
            }
            self.gl.release_current();
            self.is_dirty = true;
        }
    }

    /// Port of `PictureDisplay` (`ops.display`).
    pub fn display(&mut self, _pic: Option<&VlcPicture>) {
        if self.is_dirty {
            self.gl.swap();
        }
    }

    /// Port of `Close(vout_display_t *vd)` (`ops.close`).
    pub fn close(mut self) {
        let _ = self.gl.make_current();
        drop(self.vgl);
        self.gl.release_current();
        drop(self.gl);
    }
}

/// Computes OpenGL bottom-left viewport placement accounting for `gl->orientation`.
pub fn compute_gl_place(
    source: &VideoFormat,
    transform: VideoTransform,
    mut dp: VoutDisplayPlacement,
) -> VoutDisplayPlace {
    let mut rotated_source = source.clone();
    rotated_source.transform_by(transform.inverse());

    if transform.is_swap() {
        std::mem::swap(&mut dp.width, &mut dp.height);
    }

    let mut place = vout_display_place_picture(&rotated_source, &dp);
    place.y = dp.height as i32 - (place.y + place.height as i32);

    if transform.is_swap() {
        place = VoutDisplayPlace {
            x: place.y,
            y: place.x,
            width: place.height,
            height: place.width,
        };
    }

    place
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockGl {
        orientation: VideoTransform,
        has_flush: bool,
        is_current: bool,
        resized: Vec<(u32, u32)>,
        flushes: usize,
        swaps: usize,
        created_with_name: Option<String>,
    }

    impl VlcGlContext for MockGl {
        fn orientation(&self) -> VideoTransform {
            self.orientation
        }

        fn make_current(&mut self) -> VlcResult<()> {
            self.is_current = true;
            Ok(())
        }

        fn release_current(&mut self) {
            self.is_current = false;
        }

        fn resize(&mut self, width: u32, height: u32) {
            self.resized.push((width, height));
        }

        fn swap(&mut self) {
            self.swaps += 1;
        }

        fn has_proc_address(&self, name: &str) -> bool {
            name == "glFlush" && self.has_flush
        }

        fn flush(&mut self) {
            self.flushes += 1;
        }
    }

    struct MockGlFactory {
        orientation: VideoTransform,
        has_flush: bool,
        last_name: Option<String>,
        last_api: Option<OpenGlApi>,
    }

    impl VlcGlFactory for MockGlFactory {
        type Gl = MockGl;

        fn create(
            &mut self,
            _cfg: &VoutDisplayCfg,
            api: OpenGlApi,
            name: Option<&str>,
        ) -> VlcResult<Self::Gl> {
            self.last_api = Some(api);
            self.last_name = name.map(str::to_owned);
            Ok(MockGl {
                orientation: self.orientation,
                has_flush: self.has_flush,
                created_with_name: name.map(str::to_owned),
                ..MockGl::default()
            })
        }
    }

    #[derive(Debug, Default)]
    struct MockRenderer {
        viewpoints: Vec<VlcViewpoint>,
        stereo_modes: Vec<VlcStereoscopicMode>,
        projections: Vec<VideoProjectionMode>,
        output_sizes: Vec<(u32, u32)>,
        viewports: Vec<(i32, i32, u32, u32)>,
        prepares: usize,
        displays: usize,
        format_updates: usize,
    }

    impl VoutDisplayOpenGl for MockRenderer {
        fn set_viewpoint(&mut self, vp: &VlcViewpoint) -> VlcResult<()> {
            self.viewpoints.push(*vp);
            Ok(())
        }

        fn update_format(
            &mut self,
            _fmt: &VideoFormat,
            _vctx: Option<&VlcVideoContext>,
        ) -> VlcResult<()> {
            self.format_updates += 1;
            Ok(())
        }

        fn change_stereo_mode(&mut self, mode: VlcStereoscopicMode) {
            self.stereo_modes.push(mode);
        }

        fn change_projection(&mut self, projection: VideoProjectionMode) {
            self.projections.push(projection);
        }

        fn set_output_size(&mut self, width: u32, height: u32) {
            self.output_sizes.push((width, height));
        }

        fn viewport(&mut self, x: i32, y: i32, width: u32, height: u32) {
            self.viewports.push((x, y, width, height));
        }

        fn prepare(&mut self, _pic: &VlcPicture, _subpicture: Option<&VlcRenderSubpicture>) {
            self.prepares += 1;
        }

        fn display(&mut self) {
            self.displays += 1;
        }
    }

    struct MockRendererFactory;

    impl VoutDisplayOpenGlFactory<MockGl> for MockRendererFactory {
        type Renderer = MockRenderer;

        fn create(
            &mut self,
            _fmt: &mut VideoFormat,
            gl: &mut MockGl,
            _viewpoint: &VlcViewpoint,
            _context: Option<&VlcVideoContext>,
        ) -> VlcResult<(Self::Renderer, Vec<VlcFourcc>)> {
            assert!(gl.is_current);
            Ok((
                MockRenderer::default(),
                vec![VlcFourcc::from_bytes(*b"RGBA")],
            ))
        }
    }

    fn sample_source(w: u32, h: u32, chroma: VlcFourcc) -> VideoFormat {
        VideoFormat {
            chroma,
            width: w,
            height: h,
            visible_width: w,
            visible_height: h,
            sar_num: 1,
            sar_den: 1,
            ..VideoFormat::default()
        }
    }

    #[test]
    fn test_module_descriptors_and_constants() {
        assert_eq!(OPENGL_MODULE.api, OpenGlApi::OpenGl);
        assert_eq!(OPENGL_MODULE.module_varname, "gl");
        assert_eq!(OPENGL_MODULE.priority, 270);
        assert_eq!(OPENGL_MODULE.shortcuts, &["opengl", "gl"]);

        assert_eq!(OPENGLES2_MODULE.api, OpenGlApi::OpenGlEs2);
        assert_eq!(OPENGLES2_MODULE.module_varname, "gles2");
        assert_eq!(OPENGLES2_MODULE.priority, 265);
        assert_eq!(OPENGLES2_MODULE.shortcuts, &["opengles2", "gles2"]);
    }

    #[test]
    fn test_x11_glx_override_and_iphone_cvpx_guard() {
        assert_eq!(
            resolve_gl_provider_name(
                OpenGlApi::OpenGl,
                WindowType::Xid,
                VLC_CODEC_NVDEC_OPAQUE,
                Some("any"),
            ),
            Some("glx".to_owned())
        );
        assert_eq!(
            resolve_gl_provider_name(
                OpenGlApi::OpenGl,
                WindowType::Xid,
                VLC_CODEC_VDPAU_VIDEO,
                Some("egl"),
            ),
            Some("egl".to_owned())
        );
        assert_eq!(
            resolve_gl_provider_name(
                OpenGlApi::OpenGlEs2,
                WindowType::Xid,
                VLC_CODEC_NVDEC_OPAQUE,
                Some("any"),
            ),
            Some("any".to_owned())
        );

        let mut fmt = sample_source(1920, 1080, VLC_CODEC_CVPX_P010);
        let source = fmt.clone();
        let cfg = VoutDisplayCfg {
            is_iphone_target: true,
            ..VoutDisplayCfg::default()
        };
        let mut gl_factory = MockGlFactory {
            orientation: VideoTransform::Normal,
            has_flush: true,
            last_name: None,
            last_api: None,
        };
        let mut renderer_factory = MockRendererFactory;
        let err = OpenGlDisplay::open(
            OpenGlApi::OpenGl,
            source,
            cfg,
            &mut fmt,
            None,
            &mut gl_factory,
            &mut renderer_factory,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn test_place_picture_normal_and_rotated() {
        let source = sample_source(1920, 1080, VlcFourcc::from_bytes(*b"I420"));
        let dp = VoutDisplayPlacement {
            width: 1920,
            height: 1200,
            sar: VlcRational::new(1, 1),
        };

        let vd_place = vout_display_place_picture(&source, &dp);
        let gl_place = compute_gl_place(&source, VideoTransform::Normal, dp);
        assert_eq!(gl_place.x, vd_place.x);
        assert_eq!(
            gl_place.y,
            dp.height as i32 - (vd_place.y + vd_place.height as i32)
        );
        assert_eq!(gl_place.width, 1920);
        assert_eq!(gl_place.height, 1080);

        let dp_portrait = VoutDisplayPlacement {
            width: 1200,
            height: 1920,
            sar: VlcRational::new(1, 1),
        };
        let rotated = compute_gl_place(&source, VideoTransform::R90, dp_portrait);
        assert_eq!(rotated.width, 1200);
        assert_eq!(rotated.height, 675);
        assert_eq!(rotated.x, 0);
        assert_eq!(rotated.y, 622);
    }

    #[test]
    fn test_render_display_lifecycle_and_dirty_flags() {
        let mut fmt = sample_source(1280, 720, VlcFourcc::from_bytes(*b"I420"));
        let source = fmt.clone();
        let cfg = VoutDisplayCfg {
            display: VoutDisplayPlacement {
                width: 1280,
                height: 720,
                sar: VlcRational::new(1, 1),
            },
            ..VoutDisplayCfg::default()
        };
        let mut gl_factory = MockGlFactory {
            orientation: VideoTransform::Normal,
            has_flush: true,
            last_name: None,
            last_api: None,
        };
        let mut renderer_factory = MockRendererFactory;

        let mut disp = OpenGlDisplay::open(
            OpenGlApi::OpenGl,
            source,
            cfg,
            &mut fmt,
            None,
            &mut gl_factory,
            &mut renderer_factory,
        )
        .expect("open succeeds");

        assert!(!disp.is_dirty);
        assert!(disp.place_changed);
        assert_eq!(disp.info.subpicture_chromas.len(), 1);

        // Display before any prepare must not swap.
        disp.display(None);
        assert_eq!(disp.gl.swaps, 0);

        disp.set_stereo_mode(VlcStereoscopicMode::Anaglyph)
            .expect("set stereo");
        disp.change_source_projection(VideoProjectionMode::Equirectangular)
            .expect("set projection");

        let pic = VlcPicture {
            format: fmt.clone(),
            frame: VlcFrame::new(Vec::new()),
        };
        disp.prepare(&pic, None, VLC_TICK_0);
        assert!(disp.is_dirty);
        assert!(!disp.place_changed);
        assert!(!disp.stereo.changed);
        assert!(!disp.restart_renderer);
        assert_eq!(disp.vgl.stereo_modes, vec![VlcStereoscopicMode::Anaglyph]);
        assert_eq!(
            disp.vgl.projections,
            vec![VideoProjectionMode::Equirectangular]
        );
        assert_eq!(disp.vgl.output_sizes, vec![(1280, 720)]);
        assert_eq!(disp.vgl.viewports, vec![(0, 0, 1280, 720)]);
        assert_eq!(disp.gl.flushes, 1);

        disp.display(Some(&pic));
        assert_eq!(disp.gl.swaps, 1);

        let vp = VlcViewpoint {
            yaw: 15.0,
            pitch: -5.0,
            roll: 0.0,
            fov: 75.0,
        };
        disp.set_viewpoint(&vp).expect("set viewpoint");
        assert_eq!(disp.viewpoint, vp);

        disp.update_format(&fmt, None).expect("update format");
        assert!(disp.place_changed);
        assert_eq!(disp.vgl.format_updates, 1);

        disp.close();
    }

    #[test]
    fn test_open_fails_without_gl_flush() {
        let mut fmt = sample_source(640, 480, VlcFourcc::from_bytes(*b"I420"));
        let source = fmt.clone();
        let cfg = VoutDisplayCfg::default();
        let mut gl_factory = MockGlFactory {
            orientation: VideoTransform::Normal,
            has_flush: false,
            last_name: None,
            last_api: None,
        };
        let mut renderer_factory = MockRendererFactory;

        let res = OpenGlDisplay::open(
            OpenGlApi::OpenGl,
            source,
            cfg,
            &mut fmt,
            None,
            &mut gl_factory,
            &mut renderer_factory,
        );
        assert!(matches!(res, Err(VlcError::Generic(_))));
    }
}
