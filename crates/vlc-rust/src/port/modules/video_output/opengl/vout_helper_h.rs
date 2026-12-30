//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/vout_helper.h`.
//!
//! OpenGL `vout_display` helper definitions, module option descriptors, and
//! `VoutDisplayOpenGl` state/rendering interface.
//!
//! Upstream provenance:
//! - Source: `modules/video_output/opengl/vout_helper.h`
//! - Copyright (C) 2004-2016 VLC authors and VideoLAN
//! - Copyright (C) 2009 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Option label for `"glinterop"` (`GLINTEROP_TEXT`).
pub const GLINTEROP_TEXT: &str = "Open GL/GLES hardware interop";

/// Option description for `"glinterop"` (`GLINTEROP_LONGTEXT`).
pub const GLINTEROP_LONGTEXT: &str = "Force a \"glinterop\" module.";

/// Option label for `"gl-sampler"` (`GLSAMPLER_TEXT`).
pub const GLSAMPLER_TEXT: &str = "Open GL/GLES sampler";

/// Option description for `"gl-sampler"` (`GLSAMPLER_LONGTEXT`).
pub const GLSAMPLER_LONGTEXT: &str = "Force an \"opengl sampler\" module.";

/// Option label for `"gl-upscaler"` (`VLC_GL_UPSCALER_TEXT`, from `gl_scale.h`).
pub const VLC_GL_UPSCALER_TEXT: &str = "OpenGL upscaler";

/// Option description for `"gl-upscaler"` (`VLC_GL_UPSCALER_LONGTEXT`, from `gl_scale.h`).
pub const VLC_GL_UPSCALER_LONGTEXT: &str = "Upscaler filter to apply during rendering";

/// Option label for `"gl-downscaler"` (`VLC_GL_DOWNSCALER_TEXT`, from `gl_scale.h`).
pub const VLC_GL_DOWNSCALER_TEXT: &str = "OpenGL downscaler";

/// Option description for `"gl-downscaler"` (`VLC_GL_DOWNSCALER_LONGTEXT`, from `gl_scale.h`).
pub const VLC_GL_DOWNSCALER_LONGTEXT: &str = "Downscaler filter to apply during rendering";

/// Default horizontal/vertical field-of-view in degrees for `VlcViewpoint`.
pub const DEFAULT_VIEWPOINT_FOV_DEGREES: f32 = 80.0;

/// Supported subpicture chromas advertised by the OpenGL renderer (`gl_subpicture_chromas`).
pub const GL_SUBPICTURE_CHROMAS: [VlcFourcc; 1] = [VlcFourcc::from_bytes(*b"RGBA")];

/// Scaling filter presets matching `enum vlc_gl_scale` in `gl_scale.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum GlScaleFilter {
    #[default]
    Builtin = 0,
    Spline16 = 1,
    Spline36 = 2,
    Spline64 = 3,
    Mitchell = 4,
    Bicubic = 5,
    EwaLanczos = 6,
    Nearest = 7,
    Bilinear = 8,
    Gaussian = 9,
    Lanczos = 10,
    Ginseng = 11,
    EwaGinseng = 12,
    EwaHann = 13,
    CatmullRom = 14,
    Robidoux = 15,
    RobidouxSharp = 16,
    EwaRobidoux = 17,
    EwaRobidouxSharp = 18,
    Sinc = 19,
    EwaJinc = 20,
}

impl GlScaleFilter {
    /// Converts a raw integer option value into a `GlScaleFilter`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Builtin),
            1 => Some(Self::Spline16),
            2 => Some(Self::Spline36),
            3 => Some(Self::Spline64),
            4 => Some(Self::Mitchell),
            5 => Some(Self::Bicubic),
            6 => Some(Self::EwaLanczos),
            7 => Some(Self::Nearest),
            8 => Some(Self::Bilinear),
            9 => Some(Self::Gaussian),
            10 => Some(Self::Lanczos),
            11 => Some(Self::Ginseng),
            12 => Some(Self::EwaGinseng),
            13 => Some(Self::EwaHann),
            14 => Some(Self::CatmullRom),
            15 => Some(Self::Robidoux),
            16 => Some(Self::RobidouxSharp),
            17 => Some(Self::EwaRobidoux),
            18 => Some(Self::EwaRobidouxSharp),
            19 => Some(Self::Sinc),
            20 => Some(Self::EwaJinc),
            _ => None,
        }
    }
}

/// Kind of VLC module configuration option emitted by `add_glopts()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum GlOptionKind {
    Module { capability: &'static str, default: &'static str },
    Integer { default: i64 },
}

/// Static descriptor representing one option registered by `add_glopts()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GlOptionDescriptor {
    pub name: &'static str,
    pub section: Option<&'static str>,
    pub text: &'static str,
    pub longtext: &'static str,
    pub kind: GlOptionKind,
}

/// Equivalent of the C `add_glopts()` macro in `vout_helper.h`.
pub const fn gl_option_descriptors() -> [GlOptionDescriptor; 4] {
    [
        GlOptionDescriptor {
            name: "glinterop",
            section: None,
            text: GLINTEROP_TEXT,
            longtext: GLINTEROP_LONGTEXT,
            kind: GlOptionKind::Module {
                capability: "glinterop",
                default: "any",
            },
        },
        GlOptionDescriptor {
            name: "gl-sampler",
            section: None,
            text: GLSAMPLER_TEXT,
            longtext: GLSAMPLER_LONGTEXT,
            kind: GlOptionKind::Module {
                capability: "opengl sampler",
                default: "any",
            },
        },
        GlOptionDescriptor {
            name: "gl-upscaler",
            section: Some("Scaling"),
            text: VLC_GL_UPSCALER_TEXT,
            longtext: VLC_GL_UPSCALER_LONGTEXT,
            kind: GlOptionKind::Integer {
                default: GlScaleFilter::Builtin as i64,
            },
        },
        GlOptionDescriptor {
            name: "gl-downscaler",
            section: Some("Scaling"),
            text: VLC_GL_DOWNSCALER_TEXT,
            longtext: VLC_GL_DOWNSCALER_LONGTEXT,
            kind: GlOptionKind::Integer {
                default: GlScaleFilter::Builtin as i64,
            },
        },
    ]
}

/// OpenGL API flavour (`vlc_gl_api_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GlApiType {
    #[default]
    OpenGl,
    OpenGlEs,
}

/// Spherical camera orientation (`vlc_viewpoint_t`).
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
            fov: DEFAULT_VIEWPOINT_FOV_DEGREES,
        }
    }
}

impl VlcViewpoint {
    /// Creates a validated viewpoint, rejecting non-finite components or non-positive FOV.
    pub fn validated(yaw: f32, pitch: f32, roll: f32, fov: f32) -> VlcResult<Self> {
        if !yaw.is_finite() || !pitch.is_finite() || !roll.is_finite() || !fov.is_finite() {
            return Err(VlcError::InvalidArg("viewpoint contains non-finite value".into()));
        }
        if fov <= 0.0 || fov >= 180.0 {
            return Err(VlcError::InvalidArg(format!(
                "viewpoint fov {fov} out of valid range (0, 180)"
            )));
        }
        Ok(Self { yaw, pitch, roll, fov })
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

/// Stereoscopic / multiview display mode (`vlc_stereoscopic_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcStereoscopicMode {
    #[default]
    Auto,
    Mono,
    LeftEye,
    RightEye,
    SideBySide,
    TopBottom,
    FrameSequential,
}

/// Video elementary stream geometry and format (`video_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
    pub projection_mode: VideoProjectionMode,
    pub multiview_mode: VlcStereoscopicMode,
    pub viewpoint: VlcViewpoint,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            projection_mode: VideoProjectionMode::Rectangular,
            multiview_mode: VlcStereoscopicMode::Auto,
            viewpoint: VlcViewpoint::default(),
        }
    }
}

impl VideoFormat {
    /// Clamps `width`/`height` (and visible dimensions) to `max_tex_size` while preserving aspect ratio.
    pub fn clamp_to_max_texture_size(&mut self, max_tex_size: u32) -> VlcResult<()> {
        if max_tex_size == 0 || (self.width <= max_tex_size && self.height <= max_tex_size) {
            return Ok(());
        }
        if self.width == 0 || self.height == 0 || self.visible_width == 0 || self.visible_height == 0 {
            return Err(VlcError::InvalidArg(
                "video format dimensions must be non-zero before texture resize".into(),
            ));
        }

        let vis_w = u64::from(self.visible_width);
        let vis_h = u64::from(self.visible_height);
        let orig_w = u64::from(self.width);
        let orig_h = u64::from(self.height);
        let max_t = u64::from(max_tex_size);

        if self.width > self.height {
            let nw_w = max_t;
            let nw_vis_w = (nw_w * vis_w / orig_w).max(1);
            self.height = (nw_w * orig_h / orig_w).max(1) as u32;
            self.width = nw_w as u32;
            self.visible_height = (nw_vis_w * vis_h / vis_w).max(1) as u32;
            self.visible_width = nw_vis_w as u32;
        } else {
            let nw_h = max_t;
            let nw_vis_h = (nw_h * vis_h / orig_h).max(1);
            self.width = (nw_h * orig_w / orig_h).max(1) as u32;
            self.height = nw_h as u32;
            self.visible_width = (nw_vis_h * vis_w / vis_h).max(1) as u32;
            self.visible_height = nw_vis_h as u32;
        }
        Ok(())
    }
}

/// OpenGL context abstraction (`vlc_gl_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlContext {
    pub api_type: GlApiType,
    pub max_texture_size: u32,
    pub orientation: u32,
    pub options: HashMap<String, VlcValue>,
    pub current: bool,
}

impl Default for VlcGlContext {
    fn default() -> Self {
        Self {
            api_type: GlApiType::OpenGl,
            max_texture_size: 4096,
            orientation: 0,
            options: HashMap::new(),
            current: true,
        }
    }
}

/// Video decoder/hardware context (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcVideoContext {
    pub device_name: String,
    pub chroma: VlcFourcc,
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
}

/// Single rendered subpicture region.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureRegion {
    pub chroma: VlcFourcc,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub alpha: u8,
}

/// Subpicture list passed to `vout_display_opengl_Prepare` (`struct vlc_render_subpicture`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcRenderSubpicture {
    pub regions: Vec<SubpictureRegion>,
    pub render_order: i64,
}

/// Active OpenGL viewport rectangle.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GlViewport {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// OpenGL video output display helper state (`vout_display_opengl_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplayOpenGl {
    pub format: VideoFormat,
    pub gl: VlcGlContext,
    pub video_context: Option<VlcVideoContext>,
    pub viewpoint: VlcViewpoint,
    pub projection: VideoProjectionMode,
    pub stereo_mode: VlcStereoscopicMode,
    pub output_width: u32,
    pub output_height: u32,
    pub viewport: GlViewport,
    pub upscaler: GlScaleFilter,
    pub downscaler: GlScaleFilter,
    pub has_prepared_frame: bool,
    pub last_pts: VlcTick,
    pub subpicture_region_count: usize,
    pub displayed_frames: u64,
}

impl VoutDisplayOpenGl {
    /// Creates a new OpenGL display helper (`vout_display_opengl_New`), clamping `fmt` if needed
    /// and returning the supported subpicture chroma list.
    pub fn new(
        fmt: &mut VideoFormat,
        gl: VlcGlContext,
        viewpoint: Option<&VlcViewpoint>,
        context: Option<VlcVideoContext>,
    ) -> VlcResult<(Self, &'static [VlcFourcc])> {
        if fmt.width == 0 || fmt.height == 0 {
            return Err(VlcError::InvalidArg("video format width and height must be non-zero".into()));
        }
        if !gl.current {
            return Err(VlcError::Generic("OpenGL context is not current".into()));
        }

        fmt.clamp_to_max_texture_size(gl.max_texture_size)?;

        let upscaler = match gl.options.get("gl-upscaler") {
            Some(VlcValue::Int(v)) => i32::try_from(*v)
                .ok()
                .and_then(GlScaleFilter::from_i32)
                .ok_or_else(|| VlcError::BadVar)?,
            None => GlScaleFilter::Builtin,
            _ => return Err(VlcError::BadVar),
        };
        let downscaler = match gl.options.get("gl-downscaler") {
            Some(VlcValue::Int(v)) => i32::try_from(*v)
                .ok()
                .and_then(GlScaleFilter::from_i32)
                .ok_or_else(|| VlcError::BadVar)?,
            None => GlScaleFilter::Builtin,
            _ => return Err(VlcError::BadVar),
        };

        let initial_vp = match viewpoint {
            Some(vp) => VlcViewpoint::validated(vp.yaw, vp.pitch, vp.roll, vp.fov)?,
            None => VlcViewpoint::default(),
        };

        let instance = Self {
            projection: fmt.projection_mode,
            stereo_mode: fmt.multiview_mode,
            output_width: fmt.visible_width.max(fmt.width),
            output_height: fmt.visible_height.max(fmt.height),
            viewport: GlViewport {
                x: 0,
                y: 0,
                width: fmt.visible_width.max(fmt.width),
                height: fmt.visible_height.max(fmt.height),
            },
            format: fmt.clone(),
            gl,
            video_context: context,
            viewpoint: initial_vp,
            upscaler,
            downscaler,
            has_prepared_frame: false,
            last_pts: VLC_TICK_INVALID,
            subpicture_region_count: 0,
            displayed_frames: 0,
        };

        Ok((instance, &GL_SUBPICTURE_CHROMAS))
    }

    /// Updates the rendering viewpoint (`vout_display_opengl_SetViewpoint`).
    pub fn set_viewpoint(&mut self, viewpoint: &VlcViewpoint) -> VlcResult<()> {
        self.viewpoint = VlcViewpoint::validated(
            viewpoint.yaw,
            viewpoint.pitch,
            viewpoint.roll,
            viewpoint.fov,
        )?;
        Ok(())
    }

    /// Sets the target output surface size (`vout_display_opengl_SetOutputSize`).
    pub fn set_output_size(&mut self, width: u32, height: u32) {
        self.output_width = width;
        self.output_height = height;
    }

    /// Updates the GL viewport rectangle (`vout_display_opengl_Viewport`).
    pub fn set_viewport(&mut self, x: i32, y: i32, width: u32, height: u32) {
        self.viewport = GlViewport { x, y, width, height };
    }

    /// Uploads/prepares picture and subpicture state (`vout_display_opengl_Prepare`).
    pub fn prepare(
        &mut self,
        picture: Option<&Picture>,
        subpicture: Option<&VlcRenderSubpicture>,
    ) -> VlcResult<()> {
        if !self.gl.current {
            return Err(VlcError::Generic("OpenGL context is not current".into()));
        }

        if let Some(pic) = picture {
            if pic.format.width == 0 || pic.format.height == 0 {
                return Err(VlcError::InvalidArg("picture dimensions must be non-zero".into()));
            }
            self.last_pts = pic.frame.pts;
            self.has_prepared_frame = true;
        }

        if let Some(spu) = subpicture {
            for region in &spu.regions {
                if !GL_SUBPICTURE_CHROMAS.contains(&region.chroma) {
                    return Err(VlcError::Unsupported(format!(
                        "unsupported subpicture chroma: {}",
                        region.chroma
                    )));
                }
            }
            self.subpicture_region_count = spu.regions.len();
        } else {
            self.subpicture_region_count = 0;
        }

        Ok(())
    }

    /// Draws the prepared frame (`vout_display_opengl_Display`).
    pub fn display(&mut self) -> VlcResult<()> {
        if !self.gl.current {
            return Err(VlcError::Generic("OpenGL context is not current".into()));
        }
        if !self.has_prepared_frame {
            return Err(VlcError::Generic("no prepared frame available to display".into()));
        }
        self.displayed_frames = self.displayed_frames.saturating_add(1);
        Ok(())
    }

    /// Updates the input video format and optional video context (`vout_display_opengl_UpdateFormat`).
    pub fn update_format(
        &mut self,
        fmt: &VideoFormat,
        vctx: Option<VlcVideoContext>,
    ) -> VlcResult<()> {
        if fmt.width == 0 || fmt.height == 0 {
            return Err(VlcError::InvalidArg("updated format must have non-zero dimensions".into()));
        }
        let mut clamped = fmt.clone();
        clamped.clamp_to_max_texture_size(self.gl.max_texture_size)?;
        self.format = clamped;
        self.video_context = vctx;
        self.has_prepared_frame = false;
        Ok(())
    }

    /// Changes the active video projection mode (`vout_display_opengl_ChangeProjection`).
    pub fn change_projection(&mut self, projection: VideoProjectionMode) -> VlcResult<()> {
        self.projection = projection;
        self.format.projection_mode = projection;
        Ok(())
    }

    /// Changes the active stereoscopic rendering mode (`vout_display_opengl_ChangeStereoMode`).
    pub fn change_stereo_mode(&mut self, stereo_mode: VlcStereoscopicMode) -> VlcResult<()> {
        self.stereo_mode = stereo_mode;
        self.format.multiview_mode = stereo_mode;
        Ok(())
    }
}

/// C-ABI-aligned free function for `vout_display_opengl_New`.
pub fn vout_display_opengl_new(
    fmt: &mut VideoFormat,
    gl: VlcGlContext,
    viewpoint: Option<&VlcViewpoint>,
    context: Option<VlcVideoContext>,
) -> VlcResult<(VoutDisplayOpenGl, &'static [VlcFourcc])> {
    VoutDisplayOpenGl::new(fmt, gl, viewpoint, context)
}

/// C-ABI-aligned free function for `vout_display_opengl_Delete`.
pub fn vout_display_opengl_delete(vgl: VoutDisplayOpenGl) {
    drop(vgl);
}

/// C-ABI-aligned free function for `vout_display_opengl_SetViewpoint`.
pub fn vout_display_opengl_set_viewpoint(
    vgl: &mut VoutDisplayOpenGl,
    viewpoint: &VlcViewpoint,
) -> VlcResult<()> {
    vgl.set_viewpoint(viewpoint)
}

/// C-ABI-aligned free function for `vout_display_opengl_SetOutputSize`.
pub fn vout_display_opengl_set_output_size(
    vgl: &mut VoutDisplayOpenGl,
    width: u32,
    height: u32,
) {
    vgl.set_output_size(width, height);
}

/// C-ABI-aligned free function for `vout_display_opengl_Viewport`.
pub fn vout_display_opengl_viewport(
    vgl: &mut VoutDisplayOpenGl,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) {
    vgl.set_viewport(x, y, width, height);
}

/// C-ABI-aligned free function for `vout_display_opengl_Prepare`.
pub fn vout_display_opengl_prepare(
    vgl: &mut VoutDisplayOpenGl,
    picture: Option<&Picture>,
    subpicture: Option<&VlcRenderSubpicture>,
) -> VlcResult<()> {
    vgl.prepare(picture, subpicture)
}

/// C-ABI-aligned free function for `vout_display_opengl_Display`.
pub fn vout_display_opengl_display(vgl: &mut VoutDisplayOpenGl) -> VlcResult<()> {
    vgl.display()
}

/// C-ABI-aligned free function for `vout_display_opengl_UpdateFormat`.
pub fn vout_display_opengl_update_format(
    vgl: &mut VoutDisplayOpenGl,
    fmt: &VideoFormat,
    vctx: Option<VlcVideoContext>,
) -> VlcResult<()> {
    vgl.update_format(fmt, vctx)
}

/// C-ABI-aligned free function for `vout_display_opengl_ChangeProjection`.
pub fn vout_display_opengl_change_projection(
    vgl: &mut VoutDisplayOpenGl,
    projection: VideoProjectionMode,
) -> VlcResult<()> {
    vgl.change_projection(projection)
}

/// C-ABI-aligned free function for `vout_display_opengl_ChangeStereoMode`.
pub fn vout_display_opengl_change_stereo_mode(
    vgl: &mut VoutDisplayOpenGl,
    stereo_mode: VlcStereoscopicMode,
) -> VlcResult<()> {
    vgl.change_stereo_mode(stereo_mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_format(width: u32, height: u32) -> VideoFormat {
        VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width,
            height,
            visible_width: width,
            visible_height: height,
            ..VideoFormat::default()
        }
    }

    #[test]
    fn option_descriptors_match_upstream_constants() {
        let opts = gl_option_descriptors();
        assert_eq!(opts.len(), 4);
        assert_eq!(opts[0].name, "glinterop");
        assert_eq!(opts[0].text, GLINTEROP_TEXT);
        assert_eq!(opts[0].longtext, GLINTEROP_LONGTEXT);
        assert_eq!(opts[1].name, "gl-sampler");
        assert_eq!(opts[2].name, "gl-upscaler");
        assert_eq!(opts[3].name, "gl-downscaler");
    }

    #[test]
    fn new_clamps_format_to_max_texture_size() {
        let mut fmt = sample_format(3840, 2160);
        let gl = VlcGlContext {
            max_texture_size: 1920,
            ..VlcGlContext::default()
        };
        let (vgl, chromas) = vout_display_opengl_new(&mut fmt, gl, None, None).unwrap();
        assert_eq!(fmt.width, 1920);
        assert_eq!(fmt.height, 1080);
        assert_eq!(chromas, &[VlcFourcc::from_bytes(*b"RGBA")]);
        assert_eq!(vgl.viewpoint.fov, DEFAULT_VIEWPOINT_FOV_DEGREES);
        vout_display_opengl_delete(vgl);
    }

    #[test]
    fn prepare_display_and_state_transitions() {
        let mut fmt = sample_format(1280, 720);
        let (mut vgl, _) = vout_display_opengl_new(&mut fmt, VlcGlContext::default(), None, None).unwrap();

        assert!(vout_display_opengl_display(&mut vgl).is_err());

        let mut frame = VlcFrame::new(vec![0; 16]);
        frame.pts = vlc_tick_from_ms(33);
        let pic = Picture {
            format: fmt.clone(),
            frame,
        };
        let spu = VlcRenderSubpicture {
            regions: vec![SubpictureRegion {
                chroma: VlcFourcc::from_bytes(*b"RGBA"),
                x: 10,
                y: 20,
                width: 100,
                height: 40,
                alpha: 255,
            }],
            render_order: 1,
        };

        vout_display_opengl_prepare(&mut vgl, Some(&pic), Some(&spu)).unwrap();
        vout_display_opengl_display(&mut vgl).unwrap();
        assert_eq!(vgl.displayed_frames, 1);
        assert_eq!(vgl.subpicture_region_count, 1);
        assert_eq!(vgl.last_pts, vlc_tick_from_ms(33));

        vout_display_opengl_set_output_size(&mut vgl, 1920, 1080);
        vout_display_opengl_viewport(&mut vgl, 0, 0, 1920, 1080);
        vout_display_opengl_change_projection(&mut vgl, VideoProjectionMode::Equirectangular).unwrap();
        vout_display_opengl_change_stereo_mode(&mut vgl, VlcStereoscopicMode::SideBySide).unwrap();
        let vp = VlcViewpoint::validated(15.0, -5.0, 0.0, 90.0).unwrap();
        vout_display_opengl_set_viewpoint(&mut vgl, &vp).unwrap();

        assert_eq!(vgl.projection, VideoProjectionMode::Equirectangular);
        assert_eq!(vgl.stereo_mode, VlcStereoscopicMode::SideBySide);
        assert_eq!(vgl.viewpoint.yaw, 15.0);
    }

    #[test]
    fn rejects_invalid_viewpoint_and_unsupported_subpicture() {
        let mut fmt = sample_format(640, 480);
        let (mut vgl, _) = vout_display_opengl_new(&mut fmt, VlcGlContext::default(), None, None).unwrap();

        let bad_vp = VlcViewpoint {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 0.0,
        };
        assert!(vout_display_opengl_set_viewpoint(&mut vgl, &bad_vp).is_err());

        let bad_spu = VlcRenderSubpicture {
            regions: vec![SubpictureRegion {
                chroma: VlcFourcc::from_bytes(*b"YUVA"),
                x: 0,
                y: 0,
                width: 16,
                height: 16,
                alpha: 255,
            }],
            render_order: 0,
        };
        assert!(vout_display_opengl_prepare(&mut vgl, None, Some(&bad_spu)).is_err());
    }
}
