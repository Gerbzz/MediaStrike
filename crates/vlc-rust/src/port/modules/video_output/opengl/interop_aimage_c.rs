//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/interop_aimage.c`
//! (Android OpenGL `AImage` / `AHardwareBuffer` / EGL interop).
//!
//! # Provenance & License
//! Ported from `modules/video_output/opengl/interop_aimage.c` in `videolan/vlc`.
//! Copyright (C) 2026 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).

use std::collections::HashSet;

use crate::prelude::*;

/// VLC module metadata corresponding to `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_DESCRIPTION: &str = "Android OpenGL AImage converter";
pub const MODULE_CAPABILITY: &str = "glinterop";
pub const MODULE_SCORE: i32 = 2;
pub const SUBCAT_VIDEO_VOUT: i32 = 301;

/// Maximum number of cached `AHardwareBuffer` -> `EGLImageKHR` mappings.
pub const AHB_CACHE_SIZE: usize = 64;

/// FourCC codec constants used by `interop_aimage.c`.
pub const VLC_CODEC_ANDROID_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"ANOP");
pub const VLC_CODEC_V308: VlcFourcc = VlcFourcc::from_bytes(*b"v308");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// OpenGL / EGL constants used by `interop_aimage.c`.
pub const GL_TEXTURE0: u32 = 0x84C0;
pub const GL_TEXTURE_EXTERNAL_OES: u32 = 0x8D65;
pub const GL_RGBA: u32 = 0x1908;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;

pub const EGL_NONE: i32 = 0x3038;
pub const EGL_EXTENSIONS: i32 = 0x3053;
pub const EGL_NATIVE_BUFFER_ANDROID: u32 = 0x3140;
pub const EGL_SYNC_NATIVE_FENCE_ANDROID: u32 = 0x3144;
pub const EGL_SYNC_NATIVE_FENCE_FD_ANDROID: i32 = 0x3145;
pub const EGL_NO_NATIVE_FENCE_FD_ANDROID: i32 = -1;

/// Required GL/EGL extension names.
pub const EXT_GL_OES_EGL_IMAGE_EXTERNAL: &str = "GL_OES_EGL_image_external";
pub const EXT_GL_EXT_YUV_TARGET: &str = "GL_EXT_YUV_target";
pub const EXT_EGL_ANDROID_GET_NATIVE_CLIENT_BUFFER: &str =
    "EGL_ANDROID_get_native_client_buffer";
pub const EXT_EGL_ANDROID_IMAGE_NATIVE_BUFFER: &str =
    "EGL_ANDROID_image_native_buffer";
pub const EXT_EGL_ANDROID_NATIVE_FENCE_SYNC: &str =
    "EGL_ANDROID_native_fence_sync";

/// Required GL procedure names loaded in `InitAImage`.
pub const REQUIRED_GL_SYMBOLS: [&str; 4] = [
    "glActiveTexture",
    "glBindTexture",
    "glFlush",
    "glEGLImageTargetTexture2DOES",
];

/// Required EGL procedure names loaded in `InitAImage`.
pub const REQUIRED_EGL_SYMBOLS: [&str; 9] = [
    "eglGetCurrentDisplay",
    "eglQueryString",
    "eglCreateImageKHR",
    "eglDestroyImageKHR",
    "eglGetNativeClientBufferANDROID",
    "eglCreateSyncKHR",
    "eglWaitSyncKHR",
    "eglDestroySyncKHR",
    "eglDupNativeFenceFDANDROID",
];

/// Opaque handle representing an Android `AImage*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AImageHandle(pub u64);

/// Opaque handle representing an Android `AHardwareBuffer*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AHardwareBufferHandle(pub u64);

/// Opaque handle representing an `EGLDisplay`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglDisplay(pub u64);

/// Opaque handle representing an `EGLContext`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglContext(pub u64);

pub const EGL_NO_CONTEXT: EglContext = EglContext(0);

/// Opaque handle representing an `EGLClientBuffer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglClientBuffer(pub u64);

/// Opaque handle representing an `EGLImageKHR`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglImage(pub u64);

/// Opaque handle representing an `EGLSyncKHR`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglSync(pub u64);

/// Android `AImageCropRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AImageCropRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Bt601Limited,
    Bt601Full,
    Bt709Limited,
    Bt709Full,
    Bt2020Limited,
    Bt2020Full,
}

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt709,
    Pq,
    Hlg,
}

/// Video format subset used by `struct vlc_gl_interop` (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub space: ColorSpace,
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunc,
}

/// Texture configuration (`struct vlc_gl_tex_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlTexCfg {
    pub w: (u32, u32),
    pub h: (u32, u32),
    pub internal: u32,
    pub format: u32,
    pub type_: u32,
}

/// Video context type identifier (`VLC_VIDEO_CONTEXT_AWINDOW`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoContextKind {
    AWindow,
    Other,
}

/// Android `AImageReader` / `AHardwareBuffer` API interface.
pub trait AImageReaderApi {
    fn aimage_get_crop_rect(&self, image: AImageHandle) -> VlcResult<AImageCropRect>;
    fn aimage_get_width(&self, image: AImageHandle) -> VlcResult<i32>;
    fn aimage_get_height(&self, image: AImageHandle) -> VlcResult<i32>;
    fn aimage_get_hardware_buffer(&self, image: AImageHandle) -> VlcResult<AHardwareBufferHandle>;
    fn ahardware_buffer_get_id(&self, ahb: AHardwareBufferHandle) -> VlcResult<u64>;
}

/// Android video context (`android_video_context_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AndroidVideoContext {
    pub kind: VideoContextKind,
    pub has_air: bool,
    pub has_air_api: bool,
}

impl AndroidVideoContext {
    pub fn has_aimage(&self) -> bool {
        self.kind == VideoContextKind::AWindow && self.has_air && self.has_air_api
    }
}

/// Android per-picture context (`struct android_picture_ctx`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AndroidPictureCtx {
    pub image: AImageHandle,
    pub fence_fd: i32,
    pub read_fence_fd: i32,
}

impl AndroidPictureCtx {
    pub fn new(image: AImageHandle, fence_fd: i32) -> Self {
        Self {
            image,
            fence_fd,
            read_fence_fd: -1,
        }
    }

    pub fn get_fence_fd(&mut self) -> i32 {
        let fd = self.fence_fd;
        self.fence_fd = -1;
        fd
    }

    pub fn set_read_fence(&mut self, fd: i32) {
        self.read_fence_fd = fd;
    }
}

/// Picture wrapper passed into `tc_aimage_update`.
#[derive(Debug, Clone, PartialEq)]
pub struct InteropPicture {
    pub frame: VlcFrame,
    pub context: Option<AndroidPictureCtx>,
}

/// GL/EGL extension lookup table (`struct vlc_gl_extension_vt`).
#[derive(Debug, Clone, Default)]
pub struct VlcGlExtensionVt {
    extensions: HashSet<String>,
}

impl VlcGlExtensionVt {
    pub fn from_extension_string(exts: &str) -> Self {
        let extensions = exts
            .split_ascii_whitespace()
            .map(str::to_owned)
            .collect();
        Self { extensions }
    }

    pub fn from_iter<I, S>(iter: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            extensions: iter.into_iter().map(Into::into).collect(),
        }
    }

    pub fn has_extension(&self, ext: &str) -> bool {
        self.extensions.contains(ext)
    }
}

/// Token check mirroring `vlc_gl_StrHasToken`.
pub fn vlc_gl_str_has_token(apis: &str, api: &str) -> bool {
    if api.is_empty() || api.chars().any(char::is_whitespace) {
        return false;
    }
    apis.split_ascii_whitespace().any(|token| token == api)
}

/// Abstraction over GL & EGL function pointers loaded by `InitAImage`.
pub trait GlEglBackend {
    fn has_symbol(&self, name: &str) -> bool;
    fn load_extensions(&self) -> VlcGlExtensionVt;

    fn gl_active_texture(&mut self, texture: u32);
    fn gl_bind_texture(&mut self, target: u32, texture: u32);
    fn gl_flush(&mut self);
    fn gl_egl_image_target_texture_2d_oes(&mut self, target: u32, image: EglImage);

    fn egl_get_current_display(&self) -> Option<EglDisplay>;
    fn egl_query_string(&self, display: EglDisplay, name: i32) -> Option<&str>;
    fn egl_get_native_client_buffer_android(
        &mut self,
        ahb: AHardwareBufferHandle,
    ) -> Option<EglClientBuffer>;
    fn egl_create_image_khr(
        &mut self,
        display: EglDisplay,
        ctx: EglContext,
        target: u32,
        buffer: EglClientBuffer,
        attribs: &[i32],
    ) -> Option<EglImage>;
    fn egl_destroy_image_khr(&mut self, display: EglDisplay, image: EglImage);
    fn egl_get_error(&self) -> u32;

    fn egl_create_sync_khr(
        &mut self,
        display: EglDisplay,
        sync_type: u32,
        attribs: &[i32],
    ) -> Option<EglSync>;
    fn egl_wait_sync_khr(&mut self, display: EglDisplay, sync: EglSync, flags: i32) -> i32;
    fn egl_destroy_sync_khr(&mut self, display: EglDisplay, sync: EglSync);
    fn egl_dup_native_fence_fd_android(&mut self, display: EglDisplay, sync: EglSync) -> i32;
    fn close_fence_fd(&mut self, fd: i32);
}

/// Single entry in the `AHardwareBuffer -> EGLImageKHR` cache (`struct ahb_slot`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AhbSlot {
    pub ahb_id: u64,
    pub valid: bool,
    pub image: Option<EglImage>,
}

/// Fixed-capacity cache of `AHB_CACHE_SIZE` (64) `AHardwareBuffer` mappings (`struct ahb_cache`).
#[derive(Debug, Clone)]
pub struct AhbCache {
    pub slots: [AhbSlot; AHB_CACHE_SIZE],
}

impl Default for AhbCache {
    fn default() -> Self {
        Self::new()
    }
}

impl AhbCache {
    /// Initializes an empty `AHardwareBuffer` cache (`ahb_cache_init`).
    pub const fn new() -> Self {
        Self {
            slots: [AhbSlot {
                ahb_id: 0,
                valid: false,
                image: None,
            }; AHB_CACHE_SIZE],
        }
    }

    pub fn init(&mut self) {
        *self = Self::new();
    }

    /// Looks up `ahb_id` or claims an available slot (evicting slot 0 when full).
    /// Returns `(slot_index, is_new)` matching `ahb_cache_get`.
    pub fn get_slot_index(&mut self, ahb_id: u64) -> (usize, bool) {
        let mut free_idx: Option<usize> = None;

        for (i, slot) in self.slots.iter().enumerate() {
            if slot.valid && slot.ahb_id == ahb_id {
                return (i, false);
            }
            if free_idx.is_none() && !slot.valid {
                free_idx = Some(i);
            }
        }

        let target_idx = free_idx.unwrap_or(0);
        self.slots[target_idx].ahb_id = ahb_id;
        self.slots[target_idx].valid = true;
        (target_idx, true)
    }
}

/// Private state for the Android `AImage` OpenGL interop (`struct priv`).
#[derive(Debug, Clone)]
pub struct AImageInteropPriv {
    pub mtx_2x3: [f32; 6],
    pub ahb_cache: AhbCache,
    pub display: EglDisplay,
}

impl AImageInteropPriv {
    pub fn new(display: EglDisplay) -> Self {
        Self {
            mtx_2x3: [0.0; 6],
            ahb_cache: AhbCache::new(),
            display,
        }
    }
}

/// Configured `vlc_gl_interop` state produced by `open`.
#[derive(Debug, Clone)]
pub struct VlcGlInterop {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub tex_target: u32,
    pub tex_count: usize,
    pub texs: [VlcGlTexCfg; 1],
    pub priv_state: Option<AImageInteropPriv>,
}

impl VlcGlInterop {
    pub fn new(fmt_in: VideoFormat) -> Self {
        Self {
            fmt_in,
            fmt_out: VideoFormat::default(),
            tex_target: 0,
            tex_count: 0,
            texs: [VlcGlTexCfg::default()],
            priv_state: None,
        }
    }
}

/// Computes the column-major 2x3 texture coordinate transform matrix
/// applying Y-flip followed by crop normalization (`ComputeAImageTransformMatrix`).
pub fn compute_aimage_transform_matrix(
    air_api: &dyn AImageReaderApi,
    image: AImageHandle,
) -> VlcResult<[f32; 6]> {
    let crop = air_api.aimage_get_crop_rect(image)?;
    let buf_width = air_api.aimage_get_width(image)?;
    let buf_height = air_api.aimage_get_height(image)?;

    if buf_width <= 0 || buf_height <= 0 || crop.right <= crop.left || crop.bottom <= crop.top {
        return Err(VlcError::Generic(
            "invalid AImage dimensions or crop rectangle".to_owned(),
        ));
    }

    let crop_w = (crop.right - crop.left) as f32;
    let crop_h = (crop.bottom - crop.top) as f32;
    let buf_w = buf_width as f32;
    let buf_h = buf_height as f32;

    // Scale + Y-flip: apply flip first (t' = 1 - t), then crop.
    let sx = crop_w / buf_w;
    let sy = -crop_h / buf_h;
    let tx = (crop.left as f32) / buf_w;
    let ty = (crop.bottom as f32) / buf_h;

    Ok([sx, 0.0, 0.0, sy, tx, ty])
}

/// Validates texture allocation inputs (`tc_aimage_allocate_textures`).
pub fn tc_aimage_allocate_textures(
    _interop: &VlcGlInterop,
    textures: &[u32],
    _tex_width: &[i32],
    _tex_height: &[i32],
) -> VlcResult<()> {
    if textures.is_empty() || textures[0] == 0 {
        return Err(VlcError::InvalidArg(
            "textures[0] must be a non-zero GL texture ID".to_owned(),
        ));
    }
    Ok(())
}

/// Looks up or creates a cached `EGLImageKHR` for `ahb` (`GetCachedEGLImage`).
pub fn get_cached_egl_image(
    priv_state: &mut AImageInteropPriv,
    air_api: &dyn AImageReaderApi,
    backend: &mut dyn GlEglBackend,
    ahb: AHardwareBufferHandle,
) -> VlcResult<EglImage> {
    let (slot_idx, is_new) = match air_api.ahardware_buffer_get_id(ahb) {
        Ok(ahb_id) => priv_state.ahb_cache.get_slot_index(ahb_id),
        Err(_) => {
            // If we can't identify buffers, always use slot 0 as "new".
            (0, true)
        }
    };

    if !is_new {
        if let Some(existing) = priv_state.ahb_cache.slots[slot_idx].image {
            return Ok(existing);
        }
    }

    if let Some(old_image) = priv_state.ahb_cache.slots[slot_idx].image.take() {
        backend.egl_destroy_image_khr(priv_state.display, old_image);
    }

    let client_buffer = match backend.egl_get_native_client_buffer_android(ahb) {
        Some(buf) => buf,
        None => {
            priv_state.ahb_cache.slots[slot_idx].valid = false;
            priv_state.ahb_cache.slots[slot_idx].image = None;
            return Err(VlcError::Generic(
                "eglGetNativeClientBufferANDROID failed".to_owned(),
            ));
        }
    };

    let attrs = [EGL_NONE];
    let egl_image = match backend.egl_create_image_khr(
        priv_state.display,
        EGL_NO_CONTEXT,
        EGL_NATIVE_BUFFER_ANDROID,
        client_buffer,
        &attrs,
    ) {
        Some(img) => img,
        None => {
            let err = backend.egl_get_error();
            priv_state.ahb_cache.slots[slot_idx].valid = false;
            priv_state.ahb_cache.slots[slot_idx].image = None;
            return Err(VlcError::Generic(format!(
                "eglCreateImageKHR failed: 0x{err:x}"
            )));
        }
    };

    priv_state.ahb_cache.slots[slot_idx].valid = true;
    priv_state.ahb_cache.slots[slot_idx].image = Some(egl_image);
    Ok(egl_image)
}

/// Updates the external OES GL texture from the picture's `AImage` (`tc_aimage_update`).
pub fn tc_aimage_update(
    interop: &mut VlcGlInterop,
    air_api: &dyn AImageReaderApi,
    backend: &mut dyn GlEglBackend,
    textures: &[u32],
    _tex_width: &[i32],
    _tex_height: &[i32],
    pic: &mut InteropPicture,
    _plane_offset: &[usize],
) -> VlcResult<()> {
    if textures.is_empty() || textures[0] == 0 {
        return Err(VlcError::InvalidArg(
            "textures[0] must be a non-zero GL texture ID".to_owned(),
        ));
    }

    let priv_state = interop
        .priv_state
        .as_mut()
        .ok_or_else(|| VlcError::Generic("interop priv_state not initialized".to_owned()))?;

    let apctx = pic
        .context
        .as_mut()
        .ok_or_else(|| VlcError::InvalidArg("picture has no AndroidPictureCtx".to_owned()))?;

    let ahb = air_api.aimage_get_hardware_buffer(apctx.image)?;

    let fence_fd = apctx.get_fence_fd();
    if fence_fd >= 0 {
        let sync_attribs = [EGL_SYNC_NATIVE_FENCE_FD_ANDROID, fence_fd, EGL_NONE];
        if let Some(sync) = backend.egl_create_sync_khr(
            priv_state.display,
            EGL_SYNC_NATIVE_FENCE_ANDROID,
            &sync_attribs,
        ) {
            backend.egl_wait_sync_khr(priv_state.display, sync, 0);
            backend.egl_destroy_sync_khr(priv_state.display, sync);
        } else {
            backend.close_fence_fd(fence_fd);
        }
    }

    let egl_image = get_cached_egl_image(priv_state, air_api, backend, ahb)?;

    backend.gl_active_texture(GL_TEXTURE0);
    backend.gl_bind_texture(GL_TEXTURE_EXTERNAL_OES, textures[0]);
    backend.gl_egl_image_target_texture_2d_oes(GL_TEXTURE_EXTERNAL_OES, egl_image);

    // Create read fence for this picture.
    let attribs = [
        EGL_SYNC_NATIVE_FENCE_FD_ANDROID,
        EGL_NO_NATIVE_FENCE_FD_ANDROID,
        EGL_NONE,
    ];
    if let Some(sync) = backend.egl_create_sync_khr(
        priv_state.display,
        EGL_SYNC_NATIVE_FENCE_ANDROID,
        &attribs,
    ) {
        backend.gl_flush();
        let read_fence_fd = backend.egl_dup_native_fence_fd_android(priv_state.display, sync);
        backend.egl_destroy_sync_khr(priv_state.display, sync);
        if read_fence_fd >= 0 {
            apctx.set_read_fence(read_fence_fd);
        }
    }

    let mtx = compute_aimage_transform_matrix(air_api, apctx.image)?;
    priv_state.mtx_2x3 = mtx;

    Ok(())
}

/// Returns the cached 2x3 transform matrix (`tc_aimage_transform_matrix`).
pub fn tc_aimage_transform_matrix(interop: &VlcGlInterop) -> Option<&[f32; 6]> {
    interop.priv_state.as_ref().map(|p| &p.mtx_2x3)
}

/// Releases all cached `EGLImageKHR` objects and clears private state (`Close`).
pub fn close(interop: &mut VlcGlInterop, backend: &mut dyn GlEglBackend) {
    if let Some(mut priv_state) = interop.priv_state.take() {
        for slot in &mut priv_state.ahb_cache.slots {
            if slot.valid {
                if let Some(image) = slot.image.take() {
                    backend.egl_destroy_image_khr(priv_state.display, image);
                }
                slot.valid = false;
            }
        }
    }
}

/// Validates required GL/EGL symbols, display, and EGL extensions (`InitAImage`).
pub fn init_aimage(backend: &dyn GlEglBackend) -> VlcResult<AImageInteropPriv> {
    for sym in REQUIRED_GL_SYMBOLS {
        if !backend.has_symbol(sym) {
            return Err(VlcError::Unsupported(format!("missing GL symbol: {sym}")));
        }
    }
    for sym in REQUIRED_EGL_SYMBOLS {
        if !backend.has_symbol(sym) {
            return Err(VlcError::Unsupported(format!("missing EGL symbol: {sym}")));
        }
    }

    let display = backend
        .egl_get_current_display()
        .ok_or_else(|| VlcError::Generic("eglGetCurrentDisplay returned null".to_owned()))?;

    let egl_exts = backend
        .egl_query_string(display, EGL_EXTENSIONS)
        .ok_or_else(|| VlcError::Generic("eglQueryString(EGL_EXTENSIONS) failed".to_owned()))?;

    if !vlc_gl_str_has_token(egl_exts, EXT_EGL_ANDROID_GET_NATIVE_CLIENT_BUFFER)
        || !vlc_gl_str_has_token(egl_exts, EXT_EGL_ANDROID_IMAGE_NATIVE_BUFFER)
        || !vlc_gl_str_has_token(egl_exts, EXT_EGL_ANDROID_NATIVE_FENCE_SYNC)
    {
        return Err(VlcError::Unsupported(
            "required Android EGL extensions are missing".to_owned(),
        ));
    }

    Ok(AImageInteropPriv::new(display))
}

/// Initializes the Android `AImage` OpenGL interop (`Open`).
pub fn open(
    interop: &mut VlcGlInterop,
    vctx: Option<&AndroidVideoContext>,
    backend: &dyn GlEglBackend,
) -> VlcResult<()> {
    if interop.fmt_in.chroma != VLC_CODEC_ANDROID_OPAQUE {
        return Err(VlcError::Unsupported(
            "input chroma must be VLC_CODEC_ANDROID_OPAQUE".to_owned(),
        ));
    }

    let avctx = vctx.ok_or_else(|| VlcError::Generic("missing video context".to_owned()))?;

    let extension_vt = backend.load_extensions();
    if !extension_vt.has_extension(EXT_GL_OES_EGL_IMAGE_EXTERNAL) {
        return Err(VlcError::Unsupported(
            "GL_OES_EGL_image_external is not available".to_owned(),
        ));
    }

    if !avctx.has_aimage() {
        return Err(VlcError::Unsupported(
            "AImageReader API is unavailable in AndroidVideoContext".to_owned(),
        ));
    }

    let priv_state = init_aimage(backend)?;
    interop.priv_state = Some(priv_state);
    interop.tex_target = GL_TEXTURE_EXTERNAL_OES;

    if extension_vt.has_extension(EXT_GL_EXT_YUV_TARGET) {
        // Represent as Packed YUV 4:4:4 since there is a single texture target available.
        interop.fmt_out.chroma = VLC_CODEC_V308;
        interop.fmt_out.space = interop.fmt_in.space;
        interop.fmt_out.primaries = interop.fmt_in.primaries;
        interop.fmt_out.transfer = interop.fmt_in.transfer;
    } else {
        interop.fmt_out.chroma = VLC_CODEC_RGBA;
        interop.fmt_out.space = ColorSpace::Undef;
    }

    interop.tex_count = 1;
    interop.texs[0] = VlcGlTexCfg {
        w: (1, 1),
        h: (1, 1),
        internal: GL_RGBA,
        format: GL_RGBA,
        type_: GL_UNSIGNED_BYTE,
    };

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct MockAirApi {
        crops: HashMap<u64, AImageCropRect>,
        dims: HashMap<u64, (i32, i32)>,
        ahbs: HashMap<u64, AHardwareBufferHandle>,
        ahb_ids: HashMap<u64, u64>,
    }

    impl MockAirApi {
        fn new() -> Self {
            Self {
                crops: HashMap::new(),
                dims: HashMap::new(),
                ahbs: HashMap::new(),
                ahb_ids: HashMap::new(),
            }
        }
    }

    impl AImageReaderApi for MockAirApi {
        fn aimage_get_crop_rect(&self, image: AImageHandle) -> VlcResult<AImageCropRect> {
            self.crops
                .get(&image.0)
                .copied()
                .ok_or_else(|| VlcError::NotFound("crop".to_owned()))
        }

        fn aimage_get_width(&self, image: AImageHandle) -> VlcResult<i32> {
            self.dims
                .get(&image.0)
                .map(|d| d.0)
                .ok_or_else(|| VlcError::NotFound("width".to_owned()))
        }

        fn aimage_get_height(&self, image: AImageHandle) -> VlcResult<i32> {
            self.dims
                .get(&image.0)
                .map(|d| d.1)
                .ok_or_else(|| VlcError::NotFound("height".to_owned()))
        }

        fn aimage_get_hardware_buffer(
            &self,
            image: AImageHandle,
        ) -> VlcResult<AHardwareBufferHandle> {
            self.ahbs
                .get(&image.0)
                .copied()
                .ok_or_else(|| VlcError::NotFound("ahb".to_owned()))
        }

        fn ahardware_buffer_get_id(&self, ahb: AHardwareBufferHandle) -> VlcResult<u64> {
            self.ahb_ids
                .get(&ahb.0)
                .copied()
                .ok_or_else(|| VlcError::NotFound("ahb_id".to_owned()))
        }
    }

    struct MockBackend {
        gl_exts: String,
        egl_exts: String,
        display: Option<EglDisplay>,
        missing_symbol: Option<String>,
        next_image_id: u64,
        next_sync_id: u64,
        created_images: Vec<EglImage>,
        destroyed_images: Vec<EglImage>,
        bound_textures: Vec<(u32, u32)>,
        closed_fds: Vec<i32>,
        fail_sync_create: bool,
        next_read_fence: i32,
    }

    impl MockBackend {
        fn standard(gl_exts: &str) -> Self {
            Self {
                gl_exts: gl_exts.to_owned(),
                egl_exts: format!(
                    "{EXT_EGL_ANDROID_GET_NATIVE_CLIENT_BUFFER} {EXT_EGL_ANDROID_IMAGE_NATIVE_BUFFER} {EXT_EGL_ANDROID_NATIVE_FENCE_SYNC}"
                ),
                display: Some(EglDisplay(1)),
                missing_symbol: None,
                next_image_id: 100,
                next_sync_id: 200,
                created_images: Vec::new(),
                destroyed_images: Vec::new(),
                bound_textures: Vec::new(),
                closed_fds: Vec::new(),
                fail_sync_create: false,
                next_read_fence: 42,
            }
        }
    }

    impl GlEglBackend for MockBackend {
        fn has_symbol(&self, name: &str) -> bool {
            self.missing_symbol.as_deref() != Some(name)
        }

        fn load_extensions(&self) -> VlcGlExtensionVt {
            VlcGlExtensionVt::from_extension_string(&self.gl_exts)
        }

        fn gl_active_texture(&mut self, _texture: u32) {}

        fn gl_bind_texture(&mut self, target: u32, texture: u32) {
            self.bound_textures.push((target, texture));
        }

        fn gl_flush(&mut self) {}

        fn gl_egl_image_target_texture_2d_oes(&mut self, _target: u32, _image: EglImage) {}

        fn egl_get_current_display(&self) -> Option<EglDisplay> {
            self.display
        }

        fn egl_query_string(&self, _display: EglDisplay, name: i32) -> Option<&str> {
            if name == EGL_EXTENSIONS {
                Some(&self.egl_exts)
            } else {
                None
            }
        }

        fn egl_get_native_client_buffer_android(
            &mut self,
            ahb: AHardwareBufferHandle,
        ) -> Option<EglClientBuffer> {
            Some(EglClientBuffer(ahb.0 + 1000))
        }

        fn egl_create_image_khr(
            &mut self,
            _display: EglDisplay,
            _ctx: EglContext,
            _target: u32,
            _buffer: EglClientBuffer,
            _attribs: &[i32],
        ) -> Option<EglImage> {
            self.next_image_id += 1;
            let img = EglImage(self.next_image_id);
            self.created_images.push(img);
            Some(img)
        }

        fn egl_destroy_image_khr(&mut self, _display: EglDisplay, image: EglImage) {
            self.destroyed_images.push(image);
        }

        fn egl_get_error(&self) -> u32 {
            0x3000
        }

        fn egl_create_sync_khr(
            &mut self,
            _display: EglDisplay,
            _sync_type: u32,
            _attribs: &[i32],
        ) -> Option<EglSync> {
            if self.fail_sync_create {
                None
            } else {
                self.next_sync_id += 1;
                Some(EglSync(self.next_sync_id))
            }
        }

        fn egl_wait_sync_khr(&mut self, _display: EglDisplay, _sync: EglSync, _flags: i32) -> i32 {
            1
        }

        fn egl_destroy_sync_khr(&mut self, _display: EglDisplay, _sync: EglSync) {}

        fn egl_dup_native_fence_fd_android(
            &mut self,
            _display: EglDisplay,
            _sync: EglSync,
        ) -> i32 {
            self.next_read_fence
        }

        fn close_fence_fd(&mut self, fd: i32) {
            self.closed_fds.push(fd);
        }
    }

    #[test]
    fn open_selects_yuv_target_or_rgba_fallback() {
        let vctx = AndroidVideoContext {
            kind: VideoContextKind::AWindow,
            has_air: true,
            has_air_api: true,
        };
        let fmt_in = VideoFormat {
            chroma: VLC_CODEC_ANDROID_OPAQUE,
            space: ColorSpace::Bt709Limited,
            primaries: ColorPrimaries::Bt709,
            transfer: TransferFunc::Bt709,
        };

        let mut interop_yuv = VlcGlInterop::new(fmt_in);
        let backend_yuv =
            MockBackend::standard("GL_OES_EGL_image_external GL_EXT_YUV_target");
        open(&mut interop_yuv, Some(&vctx), &backend_yuv).unwrap();
        assert_eq!(interop_yuv.tex_target, GL_TEXTURE_EXTERNAL_OES);
        assert_eq!(interop_yuv.fmt_out.chroma, VLC_CODEC_V308);
        assert_eq!(interop_yuv.fmt_out.space, ColorSpace::Bt709Limited);
        assert_eq!(interop_yuv.tex_count, 1);

        let mut interop_rgba = VlcGlInterop::new(fmt_in);
        let backend_rgba = MockBackend::standard("GL_OES_EGL_image_external");
        open(&mut interop_rgba, Some(&vctx), &backend_rgba).unwrap();
        assert_eq!(interop_rgba.fmt_out.chroma, VLC_CODEC_RGBA);
        assert_eq!(interop_rgba.fmt_out.space, ColorSpace::Undef);
    }

    #[test]
    fn ahb_cache_hits_and_evicts_slot_zero_when_full() {
        let mut cache = AhbCache::new();
        for id in 1..=(AHB_CACHE_SIZE as u64) {
            let (idx, is_new) = cache.get_slot_index(id);
            assert_eq!(idx, (id - 1) as usize);
            assert!(is_new);
        }

        // Hit existing entry.
        let (hit_idx, hit_is_new) = cache.get_slot_index(17);
        assert_eq!(hit_idx, 16);
        assert!(!hit_is_new);

        // Overflow evicts slot 0.
        let (evict_idx, evict_is_new) = cache.get_slot_index(999);
        assert_eq!(evict_idx, 0);
        assert!(evict_is_new);
        assert_eq!(cache.slots[0].ahb_id, 999);
    }

    #[test]
    fn transform_matrix_applies_y_flip_and_crop() {
        let mut api = MockAirApi::new();
        let img = AImageHandle(1);
        api.dims.insert(1, (1920, 1080));
        api.crops.insert(
            1,
            AImageCropRect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
        );
        let full = compute_aimage_transform_matrix(&api, img).unwrap();
        assert_eq!(full, [1.0, 0.0, 0.0, -1.0, 0.0, 1.0]);

        api.crops.insert(
            1,
            AImageCropRect {
                left: 192,
                top: 108,
                right: 1152,
                bottom: 648,
            },
        );
        let cropped = compute_aimage_transform_matrix(&api, img).unwrap();
        assert!((cropped[0] - 0.5).abs() < 1e-6);
        assert_eq!(cropped[1], 0.0);
        assert_eq!(cropped[2], 0.0);
        assert!((cropped[3] + 0.5).abs() < 1e-6);
        assert!((cropped[4] - 0.1).abs() < 1e-6);
        assert!((cropped[5] - 0.6).abs() < 1e-6);
    }

    #[test]
    fn update_caches_egl_image_updates_fences_and_closes_cleanly() {
        let vctx = AndroidVideoContext {
            kind: VideoContextKind::AWindow,
            has_air: true,
            has_air_api: true,
        };
        let mut interop = VlcGlInterop::new(VideoFormat {
            chroma: VLC_CODEC_ANDROID_OPAQUE,
            ..Default::default()
        });
        let mut backend = MockBackend::standard("GL_OES_EGL_image_external");
        open(&mut interop, Some(&vctx), &backend).unwrap();

        let mut api = MockAirApi::new();
        let img = AImageHandle(10);
        let ahb = AHardwareBufferHandle(20);
        api.dims.insert(10, (1280, 720));
        api.crops.insert(
            10,
            AImageCropRect {
                left: 0,
                top: 0,
                right: 1280,
                bottom: 720,
            },
        );
        api.ahbs.insert(10, ahb);
        api.ahb_ids.insert(20, 777);

        let mut pic = InteropPicture {
            frame: VlcFrame::new(Vec::new()),
            context: Some(AndroidPictureCtx::new(img, 7)),
        };

        tc_aimage_update(
            &mut interop,
            &api,
            &mut backend,
            &[5],
            &[1280],
            &[720],
            &mut pic,
            &[0],
        )
        .unwrap();
        // Second update with same AHB ID reuses cached EGLImage.
        tc_aimage_update(
            &mut interop,
            &api,
            &mut backend,
            &[5],
            &[1280],
            &[720],
            &mut pic,
            &[0],
        )
        .unwrap();

        assert_eq!(backend.created_images.len(), 1);
        assert_eq!(
            backend.bound_textures,
            vec![(GL_TEXTURE_EXTERNAL_OES, 5), (GL_TEXTURE_EXTERNAL_OES, 5)]
        );
        assert_eq!(pic.context.unwrap().read_fence_fd, 42);
        assert_eq!(
            tc_aimage_transform_matrix(&interop).copied(),
            Some([1.0, 0.0, 0.0, -1.0, 0.0, 1.0])
        );

        close(&mut interop, &mut backend);
        assert_eq!(backend.destroyed_images, backend.created_images);
        assert!(tc_aimage_transform_matrix(&interop).is_none());
    }

    #[test]
    fn token_matching_rejects_partial_prefixes() {
        let exts = "EGL_ANDROID_image_native_buffer EGL_ANDROID_native_fence_sync_extra";
        assert!(vlc_gl_str_has_token(exts, "EGL_ANDROID_image_native_buffer"));
        assert!(!vlc_gl_str_has_token(exts, "EGL_ANDROID_native_fence_sync"));
        assert!(!vlc_gl_str_has_token(exts, ""));
    }
}
