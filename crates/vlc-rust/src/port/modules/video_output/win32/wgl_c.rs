//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/wgl.c`
//! (WGL extension for OpenGL).
//!
//! Copyright © 2009-2016 VLC authors and VideoLAN
//! Author: Adrien Maglo <magsoft@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// Module configuration text for GPU affinity (`HW_GPU_AFFINITY_TEXT`).
pub const HW_GPU_AFFINITY_TEXT: &str = "GPU affinity";
/// Module variable name for NVIDIA GPU affinity selection.
pub const CFG_GPU_AFFINITY: &str = "gpu-affinity";
/// Default value for `"gpu-affinity"` (`-1` disables explicit affinity).
pub const DEFAULT_GPU_AFFINITY: i64 = -1;

/// Module descriptor metadata mirroring `vlc_module_begin() ... vlc_module_end()`.
pub const WGL_MODULE_SHORTNAME: &str = "WGL";
pub const WGL_MODULE_DESCRIPTION: &str = "WGL extension for OpenGL";
pub const WGL_MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VOUT";
pub const WGL_MODULE_CAPABILITY: &str = "opengl";
pub const WGL_MODULE_SCORE: i32 = 50;
pub const WGL_MODULE_SHORTCUT: &str = "wgl";

/// Dynamic library name loaded for core OpenGL 1.1 fallback symbols.
pub const OPENGL32_DLL: &str = "opengl32.dll";
/// WGL extension name controlling swap interval (vsync).
pub const WGL_EXT_SWAP_CONTROL: &str = "WGL_EXT_swap_control";

/// Win32 pixel format flags used by `VLC_PFD_INITIALIZER`.
pub const PFD_DOUBLEBUFFER: u32 = 0x0000_0001;
pub const PFD_DRAW_TO_WINDOW: u32 = 0x0000_0004;
pub const PFD_SUPPORT_OPENGL: u32 = 0x0000_0020;
pub const PFD_TYPE_RGBA: u8 = 0;
pub const PFD_MAIN_PLANE: i8 = 0;

/// Module descriptor record for the WGL OpenGL provider.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WglModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
    pub gpu_affinity_var: &'static str,
    pub gpu_affinity_default: i64,
    pub gpu_affinity_text: &'static str,
}

/// Static descriptor matching `wgl.c`'s `vlc_module_begin()` block.
pub const WGL_MODULE_DESCRIPTOR: WglModuleDescriptor = WglModuleDescriptor {
    shortname: WGL_MODULE_SHORTNAME,
    description: WGL_MODULE_DESCRIPTION,
    subcategory: WGL_MODULE_SUBCATEGORY,
    capability: WGL_MODULE_CAPABILITY,
    score: WGL_MODULE_SCORE,
    shortcut: WGL_MODULE_SHORTCUT,
    gpu_affinity_var: CFG_GPU_AFFINITY,
    gpu_affinity_default: DEFAULT_GPU_AFFINITY,
    gpu_affinity_text: HW_GPU_AFFINITY_TEXT,
};

/// Opaque Win32 window handle (`HWND`). `0` represents `NULL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hwnd(pub usize);

impl Hwnd {
    pub const NULL: Self = Self(0);

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque Win32 device context handle (`HDC`). `0` represents `NULL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hdc(pub usize);

impl Hdc {
    pub const NULL: Self = Self(0);

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque WGL rendering context handle (`HGLRC`). `0` represents `NULL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hglrc(pub usize);

impl Hglrc {
    pub const NULL: Self = Self(0);

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque Win32 DLL module handle (`HMODULE`). `0` represents `NULL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hmodule(pub usize);

impl Hmodule {
    pub const NULL: Self = Self(0);

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque NVIDIA GPU affinity handle (`HGPUNV`). `0` represents `NULL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct HgpuNv(pub usize);

impl HgpuNv {
    pub const NULL: Self = Self(0);

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque OpenGL/Win32 procedure address (`PROC` / `void *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ProcAddress(pub usize);

impl ProcAddress {
    pub const NULL: Self = Self(0);

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` if `wglGetProcAddress` returned a known sentinel failure value
    /// (`0`, `1`, `2`, `3`, or `-1`), per Khronos OpenGL function loading guidance.
    pub const fn is_invalid_wgl_proc(self) -> bool {
        is_invalid_wgl_proc_address(self.0)
    }
}

/// Checks whether a raw address returned by `wglGetProcAddress` indicates failure
/// (`NULL`, `0x1`, `0x2`, `0x3`, or `(void*)-1`).
pub const fn is_invalid_wgl_proc_address(addr: usize) -> bool {
    matches!(addr, 0 | 1 | 2 | 3) || addr == usize::MAX
}

/// Win32 `PIXELFORMATDESCRIPTOR` subset initialized by `VLC_PFD_INITIALIZER`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PixelFormatDescriptor {
    pub n_size: u16,
    pub n_version: u16,
    pub dw_flags: u32,
    pub i_pixel_type: u8,
    pub c_color_bits: u8,
    pub c_depth_bits: u8,
    pub i_layer_type: i8,
}

/// Default Win32 `PIXELFORMATDESCRIPTOR` matching `VLC_PFD_INITIALIZER` in `wgl.c`.
pub const VLC_PFD_INITIALIZER: PixelFormatDescriptor = PixelFormatDescriptor {
    n_size: 40,
    n_version: 1,
    dw_flags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
    i_pixel_type: PFD_TYPE_RGBA,
    c_color_bits: 24,
    c_depth_bits: 16,
    i_layer_type: PFD_MAIN_PLANE,
};

impl Default for PixelFormatDescriptor {
    fn default() -> Self {
        VLC_PFD_INITIALIZER
    }
}

/// VLC window surface kind (`enum vlc_window_type` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Hwnd,
    Other,
}

/// Native window handle payload (`vlc_window_t::handle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcWindowHandle {
    pub hwnd: Hwnd,
}

/// Minimal `vlc_window_t` representation required by WGL.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub handle: VlcWindowHandle,
}

impl VlcWindow {
    pub const fn from_hwnd(hwnd: Hwnd) -> Self {
        Self {
            window_type: VlcWindowType::Hwnd,
            handle: VlcWindowHandle { hwnd },
        }
    }
}

/// OpenGL context configuration (`struct vlc_gl_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlCfg {
    pub need_alpha: bool,
}

/// Populated operations table mirroring `static const struct vlc_gl_operations gl_ops`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcGlOps {
    pub has_make_current: bool,
    pub has_release_current: bool,
    pub has_resize: bool,
    pub has_swap: bool,
    pub has_get_proc_address: bool,
    pub has_close: bool,
}

impl VlcGlOps {
    pub const WGL_DEFAULT: Self = Self {
        has_make_current: true,
        has_release_current: true,
        has_resize: false,
        has_swap: true,
        has_get_proc_address: true,
        has_close: true,
    };
}

/// Log severity emitted by `msg_Err` / `msg_Dbg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum WglLogLevel {
    Debug,
    Error,
}

/// Recorded log message from WGL operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WglLogEntry {
    pub level: WglLogLevel,
    pub message: String,
}

/// Private WGL state (`vout_display_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplaySys {
    pub hvideownd: Hwnd,
    pub hgldc: Hdc,
    pub hglrc: Hglrc,
    pub hopengl: Hmodule,
    pub affinity_hdc: Hdc,
}

/// Safe abstraction over Win32 GDI, WGL, and `opengl32.dll` primitives.
pub trait WglBackend {
    fn get_dc(&mut self, hwnd: Hwnd) -> Hdc;
    fn release_dc(&mut self, hwnd: Hwnd, hdc: Hdc) -> bool;
    fn get_module_handle_a(&mut self, module_name: &str) -> Hmodule;
    fn choose_pixel_format(&mut self, hdc: Hdc, pfd: &PixelFormatDescriptor) -> i32;
    fn set_pixel_format(&mut self, hdc: Hdc, format: i32, pfd: &PixelFormatDescriptor) -> bool;
    fn wgl_create_context(&mut self, hdc: Hdc) -> Hglrc;
    fn wgl_delete_context(&mut self, hglrc: Hglrc) -> bool;
    fn wgl_make_current(&mut self, hdc: Hdc, hglrc: Hglrc) -> bool;
    fn wgl_get_proc_address(&mut self, name: &str) -> ProcAddress;
    fn get_proc_address(&mut self, module: Hmodule, name: &str) -> ProcAddress;
    fn swap_buffers(&mut self, hdc: Hdc) -> bool;
    fn gl_get_extensions(&mut self) -> Option<String>;
    fn get_last_error(&self) -> u32;
    fn wgl_enum_gpus_nv(&mut self, gpu_index: u32) -> Option<HgpuNv>;
    fn wgl_create_affinity_dc_nv(&mut self, gpu_mask: &[HgpuNv; 2]) -> Hdc;
    fn wgl_delete_dc_nv(&mut self, hdc: Hdc) -> bool;
    fn wgl_swap_interval_ext(&mut self, interval: i32) -> bool;
}

/// Deterministic pure-Rust software WGL backend for testing and headless simulation.
#[derive(Debug, Clone)]
pub struct SoftwareWglBackend {
    next_handle: usize,
    pub opengl_module: Hmodule,
    pub extensions: Option<String>,
    pub wgl_procs: HashMap<String, ProcAddress>,
    pub module_procs: HashMap<String, ProcAddress>,
    pub nv_gpus: Vec<HgpuNv>,
    pub active_dcs: Vec<Hdc>,
    pub affinity_dcs: Vec<Hdc>,
    pub contexts: Vec<(Hglrc, Hdc)>,
    pub current_dc: Hdc,
    pub current_rc: Hglrc,
    pub swap_count: u64,
    pub swap_interval: Option<i32>,
    pub last_error: u32,
    pub fail_get_dc: bool,
    pub fail_create_context: bool,
    pub fail_make_current_with_rc: bool,
}

impl Default for SoftwareWglBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl SoftwareWglBackend {
    pub fn new() -> Self {
        let mut wgl_procs = HashMap::new();
        wgl_procs.insert("wglSwapIntervalEXT".to_string(), ProcAddress(0x1001));

        let mut module_procs = HashMap::new();
        module_procs.insert("glClear".to_string(), ProcAddress(0x2001));
        module_procs.insert("glGetString".to_string(), ProcAddress(0x2002));

        Self {
            next_handle: 0x100,
            opengl_module: Hmodule(0x7000_0000),
            extensions: Some("GL_ARB_multitexture WGL_EXT_swap_control".to_string()),
            wgl_procs,
            module_procs,
            nv_gpus: Vec::new(),
            active_dcs: Vec::new(),
            affinity_dcs: Vec::new(),
            contexts: Vec::new(),
            current_dc: Hdc::NULL,
            current_rc: Hglrc::NULL,
            swap_count: 0,
            swap_interval: None,
            last_error: 0,
            fail_get_dc: false,
            fail_create_context: false,
            fail_make_current_with_rc: false,
        }
    }

    pub fn enable_nv_gpu_affinity(&mut self, gpu_count: usize) {
        self.wgl_procs
            .insert("wglEnumGpusNV".to_string(), ProcAddress(0x1002));
        self.wgl_procs
            .insert("wglCreateAffinityDCNV".to_string(), ProcAddress(0x1003));
        self.wgl_procs
            .insert("wglDeleteDCNV".to_string(), ProcAddress(0x1004));
        self.nv_gpus = (0..gpu_count)
            .map(|idx| HgpuNv(0x9000 + idx))
            .collect();
    }

    fn alloc_handle(&mut self) -> usize {
        self.next_handle += 1;
        self.next_handle
    }
}

impl WglBackend for SoftwareWglBackend {
    fn get_dc(&mut self, _hwnd: Hwnd) -> Hdc {
        if self.fail_get_dc {
            self.last_error = 0x57;
            return Hdc::NULL;
        }
        let dc = Hdc(self.alloc_handle());
        self.active_dcs.push(dc);
        dc
    }

    fn release_dc(&mut self, _hwnd: Hwnd, hdc: Hdc) -> bool {
        if let Some(pos) = self.active_dcs.iter().position(|&d| d == hdc) {
            self.active_dcs.swap_remove(pos);
            true
        } else {
            false
        }
    }

    fn get_module_handle_a(&mut self, module_name: &str) -> Hmodule {
        if module_name.eq_ignore_ascii_case(OPENGL32_DLL) {
            self.opengl_module
        } else {
            Hmodule::NULL
        }
    }

    fn choose_pixel_format(&mut self, hdc: Hdc, _pfd: &PixelFormatDescriptor) -> i32 {
        if hdc.is_null() { 0 } else { 1 }
    }

    fn set_pixel_format(&mut self, hdc: Hdc, format: i32, _pfd: &PixelFormatDescriptor) -> bool {
        !hdc.is_null() && format > 0
    }

    fn wgl_create_context(&mut self, hdc: Hdc) -> Hglrc {
        if self.fail_create_context || hdc.is_null() {
            self.last_error = 0x7D0;
            return Hglrc::NULL;
        }
        let rc = Hglrc(self.alloc_handle());
        self.contexts.push((rc, hdc));
        rc
    }

    fn wgl_delete_context(&mut self, hglrc: Hglrc) -> bool {
        if let Some(pos) = self.contexts.iter().position(|&(rc, _)| rc == hglrc) {
            self.contexts.swap_remove(pos);
            if self.current_rc == hglrc {
                self.current_dc = Hdc::NULL;
                self.current_rc = Hglrc::NULL;
            }
            true
        } else {
            false
        }
    }

    fn wgl_make_current(&mut self, hdc: Hdc, hglrc: Hglrc) -> bool {
        if self.fail_make_current_with_rc && !hglrc.is_null() {
            self.last_error = 0xAA;
            return false;
        }
        self.current_dc = hdc;
        self.current_rc = hglrc;
        true
    }

    fn wgl_get_proc_address(&mut self, name: &str) -> ProcAddress {
        self.wgl_procs.get(name).copied().unwrap_or(ProcAddress::NULL)
    }

    fn get_proc_address(&mut self, module: Hmodule, name: &str) -> ProcAddress {
        if module.is_null() || module != self.opengl_module {
            return ProcAddress::NULL;
        }
        self.module_procs.get(name).copied().unwrap_or(ProcAddress::NULL)
    }

    fn swap_buffers(&mut self, hdc: Hdc) -> bool {
        if hdc.is_null() {
            return false;
        }
        self.swap_count += 1;
        true
    }

    fn gl_get_extensions(&mut self) -> Option<String> {
        self.extensions.clone()
    }

    fn get_last_error(&self) -> u32 {
        self.last_error
    }

    fn wgl_enum_gpus_nv(&mut self, gpu_index: u32) -> Option<HgpuNv> {
        self.nv_gpus.get(gpu_index as usize).copied()
    }

    fn wgl_create_affinity_dc_nv(&mut self, gpu_mask: &[HgpuNv; 2]) -> Hdc {
        if gpu_mask[0].is_null() {
            return Hdc::NULL;
        }
        let dc = Hdc(self.alloc_handle());
        self.affinity_dcs.push(dc);
        dc
    }

    fn wgl_delete_dc_nv(&mut self, hdc: Hdc) -> bool {
        if let Some(pos) = self.affinity_dcs.iter().position(|&d| d == hdc) {
            self.affinity_dcs.swap_remove(pos);
            true
        } else {
            false
        }
    }

    fn wgl_swap_interval_ext(&mut self, interval: i32) -> bool {
        self.swap_interval = Some(interval);
        true
    }
}

/// Host `vlc_gl_t` instance driving the WGL backend.
#[derive(Debug)]
pub struct VlcGl<B: WglBackend> {
    pub surface: VlcWindow,
    pub sys: Option<VoutDisplaySys>,
    pub ops: Option<VlcGlOps>,
    pub vars: HashMap<String, VlcValue>,
    pub logs: Vec<WglLogEntry>,
    pub backend: B,
}

impl<B: WglBackend> VlcGl<B> {
    pub fn new(surface: VlcWindow, backend: B) -> Self {
        Self {
            surface,
            sys: None,
            ops: None,
            vars: HashMap::new(),
            logs: Vec::new(),
            backend,
        }
    }

    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Mirrors `var_InheritInteger(gl, name)`.
    pub fn var_inherit_integer(&self, name: &str, default: i64) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => default,
        }
    }

    fn log_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(WglLogEntry {
            level: WglLogLevel::Debug,
            message: msg.into(),
        });
    }

    fn log_err(&mut self, msg: impl Into<String>) {
        self.logs.push(WglLogEntry {
            level: WglLogLevel::Error,
            message: msg.into(),
        });
    }
}

/// Matches `vlc_gl_StrHasToken(extensions, token)` for space-delimited GL/WGL extension strings.
pub fn vlc_gl_str_has_token(extensions: Option<&str>, token: &str) -> bool {
    if token.is_empty() || token.contains(' ') {
        return false;
    }
    let Some(ext_str) = extensions else {
        return false;
    };
    ext_str.split(' ').any(|candidate| candidate == token)
}

/// Create a GPU Affinity DC (`CreateGPUAffinityDC`).
pub fn create_gpu_affinity_dc<B: WglBackend>(gl: &mut VlcGl<B>, nvidia_affinity: u32) {
    let hvideownd = match gl.sys.as_ref() {
        Some(sys) => sys.hvideownd,
        None => return,
    };

    let pfd = VLC_PFD_INITIALIZER;

    // Create a temporary GL context to query NVIDIA WGL affinity extensions.
    let win_dc = gl.backend.get_dc(hvideownd);
    let pf = gl.backend.choose_pixel_format(win_dc, &pfd);
    gl.backend.set_pixel_format(win_dc, pf, &pfd);
    let hglrc = gl.backend.wgl_create_context(win_dc);
    gl.backend.wgl_make_current(win_dc, hglrc);

    let enum_gpus_proc = gl.backend.wgl_get_proc_address("wglEnumGpusNV");
    let create_affinity_proc = gl.backend.wgl_get_proc_address("wglCreateAffinityDCNV");

    // Delete the temporary GL context.
    gl.backend.wgl_make_current(Hdc::NULL, Hglrc::NULL);
    gl.backend.wgl_delete_context(hglrc);
    gl.backend.release_dc(hvideownd, win_dc);

    if enum_gpus_proc.is_invalid_wgl_proc() || create_affinity_proc.is_invalid_wgl_proc() {
        return;
    }

    // Find the requested graphics card.
    let Some(h_gpu) = gl.backend.wgl_enum_gpus_nv(nvidia_affinity) else {
        return;
    };

    let gpu_mask = [h_gpu, HgpuNv::NULL];
    let affinity_hdc = gl.backend.wgl_create_affinity_dc_nv(&gpu_mask);
    if affinity_hdc.is_null() {
        return;
    }

    let aff_pf = gl.backend.choose_pixel_format(affinity_hdc, &pfd);
    gl.backend.set_pixel_format(affinity_hdc, aff_pf, &pfd);

    if let Some(sys) = gl.sys.as_mut() {
        sys.affinity_hdc = affinity_hdc;
    }
    gl.log_dbg(format!("GPU affinity set to adapter: {nvidia_affinity}"));
}

/// Destroy a GPU Affinity DC (`DestroyGPUAffinityDC`).
pub fn destroy_gpu_affinity_dc<B: WglBackend>(gl: &mut VlcGl<B>) {
    let (affinity_hdc, hvideownd) = match gl.sys.as_ref() {
        Some(sys) => (sys.affinity_hdc, sys.hvideownd),
        None => return,
    };

    if affinity_hdc.is_null() {
        return;
    }

    let pfd = VLC_PFD_INITIALIZER;

    // Create a temporary GL context to query `wglDeleteDCNV`.
    let win_dc = gl.backend.get_dc(hvideownd);
    let pf = gl.backend.choose_pixel_format(win_dc, &pfd);
    gl.backend.set_pixel_format(win_dc, pf, &pfd);
    let hglrc = gl.backend.wgl_create_context(win_dc);
    gl.backend.wgl_make_current(win_dc, hglrc);

    let delete_dc_proc = gl.backend.wgl_get_proc_address("wglDeleteDCNV");

    // Delete the temporary GL context.
    gl.backend.wgl_make_current(Hdc::NULL, Hglrc::NULL);
    gl.backend.wgl_delete_context(hglrc);
    gl.backend.release_dc(hvideownd, win_dc);

    if delete_dc_proc.is_invalid_wgl_proc() {
        return;
    }

    gl.backend.wgl_delete_dc_nv(affinity_hdc);
    if let Some(sys) = gl.sys.as_mut() {
        sys.affinity_hdc = Hdc::NULL;
    }
}

/// Open and initialize the WGL OpenGL context (`Open`).
pub fn open<B: WglBackend>(
    gl: &mut VlcGl<B>,
    width: u32,
    height: u32,
    gl_cfg: &VlcGlCfg,
) -> VlcResult<()> {
    let _ = (width, height);

    if gl_cfg.need_alpha {
        gl.log_err("Cannot support alpha yet");
        return Err(VlcError::Unsupported("Cannot support alpha yet".to_string()));
    }

    gl.sys = Some(VoutDisplaySys::default());

    // Process selected GPU affinity.
    let nvidia_affinity = gl.var_inherit_integer(CFG_GPU_AFFINITY, DEFAULT_GPU_AFFINITY);
    if nvidia_affinity >= 0 {
        create_gpu_affinity_dc(gl, nvidia_affinity as u32);
    }

    let wnd = gl.surface;
    if wnd.window_type != VlcWindowType::Hwnd || wnd.handle.hwnd.is_null() {
        close(gl);
        return Err(VlcError::Generic(
            "WGL requires a non-null HWND window surface".to_string(),
        ));
    }

    let hvideownd = wnd.handle.hwnd;
    if let Some(sys) = gl.sys.as_mut() {
        sys.hvideownd = hvideownd;
    }

    let hgldc = gl.backend.get_dc(hvideownd);
    if hgldc.is_null() {
        gl.log_err("Could not get the device context");
        close(gl);
        return Err(VlcError::Generic(
            "Could not get the device context".to_string(),
        ));
    }
    if let Some(sys) = gl.sys.as_mut() {
        sys.hgldc = hgldc;
    }

    let hopengl = gl.backend.get_module_handle_a(OPENGL32_DLL);
    if hopengl.is_null() {
        gl.log_err("Could not get the opengl32 DLL");
        close(gl);
        return Err(VlcError::Generic(
            "Could not get the opengl32 DLL".to_string(),
        ));
    }
    if let Some(sys) = gl.sys.as_mut() {
        sys.hopengl = hopengl;
    }

    // Set the pixel format for the DC.
    let pfd = VLC_PFD_INITIALIZER;
    let pf = gl.backend.choose_pixel_format(hgldc, &pfd);
    gl.backend.set_pixel_format(hgldc, pf, &pfd);

    // Create the context (using affinity DC when configured, otherwise the window DC).
    let target_dc = gl
        .sys
        .as_ref()
        .map(|s| if !s.affinity_hdc.is_null() { s.affinity_hdc } else { hgldc })
        .unwrap_or(hgldc);
    let hglrc = gl.backend.wgl_create_context(target_dc);
    if hglrc.is_null() {
        gl.log_err("Could not create the OpenGL rendering context");
        close(gl);
        return Err(VlcError::Generic(
            "Could not create the OpenGL rendering context".to_string(),
        ));
    }
    if let Some(sys) = gl.sys.as_mut() {
        sys.hglrc = hglrc;
    }

    gl.backend.wgl_make_current(hgldc, hglrc);

    let extensions = gl.backend.gl_get_extensions();
    if vlc_gl_str_has_token(extensions.as_deref(), WGL_EXT_SWAP_CONTROL) {
        let swap_interval_ext = gl.backend.wgl_get_proc_address("wglSwapIntervalEXT");
        if !swap_interval_ext.is_invalid_wgl_proc() {
            gl.backend.wgl_swap_interval_ext(1);
        }
    }

    gl.backend.wgl_make_current(hgldc, Hglrc::NULL);

    gl.ops = Some(VlcGlOps::WGL_DEFAULT);
    Ok(())
}

/// Close and tear down the WGL OpenGL context (`Close`).
pub fn close<B: WglBackend>(gl: &mut VlcGl<B>) {
    let Some((hglrc, hgldc, hvideownd)) = gl
        .sys
        .as_ref()
        .map(|s| (s.hglrc, s.hgldc, s.hvideownd))
    else {
        return;
    };

    if !hglrc.is_null() {
        gl.backend.wgl_delete_context(hglrc);
    }
    if !hgldc.is_null() {
        gl.backend.release_dc(hvideownd, hgldc);
    }

    destroy_gpu_affinity_dc(gl);

    gl.sys = None;
    gl.ops = None;
}

/// Swap front and back buffers on the WGL device context (`Swap`).
pub fn swap<B: WglBackend>(gl: &mut VlcGl<B>) {
    if let Some(hgldc) = gl.sys.as_ref().map(|s| s.hgldc) {
        gl.backend.swap_buffers(hgldc);
    }
}

/// Resolve an OpenGL function pointer via `wglGetProcAddress` with `opengl32.dll` fallback
/// (`OurGetProcAddress`).
pub fn our_get_proc_address<B: WglBackend>(gl: &mut VlcGl<B>, name: &str) -> ProcAddress {
    let hopengl = gl
        .sys
        .as_ref()
        .map(|s| s.hopengl)
        .unwrap_or(Hmodule::NULL);

    let f = gl.backend.wgl_get_proc_address(name);
    if f.is_invalid_wgl_proc() {
        return gl.backend.get_proc_address(hopengl, name);
    }
    f
}

/// Make the WGL context current on the calling thread (`MakeCurrent`).
pub fn make_current<B: WglBackend>(gl: &mut VlcGl<B>) -> VlcResult<()> {
    let Some((hvideownd, hglrc)) = gl.sys.as_ref().map(|s| (s.hvideownd, s.hglrc)) else {
        return Err(VlcError::NoObj);
    };

    let win_dc = gl.backend.get_dc(hvideownd);
    if win_dc.is_null() {
        return Err(VlcError::Generic("GetDC returned null".to_string()));
    }

    let success = gl.backend.wgl_make_current(win_dc, hglrc);
    gl.backend.release_dc(hvideownd, win_dc);

    if success {
        return Ok(());
    }

    let dw = gl.backend.get_last_error();
    let msg = format!("Cannot make wgl current, error {dw:x}");
    gl.log_err(msg.clone());
    Err(VlcError::Generic(msg))
}

/// Release the current WGL context from the calling thread (`ReleaseCurrent`).
pub fn release_current<B: WglBackend>(gl: &mut VlcGl<B>) {
    gl.backend.wgl_make_current(Hdc::NULL, Hglrc::NULL);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proc_address_sentinels_and_fallback() {
        for sentinel in [0usize, 1, 2, 3, usize::MAX] {
            assert!(is_invalid_wgl_proc_address(sentinel));
            assert!(ProcAddress(sentinel).is_invalid_wgl_proc());
        }
        assert!(!is_invalid_wgl_proc_address(0x1234));

        let mut backend = SoftwareWglBackend::new();
        backend
            .wgl_procs
            .insert("glClear".to_string(), ProcAddress(2));
        let mut gl = VlcGl::new(VlcWindow::from_hwnd(Hwnd(42)), backend);
        open(&mut gl, 1280, 720, &VlcGlCfg::default()).unwrap();

        assert_eq!(our_get_proc_address(&mut gl, "glClear"), ProcAddress(0x2001));
        assert_eq!(
            our_get_proc_address(&mut gl, "wglSwapIntervalEXT"),
            ProcAddress(0x1001)
        );
        close(&mut gl);
    }

    #[test]
    fn open_make_current_swap_release_close_lifecycle() {
        let mut gl = VlcGl::new(VlcWindow::from_hwnd(Hwnd(99)), SoftwareWglBackend::new());
        open(&mut gl, 1920, 1080, &VlcGlCfg { need_alpha: false }).unwrap();

        assert_eq!(gl.ops, Some(VlcGlOps::WGL_DEFAULT));
        assert_eq!(gl.backend.swap_interval, Some(1));
        assert_eq!(gl.backend.current_rc, Hglrc::NULL);

        make_current(&mut gl).unwrap();
        assert_ne!(gl.backend.current_rc, Hglrc::NULL);
        assert!(gl.backend.active_dcs.len() == 1);

        swap(&mut gl);
        assert_eq!(gl.backend.swap_count, 1);

        release_current(&mut gl);
        assert_eq!(gl.backend.current_rc, Hglrc::NULL);

        close(&mut gl);
        assert!(gl.sys.is_none());
        assert!(gl.backend.contexts.is_empty());
        assert!(gl.backend.active_dcs.is_empty());
    }

    #[test]
    fn open_rejects_alpha_and_invalid_window() {
        let mut gl = VlcGl::new(VlcWindow::from_hwnd(Hwnd(1)), SoftwareWglBackend::new());
        let err = open(&mut gl, 640, 480, &VlcGlCfg { need_alpha: true }).unwrap_err();
        assert_eq!(err, VlcError::Unsupported("Cannot support alpha yet".to_string()));
        assert!(gl.sys.is_none());

        let mut gl_bad_win = VlcGl::new(
            VlcWindow {
                window_type: VlcWindowType::Other,
                handle: VlcWindowHandle { hwnd: Hwnd(1) },
            },
            SoftwareWglBackend::new(),
        );
        assert!(open(&mut gl_bad_win, 640, 480, &VlcGlCfg::default()).is_err());
        assert!(gl_bad_win.sys.is_none());
    }

    #[test]
    fn gpu_affinity_lifecycle_and_extension_tokens() {
        assert!(vlc_gl_str_has_token(
            Some("WGL_ARB_extensions_string WGL_EXT_swap_control"),
            "WGL_EXT_swap_control"
        ));
        assert!(!vlc_gl_str_has_token(
            Some("WGL_EXT_swap_control2"),
            "WGL_EXT_swap_control"
        ));
        assert!(!vlc_gl_str_has_token(None, "WGL_EXT_swap_control"));

        let mut backend = SoftwareWglBackend::new();
        backend.enable_nv_gpu_affinity(2);
        let mut gl = VlcGl::new(VlcWindow::from_hwnd(Hwnd(77)), backend);
        gl.set_var(CFG_GPU_AFFINITY, VlcValue::Int(1));

        open(&mut gl, 800, 600, &VlcGlCfg::default()).unwrap();
        let aff_dc = gl.sys.as_ref().unwrap().affinity_hdc;
        assert!(!aff_dc.is_null());
        assert_eq!(gl.backend.affinity_dcs, vec![aff_dc]);
        assert!(gl
            .logs
            .iter()
            .any(|l| l.level == WglLogLevel::Debug && l.message.contains("adapter: 1")));

        close(&mut gl);
        assert!(gl.backend.affinity_dcs.is_empty());
        assert!(gl.backend.contexts.is_empty());
    }

    #[test]
    fn make_current_error_logs_last_error() {
        let mut backend = SoftwareWglBackend::new();
        backend.fail_make_current_with_rc = true;
        let mut gl = VlcGl::new(VlcWindow::from_hwnd(Hwnd(5)), backend);
        open(&mut gl, 320, 240, &VlcGlCfg::default()).unwrap();

        let err = make_current(&mut gl).unwrap_err();
        match err {
            VlcError::Generic(msg) => assert!(msg.contains("error aa")),
            other => panic!("unexpected error: {other:?}"),
        }
        assert!(gl
            .logs
            .iter()
            .any(|l| l.level == WglLogLevel::Error && l.message.contains("error aa")));
        close(&mut gl);
    }
}
