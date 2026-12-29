//! Pure-Rust port of `videolan/vlc` `include/vlc_opengl.h` (VLC GL API).
//!
//! Upstream provenance: `include/vlc_opengl.h` from `videolan/vlc`.
//! Copyright (C) 2009 Laurent Aimar, (C) 2011 Rémi Denis-Courmont.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), or GPL-2.0-or-later where applicable.

use crate::prelude::*;

/// Module capability string for standard desktop OpenGL (`set_callback_opengl`).
pub const CAPABILITY_OPENGL: &str = "opengl";
/// Module capability string for off-screen desktop OpenGL (`set_callback_opengl_offscreen`).
pub const CAPABILITY_OPENGL_OFFSCREEN: &str = "opengl offscreen";
/// Module capability string for OpenGL ES 2 (`set_callback_opengl_es2`).
pub const CAPABILITY_OPENGL_ES2: &str = "opengl es2";
/// Module capability string for off-screen OpenGL ES 2 (`set_callback_opengl_es2_offscreen`).
pub const CAPABILITY_OPENGL_ES2_OFFSCREEN: &str = "opengl es2 offscreen";

/// Raw flag constant matching `VLC_OPENGL`.
pub const VLC_OPENGL: u32 = 0;
/// Raw flag constant matching `VLC_OPENGL_ES2`.
pub const VLC_OPENGL_ES2: u32 = 1;

/// OpenGL API type (`enum vlc_gl_api_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcGlApiType {
    /// Standard desktop OpenGL (`VLC_OPENGL`).
    #[default]
    OpenGl = VLC_OPENGL,
    /// OpenGL ES 2.x (`VLC_OPENGL_ES2`).
    OpenGlEs2 = VLC_OPENGL_ES2,
}

impl VlcGlApiType {
    /// Converts raw `flags` passed to `vlc_gl_Create` / `vlc_gl_CreateOffscreen`.
    pub fn from_flags(flags: u32) -> VlcResult<Self> {
        match flags {
            VLC_OPENGL => Ok(Self::OpenGl),
            VLC_OPENGL_ES2 => Ok(Self::OpenGlEs2),
            other => Err(VlcError::InvalidArg(format!(
                "unsupported OpenGL API flag: {other}"
            ))),
        }
    }

    /// Returns the VLC module capability string for this API type and surface mode.
    pub const fn capability(self, offscreen: bool) -> &'static str {
        match (self, offscreen) {
            (Self::OpenGl, false) => CAPABILITY_OPENGL,
            (Self::OpenGl, true) => CAPABILITY_OPENGL_OFFSCREEN,
            (Self::OpenGlEs2, false) => CAPABILITY_OPENGL_ES2,
            (Self::OpenGlEs2, true) => CAPABILITY_OPENGL_ES2_OFFSCREEN,
        }
    }
}

/// Module capability descriptors matching `set_callback_opengl*` macros.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcGlCapability {
    OpenGl,
    OpenGlOffscreen,
    OpenGlEs2,
    OpenGlEs2Offscreen,
}

impl VlcGlCapability {
    /// Returns the exact VLC capability string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OpenGl => CAPABILITY_OPENGL,
            Self::OpenGlOffscreen => CAPABILITY_OPENGL_OFFSCREEN,
            Self::OpenGlEs2 => CAPABILITY_OPENGL_ES2,
            Self::OpenGlEs2Offscreen => CAPABILITY_OPENGL_ES2_OFFSCREEN,
        }
    }

    /// Returns the corresponding [`VlcGlApiType`].
    pub const fn api_type(self) -> VlcGlApiType {
        match self {
            Self::OpenGl | Self::OpenGlOffscreen => VlcGlApiType::OpenGl,
            Self::OpenGlEs2 | Self::OpenGlEs2Offscreen => VlcGlApiType::OpenGlEs2,
        }
    }

    /// Returns `true` if this capability targets off-screen rendering.
    pub const fn is_offscreen(self) -> bool {
        matches!(self, Self::OpenGlOffscreen | Self::OpenGlEs2Offscreen)
    }
}

/// Picture orientation (`video_orientation_t` from `vlc_es.h`, used by `vlc_gl_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    /// Top line represents top, left column left (`ORIENT_TOP_LEFT` / `ORIENT_NORMAL`).
    #[default]
    TopLeft = 0,
    /// Flipped horizontally (`ORIENT_TOP_RIGHT` / `ORIENT_HFLIPPED`).
    TopRight = 1,
    /// Flipped vertically (`ORIENT_BOTTOM_LEFT` / `ORIENT_VFLIPPED`).
    BottomLeft = 2,
    /// Rotated 180 degrees (`ORIENT_BOTTOM_RIGHT` / `ORIENT_ROTATED_180`).
    BottomRight = 3,
    /// Transposed (`ORIENT_LEFT_TOP` / `ORIENT_TRANSPOSED`).
    LeftTop = 4,
    /// Rotated 90 degrees anti-clockwise (`ORIENT_LEFT_BOTTOM` / `ORIENT_ROTATED_270`).
    LeftBottom = 5,
    /// Rotated 90 degrees clockwise (`ORIENT_RIGHT_TOP` / `ORIENT_ROTATED_90`).
    RightTop = 6,
    /// Anti-transposed (`ORIENT_RIGHT_BOTTOM` / `ORIENT_ANTI_TRANSPOSED`).
    RightBottom = 7,
}

impl VideoOrientation {
    pub const NORMAL: Self = Self::TopLeft;
    pub const HFLIPPED: Self = Self::TopRight;
    pub const VFLIPPED: Self = Self::BottomLeft;
    pub const ROTATED_180: Self = Self::BottomRight;
    pub const TRANSPOSED: Self = Self::LeftTop;
    pub const ROTATED_270: Self = Self::LeftBottom;
    pub const ROTATED_90: Self = Self::RightTop;
    pub const ANTI_TRANSPOSED: Self = Self::RightBottom;

    /// Returns `true` if the orientation swaps width and height (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }
}

/// OpenGL context configuration (`struct vlc_gl_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGlCfg {
    /// Whether an alpha channel is required (`false` by default).
    pub need_alpha: bool,
}

/// Lightweight window descriptor (`struct vlc_window`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub enabled: bool,
}

/// Window creation configuration (`struct vlc_window_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

/// Video output display configuration (`struct vout_display_cfg`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayCfg {
    pub window: Option<VlcWindow>,
    pub width: u32,
    pub height: u32,
}

/// Decoder device descriptor (`struct vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcDecoderDevice {
    pub id: u64,
    pub name: String,
}

/// Video context descriptor (`struct vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcVideoContext {
    pub id: u64,
    pub device_id: Option<u64>,
}

/// On-screen vs off-screen union fields of `struct vlc_gl_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcGlSurfaceTarget {
    /// On-screen window surface (`struct vlc_window *surface`).
    OnScreen {
        surface: Option<VlcWindow>,
    },
    /// Off-screen surface (`offscreen_chroma_out`, `offscreen_vctx_out`).
    OffScreen {
        chroma_out: VlcFourcc,
        vctx_out: Option<VlcVideoContext>,
    },
}

/// OpenGL provider operations table (`struct vlc_gl_operations`).
pub trait VlcGlOperations {
    /// Swaps the front and back buffers for an on-screen context.
    fn swap(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "on-screen swap is not supported by this GL provider".into(),
        ))
    }

    /// Swaps and produces an output frame for an off-screen context.
    fn swap_offscreen(&mut self) -> VlcResult<VlcFrame> {
        Err(VlcError::Unsupported(
            "off-screen swap is not supported by this GL provider".into(),
        ))
    }

    /// Makes this OpenGL context current on the calling thread.
    fn make_current(&mut self) -> VlcResult<()>;

    /// Releases this OpenGL context from the calling thread.
    fn release_current(&mut self);

    /// Notifies the provider of a surface resize.
    fn resize(&mut self, width: u32, height: u32) {
        let _ = (width, height);
    }

    /// Fetches a symbol address from the OpenGL implementation.
    ///
    /// Must be called between `make_current` and `release_current`.
    fn get_proc_address(&mut self, symbol: &str) -> Option<usize>;

    /// Closes and tears down provider resources.
    fn close(&mut self) {}
}

/// Module activation callback signature (`vlc_gl_activate`).
pub type VlcGlActivate = fn(&mut VlcGl, u32, u32, &VlcGlCfg) -> VlcResult<()>;

/// Module registration metadata mirroring `set_callback_opengl*`.
#[derive(Debug, Copy, Clone)]
pub struct VlcGlModuleDescriptor {
    pub name: &'static str,
    pub capability: VlcGlCapability,
    pub priority: i32,
    pub activate: VlcGlActivate,
}

/// A VLC OpenGL context and its underlying surface (`struct vlc_gl_t`).
pub struct VlcGl {
    /// Name of the loaded GL provider module, if any.
    pub module_name: Option<String>,
    /// Optional hardware decoder device bound to an off-screen context.
    pub device: Option<VlcDecoderDevice>,
    /// On-screen window or off-screen chroma/video-context target.
    pub target: VlcGlSurfaceTarget,
    /// Orientation signaling how content should be generated by the GL client.
    pub orientation: VideoOrientation,
    /// Active OpenGL API flavor (`VLC_OPENGL` or `VLC_OPENGL_ES2`).
    pub api_type: VlcGlApiType,
    /// Context configuration (`need_alpha`).
    pub cfg: VlcGlCfg,
    /// Current tracked viewport width.
    pub width: u32,
    /// Current tracked viewport height.
    pub height: u32,

    ops: Option<Box<dyn VlcGlOperations>>,
    is_current: bool,
    closed: bool,
    pending_surface_size: Option<(u32, u32)>,
}

impl VlcGl {
    /// Creates an on-screen OpenGL context (`vlc_gl_Create`).
    pub fn create(
        cfg: &VoutDisplayCfg,
        flags: u32,
        name: Option<&str>,
        gl_cfg: Option<&VlcGlCfg>,
        ops: Box<dyn VlcGlOperations>,
    ) -> VlcResult<Self> {
        let api_type = VlcGlApiType::from_flags(flags)?;
        let resolved_cfg = gl_cfg.copied().unwrap_or_default();

        Ok(Self {
            module_name: name.map(str::to_owned),
            device: None,
            target: VlcGlSurfaceTarget::OnScreen {
                surface: cfg.window.clone(),
            },
            orientation: VideoOrientation::NORMAL,
            api_type,
            cfg: resolved_cfg,
            width: cfg.width,
            height: cfg.height,
            ops: Some(ops),
            is_current: false,
            closed: false,
            pending_surface_size: None,
        })
    }

    /// Creates an off-screen OpenGL context (`vlc_gl_CreateOffscreen`).
    pub fn create_offscreen(
        device: Option<VlcDecoderDevice>,
        width: u32,
        height: u32,
        flags: u32,
        name: Option<&str>,
        gl_cfg: Option<&VlcGlCfg>,
        chroma_out: VlcFourcc,
        vctx_out: Option<VlcVideoContext>,
        ops: Box<dyn VlcGlOperations>,
    ) -> VlcResult<Self> {
        let api_type = VlcGlApiType::from_flags(flags)?;
        if chroma_out == VlcFourcc(0) {
            return Err(VlcError::InvalidArg(
                "offscreen OpenGL context requires a valid output chroma".into(),
            ));
        }
        let resolved_cfg = gl_cfg.copied().unwrap_or_default();

        Ok(Self {
            module_name: name.map(str::to_owned),
            device,
            target: VlcGlSurfaceTarget::OffScreen {
                chroma_out,
                vctx_out,
            },
            orientation: VideoOrientation::NORMAL,
            api_type,
            cfg: resolved_cfg,
            width,
            height,
            ops: Some(ops),
            is_current: false,
            closed: false,
            pending_surface_size: None,
        })
    }

    /// Creates a standalone window-backed OpenGL surface (`vlc_gl_surface_Create`).
    pub fn surface_create(
        window_cfg: &VlcWindowCfg,
        gl_cfg: Option<&VlcGlCfg>,
        ops: Box<dyn VlcGlOperations>,
    ) -> VlcResult<(Self, VlcWindow)> {
        let window = VlcWindow {
            id: 1,
            width: window_cfg.width,
            height: window_cfg.height,
            enabled: true,
        };
        let dcfg = VoutDisplayCfg {
            window: Some(window.clone()),
            width: window_cfg.width,
            height: window_cfg.height,
        };
        let gl = Self::create(&dcfg, VLC_OPENGL, None, gl_cfg, ops)?;
        Ok((gl, window))
    }

    /// Returns `true` if the context is currently active on the calling thread.
    pub fn is_current(&self) -> bool {
        self.is_current
    }

    /// Returns `true` if the context has been closed/deleted.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Returns `true` if this is an off-screen context.
    pub fn is_offscreen(&self) -> bool {
        matches!(self.target, VlcGlSurfaceTarget::OffScreen { .. })
    }

    /// Makes the OpenGL context current (`vlc_gl_MakeCurrent`).
    pub fn make_current(&mut self) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::InvalidArg("GL context is closed".into()));
        }
        let ops = self
            .ops
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("GL operations missing".into()))?;
        ops.make_current()?;
        self.is_current = true;
        Ok(())
    }

    /// Releases the OpenGL context (`vlc_gl_ReleaseCurrent`).
    pub fn release_current(&mut self) {
        if self.closed {
            return;
        }
        if let Some(ops) = self.ops.as_mut() {
            ops.release_current();
        }
        self.is_current = false;
    }

    /// Resizes the OpenGL viewport/surface (`vlc_gl_Resize`).
    pub fn resize(&mut self, width: u32, height: u32) {
        if self.closed {
            return;
        }
        self.width = width;
        self.height = height;
        if let VlcGlSurfaceTarget::OnScreen {
            surface: Some(win),
        } = &mut self.target
        {
            win.width = width;
            win.height = height;
        }
        if let Some(ops) = self.ops.as_mut() {
            ops.resize(width, height);
        }
    }

    /// Swaps buffers on an on-screen OpenGL context (`vlc_gl_Swap`).
    pub fn swap(&mut self) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::InvalidArg("GL context is closed".into()));
        }
        if self.is_offscreen() {
            return Err(VlcError::Unsupported(
                "cannot call on-screen swap on an offscreen GL context".into(),
            ));
        }
        let ops = self
            .ops
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("GL operations missing".into()))?;
        ops.swap()
    }

    /// Swaps and returns the rendered frame on an off-screen OpenGL context (`vlc_gl_SwapOffscreen`).
    pub fn swap_offscreen(&mut self) -> VlcResult<VlcFrame> {
        if self.closed {
            return Err(VlcError::InvalidArg("GL context is closed".into()));
        }
        if !self.is_offscreen() {
            return Err(VlcError::Unsupported(
                "cannot call swap_offscreen on an on-screen GL context".into(),
            ));
        }
        let ops = self
            .ops
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("GL operations missing".into()))?;
        ops.swap_offscreen()
    }

    /// Fetches a symbol address from the OpenGL implementation (`vlc_gl_GetProcAddress`).
    ///
    /// Note: callers should invoke this between [`VlcGl::make_current`] and
    /// [`VlcGl::release_current`].
    pub fn get_proc_address(&mut self, name: &str) -> Option<usize> {
        if self.closed || name.is_empty() {
            return None;
        }
        self.ops.as_mut()?.get_proc_address(name)
    }

    /// Records a pending asynchronous surface resize event (mirroring `vlc_gl_surface_ResizeNotify`).
    pub fn notify_surface_resize(&mut self, width: u32, height: u32) {
        if !self.closed {
            self.pending_surface_size = Some((width, height));
        }
    }

    /// Checks whether the surface dimensions changed since the last check (`vlc_gl_surface_CheckSize`).
    ///
    /// If a resize occurred, updates `width` and `height`, calls [`VlcGl::resize`],
    /// and returns `true`.
    pub fn surface_check_size(&mut self, width: &mut u32, height: &mut u32) -> bool {
        if self.closed {
            return false;
        }
        if let Some((new_w, new_h)) = self.pending_surface_size.take() {
            *width = new_w;
            *height = new_h;
            self.resize(new_w, new_h);
            return true;
        }
        false
    }

    /// Closes the OpenGL context and invokes the provider's `close` hook (`vlc_gl_Delete`).
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        if self.is_current {
            self.release_current();
        }
        if let Some(mut ops) = self.ops.take() {
            ops.close();
        }
        self.closed = true;
    }

    /// Destroys the OpenGL context by closing and dropping it (`vlc_gl_Delete`).
    pub fn delete(mut self) {
        self.close();
    }

    /// Destroys a window-backed OpenGL surface (`vlc_gl_surface_Destroy`).
    pub fn surface_destroy(mut self) {
        if let VlcGlSurfaceTarget::OnScreen {
            surface: Some(win),
        } = &mut self.target
        {
            win.enabled = false;
        }
        self.close();
    }
}

impl Drop for VlcGl {
    fn drop(&mut self) {
        self.close();
    }
}

/// Free-function wrapper matching `vlc_gl_Create`.
pub fn vlc_gl_create(
    cfg: &VoutDisplayCfg,
    flags: u32,
    name: Option<&str>,
    gl_cfg: Option<&VlcGlCfg>,
    ops: Box<dyn VlcGlOperations>,
) -> VlcResult<VlcGl> {
    VlcGl::create(cfg, flags, name, gl_cfg, ops)
}

/// Free-function wrapper matching `vlc_gl_CreateOffscreen`.
pub fn vlc_gl_create_offscreen(
    device: Option<VlcDecoderDevice>,
    width: u32,
    height: u32,
    flags: u32,
    name: Option<&str>,
    gl_cfg: Option<&VlcGlCfg>,
    chroma_out: VlcFourcc,
    vctx_out: Option<VlcVideoContext>,
    ops: Box<dyn VlcGlOperations>,
) -> VlcResult<VlcGl> {
    VlcGl::create_offscreen(
        device, width, height, flags, name, gl_cfg, chroma_out, vctx_out, ops,
    )
}

/// Free-function wrapper matching `vlc_gl_Delete`.
pub fn vlc_gl_delete(gl: VlcGl) {
    gl.delete();
}

/// Free-function wrapper matching `vlc_gl_MakeCurrent`.
pub fn vlc_gl_make_current(gl: &mut VlcGl) -> VlcResult<()> {
    gl.make_current()
}

/// Free-function wrapper matching `vlc_gl_ReleaseCurrent`.
pub fn vlc_gl_release_current(gl: &mut VlcGl) {
    gl.release_current();
}

/// Free-function wrapper matching `vlc_gl_Resize`.
pub fn vlc_gl_resize(gl: &mut VlcGl, w: u32, h: u32) {
    gl.resize(w, h);
}

/// Free-function wrapper matching `vlc_gl_Swap`.
pub fn vlc_gl_swap(gl: &mut VlcGl) -> VlcResult<()> {
    gl.swap()
}

/// Free-function wrapper matching `vlc_gl_SwapOffscreen`.
pub fn vlc_gl_swap_offscreen(gl: &mut VlcGl) -> VlcResult<VlcFrame> {
    gl.swap_offscreen()
}

/// Free-function wrapper matching `vlc_gl_GetProcAddress`.
pub fn vlc_gl_get_proc_address(gl: &mut VlcGl, name: &str) -> Option<usize> {
    gl.get_proc_address(name)
}

/// Free-function wrapper matching `vlc_gl_surface_Create`.
pub fn vlc_gl_surface_create(
    cfg: &VlcWindowCfg,
    gl_cfg: Option<&VlcGlCfg>,
    ops: Box<dyn VlcGlOperations>,
) -> VlcResult<(VlcGl, VlcWindow)> {
    VlcGl::surface_create(cfg, gl_cfg, ops)
}

/// Free-function wrapper matching `vlc_gl_surface_CheckSize`.
pub fn vlc_gl_surface_check_size(gl: &mut VlcGl, w: &mut u32, h: &mut u32) -> bool {
    gl.surface_check_size(w, h)
}

/// Free-function wrapper matching `vlc_gl_surface_Destroy`.
pub fn vlc_gl_surface_destroy(gl: VlcGl) {
    gl.surface_destroy();
}

/// Checks whether a space-delimited OpenGL extension/API string contains `api`
/// as an exact token (`vlc_gl_StrHasToken`).
pub fn vlc_gl_str_has_token(apis: &str, api: &str) -> bool {
    if api.is_empty() || api.contains(' ') {
        return false;
    }
    apis.split(' ').any(|token| !token.is_empty() && token == api)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestGlOps {
        current: bool,
        swaps: u32,
        offscreen_swaps: u32,
        last_resize: Option<(u32, u32)>,
        closed: bool,
    }

    impl TestGlOps {
        fn new() -> Self {
            Self {
                current: false,
                swaps: 0,
                offscreen_swaps: 0,
                last_resize: None,
                closed: false,
            }
        }
    }

    impl VlcGlOperations for TestGlOps {
        fn swap(&mut self) -> VlcResult<()> {
            self.swaps += 1;
            Ok(())
        }

        fn swap_offscreen(&mut self) -> VlcResult<VlcFrame> {
            self.offscreen_swaps += 1;
            Ok(VlcFrame::new(vec![0, 1, 2, 3]))
        }

        fn make_current(&mut self) -> VlcResult<()> {
            self.current = true;
            Ok(())
        }

        fn release_current(&mut self) {
            self.current = false;
        }

        fn resize(&mut self, width: u32, height: u32) {
            self.last_resize = Some((width, height));
        }

        fn get_proc_address(&mut self, symbol: &str) -> Option<usize> {
            if symbol == "glClear" {
                Some(0x1000)
            } else {
                None
            }
        }

        fn close(&mut self) {
            self.closed = true;
        }
    }

    #[test]
    fn str_has_token_matches_exact_space_delimited_tokens() {
        let exts = "  GL_ARB_texture_rg   GL_EXT_bgra GL_KHR_debug ";
        assert!(vlc_gl_str_has_token(exts, "GL_ARB_texture_rg"));
        assert!(vlc_gl_str_has_token(exts, "GL_EXT_bgra"));
        assert!(vlc_gl_str_has_token(exts, "GL_KHR_debug"));
        assert!(!vlc_gl_str_has_token(exts, "GL_ARB_texture"));
        assert!(!vlc_gl_str_has_token(exts, "EXT_bgra"));
        assert!(!vlc_gl_str_has_token(exts, ""));
        assert!(!vlc_gl_str_has_token("", "GL_KHR_debug"));
    }

    #[test]
    fn api_type_flags_and_capabilities() {
        assert_eq!(VlcGlApiType::from_flags(VLC_OPENGL), Ok(VlcGlApiType::OpenGl));
        assert_eq!(
            VlcGlApiType::from_flags(VLC_OPENGL_ES2),
            Ok(VlcGlApiType::OpenGlEs2)
        );
        assert!(VlcGlApiType::from_flags(99).is_err());

        assert_eq!(VlcGlApiType::OpenGl.capability(false), CAPABILITY_OPENGL);
        assert_eq!(
            VlcGlApiType::OpenGl.capability(true),
            CAPABILITY_OPENGL_OFFSCREEN
        );
        assert_eq!(
            VlcGlApiType::OpenGlEs2.capability(false),
            CAPABILITY_OPENGL_ES2
        );
        assert_eq!(
            VlcGlApiType::OpenGlEs2.capability(true),
            CAPABILITY_OPENGL_ES2_OFFSCREEN
        );
    }

    #[test]
    fn onscreen_lifecycle_and_surface_resize_check() {
        let win_cfg = VlcWindowCfg {
            is_fullscreen: false,
            is_decorated: true,
            width: 1280,
            height: 720,
        };
        let (mut gl, win) =
            vlc_gl_surface_create(&win_cfg, None, Box::new(TestGlOps::new())).unwrap();
        assert_eq!(win.width, 1280);
        assert_eq!(win.height, 720);
        assert!(!gl.is_offscreen());
        assert_eq!(gl.orientation, VideoOrientation::NORMAL);

        vlc_gl_make_current(&mut gl).unwrap();
        assert!(gl.is_current());
        assert_eq!(vlc_gl_get_proc_address(&mut gl, "glClear"), Some(0x1000));
        assert_eq!(vlc_gl_get_proc_address(&mut gl, "glMissing"), None);

        let mut w = 1280;
        let mut h = 720;
        assert!(!vlc_gl_surface_check_size(&mut gl, &mut w, &mut h));

        gl.notify_surface_resize(1920, 1080);
        assert!(vlc_gl_surface_check_size(&mut gl, &mut w, &mut h));
        assert_eq!((w, h), (1920, 1080));
        assert_eq!((gl.width, gl.height), (1920, 1080));
        assert!(!vlc_gl_surface_check_size(&mut gl, &mut w, &mut h));

        assert!(vlc_gl_swap(&mut gl).is_ok());
        assert!(vlc_gl_swap_offscreen(&mut gl).is_err());

        vlc_gl_release_current(&mut gl);
        assert!(!gl.is_current());
        vlc_gl_surface_destroy(gl);
    }

    #[test]
    fn offscreen_context_validation_and_swap() {
        let bad = vlc_gl_create_offscreen(
            None,
            640,
            480,
            VLC_OPENGL_ES2,
            Some("egl"),
            Some(&VlcGlCfg { need_alpha: true }),
            VlcFourcc(0),
            None,
            Box::new(TestGlOps::new()),
        );
        assert!(bad.is_err());

        let chroma = VlcFourcc::from_bytes(*b"RGBA");
        let mut gl = vlc_gl_create_offscreen(
            Some(VlcDecoderDevice {
                id: 7,
                name: "vaapi".into(),
            }),
            640,
            480,
            VLC_OPENGL_ES2,
            Some("egl"),
            Some(&VlcGlCfg { need_alpha: true }),
            chroma,
            Some(VlcVideoContext {
                id: 9,
                device_id: Some(7),
            }),
            Box::new(TestGlOps::new()),
        )
        .unwrap();

        assert!(gl.is_offscreen());
        assert_eq!(gl.api_type, VlcGlApiType::OpenGlEs2);
        assert!(gl.cfg.need_alpha);
        assert!(vlc_gl_swap(&mut gl).is_err());

        let frame = vlc_gl_swap_offscreen(&mut gl).unwrap();
        assert_eq!(frame.data, vec![0, 1, 2, 3]);
        vlc_gl_delete(gl);
    }
}
