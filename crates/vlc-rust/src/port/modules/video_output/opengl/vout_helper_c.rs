//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/vout_helper.c`
//! (and accompanying declarations from `modules/video_output/opengl/vout_helper.h`).
//!
//! Upstream provenance:
//! - File: `modules/video_output/opengl/vout_helper.c`
//! - Copyright (C) 2004-2016 VLC authors and VideoLAN
//! - Copyright (C) 2009, 2011 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::prelude::*;

/// `VLC_CODEC_RGBA` fourcc used by OpenGL subpicture rendering.
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// Supported subpicture chromas reported by `vout_display_opengl_New`.
/// Mirrors `gl_subpicture_chromas[] = { VLC_CODEC_RGBA, 0 }`.
pub const GL_SUBPICTURE_CHROMAS: &[VlcFourcc] = &[VLC_CODEC_RGBA];

/// Option description constants from `vout_helper.h`.
pub const GLINTEROP_TEXT: &str = "Open GL/GLES hardware interop";
pub const GLINTEROP_LONGTEXT: &str = "Force a \"glinterop\" module.";
pub const GLSAMPLER_TEXT: &str = "Open GL/GLES sampler";
pub const GLSAMPLER_LONGTEXT: &str = "Force an \"opengl sampler\" module.";

/// Default, minimum, and maximum viewpoint field-of-view in degrees (`vlc_viewpoint.h`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;

/// Maximum valid stereoscopic output mode (`VIDEO_STEREO_OUTPUT_MAX`).
pub const VIDEO_STEREO_OUTPUT_MAX: i32 = 4;

/// Picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VideoOrientation {
    #[default]
    Normal = 0,
    Transposed = 1,
    AntiTransposed = 2,
    HFlipped = 3,
    VFlipped = 4,
    Rotated180 = 5,
    Rotated270 = 6,
    Rotated90 = 7,
}

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

impl VideoProjectionMode {
    /// Converts a raw integer option value into a `VideoProjectionMode` if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Rectangular),
            1 => Some(Self::Equirectangular),
            0x100 => Some(Self::CubemapLayoutStandard),
            _ => None,
        }
    }

    /// Returns the raw integer discriminant used in VLC config chains.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Stereoscopic display output mode (`vlc_stereoscopic_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcStereoscopicMode {
    #[default]
    Auto = 0,
    Stereo = 1,
    LeftOnly = 2,
    RightOnly = 3,
    SideBySide = 4,
}

impl VlcStereoscopicMode {
    /// Converts a raw integer option value into a `VlcStereoscopicMode` if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Auto),
            1 => Some(Self::Stereo),
            2 => Some(Self::LeftOnly),
            3 => Some(Self::RightOnly),
            4 => Some(Self::SideBySide),
            _ => None,
        }
    }

    /// Returns the raw integer discriminant used in VLC config chains.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Viewpoint angles and field of view (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcViewpoint {
    /// Mirrors `vlc_viewpoint_init`.
    pub const fn new() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }

    /// Mirrors `vlc_viewpoint_clip`.
    pub fn clip(&mut self) {
        self.yaw %= 360.0;
        self.pitch %= 360.0;
        self.roll %= 360.0;
        self.fov = self
            .fov
            .clamp(FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX);
    }
}

/// Dolby Vision metadata subset used by `CreateFilters`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DolbyVisionMeta {
    pub rpu_present: bool,
    pub el_present: bool,
    pub bl_present: bool,
}

/// Video format description (`video_format_t` subset needed by OpenGL vout helper).
#[derive(Debug, Clone, PartialEq)]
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
    pub has_palette: bool,
    pub orientation: VideoOrientation,
    pub projection_mode: VideoProjectionMode,
    pub pose: VlcViewpoint,
    pub dovi: DolbyVisionMeta,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VlcFourcc(0),
            i_width: 0,
            i_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            i_sar_num: 1,
            i_sar_den: 1,
            has_palette: false,
            orientation: VideoOrientation::Normal,
            projection_mode: VideoProjectionMode::Rectangular,
            pose: VlcViewpoint::new(),
            dovi: DolbyVisionMeta::default(),
        }
    }
}

impl VideoFormat {
    /// Mirrors `video_format_IsSameChroma`.
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.i_chroma == other.i_chroma
    }
}

/// Picture container passed to `vout_display_opengl_Prepare`.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Vec<u8>>,
    pub pts: VlcTick,
}

impl Picture {
    /// Creates a picture with the given format and empty plane buffers.
    pub fn new(format: VideoFormat) -> Self {
        Self {
            format,
            planes: Vec::new(),
            pts: VLC_TICK_INVALID,
        }
    }
}

/// Subpicture render batch passed to `vout_display_opengl_Prepare`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcRenderSubpicture {
    pub regions: Vec<SubpictureRegion>,
}

/// Single subpicture region within `VlcRenderSubpicture`.
#[derive(Debug, Clone, PartialEq)]
pub struct SubpictureRegion {
    pub chroma: VlcFourcc,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Opaque video context handle (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcVideoContext {
    pub device_type: String,
}

/// Module option chain node (`config_chain_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigChainEntry {
    pub name: String,
    pub value: String,
}

impl ConfigChainEntry {
    /// Creates a new configuration key/value entry.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// OpenGL API capability snapshot (`struct vlc_gl_api`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcGlApi {
    pub glsl_version: i32,
    pub is_gles: bool,
    pub supports_multisample: bool,
    pub supports_sampler3d: bool,
    pub version_string: String,
    pub max_texture_size: u32,
    pub last_gl_error: u32,
    pub finish_calls: u64,
    pub flush_calls: u64,
}

impl Default for VlcGlApi {
    fn default() -> Self {
        Self {
            glsl_version: 120,
            is_gles: false,
            supports_multisample: true,
            supports_sampler3d: true,
            version_string: "3.3.0".to_string(),
            max_texture_size: 8192,
            last_gl_error: 0,
            finish_calls: 0,
            flush_calls: 0,
        }
    }
}

impl VlcGlApi {
    /// Mirrors `vlc_gl_api_Init(&vgl->api, gl)`.
    pub fn init(gl: &VlcGlContext) -> VlcResult<Self> {
        if gl.fail_api_init {
            return Err(VlcError::Generic("vlc_gl_api_Init failed".to_string()));
        }
        Ok(Self {
            glsl_version: if gl.is_gles { 300 } else { 330 },
            is_gles: gl.is_gles,
            supports_multisample: true,
            supports_sampler3d: true,
            version_string: gl.gl_version.clone(),
            max_texture_size: gl.max_texture_size,
            last_gl_error: gl.pending_gl_error,
            finish_calls: 0,
            flush_calls: 0,
        })
    }

    /// Mirrors `GL_ASSERT_NOERROR(vt)`.
    pub fn assert_no_error(&self) -> VlcResult<()> {
        if self.last_gl_error == 0 {
            Ok(())
        } else {
            Err(VlcError::Generic(format!(
                "OpenGL error: 0x{:04x}",
                self.last_gl_error
            )))
        }
    }

    /// Mirrors `vt->Finish()`.
    pub fn finish(&mut self) {
        self.finish_calls += 1;
    }

    /// Mirrors `vt->Flush()`.
    pub fn flush(&mut self) {
        self.flush_calls += 1;
    }
}

/// OpenGL context (`vlc_gl_t`) holding configuration variables, hardware limits,
/// and diagnostic logs/injection hooks for deterministic behavior.
#[derive(Debug, Clone)]
pub struct VlcGlContext {
    pub orientation: VideoOrientation,
    pub is_gles: bool,
    pub gl_version: String,
    pub max_texture_size: u32,
    pub vars: HashMap<String, i64>,
    pub logs: Vec<String>,
    /// Optional forced interop output chroma override (e.g., to model hardware conversion).
    pub interop_chroma_override: Option<VlcFourcc>,
    /// Fault injection flags for testing initialization and update paths.
    pub fail_api_init: bool,
    pub fail_interop: bool,
    pub fail_filters_new: bool,
    pub fail_pl_scale: bool,
    pub fail_renderer: bool,
    pub fail_renderer_replace: bool,
    pub fail_init_framebuffers: bool,
    pub fail_sub_interop: bool,
    pub fail_sub_renderer: bool,
    pub pending_gl_error: u32,
}

impl Default for VlcGlContext {
    fn default() -> Self {
        Self {
            orientation: VideoOrientation::Normal,
            is_gles: false,
            gl_version: "3.3.0".to_string(),
            max_texture_size: 8192,
            vars: HashMap::new(),
            logs: Vec::new(),
            interop_chroma_override: None,
            fail_api_init: false,
            fail_interop: false,
            fail_filters_new: false,
            fail_pl_scale: false,
            fail_renderer: false,
            fail_renderer_replace: false,
            fail_init_framebuffers: false,
            fail_sub_interop: false,
            fail_sub_renderer: false,
            pending_gl_error: 0,
        }
    }
}

impl VlcGlContext {
    /// Creates a new OpenGL context with default capabilities.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `var_InheritInteger(gl, name)` with default 0 when unset.
    pub fn var_inherit_integer(&self, name: &str) -> i32 {
        self.vars.get(name).copied().unwrap_or(0) as i32
    }

    /// Sets an integer configuration variable on the GL context.
    pub fn set_var_integer(&mut self, name: impl Into<String>, value: i64) {
        self.vars.insert(name.into(), value);
    }

    fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("err: {}", msg.into()));
    }

    fn msg_warn(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("warn: {}", msg.into()));
    }

    fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("dbg: {}", msg.into()));
    }
}

/// Hardware/software texture interop (`struct vlc_gl_interop`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlInterop {
    pub fmt_in: VideoFormat,
    pub for_subpictures: bool,
}

impl VlcGlInterop {
    /// Mirrors `vlc_gl_interop_New(gl, context, fmt)`.
    pub fn new(
        gl: &VlcGlContext,
        _context: Option<&VlcVideoContext>,
        fmt: &VideoFormat,
    ) -> VlcResult<Self> {
        if gl.fail_interop {
            return Err(VlcError::Generic("vlc_gl_interop_New failed".to_string()));
        }
        let mut fmt_in = fmt.clone();
        if let Some(override_chroma) = gl.interop_chroma_override {
            fmt_in.i_chroma = override_chroma;
        }
        Ok(Self {
            fmt_in,
            for_subpictures: false,
        })
    }

    /// Mirrors `vlc_gl_interop_NewForSubpictures(gl)`.
    pub fn new_for_subpictures(gl: &VlcGlContext) -> VlcResult<Self> {
        if gl.fail_sub_interop {
            return Err(VlcError::Generic(
                "vlc_gl_interop_NewForSubpictures failed".to_string(),
            ));
        }
        let mut fmt_in = VideoFormat::default();
        fmt_in.i_chroma = VLC_CODEC_RGBA;
        Ok(Self {
            fmt_in,
            for_subpictures: true,
        })
    }
}

/// Concrete OpenGL picture renderer state (`struct vlc_gl_renderer`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlRenderer {
    pub vp: VlcViewpoint,
    pub projection_mode: VideoProjectionMode,
    pub stereo_mode: VlcStereoscopicMode,
    pub target_width: u32,
    pub target_height: u32,
}

impl Default for VlcGlRenderer {
    fn default() -> Self {
        Self {
            vp: VlcViewpoint::new(),
            projection_mode: VideoProjectionMode::Rectangular,
            stereo_mode: VlcStereoscopicMode::Auto,
            target_width: 0,
            target_height: 0,
        }
    }
}

impl VlcGlRenderer {
    /// Constructs a renderer from an optional filter config chain.
    pub fn from_config(config: &[ConfigChainEntry]) -> Self {
        let mut renderer = Self::default();
        for entry in config {
            match entry.name.as_str() {
                "projection-mode" => {
                    if let Ok(raw) = entry.value.parse::<i32>() {
                        renderer.projection_mode = match raw {
                            0 => VideoProjectionMode::Rectangular,
                            1 => VideoProjectionMode::Equirectangular,
                            0x100 => VideoProjectionMode::CubemapLayoutStandard,
                            _ => VideoProjectionMode::Equirectangular,
                        };
                    }
                }
                "video-stereo-mode" => {
                    if let Ok(raw) = entry.value.parse::<i32>() {
                        renderer.stereo_mode =
                            VlcStereoscopicMode::from_i32(raw).unwrap_or(VlcStereoscopicMode::Auto);
                    }
                }
                _ => {}
            }
        }
        renderer
    }

    /// Mirrors `vlc_gl_renderer_SetViewpoint`.
    pub fn set_viewpoint(&mut self, vp: &VlcViewpoint) -> VlcResult<()> {
        if !vp.yaw.is_finite()
            || !vp.pitch.is_finite()
            || !vp.roll.is_finite()
            || !vp.fov.is_finite()
        {
            return Err(VlcError::InvalidArg(
                "non-finite viewpoint component".to_string(),
            ));
        }
        let mut clipped = *vp;
        clipped.clip();
        self.vp = clipped;
        Ok(())
    }
}

/// Filter node inside `VlcGlFilters` (`struct vlc_gl_filter`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlFilter {
    pub id: usize,
    pub name: String,
    pub config: Vec<ConfigChainEntry>,
    pub renderer_sys: Option<VlcGlRenderer>,
}

/// Viewport rectangle tracked by `VlcGlFilters`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GlViewport {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// OpenGL filter chain (`struct vlc_gl_filters`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlFilters {
    pub orientation: VideoOrientation,
    pub filters: Vec<VlcGlFilter>,
    pub framebuffers_initialized: bool,
    pub output_width: u32,
    pub output_height: u32,
    pub viewport: GlViewport,
    pub last_picture_pts: Option<VlcTick>,
    pub draw_count: u64,
    next_filter_id: usize,
}

impl VlcGlFilters {
    /// Mirrors `vlc_gl_filters_New`.
    pub fn new(
        gl: &VlcGlContext,
        _api: &VlcGlApi,
        _interop: &VlcGlInterop,
        orientation: VideoOrientation,
    ) -> VlcResult<Self> {
        if gl.fail_filters_new {
            return Err(VlcError::Generic("vlc_gl_filters_New failed".to_string()));
        }
        Ok(Self {
            orientation,
            filters: Vec::new(),
            framebuffers_initialized: false,
            output_width: 0,
            output_height: 0,
            viewport: GlViewport::default(),
            last_picture_pts: None,
            draw_count: 0,
            next_filter_id: 1,
        })
    }

    /// Mirrors `vlc_gl_filters_Append`.
    pub fn append(
        &mut self,
        gl: &VlcGlContext,
        name: &str,
        config: &[ConfigChainEntry],
    ) -> VlcResult<usize> {
        if self.framebuffers_initialized {
            return Err(VlcError::Generic(
                "cannot append filter after framebuffers are initialized".to_string(),
            ));
        }
        if name == "pl_scale" && gl.fail_pl_scale {
            return Err(VlcError::Generic("pl_scale filter failed".to_string()));
        }
        if name == "renderer" && gl.fail_renderer {
            return Err(VlcError::Generic("renderer filter failed".to_string()));
        }

        let id = self.next_filter_id;
        self.next_filter_id += 1;
        let renderer_sys = if name == "renderer" {
            Some(VlcGlRenderer::from_config(config))
        } else {
            None
        };
        self.filters.push(VlcGlFilter {
            id,
            name: name.to_string(),
            config: config.to_vec(),
            renderer_sys,
        });
        Ok(id)
    }

    /// Mirrors `vlc_gl_filters_Replace`.
    pub fn replace(
        &mut self,
        gl: &VlcGlContext,
        filter_id: usize,
        name: &str,
        config: &[ConfigChainEntry],
    ) -> VlcResult<usize> {
        if gl.fail_renderer_replace {
            return Err(VlcError::Generic("vlc_gl_filters_Replace failed".to_string()));
        }
        let pos = self
            .filters
            .iter()
            .position(|f| f.id == filter_id)
            .ok_or_else(|| VlcError::NotFound(format!("filter id {filter_id}")))?;

        let new_id = self.next_filter_id;
        self.next_filter_id += 1;
        let mut renderer_sys = if name == "renderer" {
            Some(VlcGlRenderer::from_config(config))
        } else {
            None
        };
        if let Some(ref mut r) = renderer_sys {
            r.target_width = self.output_width;
            r.target_height = self.output_height;
        }
        self.filters[pos] = VlcGlFilter {
            id: new_id,
            name: name.to_string(),
            config: config.to_vec(),
            renderer_sys,
        };
        Ok(new_id)
    }

    /// Mirrors `vlc_gl_filters_InitFramebuffers`.
    pub fn init_framebuffers(&mut self, gl: &VlcGlContext) -> VlcResult<()> {
        if gl.fail_init_framebuffers {
            return Err(VlcError::Generic(
                "vlc_gl_filters_InitFramebuffers failed".to_string(),
            ));
        }
        self.framebuffers_initialized = true;
        Ok(())
    }

    /// Returns a mutable reference to a filter's embedded renderer by filter ID.
    pub fn renderer_mut(&mut self, filter_id: usize) -> Option<&mut VlcGlRenderer> {
        self.filters
            .iter_mut()
            .find(|f| f.id == filter_id)
            .and_then(|f| f.renderer_sys.as_mut())
    }

    /// Returns an immutable reference to a filter's embedded renderer by filter ID.
    pub fn renderer(&self, filter_id: usize) -> Option<&VlcGlRenderer> {
        self.filters
            .iter()
            .find(|f| f.id == filter_id)
            .and_then(|f| f.renderer_sys.as_ref())
    }

    /// Mirrors `vlc_gl_filters_SetOutputSize`.
    pub fn set_output_size(&mut self, width: u32, height: u32) -> VlcResult<()> {
        self.output_width = width;
        self.output_height = height;
        for f in &mut self.filters {
            if let Some(ref mut r) = f.renderer_sys {
                r.target_width = width;
                r.target_height = height;
            }
        }
        Ok(())
    }

    /// Mirrors `vlc_gl_filters_SetViewport`.
    pub fn set_viewport(&mut self, x: i32, y: i32, width: u32, height: u32) {
        self.viewport = GlViewport {
            x,
            y,
            width,
            height,
        };
    }

    /// Mirrors `vlc_gl_filters_UpdatePicture`.
    pub fn update_picture(&mut self, picture: &Picture) -> VlcResult<()> {
        self.last_picture_pts = Some(picture.pts);
        Ok(())
    }

    /// Mirrors `vlc_gl_filters_Draw`.
    pub fn draw(&mut self) -> VlcResult<()> {
        if !self.framebuffers_initialized {
            return Err(VlcError::Generic(
                "filters framebuffers not initialized".to_string(),
            ));
        }
        self.draw_count += 1;
        Ok(())
    }
}

/// Subpicture OpenGL renderer (`struct vlc_gl_sub_renderer`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlSubRenderer {
    pub output_width: u32,
    pub output_height: u32,
    pub prepared_regions: usize,
    pub draw_count: u64,
}

impl VlcGlSubRenderer {
    /// Mirrors `vlc_gl_sub_renderer_New`.
    pub fn new(
        gl: &VlcGlContext,
        _api: &VlcGlApi,
        _interop: &VlcGlInterop,
    ) -> VlcResult<Self> {
        if gl.fail_sub_renderer {
            return Err(VlcError::Generic(
                "vlc_gl_sub_renderer_New failed".to_string(),
            ));
        }
        Ok(Self {
            output_width: 0,
            output_height: 0,
            prepared_regions: 0,
            draw_count: 0,
        })
    }

    /// Mirrors `vlc_gl_sub_renderer_Prepare`.
    pub fn prepare(&mut self, subpicture: Option<&VlcRenderSubpicture>) -> VlcResult<()> {
        self.prepared_regions = subpicture.map_or(0, |s| s.regions.len());
        Ok(())
    }

    /// Mirrors `vlc_gl_sub_renderer_SetOutputSize`.
    pub fn set_output_size(&mut self, width: u32, height: u32) {
        self.output_width = width;
        self.output_height = height;
    }

    /// Mirrors `vlc_gl_sub_renderer_Draw`.
    pub fn draw(&mut self) -> VlcResult<()> {
        self.draw_count += 1;
        Ok(())
    }
}

/// Internal renderer configuration used when restarting the renderer filter.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct RendererConfig {
    projection: VideoProjectionMode,
    stereo_mode: VlcStereoscopicMode,
}

/// Pure-Rust equivalent of GNU `strverscmp(s1, s2)` used in `vout_display_opengl_New`
/// to verify OpenGL version strings against `"2.0"`.
pub fn strverscmp(s1: &str, s2: &str) -> Ordering {
    let b1 = s1.as_bytes();
    let b2 = s2.as_bytes();
    let mut i = 0;

    while i < b1.len() && i < b2.len() {
        let c1 = b1[i];
        let c2 = b2[i];
        if c1 != c2 {
            let d1 = c1.is_ascii_digit();
            let d2 = c2.is_ascii_digit();
            if d1 || d2 {
                // Backtrack to the start of the contiguous digit run in the common prefix.
                let mut start = i;
                while start > 0 && b1[start - 1].is_ascii_digit() {
                    start -= 1;
                }
                if start < i || (d1 && d2) {
                    return compare_digit_runs(&b1[start..], &b2[start..]);
                }
            }
            return c1.cmp(&c2);
        }
        i += 1;
    }

    b1.len().cmp(&b2.len())
}

fn compare_digit_runs(a: &[u8], b: &[u8]) -> Ordering {
    let a_len = a.iter().take_while(|c| c.is_ascii_digit()).count();
    let b_len = b.iter().take_while(|c| c.is_ascii_digit()).count();
    let da = &a[..a_len];
    let db = &b[..b_len];

    let za = da.iter().take_while(|&&c| c == b'0').count();
    let zb = db.iter().take_while(|&&c| c == b'0').count();

    // Fractional-style comparison when leading zeros are present (matching glibc strverscmp).
    if za > 0 || zb > 0 {
        return match zb.cmp(&za) {
            Ordering::Equal => da.cmp(db),
            ord => ord,
        };
    }

    match da.len().cmp(&db.len()) {
        Ordering::Equal => da.cmp(db),
        ord => ord,
    }
}

/// Resizes `fmt` proportionally so both `i_width` and `i_height` fit within
/// `max_tex_size`. Mirrors `ResizeFormatToGLMaxTexSize`.
pub fn resize_format_to_gl_max_tex_size(fmt: &mut VideoFormat, max_tex_size: u32) {
    if max_tex_size == 0 || fmt.i_width == 0 || fmt.i_height == 0 {
        return;
    }
    let max = max_tex_size as u64;
    if fmt.i_width > fmt.i_height {
        let vis_w = fmt.i_visible_width as u64;
        let vis_h = fmt.i_visible_height as u64;
        let nw_w = max;
        let nw_vis_w = nw_w * vis_w / (fmt.i_width as u64);

        fmt.i_height = (nw_w * (fmt.i_height as u64) / (fmt.i_width as u64)) as u32;
        fmt.i_width = nw_w as u32;
        if vis_w != 0 {
            fmt.i_visible_height = (nw_vis_w * vis_h / vis_w) as u32;
        }
        fmt.i_visible_width = nw_vis_w as u32;
    } else {
        let vis_w = fmt.i_visible_width as u64;
        let vis_h = fmt.i_visible_height as u64;
        let nw_h = max;
        let nw_vis_h = nw_h * vis_h / (fmt.i_height as u64);

        fmt.i_width = (nw_h * (fmt.i_width as u64) / (fmt.i_height as u64)) as u32;
        fmt.i_height = nw_h as u32;
        if vis_h != 0 {
            fmt.i_visible_width = (nw_vis_h * vis_w / vis_h) as u32;
        }
        fmt.i_visible_height = nw_vis_h as u32;
    }
}

/// Builds the OpenGL filter chain (`pl_scale` when upscaling/downscaling/DoVi is
/// requested, followed by `renderer`) and initializes framebuffers.
/// Mirrors `CreateFilters`.
fn create_filters(
    gl: &mut VlcGlContext,
    api: &VlcGlApi,
    interop: &VlcGlInterop,
) -> VlcResult<(VlcGlFilters, usize)> {
    let mut filters = match VlcGlFilters::new(gl, api, interop, gl.orientation) {
        Ok(f) => f,
        Err(err) => {
            gl.msg_err("Could not create filters");
            return Err(err);
        }
    };

    let fmt_in = &interop.fmt_in;
    let upscaler = gl.var_inherit_integer("gl-upscaler");
    let downscaler = gl.var_inherit_integer("gl-downscaler");
    let has_dovi = fmt_in.dovi.rpu_present && !fmt_in.dovi.el_present;

    if upscaler != 0 || downscaler != 0 || has_dovi {
        let cfg = [
            ConfigChainEntry::new("upscaler", upscaler.to_string()),
            ConfigChainEntry::new("downscaler", downscaler.to_string()),
        ];

        if filters.append(gl, "pl_scale", &cfg).is_err() {
            if upscaler != 0 {
                gl.msg_err(format!(
                    "Could not apply upscaler filter, ignoring --gl-upscaler={upscaler}"
                ));
            }
            if downscaler != 0 {
                gl.msg_err(format!(
                    "Could not apply downscaler filter, ignoring --gl-downscaler={downscaler}"
                ));
            }
        }
    }

    let renderer_filter_id = match filters.append(gl, "renderer", &[]) {
        Ok(id) => id,
        Err(err) => {
            gl.msg_warn(format!(
                "Could not create renderer for {}",
                fmt_in.i_chroma
            ));
            return Err(err);
        }
    };
    api.assert_no_error()?;

    if let Err(err) = filters.init_framebuffers(gl) {
        gl.msg_err("Could not init filters framebuffers");
        return Err(err);
    }

    Ok((filters, renderer_filter_id))
}

/// Main OpenGL / OpenGL ES video output helper (`struct vout_display_opengl_t`).
#[derive(Debug, Clone)]
pub struct VoutDisplayOpenGL {
    pub gl: VlcGlContext,
    pub api: VlcGlApi,
    pub interop: VlcGlInterop,
    pub renderer_filter_id: usize,
    pub filters: VlcGlFilters,
    pub sub_interop: VlcGlInterop,
    pub sub_renderer: VlcGlSubRenderer,
    pub viewpoint: VlcViewpoint,
    pub projection: VideoProjectionMode,
    pub stereo_mode: VlcStereoscopicMode,
}

impl VoutDisplayOpenGL {
    /// Mirrors `vout_display_opengl_New`.
    ///
    /// Returns the initialized `VoutDisplayOpenGL` and the static slice of supported
    /// subpicture chromas (`GL_SUBPICTURE_CHROMAS`), updating `fmt` with the interop's
    /// input format (and clamping to `GL_MAX_TEXTURE_SIZE` if needed).
    pub fn new(
        fmt: &mut VideoFormat,
        mut gl: VlcGlContext,
        viewpoint: Option<&VlcViewpoint>,
        context: Option<&VlcVideoContext>,
    ) -> VlcResult<(Self, &'static [VlcFourcc])> {
        let api = VlcGlApi::init(&gl)?;

        if !api.is_gles {
            let supports_shaders = strverscmp(&api.version_string, "2.0") != Ordering::Less;
            if !supports_shaders {
                gl.msg_err("shaders not supported, bailing out");
                return Err(VlcError::Unsupported(
                    "OpenGL shaders (< 2.0) not supported".to_string(),
                ));
            }
        }

        let max_tex_size = api.max_texture_size;
        if fmt.i_width > max_tex_size || fmt.i_height > max_tex_size {
            resize_format_to_gl_max_tex_size(fmt, max_tex_size);
        }

        let interop = match VlcGlInterop::new(&gl, context, fmt) {
            Ok(i) => i,
            Err(err) => {
                gl.msg_err("Could not create interop");
                return Err(err);
            }
        };
        api.assert_no_error()?;

        let (filters, renderer_filter_id) = match create_filters(&mut gl, &api, &interop) {
            Ok(res) => res,
            Err(err) => {
                gl.msg_err("Could not create filters");
                return Err(err);
            }
        };
        api.assert_no_error()?;

        let sub_interop = match VlcGlInterop::new_for_subpictures(&gl) {
            Ok(si) => si,
            Err(err) => {
                gl.msg_err("Could not create sub interop");
                return Err(err);
            }
        };
        api.assert_no_error()?;

        let sub_renderer = match VlcGlSubRenderer::new(&gl, &api, &sub_interop) {
            Ok(sr) => sr,
            Err(err) => {
                gl.msg_err("Could not create sub renderer");
                return Err(err);
            }
        };
        api.assert_no_error()?;

        let projection_mode = gl.var_inherit_integer("projection-mode");
        let projection = VideoProjectionMode::from_i32(projection_mode)
            .unwrap_or(fmt.projection_mode);

        let stereo_mode_raw = gl.var_inherit_integer("video-stereo-mode");
        let stereo_mode = if stereo_mode_raw > 0 && stereo_mode_raw <= VIDEO_STEREO_OUTPUT_MAX {
            VlcStereoscopicMode::from_i32(stereo_mode_raw).unwrap_or(VlcStereoscopicMode::Auto)
        } else {
            VlcStereoscopicMode::Auto
        };

        let mut vgl = Self {
            gl,
            api,
            interop,
            renderer_filter_id,
            filters,
            sub_interop,
            sub_renderer,
            viewpoint: VlcViewpoint::new(),
            projection,
            stereo_mode,
        };

        if fmt.projection_mode != VideoProjectionMode::Rectangular {
            if let Some(vp) = viewpoint {
                if vgl.set_viewpoint(vp).is_err() {
                    vgl.gl.msg_err("Could not set viewpoint");
                }
            } else {
                vgl.gl.msg_err("Could not set viewpoint");
            }
        }

        // Forward changes to the input format requested by the interop.
        *fmt = vgl.interop.fmt_in.clone();

        vgl.api.assert_no_error()?;
        Ok((vgl, GL_SUBPICTURE_CHROMAS))
    }

    /// Returns a reference to the active renderer inside `filters`.
    pub fn renderer(&self) -> Option<&VlcGlRenderer> {
        self.filters.renderer(self.renderer_filter_id)
    }

    /// Returns a mutable reference to the active renderer inside `filters`.
    pub fn renderer_mut(&mut self) -> Option<&mut VlcGlRenderer> {
        self.filters.renderer_mut(self.renderer_filter_id)
    }

    /// Mirrors `RestartRenderer`.
    fn restart_renderer(&mut self, config: RendererConfig) -> VlcResult<()> {
        let proj_str = if config.projection == VideoProjectionMode::Rectangular {
            "0"
        } else {
            "-1"
        };
        let chain = [
            ConfigChainEntry::new(
                "video-stereo-mode",
                config.stereo_mode.as_i32().to_string(),
            ),
            ConfigChainEntry::new("projection-mode", proj_str),
        ];

        let new_renderer_id =
            match self
                .filters
                .replace(&self.gl, self.renderer_filter_id, "renderer", &chain)
            {
                Ok(id) => id,
                Err(err) => {
                    self.gl.msg_err(format!(
                        "Could not re-create renderer filter for projection={} stereo_mode={}",
                        config.projection.as_i32(),
                        config.stereo_mode.as_i32()
                    ));
                    return Err(err);
                }
            };

        self.renderer_filter_id = new_renderer_id;
        let vp = self.viewpoint;
        if let Some(renderer) = self.filters.renderer_mut(self.renderer_filter_id) {
            let _ = renderer.set_viewpoint(&vp);
        }
        Ok(())
    }

    /// Mirrors `vout_display_opengl_ChangeProjection`.
    pub fn change_projection(&mut self, projection: VideoProjectionMode) -> VlcResult<()> {
        let config = RendererConfig {
            projection,
            stereo_mode: self.stereo_mode,
        };
        self.restart_renderer(config)?;
        self.projection = projection;
        self.gl.msg_dbg(format!(
            "Changed to projection mode {}",
            projection.as_i32()
        ));
        Ok(())
    }

    /// Mirrors `vout_display_opengl_ChangeStereoMode`.
    pub fn change_stereo_mode(&mut self, stereo_mode: VlcStereoscopicMode) -> VlcResult<()> {
        let config = RendererConfig {
            projection: self.projection,
            stereo_mode,
        };
        self.restart_renderer(config)?;
        self.stereo_mode = stereo_mode;
        self.gl.msg_dbg(format!(
            "Changed to stereo mode {}",
            stereo_mode.as_i32()
        ));
        Ok(())
    }

    /// Mirrors `vout_display_opengl_UpdateFormat`.
    ///
    /// Preserves the previous valid state if interop creation, chroma matching,
    /// or filter chain creation fails.
    pub fn update_format(
        &mut self,
        fmt: &VideoFormat,
        vctx: Option<&VlcVideoContext>,
    ) -> VlcResult<()> {
        if fmt.has_palette {
            return Err(VlcError::InvalidArg(
                "palettized video format is not supported".to_string(),
            ));
        }

        let interop = match VlcGlInterop::new(&self.gl, vctx, fmt) {
            Ok(i) => i,
            Err(err) => {
                self.gl.msg_err("Could not create interop");
                return Err(err);
            }
        };

        if !interop.fmt_in.is_same_chroma(fmt) {
            self.gl.msg_warn(format!(
                "Could not update format, the interop changed the requested chroma from {} to {}",
                fmt.i_chroma, interop.fmt_in.i_chroma
            ));
            return Err(VlcError::Generic(
                "interop changed requested chroma".to_string(),
            ));
        }

        let (mut filters, renderer_filter_id) =
            create_filters(&mut self.gl, &self.api, &interop)?;

        let vp = self.viewpoint;
        if let Some(renderer) = filters.renderer_mut(renderer_filter_id) {
            let _ = renderer.set_viewpoint(&vp);
        }

        self.interop = interop;
        self.filters = filters;
        self.renderer_filter_id = renderer_filter_id;

        Ok(())
    }

    /// Mirrors `vout_display_opengl_Delete`, flushing and finishing GL state cleanly.
    pub fn delete(mut self) -> VlcResult<()> {
        self.api.assert_no_error()?;
        self.api.finish();
        self.api.flush();
        self.api.assert_no_error()?;
        Ok(())
    }

    /// Mirrors `vout_display_opengl_SetViewpoint`.
    pub fn set_viewpoint(&mut self, vp: &VlcViewpoint) -> VlcResult<()> {
        let renderer = self
            .filters
            .renderer_mut(self.renderer_filter_id)
            .ok_or_else(|| VlcError::NoObj)?;
        renderer.set_viewpoint(vp)?;
        self.viewpoint = *vp;
        Ok(())
    }

    /// Mirrors `vout_display_opengl_SetOutputSize`.
    pub fn set_output_size(&mut self, width: u32, height: u32) -> VlcResult<()> {
        self.filters.set_output_size(width, height)?;
        self.sub_renderer.set_output_size(width, height);
        Ok(())
    }

    /// Mirrors `vout_display_opengl_Viewport`.
    pub fn viewport(&mut self, x: i32, y: i32, width: u32, height: u32) {
        self.filters.set_viewport(x, y, width, height);
    }

    /// Mirrors `vout_display_opengl_Prepare`.
    pub fn prepare(
        &mut self,
        picture: &Picture,
        subpicture: Option<&VlcRenderSubpicture>,
    ) -> VlcResult<()> {
        self.api.assert_no_error()?;
        self.filters.update_picture(picture)?;
        self.sub_renderer.prepare(subpicture)?;
        self.api.assert_no_error()?;
        Ok(())
    }

    /// Mirrors `vout_display_opengl_Display`.
    pub fn display(&mut self) -> VlcResult<()> {
        self.api.assert_no_error()?;
        self.filters.draw()?;
        self.sub_renderer.draw()?;
        self.api.assert_no_error()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_format_clamps_to_max_texture_size() {
        let mut landscape = VideoFormat {
            i_width: 7680,
            i_height: 4320,
            i_visible_width: 7680,
            i_visible_height: 4320,
            ..VideoFormat::default()
        };
        resize_format_to_gl_max_tex_size(&mut landscape, 4096);
        assert_eq!(landscape.i_width, 4096);
        assert_eq!(landscape.i_height, 2304);
        assert_eq!(landscape.i_visible_width, 4096);
        assert_eq!(landscape.i_visible_height, 2304);

        let mut portrait = VideoFormat {
            i_width: 2160,
            i_height: 3840,
            i_visible_width: 2000,
            i_visible_height: 3840,
            ..VideoFormat::default()
        };
        resize_format_to_gl_max_tex_size(&mut portrait, 1920);
        assert_eq!(portrait.i_height, 1920);
        assert_eq!(portrait.i_width, 1080);
        assert_eq!(portrait.i_visible_height, 1920);
        assert_eq!(portrait.i_visible_width, 1000);
    }

    #[test]
    fn gl_version_strverscmp_checks_shader_support() {
        assert_eq!(strverscmp("1.5", "2.0"), Ordering::Less);
        assert_eq!(strverscmp("2.0", "2.0"), Ordering::Equal);
        assert_eq!(strverscmp("4.6.0 NVIDIA 535", "2.0"), Ordering::Greater);
        assert_eq!(strverscmp("10.0", "2.0"), Ordering::Greater);

        let mut gl = VlcGlContext::new();
        gl.gl_version = "1.5".to_string();
        let mut fmt = VideoFormat::default();
        let err = VoutDisplayOpenGL::new(&mut fmt, gl, None, None).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn lifecycle_filters_and_viewpoint_transitions() {
        let mut gl = VlcGlContext::new();
        gl.max_texture_size = 4096;
        gl.set_var_integer("gl-upscaler", 2);
        gl.set_var_integer("projection-mode", VideoProjectionMode::Equirectangular.as_i32() as i64);
        gl.set_var_integer("video-stereo-mode", VlcStereoscopicMode::SideBySide.as_i32() as i64);

        let mut fmt = VideoFormat {
            i_chroma: VlcFourcc::from_bytes(*b"I420"),
            i_width: 1920,
            i_height: 1080,
            i_visible_width: 1920,
            i_visible_height: 1080,
            projection_mode: VideoProjectionMode::Equirectangular,
            ..VideoFormat::default()
        };
        let initial_vp = VlcViewpoint {
            yaw: 45.0,
            pitch: -10.0,
            roll: 0.0,
            fov: 90.0,
        };

        let (mut vgl, chromas) =
            VoutDisplayOpenGL::new(&mut fmt, gl, Some(&initial_vp), None).unwrap();
        assert_eq!(chromas, &[VLC_CODEC_RGBA]);
        assert_eq!(vgl.filters.filters.len(), 2);
        assert_eq!(vgl.filters.filters[0].name, "pl_scale");
        assert_eq!(vgl.filters.filters[1].name, "renderer");
        assert_eq!(vgl.projection, VideoProjectionMode::Equirectangular);
        assert_eq!(vgl.stereo_mode, VlcStereoscopicMode::SideBySide);
        assert_eq!(vgl.viewpoint.yaw, 45.0);

        vgl.set_output_size(1280, 720).unwrap();
        vgl.viewport(0, 0, 1280, 720);
        assert_eq!(vgl.sub_renderer.output_width, 1280);
        assert_eq!(vgl.filters.viewport.height, 720);

        let mut pic = Picture::new(fmt.clone());
        pic.pts = vlc_tick_from_ms(40);
        let sub = VlcRenderSubpicture {
            regions: vec![SubpictureRegion {
                chroma: VLC_CODEC_RGBA,
                x: 10,
                y: 20,
                width: 100,
                height: 32,
                pixels: vec![0; 100 * 32 * 4],
            }],
        };
        vgl.prepare(&pic, Some(&sub)).unwrap();
        vgl.display().unwrap();
        assert_eq!(vgl.filters.draw_count, 1);
        assert_eq!(vgl.sub_renderer.prepared_regions, 1);
        assert_eq!(vgl.sub_renderer.draw_count, 1);

        vgl.change_projection(VideoProjectionMode::Rectangular).unwrap();
        vgl.change_stereo_mode(VlcStereoscopicMode::LeftOnly).unwrap();
        assert_eq!(vgl.projection, VideoProjectionMode::Rectangular);
        assert_eq!(vgl.stereo_mode, VlcStereoscopicMode::LeftOnly);
        assert_eq!(vgl.renderer().unwrap().vp.yaw, 45.0);

        vgl.delete().unwrap();
    }

    #[test]
    fn update_format_preserves_state_on_chroma_mismatch_and_succeeds_on_valid_change() {
        let mut fmt = VideoFormat {
            i_chroma: VlcFourcc::from_bytes(*b"NV12"),
            i_width: 1280,
            i_height: 720,
            i_visible_width: 1280,
            i_visible_height: 720,
            ..VideoFormat::default()
        };
        let (mut vgl, _) =
            VoutDisplayOpenGL::new(&mut fmt, VlcGlContext::new(), None, None).unwrap();

        let vp = VlcViewpoint {
            yaw: 15.0,
            pitch: 5.0,
            roll: 0.0,
            fov: 75.0,
        };
        vgl.set_viewpoint(&vp).unwrap();

        // Simulate interop altering the requested chroma -> UpdateFormat must fail without clobbering state.
        vgl.gl.interop_chroma_override = Some(VlcFourcc::from_bytes(*b"RGBA"));
        let new_fmt = VideoFormat {
            i_chroma: VlcFourcc::from_bytes(*b"I420"),
            i_width: 1920,
            i_height: 1080,
            i_visible_width: 1920,
            i_visible_height: 1080,
            ..VideoFormat::default()
        };
        assert!(vgl.update_format(&new_fmt, None).is_err());
        assert_eq!(vgl.interop.fmt_in.i_chroma, VlcFourcc::from_bytes(*b"NV12"));

        // Clear override and update format cleanly -> viewpoint is preserved on the new renderer.
        vgl.gl.interop_chroma_override = None;
        vgl.update_format(&new_fmt, None).unwrap();
        assert_eq!(vgl.interop.fmt_in.i_chroma, VlcFourcc::from_bytes(*b"I420"));
        assert_eq!(vgl.renderer().unwrap().vp, vp);
    }
}
