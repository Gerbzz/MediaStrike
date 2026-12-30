//! Pure-Rust port of `videolan/vlc` `modules/video_output/android/utils.c`
//! (and its shared interface contract from `modules/video_output/android/utils.h`).
//!
//! Upstream provenance:
//! - Original C file: `modules/video_output/android/utils.c`
//! - Copyright (C) 2014-2015 VLC authors and VideoLAN
//! - Authors: Felix Abecassis, Thomas Guillem
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Provides Android video output window handling (`AWindowHandler`), JNI field
//! discovery & validation, NDK dynamic symbol resolution (`libandroid.so`,
//! `libmediandk.so`, `libsync.so`), `SurfaceTexture` wrapper abstractions
//! (NDK API 28+ vs. JNI + dummy EGL Pbuffer fallback), and native window /
//! video layout / input event dispatch in safe pure Rust.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Capability bit: `AWindow` helper supports `setVideoLayout`.
pub const AWH_CAPS_SET_VIDEO_LAYOUT: i32 = 0x1;
/// Capability bit: `AWindowHandler` is backed by an Android `SurfaceView`.
pub const AWH_CAPS_SURFACE_VIEW: i32 = 0x2;

/// Flag returned by Java `registerNative(long)` on success.
pub const AWINDOW_REGISTER_FLAGS_SUCCESS: i32 = 0x1;
/// Flag returned by Java `registerNative(long)` when a video layout listener is attached.
pub const AWINDOW_REGISTER_FLAGS_HAS_VIDEO_LAYOUT_LISTENER: i32 = 0x2;

/// Number of elements in a 4x4 column-major `SurfaceTexture` transform matrix.
pub const TRANSFORM_MATRIX_LEN: usize = 16;

/// Android dynamic libraries probed by `LoadNativeWindowAPI` / `LoadAimageReaderAPI`.
pub const LIB_ANDROID: &str = "libandroid.so";
pub const LIB_MEDIA_NDK: &str = "libmediandk.so";
pub const LIB_SYNC: &str = "libsync.so";

/// Java class descriptors resolved during `InitJNIFields`.
pub const JAVA_CLASS_SURFACE_TEXTURE: &str = "android/graphics/SurfaceTexture";
pub const JAVA_CLASS_SURFACE: &str = "android/view/Surface";

/// EGL attribute constants used by the legacy `SurfaceTexture` dummy context fallback.
pub const EGL_RED_SIZE: i32 = 0x3024;
pub const EGL_GREEN_SIZE: i32 = 0x3023;
pub const EGL_BLUE_SIZE: i32 = 0x3022;
pub const EGL_RENDERABLE_TYPE: i32 = 0x3040;
pub const EGL_OPENGL_ES2_BIT: i32 = 0x0004;
pub const EGL_WIDTH: i32 = 0x3057;
pub const EGL_HEIGHT: i32 = 0x3056;
pub const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
pub const EGL_NONE: i32 = 0x3038;

/// Legacy EGL config attributes (`5-5-5` RGB + OpenGL ES 2).
pub const LEGACY_EGL_CONF_ATTR: [i32; 9] = [
    EGL_RED_SIZE,
    5,
    EGL_GREEN_SIZE,
    5,
    EGL_BLUE_SIZE,
    5,
    EGL_RENDERABLE_TYPE,
    EGL_OPENGL_ES2_BIT,
    EGL_NONE,
];

/// 1x1 Pbuffer surface attributes for dummy EGL context creation.
pub const LEGACY_EGL_SURFACE_ATTR: [i32; 5] = [EGL_WIDTH, 1, EGL_HEIGHT, 1, EGL_NONE];

/// OpenGL ES 2 context attributes for dummy EGL context creation.
pub const LEGACY_EGL_CONTEXT_ATTR: [i32; 3] = [EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE];

/// Required symbols for NDK `ASurfaceTexture` (`libandroid.so`, API 28+).
pub const NDK_AST_SYMBOLS: &[&str] = &[
    "ASurfaceTexture_fromSurfaceTexture",
    "ASurfaceTexture_updateTexImage",
    "ASurfaceTexture_attachToGLContext",
    "ASurfaceTexture_detachFromGLContext",
    "ASurfaceTexture_getTransformMatrix",
    "ASurfaceTexture_release",
    "ASurfaceTexture_acquireANativeWindow",
    "ANativeWindow_toSurface",
];

/// Required `AHardwareBuffer` symbols from `libandroid.so` (API 31+).
pub const NDK_AHB_SYMBOLS: &[&str] = &["AHardwareBuffer_getId", "AHardwareBuffer_describe"];

/// Required `AImageReader` / `AImage` symbols from `libmediandk.so` (API 29+).
pub const NDK_AIR_SYMBOLS: &[&str] = &[
    "AImageReader_newWithUsage",
    "AImageReader_delete",
    "AImageReader_getWindow",
    "AImageReader_acquireNextImageAsync",
    "AImageReader_setImageListener",
    "AImage_deleteAsync",
    "AImage_getHardwareBuffer",
    "AImage_getTimestamp",
    "AImage_getCropRect",
    "AImage_getWidth",
    "AImage_getHeight",
];

/// Required `ASurfaceControl` / `ASurfaceTransaction` symbols from `libandroid.so` (API 29+/31+).
pub const NDK_ASC_SYMBOLS: &[&str] = &[
    // API 31+
    "ASurfaceTransaction_setCrop",
    "ASurfaceTransaction_setPosition",
    "ASurfaceTransaction_setBufferTransform",
    "ASurfaceTransaction_setScale",
    "ASurfaceTransactionStats_getPreviousReleaseFenceFd",
    // API 29+
    "ASurfaceControl_createFromWindow",
    "ASurfaceControl_release",
    "ASurfaceTransaction_create",
    "ASurfaceTransaction_delete",
    "ASurfaceTransaction_apply",
    "ASurfaceTransaction_setBuffer",
    "ASurfaceTransaction_setVisibility",
    "ASurfaceTransaction_setBufferTransparency",
    "ASurfaceTransaction_setBufferDataSpace",
    "ASurfaceTransaction_setHdrMetadata_smpte2086",
    "ASurfaceTransaction_setHdrMetadata_cta861_3",
    "ASurfaceTransaction_setOnComplete",
    "ASurfaceTransaction_setDesiredPresentTime",
];

/// JNI native callback descriptor mirroring `JNINativeMethod`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct JniNativeMethod {
    pub name: &'static str,
    pub signature: &'static str,
}

/// Native callbacks registered on the Java `AWindow` class (`jni_callbacks`).
pub const JNI_CALLBACKS: [JniNativeMethod; 2] = [
    JniNativeMethod {
        name: "nativeOnMouseEvent",
        signature: "(JIIII)V",
    },
    JniNativeMethod {
        name: "nativeOnWindowSize",
        signature: "(JII)V",
    },
];

/// Window surface slot identifier (`enum AWindow_ID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum AWindowId {
    Video = 0,
    Subtitles = 1,
}

impl AWindowId {
    /// Total number of `AWindow_ID` slots (`AWindow_Max`).
    pub const MAX: usize = 2;

    /// Converts to array index.
    pub const fn as_index(self) -> usize {
        self as usize
    }

    /// Converts an integer slot index into `AWindowId`.
    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::Video),
            1 => Some(Self::Subtitles),
            _ => None,
        }
    }
}

/// Mouse coordinate event payload (`struct awh_mouse_coords`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AwhMouseCoords {
    pub action: i32,
    pub button: i32,
    pub x: i32,
    pub y: i32,
}

/// Video display placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Callback receiver corresponding to `awh_events_t`.
pub trait AwhEventHandler: Send + Sync {
    fn on_new_window_size(&self, width: u32, height: u32);
    fn on_new_mouse_coords(&self, coords: &AwhMouseCoords);
}

/// Opaque handle representing a Java global/local object reference (`jobject` / `jclass`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct JavaObjectId(pub u64);

/// Opaque handle representing a resolved Java method (`jmethodID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct JniMethodId(pub u64);

/// Opaque handle representing an `ANativeWindow` reference.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct NativeWindowId(pub u64);

/// Opaque handle representing an NDK `ASurfaceTexture` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ASurfaceTextureId(pub u64);

/// Opaque handle representing a loaded native shared library (`dlopen`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DynamicLibId(pub u64);

/// Opaque handle representing an EGL display / surface / context.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglHandle(pub u64);

/// Sentinel value corresponding to `EGL_NO_DISPLAY` / `EGL_NO_SURFACE` / `EGL_NO_CONTEXT`.
pub const EGL_NO_HANDLE: EglHandle = EglHandle(0);

/// Initialization state machine matching `i_init_state` in `InitJNIFields`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum JniInitState {
    Uninitialized,
    Failed,
    Initialized,
}

/// Resolved JNI field/method table for `AWindow` (`jfields.AWindow`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AWindowJfields {
    pub clazz: Option<JavaObjectId>,
    pub get_video_surface: Option<JniMethodId>,
    pub get_subtitles_surface: Option<JniMethodId>,
    pub register_native: Option<JniMethodId>,
    pub unregister_native: Option<JniMethodId>,
    pub set_video_layout: Option<JniMethodId>,
}

/// Resolved JNI field/method table for `android/graphics/SurfaceTexture`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SurfaceTextureJfields {
    pub clazz: Option<JavaObjectId>,
    pub init_i: Option<JniMethodId>,
    pub init_iz: Option<JniMethodId>,
    pub init_z: Option<JniMethodId>,
    pub update_tex_image: Option<JniMethodId>,
    pub release: Option<JniMethodId>,
    pub release_tex_image: Option<JniMethodId>,
    pub get_transform_matrix: Option<JniMethodId>,
    pub detach_from_gl_context: Option<JniMethodId>,
    pub attach_to_gl_context: Option<JniMethodId>,
}

impl SurfaceTextureJfields {
    /// Returns true if at least one `SurfaceTexture` constructor was loaded.
    pub fn has_any_constructor(&self) -> bool {
        self.init_i.is_some() || self.init_iz.is_some() || self.init_z.is_some()
    }
}

/// Resolved JNI field/method table for `android/view/Surface`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SurfaceJfields {
    pub clazz: Option<JavaObjectId>,
    pub init_st: Option<JniMethodId>,
}

/// Combined JNI field/method table (`struct vlc_android_jfields`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcAndroidJfields {
    pub awindow: AWindowJfields,
    pub surface_texture: SurfaceTextureJfields,
    pub surface: SurfaceJfields,
}

/// Surface view state slot (`views[AWindow_Max]`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct WindowViewSlot {
    pub jsurface: Option<JavaObjectId>,
    pub native_window: Option<NativeWindowId>,
}

/// Resolved NDK `ASurfaceTexture` API capability state (`struct ASurfaceTextureAPI`).
#[derive(Debug, Clone, PartialEq)]
pub struct ASurfaceTextureApi {
    pub trans_mat: [f32; TRANSFORM_MATRIX_LEN],
    pub surfacetexture: Option<JavaObjectId>,
    pub ast: Option<ASurfaceTextureId>,
    pub available: bool,
}

impl Default for ASurfaceTextureApi {
    fn default() -> Self {
        Self {
            trans_mat: [0.0; TRANSFORM_MATRIX_LEN],
            surfacetexture: None,
            ast: None,
            available: false,
        }
    }
}

/// Resolved NDK `AImageReader` + `AHardwareBuffer` + `sync_merge` API availability.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AImageReaderApi {
    pub has_hardware_buffer: bool,
    pub has_image_reader: bool,
    pub has_sync_merge: bool,
}

impl AImageReaderApi {
    /// Returns true when all required `AImageReader` + `AHardwareBuffer` symbols were loaded.
    pub fn is_complete(&self) -> bool {
        self.has_hardware_buffer && self.has_image_reader
    }
}

/// Resolved NDK `ASurfaceControl` + `ASurfaceTransaction` API availability.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ASurfaceControlApi {
    pub has_surface_control: bool,
    pub has_transaction_api29: bool,
    pub has_transaction_api31: bool,
}

impl ASurfaceControlApi {
    /// Returns true when all required `ASurfaceControl` symbols were loaded.
    pub fn is_complete(&self) -> bool {
        self.has_surface_control && self.has_transaction_api29 && self.has_transaction_api31
    }
}

/// Selected `SurfaceTexture` Java constructor path (`CreateSurfaceTexture`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SurfaceTextureConstructor {
    /// API 26+: `SurfaceTexture(boolean singleBufferMode)` (detached on creation).
    InitZ,
    /// API 19+: `SurfaceTexture(int texName, boolean singleBufferMode)` (requires EGL context).
    InitIZ,
    /// Legacy: `SurfaceTexture(int texName)` (requires EGL context, forbids `single_buffer`).
    InitI,
}

/// Active backend for `VlcASurfaceTexture`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SurfaceTextureBackendKind {
    /// Uses `libandroid.so` `ASurfaceTexture_*` NDK functions.
    Ndk,
    /// Uses JNI `android/graphics/SurfaceTexture` methods.
    Jni,
}

/// Operations trait mirroring `struct vlc_asurfacetexture_operations`.
pub trait VlcASurfaceTextureOps {
    fn attach_to_gl_context(&mut self, tex_name: u32) -> VlcResult<()>;
    fn detach_from_gl_context(&mut self);
    fn update_tex_image(&mut self) -> VlcResult<[f32; TRANSFORM_MATRIX_LEN]>;
    fn release_tex_image(&mut self);
}

/// Pure-Rust `vlc_asurfacetexture` wrapper (`struct vlc_asurfacetexture_priv`).
pub struct VlcASurfaceTexture {
    pub window: Option<NativeWindowId>,
    pub jsurface: Option<JavaObjectId>,
    pub jtexture: Option<JavaObjectId>,
    pub ndk_texture: Option<ASurfaceTextureId>,
    pub backend_kind: SurfaceTextureBackendKind,
    pub trans_mat: [f32; TRANSFORM_MATRIX_LEN],
    pub attached_tex: Option<u32>,
    pub released: bool,
    bridge: Arc<Mutex<dyn AndroidHostBridge>>,
}

impl fmt::Debug for VlcASurfaceTexture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcASurfaceTexture")
            .field("window", &self.window)
            .field("jsurface", &self.jsurface)
            .field("jtexture", &self.jtexture)
            .field("ndk_texture", &self.ndk_texture)
            .field("backend_kind", &self.backend_kind)
            .field("trans_mat", &self.trans_mat)
            .field("attached_tex", &self.attached_tex)
            .field("released", &self.released)
            .field("bridge", &"<AndroidHostBridge>")
            .finish()
    }
}

impl VlcASurfaceTexture {
    /// Attaches the `SurfaceTexture` to the current OpenGL ES texture name.
    pub fn attach_to_gl_context(&mut self, tex_name: u32) -> VlcResult<()> {
        <Self as VlcASurfaceTextureOps>::attach_to_gl_context(self, tex_name)
    }

    /// Detaches the `SurfaceTexture` from the current OpenGL ES context.
    pub fn detach_from_gl_context(&mut self) {
        <Self as VlcASurfaceTextureOps>::detach_from_gl_context(self);
    }

    /// Updates the texture image to the most recent frame and returns the 4x4 transform matrix.
    pub fn update_tex_image(&mut self) -> VlcResult<[f32; TRANSFORM_MATRIX_LEN]> {
        <Self as VlcASurfaceTextureOps>::update_tex_image(self)
    }

    /// Releases the current texture buffer back to the producer queue.
    pub fn release_tex_image(&mut self) {
        <Self as VlcASurfaceTextureOps>::release_tex_image(self);
    }

    /// Explicitly destroys the `SurfaceTexture` and releases underlying handles.
    pub fn destroy(mut self) {
        self.destroy_inner();
    }

    fn destroy_inner(&mut self) {
        if self.released {
            return;
        }
        self.released = true;

        let Ok(mut bridge) = self.bridge.lock() else {
            return;
        };

        if let Some(jtex) = self.jtexture {
            bridge.jni_surface_texture_release(jtex);
        }
        if let Some(win) = self.window.take() {
            bridge.native_window_release(win);
        }
        if let Some(jsurf) = self.jsurface.take() {
            bridge.jni_delete_global_ref(jsurf);
        }
        if let Some(ast) = self.ndk_texture.take() {
            bridge.ndk_asurfacetexture_release(ast);
        }
        if let Some(jtex) = self.jtexture.take() {
            bridge.jni_delete_global_ref(jtex);
        }
    }
}

impl Drop for VlcASurfaceTexture {
    fn drop(&mut self) {
        self.destroy_inner();
    }
}

impl VlcASurfaceTextureOps for VlcASurfaceTexture {
    fn attach_to_gl_context(&mut self, tex_name: u32) -> VlcResult<()> {
        let mut bridge = self
            .bridge
            .lock()
            .map_err(|_| VlcError::Generic("android host bridge lock poisoned".into()))?;

        match self.backend_kind {
            SurfaceTextureBackendKind::Ndk => {
                let ast = self
                    .ndk_texture
                    .ok_or_else(|| VlcError::InvalidArg("missing NDK ASurfaceTexture".into()))?;
                bridge.ndk_asurfacetexture_attach_to_gl(ast, tex_name)?;
                self.attached_tex = Some(tex_name);
                Ok(())
            }
            SurfaceTextureBackendKind::Jni => {
                let jtex = self
                    .jtexture
                    .ok_or_else(|| VlcError::InvalidArg("missing JNI SurfaceTexture".into()))?;
                bridge.jni_surface_texture_attach_to_gl(jtex, tex_name)?;
                self.attached_tex = Some(tex_name);
                Ok(())
            }
        }
    }

    fn detach_from_gl_context(&mut self) {
        let Ok(mut bridge) = self.bridge.lock() else {
            return;
        };

        match self.backend_kind {
            SurfaceTextureBackendKind::Ndk => {
                if let Some(ast) = self.ndk_texture {
                    bridge.ndk_asurfacetexture_detach_from_gl(ast);
                }
            }
            SurfaceTextureBackendKind::Jni => {
                if let Some(jtex) = self.jtexture {
                    bridge.jni_surface_texture_detach_from_gl(jtex);
                }
            }
        }
        self.attached_tex = None;
    }

    fn update_tex_image(&mut self) -> VlcResult<[f32; TRANSFORM_MATRIX_LEN]> {
        let mut bridge = self
            .bridge
            .lock()
            .map_err(|_| VlcError::Generic("android host bridge lock poisoned".into()))?;

        match self.backend_kind {
            SurfaceTextureBackendKind::Ndk => {
                let ast = self
                    .ndk_texture
                    .ok_or_else(|| VlcError::InvalidArg("missing NDK ASurfaceTexture".into()))?;
                bridge.ndk_asurfacetexture_update_tex_image(ast)?;
                let mtx = bridge.ndk_asurfacetexture_get_transform_matrix(ast)?;
                self.trans_mat = mtx;
                Ok(mtx)
            }
            SurfaceTextureBackendKind::Jni => {
                let jtex = self
                    .jtexture
                    .ok_or_else(|| VlcError::InvalidArg("missing JNI SurfaceTexture".into()))?;
                bridge.jni_surface_texture_update_tex_image(jtex)?;
                let mtx = bridge.jni_surface_texture_get_transform_matrix(jtex)?;
                self.trans_mat = mtx;
                Ok(mtx)
            }
        }
    }

    fn release_tex_image(&mut self) {
        let Ok(mut bridge) = self.bridge.lock() else {
            return;
        };
        if let Some(jtex) = self.jtexture {
            bridge.jni_surface_texture_release_tex_image(jtex);
        }
    }
}

/// Safe abstraction over Android JNI / NDK / EGL / `dlopen` host services.
///
/// Implementing this trait lets callers bind either real platform shims or
/// deterministic in-memory test doubles without `unsafe` code.
pub trait AndroidHostBridge: Send + Sync {
    // --- VLC object variable lookups ---
    fn has_jvm(&self) -> bool;
    fn drawable_android_window(&self) -> Option<JavaObjectId>;
    fn inherit_vout_option(&self) -> Option<String>;

    // --- JNI class/method lookup & object lifecycle ---
    fn jni_attach_env(&mut self) -> bool;
    fn jni_get_object_class(&mut self, obj: JavaObjectId) -> VlcResult<JavaObjectId>;
    fn jni_find_class(&mut self, name: &str) -> VlcResult<JavaObjectId>;
    fn jni_new_global_ref(&mut self, obj: JavaObjectId) -> Option<JavaObjectId>;
    fn jni_delete_global_ref(&mut self, obj: JavaObjectId);
    fn jni_get_method_id(
        &mut self,
        clazz: JavaObjectId,
        name: &str,
        sig: &str,
    ) -> Option<JniMethodId>;
    fn jni_register_natives(
        &mut self,
        clazz: JavaObjectId,
        methods: &[JniNativeMethod],
    ) -> VlcResult<()>;

    // --- AWindow Java methods ---
    fn jni_awindow_register_native(&mut self, awindow: JavaObjectId, handle: u64) -> i32;
    fn jni_awindow_unregister_native(&mut self, awindow: JavaObjectId);
    fn jni_awindow_get_video_surface(&mut self, awindow: JavaObjectId) -> Option<JavaObjectId>;
    fn jni_awindow_get_subtitles_surface(&mut self, awindow: JavaObjectId)
        -> Option<JavaObjectId>;
    fn jni_awindow_set_video_layout(
        &mut self,
        awindow: JavaObjectId,
        display_width: i32,
        display_height: i32,
        place_width: i32,
        place_height: i32,
        place_x: i32,
        place_y: i32,
    );

    // --- Surface / SurfaceTexture JNI methods ---
    fn jni_new_surface_texture_z(&mut self, single_buffer: bool) -> Option<JavaObjectId>;
    fn jni_new_surface_texture_iz(
        &mut self,
        tex_name: u32,
        single_buffer: bool,
    ) -> Option<JavaObjectId>;
    fn jni_new_surface_texture_i(&mut self, tex_name: u32) -> Option<JavaObjectId>;
    fn jni_new_surface(&mut self, jtexture: JavaObjectId) -> Option<JavaObjectId>;
    fn jni_surface_texture_attach_to_gl(
        &mut self,
        jtexture: JavaObjectId,
        tex_name: u32,
    ) -> VlcResult<()>;
    fn jni_surface_texture_detach_from_gl(&mut self, jtexture: JavaObjectId);
    fn jni_surface_texture_update_tex_image(&mut self, jtexture: JavaObjectId) -> VlcResult<()>;
    fn jni_surface_texture_get_transform_matrix(
        &mut self,
        jtexture: JavaObjectId,
    ) -> VlcResult<[f32; TRANSFORM_MATRIX_LEN]>;
    fn jni_surface_texture_release_tex_image(&mut self, jtexture: JavaObjectId);
    fn jni_surface_texture_release(&mut self, jtexture: JavaObjectId);

    // --- ANativeWindow ---
    fn native_window_acquire(&mut self, win: NativeWindowId);
    fn native_window_release(&mut self, win: NativeWindowId);
    fn native_window_from_surface(&mut self, jsurface: JavaObjectId) -> Option<NativeWindowId>;

    // --- Dynamic libraries (`dlopen` / `dlsym` / `dlclose`) ---
    fn dlopen(&mut self, library_name: &str) -> Option<DynamicLibId>;
    fn dlsym(&self, lib: DynamicLibId, symbol: &str) -> bool;
    fn dlclose(&mut self, lib: DynamicLibId);

    // --- NDK ASurfaceTexture ---
    fn ndk_asurfacetexture_from_surface_texture(
        &mut self,
        jtexture: JavaObjectId,
    ) -> Option<ASurfaceTextureId>;
    fn ndk_asurfacetexture_acquire_native_window(
        &mut self,
        ast: ASurfaceTextureId,
    ) -> Option<NativeWindowId>;
    fn ndk_native_window_to_surface(&mut self, win: NativeWindowId) -> Option<JavaObjectId>;
    fn ndk_asurfacetexture_attach_to_gl(
        &mut self,
        ast: ASurfaceTextureId,
        tex_name: u32,
    ) -> VlcResult<()>;
    fn ndk_asurfacetexture_detach_from_gl(&mut self, ast: ASurfaceTextureId);
    fn ndk_asurfacetexture_update_tex_image(&mut self, ast: ASurfaceTextureId) -> VlcResult<()>;
    fn ndk_asurfacetexture_get_transform_matrix(
        &mut self,
        ast: ASurfaceTextureId,
    ) -> VlcResult<[f32; TRANSFORM_MATRIX_LEN]>;
    fn ndk_asurfacetexture_release(&mut self, ast: ASurfaceTextureId);

    // --- EGL / GLES2 fallback for legacy SurfaceTexture creation ---
    fn egl_get_default_display(&mut self) -> EglHandle;
    fn egl_initialize(&mut self, display: EglHandle) -> bool;
    fn egl_get_current_context(&self) -> EglHandle;
    fn egl_get_current_read_surface(&self) -> EglHandle;
    fn egl_choose_config(&mut self, display: EglHandle, attrs: &[i32]) -> Option<EglHandle>;
    fn egl_create_pbuffer_surface(
        &mut self,
        display: EglHandle,
        config: EglHandle,
        attrs: &[i32],
    ) -> EglHandle;
    fn egl_create_context(
        &mut self,
        display: EglHandle,
        config: EglHandle,
        attrs: &[i32],
    ) -> EglHandle;
    fn egl_make_current(
        &mut self,
        display: EglHandle,
        draw: EglHandle,
        read: EglHandle,
        context: EglHandle,
    ) -> bool;
    fn egl_destroy_context(&mut self, display: EglHandle, context: EglHandle);
    fn egl_destroy_surface(&mut self, display: EglHandle, surface: EglHandle);
    fn egl_terminate(&mut self, display: EglHandle);
    fn gl_gen_texture(&mut self) -> u32;
    fn gl_delete_texture(&mut self, tex: u32);
}

/// Manages Android native window handles, JNI bindings, NDK capabilities,
/// and `SurfaceTexture` instantiation (`struct AWindowHandler`).
pub struct AWindowHandler {
    pub has_jvm: bool,
    pub jobj: Option<JavaObjectId>,
    pub has_window: bool,
    pub jfields: VlcAndroidJfields,
    pub jni_init_state: JniInitState,
    pub views: [WindowViewSlot; AWindowId::MAX],
    pub anw_dl: Option<DynamicLibId>,
    pub ndk_ast_api: ASurfaceTextureApi,
    pub has_ndk_ast_api: bool,
    pub ndk_air_api: AImageReaderApi,
    pub ndk_air_lib: Option<DynamicLibId>,
    pub ndk_sync_lib: Option<DynamicLibId>,
    pub has_ndk_air_api: bool,
    pub ndk_asc_api: ASurfaceControlApi,
    pub has_ndk_asc_api: bool,
    pub capabilities: i32,
    events: Option<Arc<dyn AwhEventHandler>>,
    bridge: Arc<Mutex<dyn AndroidHostBridge>>,
    destroyed: bool,
}

impl AWindowHandler {
    /// Creates a new `AWindowHandler` attached to the configured Android JVM and
    /// optional `AWindow` Java object (`AWindowHandler_new`).
    pub fn new(
        bridge: Arc<Mutex<dyn AndroidHostBridge>>,
        has_window: bool,
        events: Option<Arc<dyn AwhEventHandler>>,
    ) -> VlcResult<Self> {
        let (has_jvm, drawable_jobj, vout_modules) = {
            let mut b = bridge
                .lock()
                .map_err(|_| VlcError::Generic("android host bridge lock poisoned".into()))?;

            if !b.has_jvm() {
                return Err(VlcError::Unsupported(
                    "libvlc_media_player options not set (missing android-jvm)".into(),
                ));
            }
            if !b.jni_attach_env() {
                return Err(VlcError::Generic("can't get JNIEnv".into()));
            }
            let raw_jobj = b.drawable_android_window();
            let global_jobj = raw_jobj.and_then(|o| b.jni_new_global_ref(o));
            let vout = b.inherit_vout_option();
            (true, global_jobj, vout)
        };

        let mut awh = Self {
            has_jvm,
            jobj: drawable_jobj,
            has_window,
            jfields: VlcAndroidJfields::default(),
            jni_init_state: JniInitState::Uninitialized,
            views: [WindowViewSlot::default(), WindowViewSlot::default()],
            anw_dl: None,
            ndk_ast_api: ASurfaceTextureApi::default(),
            has_ndk_ast_api: false,
            ndk_air_api: AImageReaderApi::default(),
            ndk_air_lib: None,
            ndk_sync_lib: None,
            has_ndk_air_api: false,
            ndk_asc_api: ASurfaceControlApi::default(),
            has_ndk_asc_api: false,
            capabilities: 0,
            events: events.clone(),
            bridge: Arc::clone(&bridge),
            destroyed: false,
        };

        if let Err(err) = awh.init_jni_fields() {
            awh.cleanup_on_init_failure();
            return Err(err);
        }

        let mut flags = 0i32;
        if has_window && events.is_some() {
            if let Some(jobj) = awh.jobj {
                let handle_id = jobj.0;
                flags = {
                    let mut b = awh
                        .bridge
                        .lock()
                        .map_err(|_| VlcError::Generic("bridge lock poisoned".into()))?;
                    b.jni_awindow_register_native(jobj, handle_id)
                };
                if (flags & AWINDOW_REGISTER_FLAGS_SUCCESS) == 0 {
                    awh.cleanup_on_init_failure();
                    return Err(VlcError::Generic("AWindow already registered".into()));
                }
            } else {
                awh.cleanup_on_init_failure();
                return Err(VlcError::Generic("AWindow object missing for registration".into()));
            }
        }

        awh.load_native_window_api();

        awh.capabilities = 0;
        if has_window && (flags & AWINDOW_REGISTER_FLAGS_HAS_VIDEO_LAYOUT_LISTENER) != 0 {
            awh.capabilities |= AWH_CAPS_SET_VIDEO_LAYOUT;
        }

        // Force mediacodec to setup an OpenGL surface when vout is forced to gles2/opengles2.
        if (awh.capabilities & AWH_CAPS_SET_VIDEO_LAYOUT) != 0 && awh.events.is_some() {
            if let Some(ref vout) = vout_modules {
                if vout.starts_with("gles2") || vout.starts_with("opengles2") {
                    awh.capabilities &= !AWH_CAPS_SET_VIDEO_LAYOUT;
                }
            }
        }

        awh.capabilities |= AWH_CAPS_SURFACE_VIEW;

        Ok(awh)
    }

    /// Creates an `AWindowHandler` directly from existing `ANativeWindow` handles
    /// without a JVM (`AWindowHandler_newFromANWs`).
    pub fn new_from_anws(
        bridge: Arc<Mutex<dyn AndroidHostBridge>>,
        video: NativeWindowId,
        subtitle: Option<NativeWindowId>,
    ) -> VlcResult<Self> {
        {
            let mut b = bridge
                .lock()
                .map_err(|_| VlcError::Generic("android host bridge lock poisoned".into()))?;
            b.native_window_acquire(video);
            if let Some(sub) = subtitle {
                b.native_window_acquire(sub);
            }
        }

        let mut awh = Self {
            has_jvm: false,
            jobj: None,
            has_window: false,
            jfields: VlcAndroidJfields::default(),
            jni_init_state: JniInitState::Uninitialized,
            views: [
                WindowViewSlot {
                    jsurface: None,
                    native_window: Some(video),
                },
                WindowViewSlot {
                    jsurface: None,
                    native_window: subtitle,
                },
            ],
            anw_dl: None,
            ndk_ast_api: ASurfaceTextureApi::default(),
            has_ndk_ast_api: false,
            ndk_air_api: AImageReaderApi::default(),
            ndk_air_lib: None,
            ndk_sync_lib: None,
            has_ndk_air_api: false,
            ndk_asc_api: ASurfaceControlApi::default(),
            has_ndk_asc_api: false,
            capabilities: 0,
            events: None,
            bridge,
            destroyed: false,
        };

        awh.load_native_window_api();
        Ok(awh)
    }

    fn cleanup_on_init_failure(&mut self) {
        if let Ok(mut b) = self.bridge.lock() {
            if let Some(c) = self.jfields.surface_texture.clazz.take() {
                b.jni_delete_global_ref(c);
            }
            if let Some(c) = self.jfields.surface.clazz.take() {
                b.jni_delete_global_ref(c);
            }
            if let Some(c) = self.jfields.awindow.clazz.take() {
                b.jni_delete_global_ref(c);
            }
            if let Some(obj) = self.jobj.take() {
                b.jni_delete_global_ref(obj);
            }
        }
        self.destroyed = true;
    }

    /// Initializes `AWindow`, `SurfaceTexture`, and `Surface` JNI field/method descriptors
    /// (`InitJNIFields`).
    fn init_jni_fields(&mut self) -> VlcResult<()> {
        if self.jni_init_state != JniInitState::Uninitialized {
            return if self.jni_init_state == JniInitState::Initialized {
                Ok(())
            } else {
                Err(VlcError::Generic("AndroidNativeWindow jni init failed".into()))
            };
        }

        let mut b = self
            .bridge
            .lock()
            .map_err(|_| VlcError::Generic("android host bridge lock poisoned".into()))?;

        if let Some(jobj) = self.jobj {
            let local_cls = match b.jni_get_object_class(jobj) {
                Ok(c) => c,
                Err(e) => {
                    self.jni_init_state = JniInitState::Failed;
                    return Err(e);
                }
            };
            let global_cls = b.jni_new_global_ref(local_cls);
            let Some(aw_cls) = global_cls else {
                self.jni_init_state = JniInitState::Failed;
                return Err(VlcError::Generic("failed to retain AWindow class ref".into()));
            };
            self.jfields.awindow.clazz = Some(aw_cls);

            self.jfields.awindow.get_video_surface =
                b.jni_get_method_id(aw_cls, "getVideoSurface", "()Landroid/view/Surface;");
            self.jfields.awindow.get_subtitles_surface =
                b.jni_get_method_id(aw_cls, "getSubtitlesSurface", "()Landroid/view/Surface;");
            self.jfields.awindow.register_native =
                b.jni_get_method_id(aw_cls, "registerNative", "(J)I");
            self.jfields.awindow.unregister_native =
                b.jni_get_method_id(aw_cls, "unregisterNative", "()V");
            self.jfields.awindow.set_video_layout =
                b.jni_get_method_id(aw_cls, "setVideoLayout", "(IIIIII)V");

            if self.jfields.awindow.get_video_surface.is_none()
                || self.jfields.awindow.get_subtitles_surface.is_none()
                || self.jfields.awindow.register_native.is_none()
                || self.jfields.awindow.unregister_native.is_none()
                || self.jfields.awindow.set_video_layout.is_none()
            {
                self.jni_init_state = JniInitState::Failed;
                return Err(VlcError::Generic("missing critical AWindow method".into()));
            }

            if let Err(e) = b.jni_register_natives(aw_cls, &JNI_CALLBACKS) {
                self.jni_init_state = JniInitState::Failed;
                return Err(e);
            }
        }

        let st_local = match b.jni_find_class(JAVA_CLASS_SURFACE_TEXTURE) {
            Ok(c) => c,
            Err(e) => {
                self.jni_init_state = JniInitState::Failed;
                return Err(e);
            }
        };
        let Some(st_cls) = b.jni_new_global_ref(st_local) else {
            self.jni_init_state = JniInitState::Failed;
            return Err(VlcError::Generic("SurfaceTexture global ref failed".into()));
        };
        self.jfields.surface_texture.clazz = Some(st_cls);

        // Non-critical constructor probes + releaseTexImage
        self.jfields.surface_texture.init_i = b.jni_get_method_id(st_cls, "<init>", "(I)V");
        self.jfields.surface_texture.init_iz = b.jni_get_method_id(st_cls, "<init>", "(IZ)V");
        self.jfields.surface_texture.init_z = b.jni_get_method_id(st_cls, "<init>", "(Z)V");
        self.jfields.surface_texture.release_tex_image =
            b.jni_get_method_id(st_cls, "releaseTexImage", "()V");

        // Critical SurfaceTexture methods
        self.jfields.surface_texture.update_tex_image =
            b.jni_get_method_id(st_cls, "updateTexImage", "()V");
        self.jfields.surface_texture.get_transform_matrix =
            b.jni_get_method_id(st_cls, "getTransformMatrix", "([F)V");
        self.jfields.surface_texture.release = b.jni_get_method_id(st_cls, "release", "()V");
        self.jfields.surface_texture.attach_to_gl_context =
            b.jni_get_method_id(st_cls, "attachToGLContext", "(I)V");
        self.jfields.surface_texture.detach_from_gl_context =
            b.jni_get_method_id(st_cls, "detachFromGLContext", "()V");

        if self.jfields.surface_texture.update_tex_image.is_none()
            || self.jfields.surface_texture.get_transform_matrix.is_none()
            || self.jfields.surface_texture.release.is_none()
            || self.jfields.surface_texture.attach_to_gl_context.is_none()
            || self.jfields.surface_texture.detach_from_gl_context.is_none()
        {
            self.jni_init_state = JniInitState::Failed;
            return Err(VlcError::Generic("missing critical SurfaceTexture method".into()));
        }

        if !self.jfields.surface_texture.has_any_constructor() {
            b.jni_delete_global_ref(st_cls);
            self.jfields.surface_texture.clazz = None;
            self.jni_init_state = JniInitState::Failed;
            return Err(VlcError::Generic("no SurfaceTexture constructor available".into()));
        }

        let surf_local = match b.jni_find_class(JAVA_CLASS_SURFACE) {
            Ok(c) => c,
            Err(e) => {
                b.jni_delete_global_ref(st_cls);
                self.jfields.surface_texture.clazz = None;
                self.jni_init_state = JniInitState::Failed;
                return Err(e);
            }
        };
        let Some(surf_cls) = b.jni_new_global_ref(surf_local) else {
            b.jni_delete_global_ref(st_cls);
            self.jfields.surface_texture.clazz = None;
            self.jni_init_state = JniInitState::Failed;
            return Err(VlcError::Generic("Surface global ref failed".into()));
        };
        self.jfields.surface.clazz = Some(surf_cls);

        self.jfields.surface.init_st = b.jni_get_method_id(
            surf_cls,
            "<init>",
            "(Landroid/graphics/SurfaceTexture;)V",
        );
        if self.jfields.surface.init_st.is_none() {
            b.jni_delete_global_ref(st_cls);
            b.jni_delete_global_ref(surf_cls);
            self.jfields.surface_texture.clazz = None;
            self.jfields.surface.clazz = None;
            self.jni_init_state = JniInitState::Failed;
            return Err(VlcError::Generic("Surface.<init>(SurfaceTexture) missing".into()));
        }

        self.jni_init_state = JniInitState::Initialized;
        Ok(())
    }

    /// Probes `libandroid.so`, `libmediandk.so`, and `libsync.so` for NDK APIs
    /// (`LoadNativeWindowAPI`).
    fn load_native_window_api(&mut self) {
        let Ok(mut b) = self.bridge.lock() else {
            return;
        };

        let Some(lib_android) = b.dlopen(LIB_ANDROID) else {
            return;
        };

        self.has_ndk_ast_api = NDK_AST_SYMBOLS.iter().all(|sym| b.dlsym(lib_android, sym));
        self.ndk_ast_api.available = self.has_ndk_ast_api;

        self.has_ndk_air_api = Self::load_aimage_reader_api(
            &mut self.ndk_sync_lib,
            &mut self.ndk_air_lib,
            &mut self.ndk_air_api,
            &mut *b,
            lib_android,
        );

        let has_asc = NDK_ASC_SYMBOLS.iter().all(|sym| b.dlsym(lib_android, sym));
        self.ndk_asc_api = ASurfaceControlApi {
            has_surface_control: has_asc,
            has_transaction_api29: has_asc,
            has_transaction_api31: has_asc,
        };
        self.has_ndk_asc_api = has_asc;

        self.anw_dl = Some(lib_android);
    }

    fn load_aimage_reader_api(
        ndk_sync_lib: &mut Option<DynamicLibId>,
        ndk_air_lib: &mut Option<DynamicLibId>,
        ndk_air_api: &mut AImageReaderApi,
        b: &mut dyn AndroidHostBridge,
        lib_android: DynamicLibId,
    ) -> bool {
        let has_ahb = NDK_AHB_SYMBOLS.iter().all(|sym| b.dlsym(lib_android, sym));
        if !has_ahb {
            return false;
        }

        let Some(lib_media) = b.dlopen(LIB_MEDIA_NDK) else {
            return false;
        };

        let has_air = NDK_AIR_SYMBOLS.iter().all(|sym| b.dlsym(lib_media, sym));
        if !has_air {
            b.dlclose(lib_media);
            return false;
        }

        let mut has_sync_merge = false;
        if let Some(lib_sync) = b.dlopen(LIB_SYNC) {
            if b.dlsym(lib_sync, "sync_merge") {
                *ndk_sync_lib = Some(lib_sync);
                has_sync_merge = true;
            } else {
                b.dlclose(lib_sync);
                b.dlclose(lib_media);
                return false;
            }
        }

        *ndk_air_lib = Some(lib_media);
        *ndk_air_api = AImageReaderApi {
            has_hardware_buffer: true,
            has_image_reader: true,
            has_sync_merge,
        };
        true
    }

    /// Returns the `AImageReader` API descriptor if both `AImageReader` and
    /// `ASurfaceControl` NDK APIs are available (`AWindowHandler_getAImageReaderApi`).
    pub fn get_aimage_reader_api(&self) -> Option<&AImageReaderApi> {
        if self.has_ndk_air_api && self.has_ndk_asc_api {
            Some(&self.ndk_air_api)
        } else {
            None
        }
    }

    /// Returns the `ASurfaceControl` API descriptor if both `AImageReader` and
    /// `ASurfaceControl` NDK APIs are available (`AWindowHandler_getASurfaceControlApi`).
    pub fn get_asurface_control_api(&self) -> Option<&ASurfaceControlApi> {
        if self.has_ndk_air_api && self.has_ndk_asc_api {
            Some(&self.ndk_asc_api)
        } else {
            None
        }
    }

    /// Returns the capability bitmask (`AWindowHandler_getCapabilities`).
    pub fn get_capabilities(&self) -> i32 {
        self.capabilities
    }

    /// Selects which `SurfaceTexture` Java constructor will be used based on loaded methods.
    pub fn select_surfacetexture_constructor(&self) -> VlcResult<SurfaceTextureConstructor> {
        if self.jfields.surface_texture.init_z.is_some() {
            Ok(SurfaceTextureConstructor::InitZ)
        } else if self.jfields.surface_texture.init_iz.is_some() {
            Ok(SurfaceTextureConstructor::InitIZ)
        } else if self.jfields.surface_texture.init_i.is_some() {
            Ok(SurfaceTextureConstructor::InitI)
        } else {
            Err(VlcError::Unsupported(
                "no SurfaceTexture constructor loaded".into(),
            ))
        }
    }

    /// Creates a new `VlcASurfaceTexture` (`vlc_asurfacetexture_New` / `CreateSurfaceTexture`).
    pub fn create_surface_texture(&mut self, single_buffer: bool) -> VlcResult<VlcASurfaceTexture> {
        if !self.has_jvm {
            return Err(VlcError::Unsupported(
                "cannot create SurfaceTexture without JVM".into(),
            ));
        }

        let ctor = self.select_surfacetexture_constructor()?;

        let mut b = self
            .bridge
            .lock()
            .map_err(|_| VlcError::Generic("android host bridge lock poisoned".into()))?;

        if !b.jni_attach_env() {
            return Err(VlcError::Generic("can't attach JNIEnv for SurfaceTexture".into()));
        }

        // Track dummy EGL resources so error paths mirror upstream cleanup cleanly.
        let mut egl_display = EGL_NO_HANDLE;
        let mut egl_surface = EGL_NO_HANDLE;
        let mut egl_context = EGL_NO_HANDLE;
        let mut prev_context = EGL_NO_HANDLE;
        let mut prev_surface = EGL_NO_HANDLE;
        let mut dummy_tex: Option<u32> = None;

        let local_st = match ctor {
            SurfaceTextureConstructor::InitZ => b.jni_new_surface_texture_z(single_buffer),
            SurfaceTextureConstructor::InitIZ | SurfaceTextureConstructor::InitI => {
                if ctor == SurfaceTextureConstructor::InitI && single_buffer {
                    return Err(VlcError::Unsupported(
                        "legacy SurfaceTexture(int) constructor does not support single_buffer"
                            .into(),
                    ));
                }

                egl_display = b.egl_get_default_display();
                if egl_display == EGL_NO_HANDLE || !b.egl_initialize(egl_display) {
                    return Err(VlcError::Generic("eglInitialize failed".into()));
                }

                prev_context = b.egl_get_current_context();
                prev_surface = b.egl_get_current_read_surface();

                let Some(cfg) = b.egl_choose_config(egl_display, &LEGACY_EGL_CONF_ATTR) else {
                    b.egl_terminate(egl_display);
                    return Err(VlcError::Generic("eglChooseConfig failed".into()));
                };

                egl_surface =
                    b.egl_create_pbuffer_surface(egl_display, cfg, &LEGACY_EGL_SURFACE_ATTR);
                if egl_surface == EGL_NO_HANDLE {
                    b.egl_terminate(egl_display);
                    return Err(VlcError::Generic("eglCreatePbufferSurface failed".into()));
                }

                egl_context = b.egl_create_context(egl_display, cfg, &LEGACY_EGL_CONTEXT_ATTR);
                if egl_context == EGL_NO_HANDLE
                    || !b.egl_make_current(egl_display, egl_surface, egl_surface, egl_context)
                {
                    if egl_context != EGL_NO_HANDLE {
                        b.egl_destroy_context(egl_display, egl_context);
                    }
                    b.egl_destroy_surface(egl_display, egl_surface);
                    b.egl_terminate(egl_display);
                    return Err(VlcError::Generic("eglCreateContext/eglMakeCurrent failed".into()));
                }

                let tex = b.gl_gen_texture();
                dummy_tex = Some(tex);

                match ctor {
                    SurfaceTextureConstructor::InitIZ => {
                        b.jni_new_surface_texture_iz(tex, single_buffer)
                    }
                    SurfaceTextureConstructor::InitI => b.jni_new_surface_texture_i(tex),
                    SurfaceTextureConstructor::InitZ => unreachable!(),
                }
            }
        };

        let cleanup_egl_on_err = |b: &mut dyn AndroidHostBridge,
                                dummy_tex: Option<u32>,
                                egl_display: EglHandle,
                                egl_surface: EglHandle,
                                egl_context: EglHandle| {
            if egl_context != EGL_NO_HANDLE {
                if let Some(t) = dummy_tex {
                    b.gl_delete_texture(t);
                }
                b.egl_make_current(egl_display, EGL_NO_HANDLE, EGL_NO_HANDLE, EGL_NO_HANDLE);
                b.egl_destroy_context(egl_display, egl_context);
            }
            if egl_surface != EGL_NO_HANDLE {
                b.egl_destroy_surface(egl_display, egl_surface);
            }
            if egl_display != EGL_NO_HANDLE {
                b.egl_terminate(egl_display);
            }
        };

        let Some(local_st_obj) = local_st else {
            cleanup_egl_on_err(&mut *b, dummy_tex, egl_display, egl_surface, egl_context);
            return Err(VlcError::Generic("failed to construct Java SurfaceTexture".into()));
        };

        let Some(jtexture) = b.jni_new_global_ref(local_st_obj) else {
            cleanup_egl_on_err(&mut *b, dummy_tex, egl_display, egl_surface, egl_context);
            return Err(VlcError::Generic("NewGlobalRef(SurfaceTexture) failed".into()));
        };

        let (backend_kind, ndk_texture, window, jsurface) = if self.has_ndk_ast_api {
            let Some(ast) = b.ndk_asurfacetexture_from_surface_texture(jtexture) else {
                b.jni_delete_global_ref(jtexture);
                cleanup_egl_on_err(&mut *b, dummy_tex, egl_display, egl_surface, egl_context);
                return Err(VlcError::Generic("ASurfaceTexture_fromSurfaceTexture failed".into()));
            };
            let Some(win) = b.ndk_asurfacetexture_acquire_native_window(ast) else {
                b.ndk_asurfacetexture_release(ast);
                b.jni_delete_global_ref(jtexture);
                cleanup_egl_on_err(&mut *b, dummy_tex, egl_display, egl_surface, egl_context);
                return Err(VlcError::Generic(
                    "ASurfaceTexture_acquireANativeWindow failed".into(),
                ));
            };
            let Some(local_surf) = b.ndk_native_window_to_surface(win) else {
                b.native_window_release(win);
                b.ndk_asurfacetexture_release(ast);
                b.jni_delete_global_ref(jtexture);
                cleanup_egl_on_err(&mut *b, dummy_tex, egl_display, egl_surface, egl_context);
                return Err(VlcError::Generic("ANativeWindow_toSurface failed".into()));
            };
            let Some(global_surf) = b.jni_new_global_ref(local_surf) else {
                b.native_window_release(win);
                b.ndk_asurfacetexture_release(ast);
                b.jni_delete_global_ref(jtexture);
                cleanup_egl_on_err(&mut *b, dummy_tex, egl_display, egl_surface, egl_context);
                return Err(VlcError::Generic("NewGlobalRef(Surface) failed".into()));
            };
            (SurfaceTextureBackendKind::Ndk, Some(ast), Some(win), Some(global_surf))
        } else {
            let Some(local_surf) = b.jni_new_surface(jtexture) else {
                b.jni_delete_global_ref(jtexture);
                cleanup_egl_on_err(&mut *b, dummy_tex, egl_display, egl_surface, egl_context);
                return Err(VlcError::Generic("new Surface(SurfaceTexture) failed".into()));
            };
            let Some(global_surf) = b.jni_new_global_ref(local_surf) else {
                b.jni_delete_global_ref(jtexture);
                cleanup_egl_on_err(&mut *b, dummy_tex, egl_display, egl_surface, egl_context);
                return Err(VlcError::Generic("NewGlobalRef(Surface) failed".into()));
            };
            let Some(win) = b.native_window_from_surface(global_surf) else {
                b.jni_delete_global_ref(global_surf);
                b.jni_delete_global_ref(jtexture);
                cleanup_egl_on_err(&mut *b, dummy_tex, egl_display, egl_surface, egl_context);
                return Err(VlcError::Generic("ANativeWindow_fromSurface failed".into()));
            };
            (SurfaceTextureBackendKind::Jni, None, Some(win), Some(global_surf))
        };

        // Detach from dummy GL context and tear down temporary EGL state.
        if egl_display != EGL_NO_HANDLE {
            match backend_kind {
                SurfaceTextureBackendKind::Ndk => {
                    if let Some(ast) = ndk_texture {
                        b.ndk_asurfacetexture_detach_from_gl(ast);
                    }
                }
                SurfaceTextureBackendKind::Jni => {
                    b.jni_surface_texture_detach_from_gl(jtexture);
                }
            }
            if let Some(t) = dummy_tex {
                b.gl_delete_texture(t);
            }
            b.egl_make_current(egl_display, prev_surface, prev_surface, prev_context);
            b.egl_destroy_context(egl_display, egl_context);
            b.egl_destroy_surface(egl_display, egl_surface);
            b.egl_terminate(egl_display);
        }

        drop(b);

        Ok(VlcASurfaceTexture {
            window,
            jsurface,
            jtexture: Some(jtexture),
            ndk_texture,
            backend_kind,
            trans_mat: [0.0; TRANSFORM_MATRIX_LEN],
            attached_tex: None,
            released: false,
            bridge: Arc::clone(&self.bridge),
        })
    }

    /// Acquires or returns the cached `ANativeWindow` for the given slot
    /// (`AWindowHandler_getANativeWindow`).
    pub fn get_anative_window(&mut self, id: AWindowId) -> VlcResult<NativeWindowId> {
        let idx = id.as_index();
        if let Some(win) = self.views[idx].native_window {
            return Ok(win);
        }

        let mut b = self
            .bridge
            .lock()
            .map_err(|_| VlcError::Generic("android host bridge lock poisoned".into()))?;

        if !self.has_jvm || !b.jni_attach_env() {
            return Err(VlcError::Generic("can't get JNIEnv".into()));
        }

        if !self.has_window {
            return Err(VlcError::NoObj);
        }
        let jobj = self.jobj.ok_or(VlcError::NoObj)?;

        let local_surface = match id {
            AWindowId::Video => b.jni_awindow_get_video_surface(jobj),
            AWindowId::Subtitles => b.jni_awindow_get_subtitles_surface(jobj),
        }
        .ok_or_else(|| VlcError::Generic("AWindow surface getter returned null".into()))?;

        let global_surface = b
            .jni_new_global_ref(local_surface)
            .ok_or_else(|| VlcError::Generic("NewGlobalRef(Surface) failed".into()))?;
        self.views[idx].jsurface = Some(global_surface);

        let win = b
            .native_window_from_surface(global_surface)
            .ok_or_else(|| VlcError::Generic("ANativeWindow_fromSurface failed".into()))?;
        self.views[idx].native_window = Some(win);
        Ok(win)
    }

    /// Releases the `ANativeWindow` and `Surface` global ref for the specified slot
    /// (`AWindowHandler_releaseANativeWindow`).
    pub fn release_anative_window(&mut self, id: AWindowId) {
        let Ok(mut b) = self.bridge.lock() else {
            return;
        };
        let has_env = self.has_jvm && b.jni_attach_env();
        Self::release_anative_window_with_bridge(&mut self.views, &mut *b, has_env, id);
    }

    fn release_anative_window_with_bridge(
        views: &mut [WindowViewSlot; AWindowId::MAX],
        b: &mut dyn AndroidHostBridge,
        has_env: bool,
        id: AWindowId,
    ) {
        let idx = id.as_index();
        if let Some(win) = views[idx].native_window.take() {
            b.native_window_release(win);
        }
        if has_env {
            if let Some(jsurf) = views[idx].jsurface.take() {
                b.jni_delete_global_ref(jsurf);
            }
        }
    }

    /// Updates the Java `AWindow` video layout (`AWindowHandler_setVideoLayout`).
    pub fn set_video_layout(
        &mut self,
        display_width: i32,
        display_height: i32,
        place: Option<VoutDisplayPlace>,
    ) -> VlcResult<()> {
        if (self.capabilities & AWH_CAPS_SET_VIDEO_LAYOUT) == 0 {
            return Err(VlcError::Unsupported(
                "AWH_CAPS_SET_VIDEO_LAYOUT capability not present".into(),
            ));
        }

        let mut b = self
            .bridge
            .lock()
            .map_err(|_| VlcError::Generic("android host bridge lock poisoned".into()))?;

        if !self.has_jvm || !b.jni_attach_env() {
            return Err(VlcError::Generic("can't get JNIEnv".into()));
        }

        let jobj = self.jobj.ok_or(VlcError::NoObj)?;
        let place = place.unwrap_or_default();
        b.jni_awindow_set_video_layout(
            jobj,
            display_width,
            display_height,
            place.width as i32,
            place.height as i32,
            place.x,
            place.y,
        );
        Ok(())
    }

    /// Dispatches a mouse event received from JNI (`AndroidNativeWindow_onMouseEvent`).
    pub fn on_mouse_event(&self, action: i32, button: i32, x: i32, y: i32) {
        if let Some(ref cb) = self.events {
            cb.on_new_mouse_coords(
                &AwhMouseCoords {
                    action,
                    button,
                    x,
                    y,
                },
            );
        }
    }

    /// Dispatches a window resize event received from JNI (`AndroidNativeWindow_onWindowSize`).
    pub fn on_window_size(&self, width: i32, height: i32) {
        if width >= 0 && height >= 0 {
            if let Some(ref cb) = self.events {
                cb.on_new_window_size(width as u32, height as u32);
            }
        }
    }

    /// Explicitly destroys the handler (`AWindowHandler_destroy`).
    pub fn destroy(mut self) {
        self.destroy_inner();
    }

    fn destroy_inner(&mut self) {
        if self.destroyed {
            return;
        }
        self.destroyed = true;

        let Ok(mut b) = self.bridge.lock() else {
            return;
        };

        let has_env = self.has_jvm && b.jni_attach_env();
        if has_env {
            if let Some(c) = self.jfields.surface_texture.clazz.take() {
                b.jni_delete_global_ref(c);
            }
            if let Some(c) = self.jfields.surface.clazz.take() {
                b.jni_delete_global_ref(c);
            }
            if let Some(obj) = self.jobj {
                b.jni_awindow_unregister_native(obj);
            }
        }

        Self::release_anative_window_with_bridge(
            &mut self.views,
            &mut *b,
            has_env,
            AWindowId::Video,
        );
        Self::release_anative_window_with_bridge(
            &mut self.views,
            &mut *b,
            has_env,
            AWindowId::Subtitles,
        );

        if has_env {
            if let Some(c) = self.jfields.awindow.clazz.take() {
                b.jni_delete_global_ref(c);
            }
            if let Some(obj) = self.jobj.take() {
                b.jni_delete_global_ref(obj);
            }
        }

        if let Some(lib) = self.ndk_sync_lib.take() {
            b.dlclose(lib);
        }
        if let Some(lib) = self.ndk_air_lib.take() {
            b.dlclose(lib);
        }
        if let Some(lib) = self.anw_dl.take() {
            b.dlclose(lib);
        }
    }
}

impl Drop for AWindowHandler {
    fn drop(&mut self) {
        self.destroy_inner();
    }
}

/// Free-function wrapper matching `vlc_asurfacetexture_New`.
pub fn vlc_asurfacetexture_new(
    awh: &mut AWindowHandler,
    single_buffer: bool,
) -> VlcResult<VlcASurfaceTexture> {
    awh.create_surface_texture(single_buffer)
}

/// Free-function wrapper matching `vlc_asurfacetexture_Delete`.
pub fn vlc_asurfacetexture_delete(st: VlcASurfaceTexture) {
    st.destroy();
}

/// Free-function wrapper matching `SurfaceTexture_attachToGLContext`.
pub fn surface_texture_attach_to_gl_context(
    st: &mut VlcASurfaceTexture,
    tex_name: u32,
) -> VlcResult<()> {
    st.attach_to_gl_context(tex_name)
}

/// Free-function wrapper matching `SurfaceTexture_detachFromGLContext`.
pub fn surface_texture_detach_from_gl_context(st: &mut VlcASurfaceTexture) {
    st.detach_from_gl_context();
}

/// Free-function wrapper matching `SurfaceTexture_updateTexImage`.
pub fn surface_texture_update_tex_image(
    st: &mut VlcASurfaceTexture,
) -> VlcResult<[f32; TRANSFORM_MATRIX_LEN]> {
    st.update_tex_image()
}

/// Free-function wrapper matching `SurfaceTexture_releaseTexImage`.
pub fn surface_texture_release_tex_image(st: &mut VlcASurfaceTexture) {
    st.release_tex_image();
}

/// In-memory reference implementation of `AndroidHostBridge` useful for
/// headless simulation and deterministic verification.
#[derive(Debug)]
pub struct MockAndroidHostBridge {
    pub has_jvm: bool,
    pub env_attach_ok: bool,
    pub drawable_window: Option<JavaObjectId>,
    pub vout_option: Option<String>,
    pub register_flags: i32,
    pub available_libs: HashMap<String, HashSet<String>>,
    pub available_st_ctors: (bool, bool, bool), // (init_i, init_iz, init_z)
    pub egl_ok: bool,
    pub next_id: u64,
    pub next_tex_id: u32,
    pub active_global_refs: HashSet<JavaObjectId>,
    pub acquired_native_windows: HashMap<NativeWindowId, usize>,
    pub open_libs: HashMap<DynamicLibId, String>,
    pub registered_natives: bool,
    pub unregistered_natives: bool,
    pub last_layout: Option<(i32, i32, i32, i32, i32, i32)>,
    pub st_attached_tex: HashMap<u64, Option<u32>>,
    pub st_matrix: [f32; TRANSFORM_MATRIX_LEN],
    pub egl_make_current_log: Vec<(EglHandle, EglHandle, EglHandle)>,
}

impl Default for MockAndroidHostBridge {
    fn default() -> Self {
        Self {
            has_jvm: true,
            env_attach_ok: true,
            drawable_window: Some(JavaObjectId(1)),
            vout_option: None,
            register_flags: AWINDOW_REGISTER_FLAGS_SUCCESS
                | AWINDOW_REGISTER_FLAGS_HAS_VIDEO_LAYOUT_LISTENER,
            available_libs: HashMap::new(),
            available_st_ctors: (true, true, true),
            egl_ok: true,
            next_id: 100,
            next_tex_id: 1,
            active_global_refs: HashSet::new(),
            acquired_native_windows: HashMap::new(),
            open_libs: HashMap::new(),
            registered_natives: false,
            unregistered_natives: false,
            last_layout: None,
            st_attached_tex: HashMap::new(),
            st_matrix: [
                1.0, 0.0, 0.0, 0.0, //
                0.0, 1.0, 0.0, 0.0, //
                0.0, 0.0, 1.0, 0.0, //
                0.0, 0.0, 0.0, 1.0, //
            ],
            egl_make_current_log: Vec::new(),
        }
    }
}

impl MockAndroidHostBridge {
    /// Enables all NDK symbols (`libandroid.so`, `libmediandk.so`, `libsync.so`).
    pub fn enable_all_ndk_apis(&mut self) {
        let mut android_syms: HashSet<String> = HashSet::new();
        for s in NDK_AST_SYMBOLS
            .iter()
            .chain(NDK_AHB_SYMBOLS.iter())
            .chain(NDK_ASC_SYMBOLS.iter())
        {
            android_syms.insert((*s).to_string());
        }
        self.available_libs.insert(LIB_ANDROID.into(), android_syms);

        let media_syms: HashSet<String> = NDK_AIR_SYMBOLS.iter().map(|s| (*s).to_string()).collect();
        self.available_libs.insert(LIB_MEDIA_NDK.into(), media_syms);

        let mut sync_syms = HashSet::new();
        sync_syms.insert("sync_merge".to_string());
        self.available_libs.insert(LIB_SYNC.into(), sync_syms);
    }

    fn alloc_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
}

impl AndroidHostBridge for MockAndroidHostBridge {
    fn has_jvm(&self) -> bool {
        self.has_jvm
    }

    fn drawable_android_window(&self) -> Option<JavaObjectId> {
        self.drawable_window
    }

    fn inherit_vout_option(&self) -> Option<String> {
        self.vout_option.clone()
    }

    fn jni_attach_env(&mut self) -> bool {
        self.env_attach_ok
    }

    fn jni_get_object_class(&mut self, _obj: JavaObjectId) -> VlcResult<JavaObjectId> {
        Ok(JavaObjectId(self.alloc_id()))
    }

    fn jni_find_class(&mut self, name: &str) -> VlcResult<JavaObjectId> {
        if name == JAVA_CLASS_SURFACE_TEXTURE || name == JAVA_CLASS_SURFACE {
            Ok(JavaObjectId(self.alloc_id()))
        } else {
            Err(VlcError::NotFound(name.into()))
        }
    }

    fn jni_new_global_ref(&mut self, obj: JavaObjectId) -> Option<JavaObjectId> {
        let g = JavaObjectId(if obj.0 == 1 { self.alloc_id() } else { obj.0 });
        self.active_global_refs.insert(g);
        Some(g)
    }

    fn jni_delete_global_ref(&mut self, obj: JavaObjectId) {
        self.active_global_refs.remove(&obj);
    }

    fn jni_get_method_id(
        &mut self,
        _clazz: JavaObjectId,
        name: &str,
        sig: &str,
    ) -> Option<JniMethodId> {
        if name == "<init>" {
            match sig {
                "(I)V" if !self.available_st_ctors.0 => return None,
                "(IZ)V" if !self.available_st_ctors.1 => return None,
                "(Z)V" if !self.available_st_ctors.2 => return None,
                _ => {}
            }
        }
        Some(JniMethodId(self.alloc_id()))
    }

    fn jni_register_natives(
        &mut self,
        _clazz: JavaObjectId,
        _methods: &[JniNativeMethod],
    ) -> VlcResult<()> {
        self.registered_natives = true;
        Ok(())
    }

    fn jni_awindow_register_native(&mut self, _awindow: JavaObjectId, _handle: u64) -> i32 {
        self.register_flags
    }

    fn jni_awindow_unregister_native(&mut self, _awindow: JavaObjectId) {
        self.unregistered_natives = true;
    }

    fn jni_awindow_get_video_surface(&mut self, _awindow: JavaObjectId) -> Option<JavaObjectId> {
        Some(JavaObjectId(self.alloc_id()))
    }

    fn jni_awindow_get_subtitles_surface(
        &mut self,
        _awindow: JavaObjectId,
    ) -> Option<JavaObjectId> {
        Some(JavaObjectId(self.alloc_id()))
    }

    fn jni_awindow_set_video_layout(
        &mut self,
        _awindow: JavaObjectId,
        display_width: i32,
        display_height: i32,
        place_width: i32,
        place_height: i32,
        place_x: i32,
        place_y: i32,
    ) {
        self.last_layout = Some((
            display_width,
            display_height,
            place_width,
            place_height,
            place_x,
            place_y,
        ));
    }

    fn jni_new_surface_texture_z(&mut self, _single_buffer: bool) -> Option<JavaObjectId> {
        Some(JavaObjectId(self.alloc_id()))
    }

    fn jni_new_surface_texture_iz(
        &mut self,
        _tex_name: u32,
        _single_buffer: bool,
    ) -> Option<JavaObjectId> {
        Some(JavaObjectId(self.alloc_id()))
    }

    fn jni_new_surface_texture_i(&mut self, _tex_name: u32) -> Option<JavaObjectId> {
        Some(JavaObjectId(self.alloc_id()))
    }

    fn jni_new_surface(&mut self, _jtexture: JavaObjectId) -> Option<JavaObjectId> {
        Some(JavaObjectId(self.alloc_id()))
    }

    fn jni_surface_texture_attach_to_gl(
        &mut self,
        jtexture: JavaObjectId,
        tex_name: u32,
    ) -> VlcResult<()> {
        self.st_attached_tex.insert(jtexture.0, Some(tex_name));
        Ok(())
    }

    fn jni_surface_texture_detach_from_gl(&mut self, jtexture: JavaObjectId) {
        self.st_attached_tex.insert(jtexture.0, None);
    }

    fn jni_surface_texture_update_tex_image(&mut self, _jtexture: JavaObjectId) -> VlcResult<()> {
        Ok(())
    }

    fn jni_surface_texture_get_transform_matrix(
        &mut self,
        _jtexture: JavaObjectId,
    ) -> VlcResult<[f32; TRANSFORM_MATRIX_LEN]> {
        Ok(self.st_matrix)
    }

    fn jni_surface_texture_release_tex_image(&mut self, _jtexture: JavaObjectId) {}

    fn jni_surface_texture_release(&mut self, _jtexture: JavaObjectId) {}

    fn native_window_acquire(&mut self, win: NativeWindowId) {
        *self.acquired_native_windows.entry(win).or_insert(0) += 1;
    }

    fn native_window_release(&mut self, win: NativeWindowId) {
        if let Some(cnt) = self.acquired_native_windows.get_mut(&win) {
            if *cnt <= 1 {
                self.acquired_native_windows.remove(&win);
            } else {
                *cnt -= 1;
            }
        }
    }

    fn native_window_from_surface(&mut self, _jsurface: JavaObjectId) -> Option<NativeWindowId> {
        let win = NativeWindowId(self.alloc_id());
        self.native_window_acquire(win);
        Some(win)
    }

    fn dlopen(&mut self, library_name: &str) -> Option<DynamicLibId> {
        if self.available_libs.contains_key(library_name) {
            let id = DynamicLibId(self.alloc_id());
            self.open_libs.insert(id, library_name.to_string());
            Some(id)
        } else {
            None
        }
    }

    fn dlsym(&self, lib: DynamicLibId, symbol: &str) -> bool {
        self.open_libs
            .get(&lib)
            .and_then(|name| self.available_libs.get(name))
            .is_some_and(|syms| syms.contains(symbol))
    }

    fn dlclose(&mut self, lib: DynamicLibId) {
        self.open_libs.remove(&lib);
    }

    fn ndk_asurfacetexture_from_surface_texture(
        &mut self,
        _jtexture: JavaObjectId,
    ) -> Option<ASurfaceTextureId> {
        Some(ASurfaceTextureId(self.alloc_id()))
    }

    fn ndk_asurfacetexture_acquire_native_window(
        &mut self,
        _ast: ASurfaceTextureId,
    ) -> Option<NativeWindowId> {
        let win = NativeWindowId(self.alloc_id());
        self.native_window_acquire(win);
        Some(win)
    }

    fn ndk_native_window_to_surface(&mut self, _win: NativeWindowId) -> Option<JavaObjectId> {
        Some(JavaObjectId(self.alloc_id()))
    }

    fn ndk_asurfacetexture_attach_to_gl(
        &mut self,
        ast: ASurfaceTextureId,
        tex_name: u32,
    ) -> VlcResult<()> {
        self.st_attached_tex.insert(ast.0, Some(tex_name));
        Ok(())
    }

    fn ndk_asurfacetexture_detach_from_gl(&mut self, ast: ASurfaceTextureId) {
        self.st_attached_tex.insert(ast.0, None);
    }

    fn ndk_asurfacetexture_update_tex_image(&mut self, _ast: ASurfaceTextureId) -> VlcResult<()> {
        Ok(())
    }

    fn ndk_asurfacetexture_get_transform_matrix(
        &mut self,
        _ast: ASurfaceTextureId,
    ) -> VlcResult<[f32; TRANSFORM_MATRIX_LEN]> {
        Ok(self.st_matrix)
    }

    fn ndk_asurfacetexture_release(&mut self, _ast: ASurfaceTextureId) {}

    fn egl_get_default_display(&mut self) -> EglHandle {
        if self.egl_ok {
            EglHandle(self.alloc_id())
        } else {
            EGL_NO_HANDLE
        }
    }

    fn egl_initialize(&mut self, display: EglHandle) -> bool {
        self.egl_ok && display != EGL_NO_HANDLE
    }

    fn egl_get_current_context(&self) -> EglHandle {
        EglHandle(10)
    }

    fn egl_get_current_read_surface(&self) -> EglHandle {
        EglHandle(11)
    }

    fn egl_choose_config(&mut self, _display: EglHandle, _attrs: &[i32]) -> Option<EglHandle> {
        self.egl_ok.then(|| EglHandle(self.alloc_id()))
    }

    fn egl_create_pbuffer_surface(
        &mut self,
        _display: EglHandle,
        _config: EglHandle,
        _attrs: &[i32],
    ) -> EglHandle {
        if self.egl_ok {
            EglHandle(self.alloc_id())
        } else {
            EGL_NO_HANDLE
        }
    }

    fn egl_create_context(
        &mut self,
        _display: EglHandle,
        _config: EglHandle,
        _attrs: &[i32],
    ) -> EglHandle {
        if self.egl_ok {
            EglHandle(self.alloc_id())
        } else {
            EGL_NO_HANDLE
        }
    }

    fn egl_make_current(
        &mut self,
        display: EglHandle,
        draw: EglHandle,
        read: EglHandle,
        context: EglHandle,
    ) -> bool {
        self.egl_make_current_log.push((display, draw, context));
        let _ = read;
        self.egl_ok
    }

    fn egl_destroy_context(&mut self, _display: EglHandle, _context: EglHandle) {}
    fn egl_destroy_surface(&mut self, _display: EglHandle, _surface: EglHandle) {}
    fn egl_terminate(&mut self, _display: EglHandle) {}

    fn gl_gen_texture(&mut self) -> u32 {
        let t = self.next_tex_id;
        self.next_tex_id += 1;
        t
    }

    fn gl_delete_texture(&mut self, _tex: u32) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestEvents {
        sizes: Mutex<Vec<(u32, u32)>>,
        mice: Mutex<Vec<AwhMouseCoords>>,
    }

    impl TestEvents {
        fn new() -> Self {
            Self {
                sizes: Mutex::new(Vec::new()),
                mice: Mutex::new(Vec::new()),
            }
        }
    }

    impl AwhEventHandler for TestEvents {
        fn on_new_window_size(&self, width: u32, height: u32) {
            self.sizes.lock().unwrap().push((width, height));
        }

        fn on_new_mouse_coords(&self, coords: &AwhMouseCoords) {
            self.mice.lock().unwrap().push(*coords);
        }
    }

    #[test]
    fn awindow_handler_capabilities_gles2_hack_and_api_gating() {
        let mut mock = MockAndroidHostBridge::default();
        mock.enable_all_ndk_apis();
        mock.vout_option = Some("gles2,none".into());
        let bridge = Arc::new(Mutex::new(mock));
        let events = Arc::new(TestEvents::new());

        let mut awh = AWindowHandler::new(bridge.clone(), true, Some(events.clone())).unwrap();
        // gles2 forces SET_VIDEO_LAYOUT off while keeping SURFACE_VIEW on
        assert_eq!(awh.get_capabilities(), AWH_CAPS_SURFACE_VIEW);
        assert!(awh.get_aimage_reader_api().is_some());
        assert!(awh.get_asurface_control_api().is_some());
        assert!(awh.set_video_layout(1920, 1080, None).is_err());

        // Negative window dimensions must be ignored by on_window_size
        awh.on_window_size(-1, 720);
        awh.on_window_size(1280, 720);
        awh.on_mouse_event(1, 0, 50, 80);

        assert_eq!(*events.sizes.lock().unwrap(), vec![(1280, 720)]);
        assert_eq!(
            *events.mice.lock().unwrap(),
            vec![AwhMouseCoords {
                action: 1,
                button: 0,
                x: 50,
                y: 80
            }]
        );

        let win = awh.get_anative_window(AWindowId::Video).unwrap();
        assert_eq!(awh.get_anative_window(AWindowId::Video).unwrap(), win);
        awh.destroy();

        let b = bridge.lock().unwrap();
        assert!(b.unregistered_natives);
        assert!(b.active_global_refs.is_empty());
        assert!(b.acquired_native_windows.is_empty());
        assert!(b.open_libs.is_empty());
    }

    #[test]
    fn surface_texture_ndk_and_legacy_egl_paths() {
        // 1) NDK + init_z fast path
        let mut mock = MockAndroidHostBridge::default();
        mock.enable_all_ndk_apis();
        let bridge = Arc::new(Mutex::new(mock));
        let mut awh = AWindowHandler::new(bridge.clone(), true, None).unwrap();

        let mut st = vlc_asurfacetexture_new(&mut awh, true).unwrap();
        assert_eq!(st.backend_kind, SurfaceTextureBackendKind::Ndk);
        surface_texture_attach_to_gl_context(&mut st, 42).unwrap();
        assert_eq!(st.attached_tex, Some(42));
        let mtx = surface_texture_update_tex_image(&mut st).unwrap();
        assert_eq!(mtx[0], 1.0);
        surface_texture_detach_from_gl_context(&mut st);
        assert_eq!(st.attached_tex, None);
        vlc_asurfacetexture_delete(st);
        awh.destroy();
        assert!(bridge.lock().unwrap().active_global_refs.is_empty());

        // 2) Legacy JNI + init_i fallback (forbids single_buffer=true, uses EGL pbuffer otherwise)
        let mut legacy = MockAndroidHostBridge::default();
        legacy.available_st_ctors = (true, false, false);
        let legacy_bridge = Arc::new(Mutex::new(legacy));
        let mut legacy_awh = AWindowHandler::new(legacy_bridge.clone(), true, None).unwrap();

        assert!(vlc_asurfacetexture_new(&mut legacy_awh, true).is_err());
        let st_legacy = vlc_asurfacetexture_new(&mut legacy_awh, false).unwrap();
        assert_eq!(st_legacy.backend_kind, SurfaceTextureBackendKind::Jni);
        assert_eq!(legacy_bridge.lock().unwrap().egl_make_current_log.len(), 2);
        vlc_asurfacetexture_delete(st_legacy);
        legacy_awh.destroy();
        assert!(legacy_bridge.lock().unwrap().active_global_refs.is_empty());
    }

    #[test]
    fn new_from_anws_and_layout_update() {
        let mut mock = MockAndroidHostBridge::default();
        let vid = NativeWindowId(77);
        let sub = NativeWindowId(88);
        let bridge = Arc::new(Mutex::new(mock));

        {
            let mut awh = AWindowHandler::new_from_anws(bridge.clone(), vid, Some(sub)).unwrap();
            assert_eq!(awh.get_capabilities(), 0);
            assert_eq!(awh.get_anative_window(AWindowId::Video).unwrap(), vid);
            assert_eq!(awh.get_anative_window(AWindowId::Subtitles).unwrap(), sub);
            assert_eq!(bridge.lock().unwrap().acquired_native_windows.len(), 2);
            awh.release_anative_window(AWindowId::Subtitles);
            assert_eq!(bridge.lock().unwrap().acquired_native_windows.len(), 1);
        }
        assert!(bridge.lock().unwrap().acquired_native_windows.is_empty());

        // Verify setVideoLayout passes place parameters cleanly
        mock = MockAndroidHostBridge::default();
        let layout_bridge = Arc::new(Mutex::new(mock));
        let events = Arc::new(TestEvents::new());
        let mut awh2 = AWindowHandler::new(layout_bridge.clone(), true, Some(events)).unwrap();
        assert_ne!(awh2.get_capabilities() & AWH_CAPS_SET_VIDEO_LAYOUT, 0);
        awh2.set_video_layout(
            1080,
            2400,
            Some(VoutDisplayPlace {
                x: 10,
                y: 20,
                width: 1060,
                height: 600,
            }),
        )
        .unwrap();
        assert_eq!(
            layout_bridge.lock().unwrap().last_layout,
            Some((1080, 2400, 1060, 600, 10, 20))
        );
    }
}
