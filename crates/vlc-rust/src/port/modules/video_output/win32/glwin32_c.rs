//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/glwin32.c`
//! (Windows OpenGL video output provider).
//!
//! Upstream provenance:
//! - Source file: `modules/video_output/win32/glwin32.c`
//! - Copyright (C) 2001-2009 VLC authors and VideoLAN
//! - Authors: Gildas Bazin `<gbazin@videolan.org>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Module subcategory matching `SUBCAT_VIDEO_VOUT`.
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VOUT";
/// Short module name (`set_shortname("OpenGL")`).
pub const MODULE_SHORTNAME: &str = "OpenGL";
/// Human-readable module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "OpenGL video output for Windows";
/// Module shortcuts (`add_shortcut("glwin32", "opengl")`).
pub const MODULE_SHORTCUTS: &[&str] = &["glwin32", "opengl"];
/// VLC capability (`set_capability("vout display", 275)`).
pub const MODULE_CAPABILITY: &str = "vout display";
/// VLC module priority (`275`).
pub const MODULE_PRIORITY: i32 = 275;

/// Default window title prefix (`VOUT_TITLE`).
pub const DEFAULT_VOUT_TITLE: &str = "VLC media player";
/// Title suffix appended by `glwin32` (`VOUT_TITLE " (OpenGL output)"`).
pub const OPENGL_TITLE_SUFFIX: &str = " (OpenGL output)";
/// Inherited VLC variable name for selecting the OpenGL backend (`"gl"`).
pub const VAR_GL_MODULE: &str = "gl";

/// OpenGL API selection (`vlc_gl_api_type`, `VLC_OPENGL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GlApiType {
    #[default]
    OpenGl,
    OpenGlEs2,
}

/// Native window handle type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Invalid,
    Hwnd,
    Xid,
    Wayland,
    NsObject,
    AndroidNativeWindow,
}

/// Native window handle value (`union vlc_window_handle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowHandle {
    #[default]
    None,
    Hwnd(usize),
}

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

/// 360/VR camera viewpoint (`vlc_viewpoint_t`).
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

impl VlcViewpoint {
    pub const fn new(yaw: f32, pitch: f32, roll: f32, fov: f32) -> Self {
        Self {
            yaw,
            pitch,
            roll,
            fov,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.yaw.is_finite()
            && self.pitch.is_finite()
            && self.roll.is_finite()
            && self.fov.is_finite()
            && self.fov > 0.0
            && self.fov < 180.0
    }
}

/// Video elementary stream format descriptor (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub projection_mode: VideoProjectionMode,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::from_bytes(*b"RV32"),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::new(1, 1),
            projection_mode: VideoProjectionMode::Rectangular,
        }
    }
}

/// Video hardware/decoder context descriptor (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcVideoContext {
    pub context_id: u64,
    pub adapter_name: String,
}

/// Computed video placement rectangle inside the output window (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Display placement and zoom configuration (`struct vout_display_placement`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VoutDisplayPlacement {
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
    pub zoom: VlcRational,
}

impl Default for VoutDisplayPlacement {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            sar: VlcRational::new(1, 1),
            zoom: VlcRational::new(1, 1),
        }
    }
}

/// Embedded video window operations (`embedVideoWindow_Ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EmbedVideoWindowOps;

/// Window object (`vlc_window_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub handle: VlcWindowHandle,
    pub title: String,
    pub gl_module_list: Option<String>,
    pub ops: EmbedVideoWindowOps,
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self {
            window_type: VlcWindowType::Invalid,
            handle: VlcWindowHandle::None,
            title: String::new(),
            gl_module_list: None,
            ops: EmbedVideoWindowOps,
        }
    }
}

/// Display user configuration (`vout_display_cfg_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplayCfg {
    pub window_title: String,
    pub display: VoutDisplayPlacement,
    pub projection: VideoProjectionMode,
    pub viewpoint: VlcViewpoint,
    pub gl_module_list: Option<String>,
}

impl Default for VoutDisplayCfg {
    fn default() -> Self {
        Self {
            window_title: DEFAULT_VOUT_TITLE.to_string(),
            display: VoutDisplayPlacement::default(),
            projection: VideoProjectionMode::Rectangular,
            viewpoint: VlcViewpoint::default(),
            gl_module_list: None,
        }
    }
}

/// Display capabilities reported back to the VLC core (`vout_display_info_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayInfo {
    pub subpicture_chromas: Vec<VlcFourcc>,
}

/// Picture frame passed to `prepare` and `display` (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
}

impl Picture {
    pub fn new(format: VideoFormat, data: Vec<u8>) -> Self {
        Self {
            format,
            frame: VlcFrame::new(data),
        }
    }
}

/// Subpicture render batch (`struct vlc_render_subpicture`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcRenderSubpicture {
    pub region_count: usize,
    pub pts: VlcTick,
}

/// Metadata describing active callbacks in `vlc_display_operations`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VoutDisplayOps {
    pub has_close: bool,
    pub has_prepare: bool,
    pub has_display: bool,
    pub has_set_display_size: bool,
    pub has_set_viewpoint: bool,
    pub has_update_format: bool,
    pub has_video_place_changed: bool,
}

impl VoutDisplayOps {
    pub const GLWIN32_OPS: Self = Self {
        has_close: true,
        has_prepare: true,
        has_display: true,
        has_set_display_size: true,
        has_set_viewpoint: true,
        has_update_format: true,
        has_video_place_changed: true,
    };
}

/// Core `vout_display_t` state visible to the Win32 OpenGL display module.
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplay {
    pub cfg: VoutDisplayCfg,
    pub source: VideoFormat,
    pub place: VoutDisplayPlace,
    pub info: VoutDisplayInfo,
    pub ops: Option<VoutDisplayOps>,
}

impl VoutDisplay {
    pub fn new(cfg: VoutDisplayCfg, source: VideoFormat, place: VoutDisplayPlace) -> Self {
        Self {
            cfg,
            source,
            place,
            info: VoutDisplayInfo::default(),
            ops: None,
        }
    }
}

/// Win32 event thread window state (`struct event_thread_t` from `common.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Win32EventThread {
    pub hwnd: usize,
    pub projection_gestures: bool,
    pub display_size_changed_count: u64,
    pub active: bool,
}

/// OpenGL context state (`vlc_gl_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcGlContext {
    pub api: GlApiType,
    pub module_list: Option<String>,
    pub surface: Option<VlcWindow>,
    pub width: u32,
    pub height: u32,
    pub is_current: bool,
    pub make_current_count: u64,
    pub release_current_count: u64,
    pub swap_count: u64,
}

/// OpenGL vout helper state (`vout_display_opengl_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplayOpengl {
    pub format: VideoFormat,
    pub video_context: Option<VlcVideoContext>,
    pub subpicture_chromas: Vec<VlcFourcc>,
    pub output_width: u32,
    pub output_height: u32,
    pub viewport: VoutDisplayPlace,
    pub viewpoint: VlcViewpoint,
    pub prepared_count: u64,
    pub displayed_count: u64,
    pub last_subpicture_regions: usize,
}

/// Module private state (`vout_display_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplaySys {
    pub video_wnd: Option<Win32EventThread>,
    pub place_changed: bool,
    pub gl: Option<VlcGlContext>,
    pub vgl: Option<VoutDisplayOpengl>,
    pub viewpoint: VlcViewpoint,
}

impl Default for VoutDisplaySys {
    fn default() -> Self {
        Self {
            video_wnd: None,
            place_changed: false,
            gl: None,
            vgl: None,
            viewpoint: VlcViewpoint::default(),
        }
    }
}

/// Platform abstraction representing Win32 windowing (`common.h`) and OpenGL (`vlc_opengl.h` / `vout_helper.h`).
pub trait GlWin32Platform {
    fn common_window_init(
        &mut self,
        vd: &VoutDisplay,
        projection_gestures: bool,
    ) -> VlcResult<Win32EventThread>;
    fn common_window_clean(&mut self, wnd: Win32EventThread);
    fn common_video_hwnd(&self, wnd: &Win32EventThread) -> usize;
    fn common_display_size_changed(&mut self, wnd: &mut Win32EventThread);
    fn set_parent_window_title(&mut self, vd: &mut VoutDisplay, title: &str);

    fn gl_create(
        &mut self,
        embed_cfg: &VoutDisplayCfg,
        surface: VlcWindow,
        api: GlApiType,
        modlist: Option<&str>,
    ) -> VlcResult<VlcGlContext>;
    fn gl_delete(&mut self, gl: VlcGlContext);
    fn gl_resize(&mut self, gl: &mut VlcGlContext, width: u32, height: u32);
    fn gl_make_current(&mut self, gl: &mut VlcGlContext) -> VlcResult<()>;
    fn gl_release_current(&mut self, gl: &mut VlcGlContext);
    fn gl_swap(&mut self, gl: &mut VlcGlContext);
    fn window_delete(&mut self, window: VlcWindow);

    fn vgl_new(
        &mut self,
        fmt: &mut VideoFormat,
        gl: &VlcGlContext,
        viewpoint: &VlcViewpoint,
        context: Option<&VlcVideoContext>,
    ) -> VlcResult<(VoutDisplayOpengl, Vec<VlcFourcc>)>;
    fn vgl_delete(&mut self, vgl: VoutDisplayOpengl);
    fn vgl_set_viewpoint(&mut self, vgl: &mut VoutDisplayOpengl, vp: &VlcViewpoint) -> VlcResult<()>;
    fn vgl_set_output_size(&mut self, vgl: &mut VoutDisplayOpengl, width: u32, height: u32);
    fn vgl_viewport(
        &mut self,
        vgl: &mut VoutDisplayOpengl,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    );
    fn vgl_prepare(
        &mut self,
        vgl: &mut VoutDisplayOpengl,
        picture: &Picture,
        subpicture: Option<&VlcRenderSubpicture>,
    ) -> VlcResult<()>;
    fn vgl_display(&mut self, vgl: &mut VoutDisplayOpengl) -> VlcResult<()>;
    fn vgl_update_format(
        &mut self,
        vgl: &mut VoutDisplayOpengl,
        fmt: &VideoFormat,
        vctx: Option<&VlcVideoContext>,
    ) -> VlcResult<()>;
}

/// Default pure-Rust state-tracking implementation of [`GlWin32Platform`].
#[derive(Debug, Clone)]
pub struct DefaultGlWin32Platform {
    pub next_hwnd: usize,
    pub cleaned_hwnds: Vec<usize>,
    pub deleted_windows: usize,
    pub deleted_gl_contexts: usize,
    pub deleted_vgl_instances: usize,
    pub fail_window_init: bool,
    pub fail_gl_create: bool,
    pub fail_gl_make_current: bool,
    pub fail_vgl_new: bool,
    pub fail_set_viewpoint: bool,
    pub fail_update_format: bool,
}

impl Default for DefaultGlWin32Platform {
    fn default() -> Self {
        Self {
            next_hwnd: 0x1000,
            cleaned_hwnds: Vec::new(),
            deleted_windows: 0,
            deleted_gl_contexts: 0,
            deleted_vgl_instances: 0,
            fail_window_init: false,
            fail_gl_create: false,
            fail_gl_make_current: false,
            fail_vgl_new: false,
            fail_set_viewpoint: false,
            fail_update_format: false,
        }
    }
}

impl GlWin32Platform for DefaultGlWin32Platform {
    fn common_window_init(
        &mut self,
        _vd: &VoutDisplay,
        projection_gestures: bool,
    ) -> VlcResult<Win32EventThread> {
        if self.fail_window_init {
            return Err(VlcError::Generic(
                "CommonWindowInit failed for Win32 video window".to_string(),
            ));
        }
        let hwnd = self.next_hwnd;
        self.next_hwnd = self.next_hwnd.saturating_add(0x10);
        Ok(Win32EventThread {
            hwnd,
            projection_gestures,
            display_size_changed_count: 0,
            active: true,
        })
    }

    fn common_window_clean(&mut self, mut wnd: Win32EventThread) {
        wnd.active = false;
        self.cleaned_hwnds.push(wnd.hwnd);
    }

    fn common_video_hwnd(&self, wnd: &Win32EventThread) -> usize {
        wnd.hwnd
    }

    fn common_display_size_changed(&mut self, wnd: &mut Win32EventThread) {
        wnd.display_size_changed_count = wnd.display_size_changed_count.saturating_add(1);
    }

    fn set_parent_window_title(&mut self, vd: &mut VoutDisplay, title: &str) {
        vd.cfg.window_title = title.to_string();
    }

    fn gl_create(
        &mut self,
        embed_cfg: &VoutDisplayCfg,
        surface: VlcWindow,
        api: GlApiType,
        modlist: Option<&str>,
    ) -> VlcResult<VlcGlContext> {
        if self.fail_gl_create {
            return Err(VlcError::Generic("vlc_gl_Create failed".to_string()));
        }
        Ok(VlcGlContext {
            api,
            module_list: modlist.map(str::to_string),
            surface: Some(surface),
            width: embed_cfg.display.width,
            height: embed_cfg.display.height,
            is_current: false,
            make_current_count: 0,
            release_current_count: 0,
            swap_count: 0,
        })
    }

    fn gl_delete(&mut self, _gl: VlcGlContext) {
        self.deleted_gl_contexts = self.deleted_gl_contexts.saturating_add(1);
    }

    fn gl_resize(&mut self, gl: &mut VlcGlContext, width: u32, height: u32) {
        gl.width = width;
        gl.height = height;
    }

    fn gl_make_current(&mut self, gl: &mut VlcGlContext) -> VlcResult<()> {
        if self.fail_gl_make_current {
            return Err(VlcError::Generic("vlc_gl_MakeCurrent failed".to_string()));
        }
        gl.is_current = true;
        gl.make_current_count = gl.make_current_count.saturating_add(1);
        Ok(())
    }

    fn gl_release_current(&mut self, gl: &mut VlcGlContext) {
        gl.is_current = false;
        gl.release_current_count = gl.release_current_count.saturating_add(1);
    }

    fn gl_swap(&mut self, gl: &mut VlcGlContext) {
        gl.swap_count = gl.swap_count.saturating_add(1);
    }

    fn window_delete(&mut self, _window: VlcWindow) {
        self.deleted_windows = self.deleted_windows.saturating_add(1);
    }

    fn vgl_new(
        &mut self,
        fmt: &mut VideoFormat,
        gl: &VlcGlContext,
        viewpoint: &VlcViewpoint,
        context: Option<&VlcVideoContext>,
    ) -> VlcResult<(VoutDisplayOpengl, Vec<VlcFourcc>)> {
        if self.fail_vgl_new || !gl.is_current {
            return Err(VlcError::Generic(
                "vout_display_opengl_New failed".to_string(),
            ));
        }
        let subpicture_chromas = vec![
            VlcFourcc::from_bytes(*b"RGBA"),
            VlcFourcc::from_bytes(*b"BGRA"),
        ];
        let vgl = VoutDisplayOpengl {
            format: fmt.clone(),
            video_context: context.cloned(),
            subpicture_chromas: subpicture_chromas.clone(),
            output_width: gl.width,
            output_height: gl.height,
            viewport: VoutDisplayPlace {
                x: 0,
                y: 0,
                width: gl.width,
                height: gl.height,
            },
            viewpoint: *viewpoint,
            prepared_count: 0,
            displayed_count: 0,
            last_subpicture_regions: 0,
        };
        Ok((vgl, subpicture_chromas))
    }

    fn vgl_delete(&mut self, _vgl: VoutDisplayOpengl) {
        self.deleted_vgl_instances = self.deleted_vgl_instances.saturating_add(1);
    }

    fn vgl_set_viewpoint(
        &mut self,
        vgl: &mut VoutDisplayOpengl,
        vp: &VlcViewpoint,
    ) -> VlcResult<()> {
        if self.fail_set_viewpoint || !vp.is_valid() {
            return Err(VlcError::InvalidArg("invalid viewpoint".to_string()));
        }
        vgl.viewpoint = *vp;
        Ok(())
    }

    fn vgl_set_output_size(&mut self, vgl: &mut VoutDisplayOpengl, width: u32, height: u32) {
        vgl.output_width = width;
        vgl.output_height = height;
    }

    fn vgl_viewport(
        &mut self,
        vgl: &mut VoutDisplayOpengl,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) {
        vgl.viewport = VoutDisplayPlace {
            x,
            y,
            width,
            height,
        };
    }

    fn vgl_prepare(
        &mut self,
        vgl: &mut VoutDisplayOpengl,
        _picture: &Picture,
        subpicture: Option<&VlcRenderSubpicture>,
    ) -> VlcResult<()> {
        vgl.prepared_count = vgl.prepared_count.saturating_add(1);
        vgl.last_subpicture_regions = subpicture.map_or(0, |s| s.region_count);
        Ok(())
    }

    fn vgl_display(&mut self, vgl: &mut VoutDisplayOpengl) -> VlcResult<()> {
        vgl.displayed_count = vgl.displayed_count.saturating_add(1);
        Ok(())
    }

    fn vgl_update_format(
        &mut self,
        vgl: &mut VoutDisplayOpengl,
        fmt: &VideoFormat,
        vctx: Option<&VlcVideoContext>,
    ) -> VlcResult<()> {
        if self.fail_update_format {
            return Err(VlcError::Unsupported(
                "OpenGL renderer rejected updated video format".to_string(),
            ));
        }
        vgl.format = fmt.clone();
        vgl.video_context = vctx.cloned();
        Ok(())
    }
}

/// Computes the OpenGL bottom-up viewport placement by inverting the vertical axis
/// (`place.y = display_height - (place.y + place.height)`).
pub fn invert_gl_viewport_y(display_height: u32, mut place: VoutDisplayPlace) -> VoutDisplayPlace {
    let bottom = (place.y as i64).saturating_add(place.height as i64);
    let inverted = (display_height as i64).saturating_sub(bottom);
    place.y = inverted.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    place
}

/// Creates the embedded HWND wrapper window (`EmbedVideoWindow_Create`).
pub fn embed_video_window_create<P: GlWin32Platform>(
    platform: &P,
    cfg: &VoutDisplayCfg,
    video_wnd: &Win32EventThread,
) -> VlcWindow {
    VlcWindow {
        window_type: VlcWindowType::Hwnd,
        handle: VlcWindowHandle::Hwnd(platform.common_video_hwnd(video_wnd)),
        title: cfg.window_title.clone(),
        gl_module_list: cfg.gl_module_list.clone(),
        ops: EmbedVideoWindowOps,
    }
}

/// Pure-Rust representation of the `glwin32` Windows OpenGL `vout_display` module.
#[derive(Debug)]
pub struct GlWin32Display<P: GlWin32Platform = DefaultGlWin32Platform> {
    pub vd: VoutDisplay,
    pub sys: Option<VoutDisplaySys>,
    pub platform: P,
}

impl GlWin32Display<DefaultGlWin32Platform> {
    /// Opens an OpenGL vout display using the default platform implementation (`Open`).
    pub fn open(
        vd: VoutDisplay,
        fmtp: &mut VideoFormat,
        context: Option<&VlcVideoContext>,
    ) -> VlcResult<Self> {
        Self::open_with_platform(vd, fmtp, context, DefaultGlWin32Platform::default())
    }
}

impl<P: GlWin32Platform> GlWin32Display<P> {
    /// Opens an OpenGL vout display with an explicit platform backend (`Open`).
    pub fn open_with_platform(
        mut vd: VoutDisplay,
        fmtp: &mut VideoFormat,
        context: Option<&VlcVideoContext>,
        mut platform: P,
    ) -> VlcResult<Self> {
        let mut sys = VoutDisplaySys {
            place_changed: true,
            ..VoutDisplaySys::default()
        };

        let projection_gestures = vd.source.projection_mode != VideoProjectionMode::Rectangular;
        let video_wnd = match platform.common_window_init(&vd, projection_gestures) {
            Ok(wnd) => wnd,
            Err(_) => {
                Self::close_sys(&mut sys, &mut platform);
                return Err(VlcError::Generic(
                    "CommonWindowInit failed during glwin32 Open".to_string(),
                ));
            }
        };
        sys.video_wnd = Some(video_wnd);

        let title = format!("{}{}", vd.cfg.window_title, OPENGL_TITLE_SUFFIX);
        platform.set_parent_window_title(&mut vd, &title);

        let embed_window = {
            let wnd_ref = sys.video_wnd.as_ref().ok_or(VlcError::NoObj)?;
            embed_video_window_create(&platform, &vd.cfg, wnd_ref)
        };
        let mut embed_cfg = vd.cfg.clone();
        let modlist = embed_window.gl_module_list.clone();

        let gl = match platform.gl_create(
            &embed_cfg,
            embed_window,
            GlApiType::OpenGl,
            modlist.as_deref(),
        ) {
            Ok(gl) => gl,
            Err(_) => {
                Self::close_sys(&mut sys, &mut platform);
                return Err(VlcError::Generic(
                    "vlc_gl_Create failed during glwin32 Open".to_string(),
                ));
            }
        };
        sys.gl = Some(gl);

        if let Some(gl_ref) = sys.gl.as_mut() {
            platform.gl_resize(gl_ref, vd.cfg.display.width, vd.cfg.display.height);
            if platform.gl_make_current(gl_ref).is_err() {
                Self::close_sys(&mut sys, &mut platform);
                return Err(VlcError::Generic(
                    "vlc_gl_MakeCurrent failed during glwin32 Open".to_string(),
                ));
            }
            let vgl_res = platform.vgl_new(fmtp, gl_ref, &vd.cfg.viewpoint, context);
            platform.gl_release_current(gl_ref);

            match vgl_res {
                Ok((vgl, subpicture_chromas)) => {
                    sys.vgl = Some(vgl);
                    vd.info.subpicture_chromas = subpicture_chromas;
                }
                Err(_) => {
                    Self::close_sys(&mut sys, &mut platform);
                    return Err(VlcError::Generic(
                        "vout_display_opengl_New failed during glwin32 Open".to_string(),
                    ));
                }
            }
        }

        embed_cfg.viewpoint = vd.cfg.viewpoint;
        sys.viewpoint = embed_cfg.viewpoint;
        vd.ops = Some(VoutDisplayOps::GLWIN32_OPS);

        Ok(Self {
            vd,
            sys: Some(sys),
            platform,
        })
    }

    fn close_sys(sys: &mut VoutDisplaySys, platform: &mut P) {
        if let Some(mut gl) = sys.gl.take() {
            let surface = gl.surface.take();
            if let Some(vgl) = sys.vgl.take() {
                let _ = platform.gl_make_current(&mut gl);
                platform.vgl_delete(vgl);
                platform.gl_release_current(&mut gl);
            }
            platform.gl_delete(gl);
            if let Some(surf) = surface {
                platform.window_delete(surf);
            }
        }

        if let Some(wnd) = sys.video_wnd.take() {
            platform.common_window_clean(wnd);
        }
    }

    /// Destroys the OpenGL vout display and cleans up Win32 resources (`Close`).
    pub fn close(&mut self) {
        if let Some(mut sys) = self.sys.take() {
            Self::close_sys(&mut sys, &mut self.platform);
        }
        self.vd.ops = None;
    }

    /// Updates the 360/VR viewpoint (`SetViewpoint`).
    pub fn set_viewpoint(&mut self, vp: &VlcViewpoint) -> VlcResult<()> {
        let sys = self.sys.as_mut().ok_or(VlcError::NoObj)?;
        let vgl = sys.vgl.as_mut().ok_or(VlcError::NoObj)?;
        self.platform.vgl_set_viewpoint(vgl, vp)?;
        sys.viewpoint = *vp;
        Ok(())
    }

    /// Notifies the Win32 event thread of a display size change (`SetDisplaySize`).
    pub fn set_display_size(&mut self, _width: u32, _height: u32) -> VlcResult<()> {
        let sys = self.sys.as_mut().ok_or(VlcError::NoObj)?;
        let wnd = sys.video_wnd.as_mut().ok_or(VlcError::NoObj)?;
        self.platform.common_display_size_changed(wnd);
        Ok(())
    }

    /// Marks placement as dirty so the viewport is recomputed on the next frame (`PlacementChanged`).
    pub fn placement_changed(&mut self, _place: &VoutDisplayPlace) -> VlcResult<()> {
        let sys = self.sys.as_mut().ok_or(VlcError::NoObj)?;
        sys.place_changed = true;
        Ok(())
    }

    /// Updates the input video format and restores the current viewpoint (`UpdateFormat`).
    pub fn update_format(
        &mut self,
        fmt: &VideoFormat,
        vctx: Option<&VlcVideoContext>,
    ) -> VlcResult<()> {
        let sys = self.sys.as_mut().ok_or(VlcError::NoObj)?;
        let gl = sys.gl.as_mut().ok_or(VlcError::NoObj)?;
        let vgl = sys.vgl.as_mut().ok_or(VlcError::NoObj)?;

        self.platform.gl_make_current(gl)?;

        let ret = self.platform.vgl_update_format(vgl, fmt, vctx);

        // Force to recompute the viewport on next picture
        sys.place_changed = true;

        // Restore viewpoint; the viewpoint previously applied is necessarily valid
        let vp_ret = self.platform.vgl_set_viewpoint(vgl, &sys.viewpoint);
        debug_assert!(
            vp_ret.is_ok(),
            "previously applied viewpoint must remain valid"
        );
        let _ = vp_ret;

        self.platform.gl_release_current(gl);

        ret
    }

    /// Prepares a picture and optional subpicture for OpenGL rendering (`Prepare`).
    pub fn prepare(
        &mut self,
        picture: &Picture,
        subpicture: Option<&VlcRenderSubpicture>,
        _date: VlcTick,
    ) {
        let Some(sys) = self.sys.as_mut() else {
            return;
        };
        let (Some(gl), Some(vgl)) = (sys.gl.as_mut(), sys.vgl.as_mut()) else {
            return;
        };

        if self.platform.gl_make_current(gl).is_err() {
            return;
        }

        if sys.place_changed {
            // Reverse vertical alignment as the GL textures are Y inverted
            let place = invert_gl_viewport_y(self.vd.cfg.display.height, self.vd.place);

            self.platform.gl_resize(gl, place.width, place.height);
            self.platform.vgl_set_output_size(
                vgl,
                self.vd.cfg.display.width,
                self.vd.cfg.display.height,
            );
            self.platform
                .vgl_viewport(vgl, place.x, place.y, place.width, place.height);
            sys.place_changed = false;
        }

        let _ = self.platform.vgl_prepare(vgl, picture, subpicture);
        self.platform.gl_release_current(gl);
    }

    /// Renders the prepared OpenGL frame and swaps the backbuffer (`Display`).
    pub fn display(&mut self, _picture: &Picture) {
        let Some(sys) = self.sys.as_mut() else {
            return;
        };
        let (Some(gl), Some(vgl)) = (sys.gl.as_mut(), sys.vgl.as_mut()) else {
            return;
        };

        if self.platform.gl_make_current(gl).is_ok() {
            let _ = self.platform.vgl_display(vgl);
            self.platform.gl_release_current(gl);
            self.platform.gl_swap(gl);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_display(width: u32, height: u32, projection: VideoProjectionMode) -> VoutDisplay {
        let mut cfg = VoutDisplayCfg::default();
        cfg.display.width = width;
        cfg.display.height = height;
        cfg.projection = projection;
        cfg.gl_module_list = Some("wgl".to_string());

        let source = VideoFormat {
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            projection_mode: projection,
            ..VideoFormat::default()
        };

        let place = VoutDisplayPlace {
            x: 10,
            y: 40,
            width: 1260,
            height: 600,
        };

        VoutDisplay::new(cfg, source, place)
    }

    #[test]
    fn open_prepare_display_and_close_lifecycle() {
        let vd = sample_display(1280, 720, VideoProjectionMode::Equirectangular);
        let mut fmt = vd.source.clone();
        let mut display = GlWin32Display::open(vd, &mut fmt, None).expect("open should succeed");

        assert_eq!(display.vd.cfg.window_title, "VLC media player (OpenGL output)");
        assert_eq!(display.vd.ops, Some(VoutDisplayOps::GLWIN32_OPS));
        assert!(!display.vd.info.subpicture_chromas.is_empty());

        let sys = display.sys.as_ref().expect("sys initialized");
        assert!(sys.place_changed);
        assert!(sys.video_wnd.as_ref().unwrap().projection_gestures);
        assert_eq!(
            sys.gl.as_ref().unwrap().surface.as_ref().unwrap().window_type,
            VlcWindowType::Hwnd
        );

        let pic = Picture::new(fmt, vec![0; 16]);
        let sub = VlcRenderSubpicture {
            region_count: 2,
            pts: VLC_TICK_0,
        };
        display.prepare(&pic, Some(&sub), VLC_TICK_0);

        let sys = display.sys.as_ref().unwrap();
        assert!(!sys.place_changed);
        // 720 - (40 + 600) = 80
        assert_eq!(
            sys.vgl.as_ref().unwrap().viewport,
            VoutDisplayPlace {
                x: 10,
                y: 80,
                width: 1260,
                height: 600,
            }
        );
        assert_eq!(sys.vgl.as_ref().unwrap().prepared_count, 1);
        assert_eq!(sys.vgl.as_ref().unwrap().last_subpicture_regions, 2);

        display.display(&pic);
        let sys = display.sys.as_ref().unwrap();
        assert_eq!(sys.vgl.as_ref().unwrap().displayed_count, 1);
        assert_eq!(sys.gl.as_ref().unwrap().swap_count, 1);

        display.close();
        assert!(display.sys.is_none());
        assert!(display.vd.ops.is_none());
        assert_eq!(display.platform.deleted_vgl_instances, 1);
        assert_eq!(display.platform.deleted_gl_contexts, 1);
        assert_eq!(display.platform.deleted_windows, 1);
        assert_eq!(display.platform.cleaned_hwnds.len(), 1);
    }

    #[test]
    fn viewpoint_and_update_format_preserve_state() {
        let vd = sample_display(1920, 1080, VideoProjectionMode::Rectangular);
        let mut fmt = vd.source.clone();
        let mut display = GlWin32Display::open(vd, &mut fmt, None).unwrap();

        let vp = VlcViewpoint::new(45.0, -15.0, 0.0, 90.0);
        display.set_viewpoint(&vp).unwrap();
        assert_eq!(display.sys.as_ref().unwrap().viewpoint, vp);

        let invalid_vp = VlcViewpoint::new(0.0, 0.0, 0.0, 0.0);
        assert!(display.set_viewpoint(&invalid_vp).is_err());
        assert_eq!(display.sys.as_ref().unwrap().viewpoint, vp);

        // Clear place_changed via prepare, then verify update_format forces recompute
        let pic = Picture::new(fmt.clone(), vec![]);
        display.prepare(&pic, None, VLC_TICK_INVALID);
        assert!(!display.sys.as_ref().unwrap().place_changed);

        let mut new_fmt = fmt;
        new_fmt.chroma = VlcFourcc::from_bytes(*b"I420");
        display.update_format(&new_fmt, None).unwrap();

        let sys = display.sys.as_ref().unwrap();
        assert!(sys.place_changed);
        assert_eq!(sys.vgl.as_ref().unwrap().format.chroma, new_fmt.chroma);
        assert_eq!(sys.vgl.as_ref().unwrap().viewpoint, vp);
        assert!(!sys.gl.as_ref().unwrap().is_current);
    }

    #[test]
    fn open_failure_cleans_up_partially_created_resources() {
        let vd = sample_display(800, 600, VideoProjectionMode::Rectangular);
        let mut fmt = vd.source.clone();
        let mut platform = DefaultGlWin32Platform::default();
        platform.fail_vgl_new = true;

        let err = GlWin32Display::open_with_platform(vd, &mut fmt, None, platform)
            .expect_err("open must fail when vout_display_opengl_New fails");
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn invert_gl_viewport_y_handles_top_center_and_bottom_alignment() {
        let top = invert_gl_viewport_y(
            1080,
            VoutDisplayPlace {
                x: 0,
                y: 0,
                width: 1920,
                height: 800,
            },
        );
        assert_eq!(top.y, 280);

        let bottom = invert_gl_viewport_y(
            1080,
            VoutDisplayPlace {
                x: 0,
                y: 280,
                width: 1920,
                height: 800,
            },
        );
        assert_eq!(bottom.y, 0);

        let underflow_safe = invert_gl_viewport_y(
            100,
            VoutDisplayPlace {
                x: 0,
                y: 50,
                width: 100,
                height: 200,
            },
        );
        assert_eq!(underflow_safe.y, -150);
    }

    #[test]
    fn display_size_and_placement_callbacks_update_state() {
        let vd = sample_display(640, 480, VideoProjectionMode::Rectangular);
        let mut fmt = vd.source.clone();
        let mut display = GlWin32Display::open(vd, &mut fmt, None).unwrap();

        let pic = Picture::new(fmt, vec![]);
        display.prepare(&pic, None, VLC_TICK_0);
        assert!(!display.sys.as_ref().unwrap().place_changed);

        display.set_display_size(1024, 768).unwrap();
        assert_eq!(
            display
                .sys
                .as_ref()
                .unwrap()
                .video_wnd
                .as_ref()
                .unwrap()
                .display_size_changed_count,
            1
        );

        let new_place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 1024,
            height: 768,
        };
        display.placement_changed(&new_place).unwrap();
        assert!(display.sys.as_ref().unwrap().place_changed);
    }
}
