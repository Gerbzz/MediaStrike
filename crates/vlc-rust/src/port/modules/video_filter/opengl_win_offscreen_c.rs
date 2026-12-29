//! Pure-Rust port of `videolan/vlc` `modules/video_filter/opengl_win_offscreen.c`.
//!
//! Upstream provenance:
//! - Source: `modules/video_filter/opengl_win_offscreen.c`
//! - License: `LGPL-2.1-or-later`
//! - Copyright © 2025 Videolabs, VLC authors and VideoLAN
//! - Authors: Alexandre Janniaux, Romain Vimont, Steve Lhomme
//!
//! Implements the Windows offscreen OpenGL (`WGL_ARB_pbuffer` + PBO readback)
//! provider state machine, WGL extension loader, PBO/FBO/texture ring buffer
//! synchronization, and picture context lifecycle in safe pure Rust.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// Number of PBO / FBO / texture slots in the offscreen ring buffer (`BUFFER_COUNT`).
pub const BUFFER_COUNT: usize = 4;

/// VLC RGBA chroma fourcc (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// VLC module metadata matching `vlc_module_begin() ... vlc_module_end()`.
pub const MODULE_SHORTCUT: &str = "opengl_win_offscreen";
pub const MODULE_SHORTNAME: &str = "opengl_offscreen";
pub const MODULE_DESCRIPTION: &str = "offscreen opengl provider for Windows";
pub const MODULE_CAPABILITY: &str = "opengl offscreen";
pub const MODULE_SCORE: i32 = 1;

/// OpenGL constants used by the offscreen PBO/FBO pipeline.
pub const GL_TRUE: i32 = 1;
pub const GL_TEXTURE_2D: u32 = 0x0DE1;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
pub const GL_RGBA: u32 = 0x1908;
pub const GL_PACK_ROW_LENGTH: u32 = 0x0D02;
pub const GL_MAP_READ_BIT: u32 = 0x0001;
pub const GL_STREAM_READ: u32 = 0x88E1;
pub const GL_PIXEL_PACK_BUFFER: u32 = 0x88EB;
pub const GL_DRAW_FRAMEBUFFER: u32 = 0x8CA9;
pub const GL_FRAMEBUFFER: u32 = 0x8D40;
pub const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;

/// WGL pixel format / pbuffer constants.
pub const WGL_DRAW_TO_PBUFFER_ARB: i32 = 0x202D;
pub const WGL_SUPPORT_OPENGL_ARB: i32 = 0x2010;
pub const WGL_PIXEL_TYPE_ARB: i32 = 0x2013;
pub const WGL_TYPE_RGBA_ARB: i32 = 0x202B;
pub const WGL_DEPTH_BITS_ARB: i32 = 0x2022;
pub const WGL_RED_BITS_ARB: i32 = 0x2015;
pub const WGL_GREEN_BITS_ARB: i32 = 0x2017;
pub const WGL_BLUE_BITS_ARB: i32 = 0x2019;
pub const WGL_ALPHA_BITS_ARB: i32 = 0x201B;

/// Win32 `PIXELFORMATDESCRIPTOR` flags.
pub const PFD_DOUBLEBUFFER: u32 = 0x0000_0001;
pub const PFD_DRAW_TO_WINDOW: u32 = 0x0000_0004;
pub const PFD_SUPPORT_OPENGL: u32 = 0x0000_0020;
pub const PFD_TYPE_RGBA: u8 = 0;
pub const PFD_MAIN_PLANE: u8 = 0;

/// Required WGL extensions for offscreen pbuffer rendering.
pub const REQUIRED_WGL_EXTENSIONS: [&str; 2] = ["WGL_ARB_pbuffer", "WGL_ARB_pixel_format"];

/// WGL extension procedure names loaded by `LoadWGLExt`.
pub const WGL_EXT_NAMES: [&str; 6] = [
    "wglGetExtensionsStringARB",
    "wglChoosePixelFormatARB",
    "wglCreatePbufferARB",
    "wglDestroyPbufferARB",
    "wglGetPbufferDCARB",
    "wglReleasePbufferDCARB",
];

/// Attribute list passed to `wglChoosePixelFormatARB` in `Open`.
pub const WGL_FORMAT_ATTRIBUTES: [i32; 18] = [
    WGL_DRAW_TO_PBUFFER_ARB,
    GL_TRUE,
    WGL_SUPPORT_OPENGL_ARB,
    GL_TRUE,
    WGL_PIXEL_TYPE_ARB,
    WGL_TYPE_RGBA_ARB,
    WGL_DEPTH_BITS_ARB,
    24,
    WGL_RED_BITS_ARB,
    8,
    WGL_GREEN_BITS_ARB,
    8,
    WGL_BLUE_BITS_ARB,
    8,
    WGL_ALPHA_BITS_ARB,
    8,
    0,
    0,
];

/// Float attribute terminator passed to `wglChoosePixelFormatARB`.
pub const WGL_FLOAT_ATTRIBUTES: [f32; 2] = [0.0, 0.0];

/// Maximum pixel format candidates requested from `wglChoosePixelFormatARB`.
pub const MAX_PIXEL_FORMATS: usize = 50;

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    VFlipped,
    HFlipped,
    Rotated180,
}

/// Minimal `video_format_t` representation for offscreen output.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

impl VideoFormat {
    /// Mirrors `video_format_Init(&sys->fmt_out, chroma)`.
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
        }
    }
}

/// Offscreen OpenGL configuration (`struct vlc_gl_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlCfg {
    pub need_alpha: bool,
}

/// Win32 `PIXELFORMATDESCRIPTOR` parameters.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PixelFormatDescriptor {
    pub version: u16,
    pub flags: u32,
    pub pixel_type: u8,
    pub color_bits: u8,
    pub depth_bits: u8,
    pub layer_type: u8,
}

impl Default for PixelFormatDescriptor {
    fn default() -> Self {
        Self {
            version: 1,
            flags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
            pixel_type: PFD_TYPE_RGBA,
            color_bits: 24,
            depth_bits: 16,
            layer_type: PFD_MAIN_PLANE,
        }
    }
}

/// Opaque Win32/WGL handles for safe backend abstraction.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct HModuleHandle(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct HdcHandle(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct HglrcHandle(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct HpbufferHandle(pub u64);

/// Resolved OpenGL/WGL procedure address.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ProcAddress {
    pub name: String,
    pub addr: usize,
}

/// Returns `true` when `addr` is one of the Khronos WGL sentinel failure values
/// (`0`, `1`, `2`, `3`, or `-1` cast to `usize`) that require `GetProcAddress` fallback.
pub const fn is_wgl_proc_sentinel(addr: usize) -> bool {
    addr == 0 || addr == 1 || addr == 2 || addr == 3 || addr == usize::MAX
}

/// Token check matching `vlc_gl_StrHasToken` on space-delimited GL/WGL extension strings.
pub fn vlc_gl_str_has_token(extensions: &str, token: &str) -> bool {
    if token.is_empty() || token.contains(char::is_whitespace) {
        return false;
    }
    extensions.split_whitespace().any(|ext| ext == token)
}

/// Loaded WGL extension procedure table (`struct wgl_vt`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WglVt {
    pub get_extensions_string_arb: ProcAddress,
    pub choose_pixel_format_arb: ProcAddress,
    pub create_pbuffer_arb: ProcAddress,
    pub destroy_pbuffer_arb: ProcAddress,
    pub get_pbuffer_dc_arb: ProcAddress,
    pub release_pbuffer_dc_arb: ProcAddress,
}

/// Picture plane payload (`plane_t` / `picture_resource_t` slice).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
}

/// Synchronization and mapping state for all `BUFFER_COUNT` PBO slots.
#[derive(Debug)]
struct PboPoolSync {
    slots: [PboSlotState; BUFFER_COUNT],
}

#[derive(Debug, Clone, Default)]
struct PboSlotState {
    buffer_mapping: Option<Vec<u8>>,
    rc: usize,
}

/// Shared synchronization handle for `pbo_picture_context` (`vlc_mutex_t` + `vlc_cond_t`).
#[derive(Debug, Clone)]
struct PboPoolHandle {
    sync: Arc<(Mutex<PboPoolSync>, Condvar)>,
}

impl PboPoolHandle {
    fn new() -> Self {
        Self {
            sync: Arc::new((
                Mutex::new(PboPoolSync {
                    slots: std::array::from_fn(|_| PboSlotState::default()),
                }),
                Condvar::new(),
            )),
        }
    }

    fn increment_rc(&self, index: usize) {
        let (lock, _) = &*self.sync;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.slots[index].rc += 1;
    }

    fn decrement_rc(&self, index: usize) {
        let (lock, cond) = &*self.sync;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        if guard.slots[index].rc > 0 {
            guard.slots[index].rc -= 1;
        }
        cond.notify_one();
    }

    fn rc(&self, index: usize) -> usize {
        let (lock, _) = &*self.sync;
        let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.slots[index].rc
    }

    fn has_mapping(&self, index: usize) -> bool {
        let (lock, _) = &*self.sync;
        let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.slots[index].buffer_mapping.is_some()
    }

    fn set_mapping(&self, index: usize, mapping: Option<Vec<u8>>) {
        let (lock, _) = &*self.sync;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.slots[index].buffer_mapping = mapping;
    }

    /// Mirrors `UpdateBuffer`: finds a slot with `rc == 0`, waiting on `cond` if all are in use.
    fn wait_for_free_slot(&self) -> usize {
        let (lock, cond) = &*self.sync;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            for index in 0..BUFFER_COUNT {
                if guard.slots[index].rc == 0 {
                    return index;
                }
            }
            guard = cond.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// Safe reference-counted picture context (`struct pbo_picture_context`).
///
/// Cloning increments `rc` (mirroring `picture_context_copy`) and dropping
/// decrements `rc` and signals the pool condition variable (mirroring
/// `picture_context_destroy`).
#[derive(Debug)]
pub struct PboPictureContext {
    index: usize,
    pool: PboPoolHandle,
}

impl PboPictureContext {
    /// Returns the PBO ring slot index owned by this context.
    pub fn slot_index(&self) -> usize {
        self.index
    }

    /// Returns the current reference count of this slot.
    pub fn ref_count(&self) -> usize {
        self.pool.rc(self.index)
    }

    /// Explicit `picture_context_copy` equivalent.
    pub fn copy_context(&self) -> Self {
        self.clone()
    }

    /// Explicit `picture_context_destroy` equivalent (also runs on `Drop`).
    pub fn destroy(self) {
        drop(self);
    }
}

impl Clone for PboPictureContext {
    fn clone(&self) -> Self {
        self.pool.increment_rc(self.index);
        Self {
            index: self.index,
            pool: self.pool.clone(),
        }
    }
}

impl Drop for PboPictureContext {
    fn drop(&mut self) {
        self.pool.decrement_rc(self.index);
    }
}

/// Offscreen picture returned by `Swap` (`picture_t`).
#[derive(Debug, Clone)]
pub struct OffscreenPicture {
    pub format: VideoFormat,
    pub plane: PicturePlane,
    pub context: PboPictureContext,
}

/// Abstraction over Win32 GDI/WGL functions required by `opengl_win_offscreen.c`.
pub trait WglBackend {
    fn get_module_handle(&mut self, name: &str) -> VlcResult<HModuleHandle>;
    fn get_dc(&mut self) -> VlcResult<HdcHandle>;
    fn release_dc(&mut self, dc: HdcHandle);
    fn choose_pixel_format(&mut self, dc: HdcHandle, pfd: &PixelFormatDescriptor) -> VlcResult<i32>;
    fn set_pixel_format(
        &mut self,
        dc: HdcHandle,
        format: i32,
        pfd: &PixelFormatDescriptor,
    ) -> VlcResult<()>;
    fn wgl_create_context(&mut self, dc: HdcHandle) -> VlcResult<HglrcHandle>;
    fn wgl_delete_context(&mut self, glrc: HglrcHandle);
    fn wgl_make_current(
        &mut self,
        dc: Option<HdcHandle>,
        glrc: Option<HglrcHandle>,
    ) -> VlcResult<()>;
    fn wgl_get_proc_address(&mut self, procname: &str) -> Option<ProcAddress>;
    fn get_proc_address(&mut self, module: HModuleHandle, procname: &str) -> Option<ProcAddress>;
    fn get_extensions_string_arb(&mut self, dc: HdcHandle) -> VlcResult<String>;
    fn choose_pixel_format_arb(
        &mut self,
        dc: HdcHandle,
        int_attribs: &[i32],
        float_attribs: &[f32],
        max_formats: usize,
    ) -> VlcResult<Vec<i32>>;
    fn create_pbuffer_arb(
        &mut self,
        dc: HdcHandle,
        pixel_format: i32,
        width: u32,
        height: u32,
    ) -> VlcResult<HpbufferHandle>;
    fn destroy_pbuffer_arb(&mut self, pbuffer: HpbufferHandle);
    fn get_pbuffer_dc_arb(&mut self, pbuffer: HpbufferHandle) -> VlcResult<HdcHandle>;
    fn release_pbuffer_dc_arb(&mut self, pbuffer: HpbufferHandle, dc: HdcHandle);
}

/// Abstraction over OpenGL vtable (`opengl_vtable_t`) + `vlc_gl_api_Init`.
pub trait GlVtable {
    fn init_api(&mut self) -> VlcResult<()>;
    fn gen_buffers(&mut self, count: usize) -> Vec<u32>;
    fn gen_framebuffers(&mut self, count: usize) -> Vec<u32>;
    fn gen_textures(&mut self, count: usize) -> Vec<u32>;
    fn delete_buffers(&mut self, buffers: &[u32]);
    fn delete_framebuffers(&mut self, framebuffers: &[u32]);
    fn delete_textures(&mut self, textures: &[u32]);
    fn bind_buffer(&mut self, target: u32, buffer: u32);
    fn bind_framebuffer(&mut self, target: u32, framebuffer: u32);
    fn bind_texture(&mut self, target: u32, texture: u32);
    fn buffer_data(&mut self, target: u32, size: usize, usage: u32);
    fn tex_image_2d(
        &mut self,
        target: u32,
        level: i32,
        internal_format: u32,
        width: u32,
        height: u32,
        border: i32,
        format: u32,
        ty: u32,
    );
    fn framebuffer_texture_2d(
        &mut self,
        target: u32,
        attachment: u32,
        tex_target: u32,
        texture: u32,
        level: i32,
    );
    fn read_pixels(
        &mut self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        format: u32,
        ty: u32,
        offset: usize,
    );
    fn map_buffer_range(
        &mut self,
        target: u32,
        offset: usize,
        length: usize,
        access: u32,
    ) -> VlcResult<Vec<u8>>;
    fn unmap_buffer(&mut self, target: u32) -> bool;
    fn get_integerv(&mut self, pname: u32) -> i32;
}

/// Pure-Rust in-memory simulation of the Windows WGL backend for deterministic testing.
#[derive(Debug, Clone)]
pub struct SoftwareWglBackend {
    pub extensions: String,
    pub module_available: bool,
    pub fail_wgl_ext: Option<String>,
    pub proc_addrs: HashMap<String, usize>,
    pub opengl_exports: HashMap<String, usize>,
    pub current_dc: Option<HdcHandle>,
    pub current_glrc: Option<HglrcHandle>,
    next_id: u64,
    active_dcs: Vec<HdcHandle>,
    active_glrcs: Vec<HglrcHandle>,
    active_pbuffers: Vec<HpbufferHandle>,
}

impl Default for SoftwareWglBackend {
    fn default() -> Self {
        let mut proc_addrs = HashMap::new();
        for (idx, name) in WGL_EXT_NAMES.iter().enumerate() {
            proc_addrs.insert((*name).to_string(), 0x1000 + idx * 16);
        }
        let mut opengl_exports = HashMap::new();
        opengl_exports.insert("glGetString".to_string(), 0x2000);
        opengl_exports.insert("glReadPixels".to_string(), 0x2010);

        Self {
            extensions: "WGL_ARB_extensions_string WGL_ARB_pixel_format WGL_ARB_pbuffer"
                .to_string(),
            module_available: true,
            fail_wgl_ext: None,
            proc_addrs,
            opengl_exports,
            current_dc: None,
            current_glrc: None,
            next_id: 1,
            active_dcs: Vec::new(),
            active_glrcs: Vec::new(),
            active_pbuffers: Vec::new(),
        }
    }
}

impl SoftwareWglBackend {
    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn active_dc_count(&self) -> usize {
        self.active_dcs.len()
    }

    pub fn active_glrc_count(&self) -> usize {
        self.active_glrcs.len()
    }

    pub fn active_pbuffer_count(&self) -> usize {
        self.active_pbuffers.len()
    }
}

impl WglBackend for SoftwareWglBackend {
    fn get_module_handle(&mut self, name: &str) -> VlcResult<HModuleHandle> {
        if !self.module_available || !name.eq_ignore_ascii_case("opengl32.dll") {
            return Err(VlcError::NotFound(format!("Could not get {name}")));
        }
        Ok(HModuleHandle(1))
    }

    fn get_dc(&mut self) -> VlcResult<HdcHandle> {
        let dc = HdcHandle(self.alloc_id());
        self.active_dcs.push(dc);
        Ok(dc)
    }

    fn release_dc(&mut self, dc: HdcHandle) {
        self.active_dcs.retain(|&x| x != dc);
    }

    fn choose_pixel_format(
        &mut self,
        _dc: HdcHandle,
        _pfd: &PixelFormatDescriptor,
    ) -> VlcResult<i32> {
        Ok(1)
    }

    fn set_pixel_format(
        &mut self,
        _dc: HdcHandle,
        format: i32,
        _pfd: &PixelFormatDescriptor,
    ) -> VlcResult<()> {
        if format <= 0 {
            return Err(VlcError::InvalidArg("invalid pixel format".into()));
        }
        Ok(())
    }

    fn wgl_create_context(&mut self, _dc: HdcHandle) -> VlcResult<HglrcHandle> {
        let glrc = HglrcHandle(self.alloc_id());
        self.active_glrcs.push(glrc);
        Ok(glrc)
    }

    fn wgl_delete_context(&mut self, glrc: HglrcHandle) {
        if self.current_glrc == Some(glrc) {
            self.current_dc = None;
            self.current_glrc = None;
        }
        self.active_glrcs.retain(|&x| x != glrc);
    }

    fn wgl_make_current(
        &mut self,
        dc: Option<HdcHandle>,
        glrc: Option<HglrcHandle>,
    ) -> VlcResult<()> {
        self.current_dc = dc;
        self.current_glrc = glrc;
        Ok(())
    }

    fn wgl_get_proc_address(&mut self, procname: &str) -> Option<ProcAddress> {
        if self.fail_wgl_ext.as_deref() == Some(procname) {
            return None;
        }
        self.proc_addrs
            .get(procname)
            .copied()
            .map(|addr| ProcAddress {
                name: procname.to_string(),
                addr,
            })
    }

    fn get_proc_address(&mut self, _module: HModuleHandle, procname: &str) -> Option<ProcAddress> {
        self.opengl_exports
            .get(procname)
            .copied()
            .map(|addr| ProcAddress {
                name: procname.to_string(),
                addr,
            })
    }

    fn get_extensions_string_arb(&mut self, _dc: HdcHandle) -> VlcResult<String> {
        Ok(self.extensions.clone())
    }

    fn choose_pixel_format_arb(
        &mut self,
        _dc: HdcHandle,
        _int_attribs: &[i32],
        _float_attribs: &[f32],
        max_formats: usize,
    ) -> VlcResult<Vec<i32>> {
        if max_formats == 0 {
            return Ok(Vec::new());
        }
        Ok(vec![1])
    }

    fn create_pbuffer_arb(
        &mut self,
        _dc: HdcHandle,
        _pixel_format: i32,
        width: u32,
        height: u32,
    ) -> VlcResult<HpbufferHandle> {
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg("pbuffer dimensions must be > 0".into()));
        }
        let handle = HpbufferHandle(self.alloc_id());
        self.active_pbuffers.push(handle);
        Ok(handle)
    }

    fn destroy_pbuffer_arb(&mut self, pbuffer: HpbufferHandle) {
        self.active_pbuffers.retain(|&x| x != pbuffer);
    }

    fn get_pbuffer_dc_arb(&mut self, _pbuffer: HpbufferHandle) -> VlcResult<HdcHandle> {
        let dc = HdcHandle(self.alloc_id());
        self.active_dcs.push(dc);
        Ok(dc)
    }

    fn release_pbuffer_dc_arb(&mut self, _pbuffer: HpbufferHandle, dc: HdcHandle) {
        self.active_dcs.retain(|&x| x != dc);
    }
}

/// Pure-Rust in-memory simulation of the OpenGL PBO/FBO vtable.
#[derive(Debug, Default)]
pub struct SoftwareGlVtable {
    pub init_should_fail: bool,
    pub bound_pbo: u32,
    pub bound_framebuffer: u32,
    pub bound_draw_framebuffer: u32,
    pub bound_texture: u32,
    pub buffers: HashMap<u32, Vec<u8>>,
    pub framebuffers: HashMap<u32, u32>,
    pub textures: HashMap<u32, (u32, u32)>,
    pub mapped_pbos: Vec<u32>,
    pub read_count: usize,
    next_gl_id: u32,
}

impl SoftwareGlVtable {
    fn next_id(&mut self) -> u32 {
        self.next_gl_id += 1;
        self.next_gl_id
    }
}

impl GlVtable for SoftwareGlVtable {
    fn init_api(&mut self) -> VlcResult<()> {
        if self.init_should_fail {
            return Err(VlcError::Generic("Failed to initialize gl_api".into()));
        }
        Ok(())
    }

    fn gen_buffers(&mut self, count: usize) -> Vec<u32> {
        (0..count)
            .map(|_| {
                let id = self.next_id();
                self.buffers.insert(id, Vec::new());
                id
            })
            .collect()
    }

    fn gen_framebuffers(&mut self, count: usize) -> Vec<u32> {
        (0..count)
            .map(|_| {
                let id = self.next_id();
                self.framebuffers.insert(id, 0);
                id
            })
            .collect()
    }

    fn gen_textures(&mut self, count: usize) -> Vec<u32> {
        (0..count)
            .map(|_| {
                let id = self.next_id();
                self.textures.insert(id, (0, 0));
                id
            })
            .collect()
    }

    fn delete_buffers(&mut self, buffers: &[u32]) {
        for id in buffers {
            self.buffers.remove(id);
        }
    }

    fn delete_framebuffers(&mut self, framebuffers: &[u32]) {
        for id in framebuffers {
            self.framebuffers.remove(id);
        }
    }

    fn delete_textures(&mut self, textures: &[u32]) {
        for id in textures {
            self.textures.remove(id);
        }
    }

    fn bind_buffer(&mut self, target: u32, buffer: u32) {
        if target == GL_PIXEL_PACK_BUFFER {
            self.bound_pbo = buffer;
        }
    }

    fn bind_framebuffer(&mut self, target: u32, framebuffer: u32) {
        match target {
            GL_FRAMEBUFFER => {
                self.bound_framebuffer = framebuffer;
                self.bound_draw_framebuffer = framebuffer;
            }
            GL_DRAW_FRAMEBUFFER => {
                self.bound_draw_framebuffer = framebuffer;
            }
            _ => {}
        }
    }

    fn bind_texture(&mut self, target: u32, texture: u32) {
        if target == GL_TEXTURE_2D {
            self.bound_texture = texture;
        }
    }

    fn buffer_data(&mut self, target: u32, size: usize, _usage: u32) {
        if target == GL_PIXEL_PACK_BUFFER {
            if let Some(buf) = self.buffers.get_mut(&self.bound_pbo) {
                buf.resize(size, 0);
            }
        }
    }

    fn tex_image_2d(
        &mut self,
        target: u32,
        _level: i32,
        _internal_format: u32,
        width: u32,
        height: u32,
        _border: i32,
        _format: u32,
        _ty: u32,
    ) {
        if target == GL_TEXTURE_2D {
            self.textures.insert(self.bound_texture, (width, height));
        }
    }

    fn framebuffer_texture_2d(
        &mut self,
        target: u32,
        attachment: u32,
        tex_target: u32,
        texture: u32,
        _level: i32,
    ) {
        if target == GL_FRAMEBUFFER
            && attachment == GL_COLOR_ATTACHMENT0
            && tex_target == GL_TEXTURE_2D
        {
            self.framebuffers.insert(self.bound_framebuffer, texture);
        }
    }

    fn read_pixels(
        &mut self,
        _x: i32,
        _y: i32,
        width: u32,
        height: u32,
        _format: u32,
        _ty: u32,
        _offset: usize,
    ) {
        self.read_count += 1;
        let expected_len = (width as usize) * (height as usize) * 4;
        let tag = (self.read_count & 0xFF) as u8;
        if let Some(buf) = self.buffers.get_mut(&self.bound_pbo) {
            buf.resize(expected_len, tag);
            buf.fill(tag);
        }
    }

    fn map_buffer_range(
        &mut self,
        target: u32,
        offset: usize,
        length: usize,
        _access: u32,
    ) -> VlcResult<Vec<u8>> {
        if target != GL_PIXEL_PACK_BUFFER {
            return Err(VlcError::InvalidArg("expected GL_PIXEL_PACK_BUFFER".into()));
        }
        let buf = self
            .buffers
            .get(&self.bound_pbo)
            .ok_or_else(|| VlcError::NotFound("bound PBO missing".into()))?;
        let end = offset.saturating_add(length);
        if end > buf.len() {
            return Err(VlcError::InvalidArg("MapBufferRange out of bounds".into()));
        }
        if !self.mapped_pbos.contains(&self.bound_pbo) {
            self.mapped_pbos.push(self.bound_pbo);
        }
        Ok(buf[offset..end].to_vec())
    }

    fn unmap_buffer(&mut self, target: u32) -> bool {
        if target != GL_PIXEL_PACK_BUFFER {
            return false;
        }
        self.mapped_pbos.retain(|&id| id != self.bound_pbo);
        true
    }

    fn get_integerv(&mut self, pname: u32) -> i32 {
        if pname == GL_PACK_ROW_LENGTH { 0 } else { 0 }
    }
}

/// Windows offscreen OpenGL (`vlc_gl_pbuffer`) instance.
#[derive(Debug)]
pub struct VlcGlPbuffer<B: WglBackend, G: GlVtable> {
    pub fmt_out: VideoFormat,
    pub offscreen_chroma_out: VlcFourcc,
    pub orientation: VideoOrientation,
    pub h_opengl: HModuleHandle,
    pub hbuffer: HpbufferHandle,
    pub pixel_buffer_dc: HdcHandle,
    pub h_glrc: HglrcHandle,
    pub wgl_vt: WglVt,
    pub current_flip: usize,
    pub pixelbuffers: [u32; BUFFER_COUNT],
    pub framebuffers: [u32; BUFFER_COUNT],
    pub textures: [u32; BUFFER_COUNT],
    pub current: bool,
    pool: PboPoolHandle,
    backend: B,
    gl: G,
    closed: bool,
}

/// Loads required WGL ARB extension entrypoints (`LoadWGLExt`).
pub fn load_wgl_ext<B: WglBackend>(backend: &mut B) -> VlcResult<WglVt> {
    let mut load = |name: &str| -> VlcResult<ProcAddress> {
        backend
            .wgl_get_proc_address(name)
            .filter(|p| !is_wgl_proc_sentinel(p.addr))
            .ok_or_else(|| VlcError::Generic(format!("'{name}' could not be loaded")))
    };

    Ok(WglVt {
        get_extensions_string_arb: load("wglGetExtensionsStringARB")?,
        choose_pixel_format_arb: load("wglChoosePixelFormatARB")?,
        create_pbuffer_arb: load("wglCreatePbufferARB")?,
        destroy_pbuffer_arb: load("wglDestroyPbufferARB")?,
        get_pbuffer_dc_arb: load("wglGetPbufferDCARB")?,
        release_pbuffer_dc_arb: load("wglReleasePbufferDCARB")?,
    })
}

impl<B: WglBackend, G: GlVtable> VlcGlPbuffer<B, G> {
    /// Initializes an offscreen WGL pbuffer provider (`Open`).
    pub fn open(
        width: u32,
        height: u32,
        gl_cfg: &VlcGlCfg,
        mut backend: B,
        mut gl: G,
    ) -> VlcResult<Self> {
        if gl_cfg.need_alpha {
            return Err(VlcError::Unsupported("Cannot support alpha yet".into()));
        }

        let mut fmt_out = VideoFormat::init(VLC_CODEC_RGBA);
        fmt_out.width = width;
        fmt_out.visible_width = width;
        fmt_out.height = height;
        fmt_out.visible_height = height;

        let h_opengl = backend.get_module_handle("opengl32.dll")?;

        let mut tmp_screen_dc: Option<HdcHandle> = None;
        let mut tmp_glrc: Option<HglrcHandle> = None;
        let mut hbuffer: Option<HpbufferHandle> = None;
        let mut pixel_buffer_dc: Option<HdcHandle> = None;
        let mut h_glrc: Option<HglrcHandle> = None;

        let cleanup_error = |b: &mut B,
                             tmp_dc: Option<HdcHandle>,
                             tmp_rc: Option<HglrcHandle>,
                             pbuf: Option<HpbufferHandle>,
                             pbuf_dc: Option<HdcHandle>,
                             rc: Option<HglrcHandle>| {
            let _ = b.wgl_make_current(None, None);
            if let (Some(buf), Some(dc)) = (pbuf, pbuf_dc) {
                b.release_pbuffer_dc_arb(buf, dc);
            }
            if let Some(buf) = pbuf {
                b.destroy_pbuffer_arb(buf);
            }
            if let Some(ctx) = rc {
                b.wgl_delete_context(ctx);
            }
            if let Some(ctx) = tmp_rc {
                b.wgl_delete_context(ctx);
            }
            if let Some(dc) = tmp_dc {
                b.release_dc(dc);
            }
        };

        let dc = match backend.get_dc() {
            Ok(dc) => {
                tmp_screen_dc = Some(dc);
                dc
            }
            Err(err) => {
                cleanup_error(
                    &mut backend,
                    tmp_screen_dc,
                    tmp_glrc,
                    hbuffer,
                    pixel_buffer_dc,
                    h_glrc,
                );
                return Err(err);
            }
        };

        let pfd = PixelFormatDescriptor::default();
        if let Err(err) = backend
            .choose_pixel_format(dc, &pfd)
            .and_then(|fmt| backend.set_pixel_format(dc, fmt, &pfd))
        {
            cleanup_error(
                &mut backend,
                tmp_screen_dc,
                tmp_glrc,
                hbuffer,
                pixel_buffer_dc,
                h_glrc,
            );
            return Err(err);
        }

        let rc_tmp = match backend.wgl_create_context(dc) {
            Ok(rc) => {
                tmp_glrc = Some(rc);
                rc
            }
            Err(err) => {
                cleanup_error(
                    &mut backend,
                    tmp_screen_dc,
                    tmp_glrc,
                    hbuffer,
                    pixel_buffer_dc,
                    h_glrc,
                );
                return Err(err);
            }
        };

        if let Err(err) = backend.wgl_make_current(Some(dc), Some(rc_tmp)) {
            cleanup_error(
                &mut backend,
                tmp_screen_dc,
                tmp_glrc,
                hbuffer,
                pixel_buffer_dc,
                h_glrc,
            );
            return Err(err);
        }

        let wgl_vt = match load_wgl_ext(&mut backend) {
            Ok(vt) => vt,
            Err(err) => {
                cleanup_error(
                    &mut backend,
                    tmp_screen_dc,
                    tmp_glrc,
                    hbuffer,
                    pixel_buffer_dc,
                    h_glrc,
                );
                return Err(err);
            }
        };

        let extensions = match backend.get_extensions_string_arb(dc) {
            Ok(ext) => ext,
            Err(err) => {
                cleanup_error(
                    &mut backend,
                    tmp_screen_dc,
                    tmp_glrc,
                    hbuffer,
                    pixel_buffer_dc,
                    h_glrc,
                );
                return Err(err);
            }
        };

        if !vlc_gl_str_has_token(&extensions, REQUIRED_WGL_EXTENSIONS[0])
            || !vlc_gl_str_has_token(&extensions, REQUIRED_WGL_EXTENSIONS[1])
        {
            cleanup_error(
                &mut backend,
                tmp_screen_dc,
                tmp_glrc,
                hbuffer,
                pixel_buffer_dc,
                h_glrc,
            );
            return Err(VlcError::Generic(
                "wgl pixel buffer extensions missing".into(),
            ));
        }

        let formats = match backend.choose_pixel_format_arb(
            dc,
            &WGL_FORMAT_ATTRIBUTES,
            &WGL_FLOAT_ATTRIBUTES,
            MAX_PIXEL_FORMATS,
        ) {
            Ok(list) if !list.is_empty() => list,
            Ok(_) => {
                cleanup_error(
                    &mut backend,
                    tmp_screen_dc,
                    tmp_glrc,
                    hbuffer,
                    pixel_buffer_dc,
                    h_glrc,
                );
                return Err(VlcError::Generic(
                    "could not find appropriate pixel buffer PixelFormat".into(),
                ));
            }
            Err(err) => {
                cleanup_error(
                    &mut backend,
                    tmp_screen_dc,
                    tmp_glrc,
                    hbuffer,
                    pixel_buffer_dc,
                    h_glrc,
                );
                return Err(err);
            }
        };

        let pbuf = match backend.create_pbuffer_arb(dc, formats[0], width, height) {
            Ok(buf) => {
                hbuffer = Some(buf);
                buf
            }
            Err(err) => {
                cleanup_error(
                    &mut backend,
                    tmp_screen_dc,
                    tmp_glrc,
                    hbuffer,
                    pixel_buffer_dc,
                    h_glrc,
                );
                return Err(err);
            }
        };

        let pbuf_dc = match backend.get_pbuffer_dc_arb(pbuf) {
            Ok(pdc) => {
                pixel_buffer_dc = Some(pdc);
                pdc
            }
            Err(err) => {
                cleanup_error(
                    &mut backend,
                    tmp_screen_dc,
                    tmp_glrc,
                    hbuffer,
                    pixel_buffer_dc,
                    h_glrc,
                );
                return Err(err);
            }
        };

        let pbuf_glrc = match backend.wgl_create_context(pbuf_dc) {
            Ok(rc) => {
                h_glrc = Some(rc);
                rc
            }
            Err(err) => {
                cleanup_error(
                    &mut backend,
                    tmp_screen_dc,
                    tmp_glrc,
                    hbuffer,
                    pixel_buffer_dc,
                    h_glrc,
                );
                return Err(err);
            }
        };

        let _ = backend.wgl_make_current(None, None);
        if let Err(err) = backend.wgl_make_current(Some(pbuf_dc), Some(pbuf_glrc)) {
            cleanup_error(
                &mut backend,
                tmp_screen_dc,
                tmp_glrc,
                hbuffer,
                pixel_buffer_dc,
                h_glrc,
            );
            return Err(err);
        }

        if let Err(err) = gl.init_api() {
            cleanup_error(
                &mut backend,
                tmp_screen_dc,
                tmp_glrc,
                hbuffer,
                pixel_buffer_dc,
                h_glrc,
            );
            return Err(err);
        }

        let pbos = gl.gen_buffers(BUFFER_COUNT);
        let fbos = gl.gen_framebuffers(BUFFER_COUNT);
        let texs = gl.gen_textures(BUFFER_COUNT);
        if pbos.len() != BUFFER_COUNT || fbos.len() != BUFFER_COUNT || texs.len() != BUFFER_COUNT {
            gl.delete_buffers(&pbos);
            gl.delete_framebuffers(&fbos);
            gl.delete_textures(&texs);
            cleanup_error(
                &mut backend,
                tmp_screen_dc,
                tmp_glrc,
                hbuffer,
                pixel_buffer_dc,
                h_glrc,
            );
            return Err(VlcError::Generic("failed to allocate GL ring objects".into()));
        }

        let mut pixelbuffers = [0u32; BUFFER_COUNT];
        let mut framebuffers = [0u32; BUFFER_COUNT];
        let mut textures = [0u32; BUFFER_COUNT];
        pixelbuffers.copy_from_slice(&pbos);
        framebuffers.copy_from_slice(&fbos);
        textures.copy_from_slice(&texs);

        let pbo_byte_len = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);

        for i in 0..BUFFER_COUNT {
            gl.bind_buffer(GL_PIXEL_PACK_BUFFER, pixelbuffers[i]);
            gl.buffer_data(GL_PIXEL_PACK_BUFFER, pbo_byte_len, GL_STREAM_READ);
            gl.bind_framebuffer(GL_FRAMEBUFFER, framebuffers[i]);
            gl.bind_texture(GL_TEXTURE_2D, textures[i]);
            gl.tex_image_2d(
                GL_TEXTURE_2D,
                0,
                GL_RGBA,
                width,
                height,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
            );
            gl.framebuffer_texture_2d(
                GL_FRAMEBUFFER,
                GL_COLOR_ATTACHMENT0,
                GL_TEXTURE_2D,
                textures[i],
                0,
            );
        }

        let current_flip = BUFFER_COUNT - 1;
        gl.bind_framebuffer(GL_DRAW_FRAMEBUFFER, framebuffers[current_flip]);
        let _ = backend.wgl_make_current(None, None);

        backend.wgl_delete_context(rc_tmp);
        backend.release_dc(dc);

        Ok(Self {
            fmt_out,
            offscreen_chroma_out: VLC_CODEC_RGBA,
            orientation: VideoOrientation::VFlipped,
            h_opengl,
            hbuffer: pbuf,
            pixel_buffer_dc: pbuf_dc,
            h_glrc: pbuf_glrc,
            wgl_vt,
            current_flip,
            pixelbuffers,
            framebuffers,
            textures,
            current: false,
            pool: PboPoolHandle::new(),
            backend,
            gl,
            closed: false,
        })
    }

    /// Makes the pbuffer WGL context current (`MakeCurrentBare`).
    pub fn make_current_bare(&mut self) -> VlcResult<()> {
        self.backend
            .wgl_make_current(Some(self.pixel_buffer_dc), Some(self.h_glrc))
    }

    /// Makes the context current and binds the active PBO and FBO (`MakeBoundCurrent`).
    pub fn make_bound_current(&mut self) -> VlcResult<()> {
        if self.current {
            return Err(VlcError::InvalidArg("GL context is already current".into()));
        }
        self.make_current_bare()?;
        self.current = true;
        self.gl
            .bind_buffer(GL_PIXEL_PACK_BUFFER, self.pixelbuffers[self.current_flip]);
        self.gl
            .bind_framebuffer(GL_FRAMEBUFFER, self.framebuffers[self.current_flip]);
        Ok(())
    }

    /// Releases the current WGL context (`ReleaseCurrent`).
    pub fn release_current(&mut self) -> VlcResult<()> {
        if !self.current {
            return Err(VlcError::InvalidArg("GL context is not current".into()));
        }
        self.backend.wgl_make_current(None, None)?;
        self.current = false;
        Ok(())
    }

    /// Resolves an OpenGL or WGL symbol (`GetSymbol`).
    pub fn get_symbol(&mut self, procname: &str) -> Option<ProcAddress> {
        if let Some(proc) = self.backend.wgl_get_proc_address(procname) {
            if !is_wgl_proc_sentinel(proc.addr) {
                return Some(proc);
            }
        }
        self.backend.get_proc_address(self.h_opengl, procname)
    }

    /// Binds the draw framebuffer for the current flip slot (`BindDrawFramebuffer`).
    pub fn bind_draw_framebuffer(&mut self) {
        self.gl.bind_framebuffer(
            GL_DRAW_FRAMEBUFFER,
            self.framebuffers[self.current_flip],
        );
    }

    /// Selects the next free PBO slot (`rc == 0`) and binds its draw framebuffer (`UpdateBuffer`).
    pub fn update_buffer(&mut self) {
        let index = self.pool.wait_for_free_slot();
        self.current_flip = index;
        self.bind_draw_framebuffer();
    }

    /// Reads the current framebuffer into the current PBO, flips buffers, and returns an `OffscreenPicture` (`Swap`).
    pub fn swap(&mut self) -> VlcResult<OffscreenPicture> {
        if !self.current {
            self.make_current_bare()?;
        }

        let slot = self.current_flip;
        self.gl
            .bind_buffer(GL_PIXEL_PACK_BUFFER, self.pixelbuffers[slot]);
        self.gl
            .bind_framebuffer(GL_FRAMEBUFFER, self.framebuffers[slot]);

        if self.pool.has_mapping(slot) {
            let _ = self.gl.unmap_buffer(GL_PIXEL_PACK_BUFFER);
            self.pool.set_mapping(slot, None);
        }

        let width = self.fmt_out.visible_width;
        let height = self.fmt_out.visible_height;
        let byte_len = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);

        self.gl
            .read_pixels(0, 0, width, height, GL_RGBA, GL_UNSIGNED_BYTE, 0);

        let pixels = match self.gl.map_buffer_range(
            GL_PIXEL_PACK_BUFFER,
            0,
            byte_len,
            GL_MAP_READ_BIT,
        ) {
            Ok(data) => data,
            Err(err) => {
                if !self.current {
                    let _ = self.backend.wgl_make_current(None, None);
                }
                return Err(err);
            }
        };

        let _queried_stride = self.gl.get_integerv(GL_PACK_ROW_LENGTH);
        let stride = width as usize;

        self.pool.set_mapping(slot, Some(pixels.clone()));
        self.pool.increment_rc(slot);
        let context = PboPictureContext {
            index: slot,
            pool: self.pool.clone(),
        };

        self.update_buffer();

        if !self.current {
            let _ = self.backend.wgl_make_current(None, None);
        }

        Ok(OffscreenPicture {
            format: self.fmt_out.clone(),
            plane: PicturePlane {
                pixels,
                lines: height as usize,
                pitch: stride * 4,
            },
            context,
        })
    }

    /// Destroys GL buffers/framebuffers/textures and releases the WGL pbuffer & context (`Close`).
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        let _ = self
            .backend
            .wgl_make_current(Some(self.pixel_buffer_dc), Some(self.h_glrc));
        self.gl.delete_buffers(&self.pixelbuffers);
        self.gl.delete_framebuffers(&self.framebuffers);
        self.gl.delete_textures(&self.textures);
        let _ = self.backend.wgl_make_current(None, None);

        self.backend.wgl_delete_context(self.h_glrc);
        self.backend
            .release_pbuffer_dc_arb(self.hbuffer, self.pixel_buffer_dc);
        self.backend.destroy_pbuffer_arb(self.hbuffer);
        self.current = false;
    }

    /// Read-only access to the underlying WGL backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Read-only access to the underlying GL vtable.
    pub fn gl(&self) -> &G {
        &self.gl
    }
}

impl<B: WglBackend, G: GlVtable> Drop for VlcGlPbuffer<B, G> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wgl_token_and_proc_sentinel_checks() {
        assert!(vlc_gl_str_has_token(
            "WGL_ARB_extensions_string WGL_ARB_pbuffer WGL_ARB_pixel_format",
            "WGL_ARB_pbuffer"
        ));
        assert!(!vlc_gl_str_has_token(
            "WGL_ARB_pbuffer_extra",
            "WGL_ARB_pbuffer"
        ));
        assert!(!vlc_gl_str_has_token("WGL_ARB_pbuffer", ""));

        assert!(is_wgl_proc_sentinel(0));
        assert!(is_wgl_proc_sentinel(1));
        assert!(is_wgl_proc_sentinel(2));
        assert!(is_wgl_proc_sentinel(3));
        assert!(is_wgl_proc_sentinel(usize::MAX));
        assert!(!is_wgl_proc_sentinel(0x1000));
    }

    #[test]
    fn test_open_rejects_alpha_and_cleans_up_on_errors() {
        let cfg_alpha = VlcGlCfg { need_alpha: true };
        let err = VlcGlPbuffer::open(
            64,
            64,
            &cfg_alpha,
            SoftwareWglBackend::default(),
            SoftwareGlVtable::default(),
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        let mut bad_ext_backend = SoftwareWglBackend::default();
        bad_ext_backend.extensions = "WGL_ARB_pixel_format".to_string();
        let err = VlcGlPbuffer::open(
            64,
            64,
            &VlcGlCfg::default(),
            bad_ext_backend,
            SoftwareGlVtable::default(),
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let mut gl_fail = SoftwareGlVtable::default();
        gl_fail.init_should_fail = true;
        let err = VlcGlPbuffer::open(
            64,
            64,
            &VlcGlCfg::default(),
            SoftwareWglBackend::default(),
            gl_fail,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn test_symbol_fallback_and_make_bound_release_current() {
        let mut backend = SoftwareWglBackend::default();
        // Sentinel 0x2 from wglGetProcAddress must fall back to GetProcAddress(opengl32.dll).
        backend.proc_addrs.insert("glReadPixels".to_string(), 2);

        let mut gl_ctx = VlcGlPbuffer::open(
            32,
            16,
            &VlcGlCfg::default(),
            backend,
            SoftwareGlVtable::default(),
        )
        .unwrap();

        assert_eq!(gl_ctx.orientation, VideoOrientation::VFlipped);
        assert_eq!(gl_ctx.offscreen_chroma_out, VLC_CODEC_RGBA);
        assert_eq!(gl_ctx.current_flip, BUFFER_COUNT - 1);

        let sym = gl_ctx.get_symbol("glReadPixels").unwrap();
        assert_eq!(sym.addr, 0x2010);

        gl_ctx.make_bound_current().unwrap();
        assert!(gl_ctx.current);
        assert_eq!(
            gl_ctx.gl().bound_pbo,
            gl_ctx.pixelbuffers[gl_ctx.current_flip]
        );
        assert_eq!(
            gl_ctx.gl().bound_framebuffer,
            gl_ctx.framebuffers[gl_ctx.current_flip]
        );

        gl_ctx.release_current().unwrap();
        assert!(!gl_ctx.current);
        assert!(gl_ctx.backend().current_glrc.is_none());
    }

    #[test]
    fn test_swap_ring_buffer_refcounts_and_close() {
        let mut gl_ctx = VlcGlPbuffer::open(
            4,
            2,
            &VlcGlCfg::default(),
            SoftwareWglBackend::default(),
            SoftwareGlVtable::default(),
        )
        .unwrap();

        let pic0 = gl_ctx.swap().unwrap();
        assert_eq!(pic0.format.chroma, VLC_CODEC_RGBA);
        assert_eq!(pic0.plane.lines, 2);
        assert_eq!(pic0.plane.pitch, 16);
        assert_eq!(pic0.plane.pixels.len(), 32);
        assert_eq!(pic0.context.slot_index(), BUFFER_COUNT - 1);
        assert_eq!(pic0.context.ref_count(), 1);

        // Copying context increments rc; dropping restores it.
        let pic0_copy = pic0.context.copy_context();
        assert_eq!(pic0.context.ref_count(), 2);
        drop(pic0_copy);
        assert_eq!(pic0.context.ref_count(), 1);

        // Next swap picks slot 0 since slot 3 still has rc == 1.
        let pic1 = gl_ctx.swap().unwrap();
        assert_eq!(pic1.context.slot_index(), 0);
        drop(pic0);
        drop(pic1);

        gl_ctx.close();
        assert_eq!(gl_ctx.gl().buffers.len(), 0);
        assert_eq!(gl_ctx.gl().framebuffers.len(), 0);
        assert_eq!(gl_ctx.gl().textures.len(), 0);
        assert_eq!(gl_ctx.backend().active_pbuffer_count(), 0);
        assert_eq!(gl_ctx.backend().active_glrc_count(), 0);
        assert_eq!(gl_ctx.backend().active_dc_count(), 0);
    }
}
