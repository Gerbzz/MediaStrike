//! Pure-Rust port of `videolan/vlc` `modules/video_output/android/utils.h`.
//!
//! Shared Android video output definitions, NDK API dispatch tables
//! (`AImageReader`, `ASurfaceControl`), `AWindowHandler` window/layout management,
//! `VlcASurfaceTexture` GL wrapper, and `AndroidPictureCtx` fence helpers.
//!
//! Upstream provenance: `videolan/vlc` `modules/video_output/android/utils.h`
//! Copyright (C) 2014-2015 VLC authors and VideoLAN
//! Licensed under LGPL-2.1-or-later.

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Capability flag: `AWindowHandler` uses VideoLAN AWindow helpers for video layout.
pub const AWH_CAPS_SET_VIDEO_LAYOUT: u32 = 0x1;

/// Capability flag: `AWindowHandler` is backed by an Android `SurfaceView`.
pub const AWH_CAPS_SURFACE_VIEW: u32 = 0x2;

/// Video context identifier mirroring `VLC_VIDEO_CONTEXT_AWINDOW`.
pub const VLC_VIDEO_CONTEXT_AWINDOW: &str = "awindow";

/// Opaque handle representing an Android `ANativeWindow`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ANativeWindowHandle {
    pub id: u64,
    pub width: i32,
    pub height: i32,
    pub format: i32,
}

impl ANativeWindowHandle {
    pub fn new(id: u64, width: i32, height: i32, format: i32) -> Self {
        Self {
            id,
            width,
            height,
            format,
        }
    }
}

/// Opaque handle representing a JNI `jobject` surface reference.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct JavaSurfaceObject {
    pub id: u64,
}

/// Opaque handle representing an Android `AImageReader`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct AImageReaderHandle {
    pub id: u64,
}

/// Opaque handle representing an Android `AImage`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct AImageHandle {
    pub id: u64,
}

/// Opaque handle representing an Android `AHardwareBuffer`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct AHardwareBufferHandle {
    pub id: u64,
}

/// Opaque handle representing an Android `ASurfaceControl`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ASurfaceControlHandle {
    pub id: u64,
    pub debug_name: String,
}

/// Opaque handle representing an Android `ASurfaceTransaction`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ASurfaceTransactionHandle {
    pub id: u64,
}

/// Opaque handle representing `ASurfaceTransactionStats`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ASurfaceTransactionStatsHandle {
    pub id: u64,
}

/// Android `ARect` / `AImageCropRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ARect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

pub type AImageCropRect = ARect;

/// Android `AHardwareBuffer_Desc`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AHardwareBufferDesc {
    pub width: u32,
    pub height: u32,
    pub layers: u32,
    pub format: u32,
    pub usage: u64,
    pub stride: u32,
    pub rfu0: u32,
    pub rfu1: u64,
}

/// Chromaticity x/y coordinates for SMPTE 2086 HDR metadata.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct XyChromaticity {
    pub x: f32,
    pub y: f32,
}

/// Android `AHdrMetadata_smpte2086`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AHdrMetadataSmpte2086 {
    pub display_primary_red: XyChromaticity,
    pub display_primary_green: XyChromaticity,
    pub display_primary_blue: XyChromaticity,
    pub white_point: XyChromaticity,
    pub max_luminance: f32,
    pub min_luminance: f32,
}

/// Android `AHdrMetadata_cta861_3`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AHdrMetadataCta861_3 {
    pub max_content_light_level: f32,
    pub max_frame_average_light_level: f32,
}

/// Video display placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Window slot identifiers (`enum AWindow_ID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(usize)]
pub enum AWindowId {
    Video = 0,
    Subtitles = 1,
    Max = 2,
}

impl AWindowId {
    pub const fn as_index(self) -> usize {
        self as usize
    }

    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::Video),
            1 => Some(Self::Subtitles),
            _ => None,
        }
    }
}

/// Mouse/touch coordinate event (`struct awh_mouse_coords`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AwhMouseCoords {
    pub i_action: i32,
    pub i_button: i32,
    pub i_x: i32,
    pub i_y: i32,
}

/// Minimal VLC window descriptor passed to `AwhEvents` callbacks.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowRef {
    pub id: u64,
    pub title: String,
}

pub type OnNewWindowSizeFn = Arc<dyn Fn(&VlcWindowRef, u32, u32) + Send + Sync>;
pub type OnNewMouseCoordsFn = Arc<dyn Fn(&VlcWindowRef, &AwhMouseCoords) + Send + Sync>;

/// Event callbacks for `AWindowHandler` (`awh_events_t`).
#[derive(Clone, Default)]
pub struct AwhEvents {
    pub on_new_window_size: Option<OnNewWindowSizeFn>,
    pub on_new_mouse_coords: Option<OnNewMouseCoordsFn>,
}

impl fmt::Debug for AwhEvents {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AwhEvents")
            .field("has_on_new_window_size", &self.on_new_window_size.is_some())
            .field(
                "has_on_new_mouse_coords",
                &self.on_new_mouse_coords.is_some(),
            )
            .finish()
    }
}

/// Listener callback invoked when a new image is available in `AImageReader`.
pub type AImageReaderImageListener = Arc<dyn Fn(&AImageReaderHandle) + Send + Sync>;

/// `AImageReader` sub-table of `aimage_reader_api`.
pub trait AImageReaderVTable: Send + Sync {
    fn new_with_usage(
        &self,
        width: i32,
        height: i32,
        format: i32,
        usage: u64,
        max_images: i32,
    ) -> VlcResult<AImageReaderHandle>;

    fn delete(&self, reader: &AImageReaderHandle);

    fn get_window(&self, reader: &AImageReaderHandle) -> VlcResult<ANativeWindowHandle>;

    /// Returns `(image, acquire_fence_fd)`.
    fn acquire_next_image_async(
        &self,
        reader: &AImageReaderHandle,
    ) -> VlcResult<(AImageHandle, i32)>;

    fn set_image_listener(
        &self,
        reader: &AImageReaderHandle,
        listener: Option<AImageReaderImageListener>,
    ) -> VlcResult<()>;
}

/// `AImage` sub-table of `aimage_reader_api`.
pub trait AImageVTable: Send + Sync {
    fn delete_async(&self, image: &AImageHandle, release_fence_fd: i32);

    fn get_hardware_buffer(&self, image: &AImageHandle) -> VlcResult<AHardwareBufferHandle>;

    fn get_timestamp(&self, image: &AImageHandle) -> VlcResult<i64>;

    fn get_crop_rect(&self, image: &AImageHandle) -> VlcResult<AImageCropRect>;

    fn get_width(&self, image: &AImageHandle) -> VlcResult<i32>;

    fn get_height(&self, image: &AImageHandle) -> VlcResult<i32>;
}

/// `AHardwareBuffer` sub-table of `aimage_reader_api`.
pub trait AHardwareBufferVTable: Send + Sync {
    fn get_id(&self, buffer: &AHardwareBufferHandle) -> VlcResult<u64>;

    fn describe(&self, buffer: &AHardwareBufferHandle) -> AHardwareBufferDesc;
}

/// Safe fence file descriptor operations supporting `sync_merge`, `dup`, and `close`.
pub trait SyncFenceVTable: Send + Sync {
    fn sync_merge(&self, name: &str, fd1: i32, fd2: i32) -> VlcResult<i32>;

    fn dup_fd(&self, fd: i32) -> VlcResult<i32>;

    fn close_fd(&self, fd: i32);
}

/// Mirror of `struct aimage_reader_api` (Android API 31+ NDK table).
pub struct AImageReaderApi {
    pub image_reader: Arc<dyn AImageReaderVTable>,
    pub image: Arc<dyn AImageVTable>,
    pub sync_fence: Arc<dyn SyncFenceVTable>,
    pub hardware_buffer: Arc<dyn AHardwareBufferVTable>,
}

impl AImageReaderApi {
    pub fn sync_merge(&self, name: &str, fd1: i32, fd2: i32) -> VlcResult<i32> {
        self.sync_fence.sync_merge(name, fd1, fd2)
    }

    pub fn dup_fd(&self, fd: i32) -> VlcResult<i32> {
        self.sync_fence.dup_fd(fd)
    }

    pub fn close_fd(&self, fd: i32) {
        self.sync_fence.close_fd(fd);
    }
}

impl fmt::Debug for AImageReaderApi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AImageReaderApi").finish_non_exhaustive()
    }
}

/// Transaction completion callback for `ASurfaceTransaction_setOnComplete`.
pub type ASurfaceTransactionOnComplete =
    Arc<dyn Fn(&ASurfaceTransactionStatsHandle) + Send + Sync>;

/// `ASurfaceControl` sub-table of `asurface_control_api`.
pub trait ASurfaceControlVTable: Send + Sync {
    fn create_from_window(
        &self,
        parent: &ANativeWindowHandle,
        debug_name: &str,
    ) -> VlcResult<ASurfaceControlHandle>;

    fn release(&self, surface_control: &ASurfaceControlHandle);
}

/// `ASurfaceTransaction` sub-table of `asurface_control_api`.
pub trait ASurfaceTransactionVTable: Send + Sync {
    fn create(&self) -> VlcResult<ASurfaceTransactionHandle>;

    fn delete(&self, transaction: &ASurfaceTransactionHandle);

    fn apply(&self, transaction: &ASurfaceTransactionHandle);

    fn set_buffer(
        &self,
        transaction: &ASurfaceTransactionHandle,
        surface_control: &ASurfaceControlHandle,
        buffer: Option<&AHardwareBufferHandle>,
        acquire_fence_fd: i32,
    );

    fn set_visibility(
        &self,
        transaction: &ASurfaceTransactionHandle,
        surface_control: &ASurfaceControlHandle,
        visibility: i8,
    );

    fn set_buffer_transparency(
        &self,
        transaction: &ASurfaceTransactionHandle,
        surface_control: &ASurfaceControlHandle,
        transparency: i8,
    );

    fn set_buffer_data_space(
        &self,
        transaction: &ASurfaceTransactionHandle,
        surface_control: &ASurfaceControlHandle,
        data_space: i32,
    );

    fn set_hdr_metadata_smpte2086(
        &self,
        transaction: &ASurfaceTransactionHandle,
        surface_control: &ASurfaceControlHandle,
        metadata: &AHdrMetadataSmpte2086,
    );

    fn set_hdr_metadata_cta861_3(
        &self,
        transaction: &ASurfaceTransactionHandle,
        surface_control: &ASurfaceControlHandle,
        metadata: &AHdrMetadataCta861_3,
    );

    fn set_on_complete(
        &self,
        transaction: &ASurfaceTransactionHandle,
        callback: ASurfaceTransactionOnComplete,
    );

    fn set_crop(
        &self,
        transaction: &ASurfaceTransactionHandle,
        surface_control: &ASurfaceControlHandle,
        crop: &ARect,
    );

    fn set_position(
        &self,
        transaction: &ASurfaceTransactionHandle,
        surface_control: &ASurfaceControlHandle,
        x: i32,
        y: i32,
    );

    fn set_buffer_transform(
        &self,
        transaction: &ASurfaceTransactionHandle,
        surface_control: &ASurfaceControlHandle,
        transform: i32,
    );

    fn set_scale(
        &self,
        transaction: &ASurfaceTransactionHandle,
        surface_control: &ASurfaceControlHandle,
        x_scale: f32,
        y_scale: f32,
    );

    fn set_desired_present_time(
        &self,
        transaction: &ASurfaceTransactionHandle,
        desired_present_time: i64,
    );
}

/// `ASurfaceTransactionStats` sub-table of `asurface_control_api`.
pub trait ASurfaceTransactionStatsVTable: Send + Sync {
    fn get_previous_release_fence_fd(
        &self,
        stats: &ASurfaceTransactionStatsHandle,
        surface_control: &ASurfaceControlHandle,
    ) -> i32;
}

/// Mirror of `struct asurface_control_api`.
pub struct ASurfaceControlApi {
    pub surface_control: Arc<dyn ASurfaceControlVTable>,
    pub surface_transaction: Arc<dyn ASurfaceTransactionVTable>,
    pub surface_transaction_stats: Arc<dyn ASurfaceTransactionStatsVTable>,
}

impl fmt::Debug for ASurfaceControlApi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ASurfaceControlApi").finish_non_exhaustive()
    }
}

/// Operations vtable for `VlcASurfaceTexture` (`struct vlc_asurfacetexture_operations`).
pub trait VlcASurfaceTextureOps: Send + Sync {
    fn attach_to_gl_context(
        &self,
        surface: &mut VlcASurfaceTextureState,
        tex_name: u32,
    ) -> VlcResult<()>;

    fn detach_from_gl_context(&self, surface: &mut VlcASurfaceTextureState);

    /// Updates the texture image and returns the 4x4 column-major transform matrix.
    fn update_tex_image(&self, surface: &mut VlcASurfaceTextureState) -> VlcResult<[f32; 16]>;

    fn release_tex_image(&self, surface: &mut VlcASurfaceTextureState);

    fn destroy(&self, surface: &mut VlcASurfaceTextureState);
}

/// Mutable state stored inside `VlcASurfaceTexture`.
#[derive(Debug, Clone, Default)]
pub struct VlcASurfaceTextureState {
    pub window: Option<ANativeWindowHandle>,
    pub jsurface: Option<JavaSurfaceObject>,
    pub attached_tex_name: Option<u32>,
    pub has_image: bool,
    pub single_buffer: bool,
    pub destroyed: bool,
    pub transform_mtx: [f32; 16],
}

/// Wrapper structure for Android `SurfaceTexture` (`struct vlc_asurfacetexture`).
pub struct VlcASurfaceTexture {
    pub state: VlcASurfaceTextureState,
    pub ops: Arc<dyn VlcASurfaceTextureOps>,
}

impl fmt::Debug for VlcASurfaceTexture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcASurfaceTexture")
            .field("state", &self.state)
            .finish()
    }
}

impl VlcASurfaceTexture {
    pub fn new(
        window: Option<ANativeWindowHandle>,
        jsurface: Option<JavaSurfaceObject>,
        single_buffer: bool,
        ops: Arc<dyn VlcASurfaceTextureOps>,
    ) -> Self {
        Self {
            state: VlcASurfaceTextureState {
                window,
                jsurface,
                attached_tex_name: None,
                has_image: false,
                single_buffer,
                destroyed: false,
                transform_mtx: [
                    1.0, 0.0, 0.0, 0.0, //
                    0.0, 1.0, 0.0, 0.0, //
                    0.0, 0.0, 1.0, 0.0, //
                    0.0, 0.0, 0.0, 1.0, //
                ],
            },
            ops,
        }
    }

    pub fn window(&self) -> Option<&ANativeWindowHandle> {
        self.state.window.as_ref()
    }

    pub fn jsurface(&self) -> Option<&JavaSurfaceObject> {
        self.state.jsurface.as_ref()
    }
}

/// Attach a `SurfaceTexture` to the OpenGL ES context current on the calling thread.
///
/// Mirrors `SurfaceTexture_attachToGLContext`.
pub fn surface_texture_attach_to_gl_context(
    st: &mut VlcASurfaceTexture,
    tex_name: u32,
) -> VlcResult<()> {
    st.ops.attach_to_gl_context(&mut st.state, tex_name)
}

/// Detach a `SurfaceTexture` from its owning OpenGL ES context.
///
/// Mirrors `SurfaceTexture_detachFromGLContext`.
pub fn surface_texture_detach_from_gl_context(st: &mut VlcASurfaceTexture) {
    st.ops.detach_from_gl_context(&mut st.state);
}

/// Delete a `VlcASurfaceTexture` object created with `vlc_asurfacetexture_new`.
///
/// Mirrors `vlc_asurfacetexture_Delete`.
pub fn vlc_asurfacetexture_delete(mut st: VlcASurfaceTexture) {
    st.ops.destroy(&mut st.state);
}

/// Update the `SurfaceTexture` to the most recent frame and return the 4x4 transform matrix.
///
/// Mirrors `SurfaceTexture_updateTexImage`.
pub fn surface_texture_update_tex_image(st: &mut VlcASurfaceTexture) -> VlcResult<[f32; 16]> {
    let mtx = st.ops.update_tex_image(&mut st.state)?;
    st.state.transform_mtx = mtx;
    Ok(mtx)
}

/// Release the current texture image held by `SurfaceTexture`.
///
/// Mirrors `SurfaceTexture_releaseTexImage`.
pub fn surface_texture_release_tex_image(st: &mut VlcASurfaceTexture) {
    st.ops.release_tex_image(&mut st.state);
}

/// Reference-counted video context holding `AndroidVideoContext` private data.
pub struct VlcVideoContext {
    pub context_type: String,
    private: Arc<Mutex<AndroidVideoContext>>,
}

impl VlcVideoContext {
    pub fn new_awindow(avctx: AndroidVideoContext) -> Arc<Self> {
        Arc::new(Self {
            context_type: VLC_VIDEO_CONTEXT_AWINDOW.to_string(),
            private: Arc::new(Mutex::new(avctx)),
        })
    }

    pub fn get_private(&self, expected_type: &str) -> VlcResult<Arc<Mutex<AndroidVideoContext>>> {
        if self.context_type == expected_type {
            Ok(Arc::clone(&self.private))
        } else {
            Err(VlcError::InvalidArg(format!(
                "video context type mismatch: expected {expected_type}, got {}",
                self.context_type
            )))
        }
    }
}

impl fmt::Debug for VlcVideoContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVideoContext")
            .field("context_type", &self.context_type)
            .finish_non_exhaustive()
    }
}

/// Base picture context (`picture_context_t`) embedded in `AndroidPictureCtx`.
#[derive(Debug, Clone, Default)]
pub struct PictureContext {
    pub vctx: Option<Arc<VlcVideoContext>>,
}

/// Render callback for `android_video_context_t::render`.
pub type AndroidRenderFn = Arc<dyn Fn(&mut PictureContext) -> bool + Send + Sync>;

/// Timestamped render callback for `android_video_context_t::render_ts`.
pub type AndroidRenderTsFn = Arc<dyn Fn(&mut PictureContext, VlcTick) -> bool + Send + Sync>;

/// Texture getter callback for `android_video_context_t::get_texture`.
pub type AndroidGetTextureFn =
    Arc<dyn Fn(&PictureContext) -> Option<Arc<Mutex<VlcASurfaceTexture>>> + Send + Sync>;

/// Mirror of `struct android_video_context_t`.
#[derive(Default)]
pub struct AndroidVideoContext {
    pub air_api: Option<Arc<AImageReaderApi>>,
    pub asc_api: Option<Arc<ASurfaceControlApi>>,
    pub air: Option<AImageReaderHandle>,
    pub texture: Option<Arc<Mutex<VlcASurfaceTexture>>>,
    pub dec_opaque: Option<Arc<dyn Any + Send + Sync>>,
    pub render: Option<AndroidRenderFn>,
    pub render_ts: Option<AndroidRenderTsFn>,
    pub get_texture: Option<AndroidGetTextureFn>,
}

impl fmt::Debug for AndroidVideoContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AndroidVideoContext")
            .field("has_air_api", &self.air_api.is_some())
            .field("has_asc_api", &self.asc_api.is_some())
            .field("air", &self.air)
            .field("has_texture", &self.texture.is_some())
            .field("has_dec_opaque", &self.dec_opaque.is_some())
            .field("has_render", &self.render.is_some())
            .field("has_render_ts", &self.render_ts.is_some())
            .field("has_get_texture", &self.get_texture.is_some())
            .finish()
    }
}

/// Atomic reference counter mirroring `vlc_atomic_rc_t`.
#[derive(Debug, Clone)]
pub struct VlcAtomicRc(Arc<AtomicUsize>);

impl Default for VlcAtomicRc {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcAtomicRc {
    pub fn new() -> Self {
        Self(Arc::new(AtomicUsize::new(1)))
    }

    pub fn inc(&self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }

    pub fn dec(&self) -> bool {
        self.0.fetch_sub(1, Ordering::AcqRel) == 1
    }

    pub fn count(&self) -> usize {
        self.0.load(Ordering::Acquire)
    }
}

/// Mirror of `struct android_picture_ctx`.
#[derive(Debug)]
pub struct AndroidPictureCtx {
    pub s: PictureContext,
    pub image: Option<AImageHandle>,
    pub fence_fd: i32,
    pub read_fence_fd: i32,
    pub rc: VlcAtomicRc,
    pub sc: Option<ASurfaceControlHandle>,
}

impl Default for AndroidPictureCtx {
    fn default() -> Self {
        Self {
            s: PictureContext::default(),
            image: None,
            fence_fd: -1,
            read_fence_fd: -1,
            rc: VlcAtomicRc::new(),
            sc: None,
        }
    }
}

impl AndroidPictureCtx {
    pub fn new(vctx: Option<Arc<VlcVideoContext>>) -> Self {
        Self {
            s: PictureContext { vctx },
            ..Self::default()
        }
    }
}

/// Duplicate `apctx->fence_fd` if non-negative, or return `-1`.
///
/// Mirrors `android_picture_ctx_get_fence_fd` in `utils.h`.
pub fn android_picture_ctx_get_fence_fd(apctx: &AndroidPictureCtx) -> VlcResult<i32> {
    if apctx.fence_fd < 0 {
        return Ok(-1);
    }

    let vctx = apctx
        .s
        .vctx
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("missing video context on AndroidPictureCtx".into()))?;
    let avctx_lock = vctx.get_private(VLC_VIDEO_CONTEXT_AWINDOW)?;
    let avctx = avctx_lock
        .lock()
        .map_err(|_| VlcError::Generic("AndroidVideoContext mutex poisoned".into()))?;
    let air_api = avctx
        .air_api
        .as_ref()
        .ok_or_else(|| VlcError::Unsupported("AImageReaderApi not configured".into()))?;
    air_api.dup_fd(apctx.fence_fd)
}

/// Set or merge the read fence descriptor on `apctx`.
///
/// Mirrors `android_picture_ctx_set_read_fence` in `utils.h`:
/// - Requires `fd >= 0`.
/// - Stores `fd` directly if `apctx.read_fence_fd < 0`.
/// - Otherwise merges `apctx.read_fence_fd` and `fd` via `avctx.air_api.sync_merge("vlc_read_fence", ...)`,
///   closes both input descriptors, and stores the merged descriptor.
pub fn android_picture_ctx_set_read_fence(
    apctx: &mut AndroidPictureCtx,
    fd: i32,
) -> VlcResult<()> {
    if fd < 0 {
        return Err(VlcError::InvalidArg(format!(
            "read fence fd must be non-negative, got {fd}"
        )));
    }

    if apctx.read_fence_fd < 0 {
        apctx.read_fence_fd = fd;
        return Ok(());
    }

    let vctx = apctx
        .s
        .vctx
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("missing video context on AndroidPictureCtx".into()))?;
    let avctx_lock = vctx.get_private(VLC_VIDEO_CONTEXT_AWINDOW)?;
    let avctx = avctx_lock
        .lock()
        .map_err(|_| VlcError::Generic("AndroidVideoContext mutex poisoned".into()))?;
    let air_api = avctx
        .air_api
        .as_ref()
        .ok_or_else(|| VlcError::Unsupported("AImageReaderApi not configured".into()))?;

    let merged = air_api.sync_merge("vlc_read_fence", apctx.read_fence_fd, fd)?;
    air_api.close_fd(apctx.read_fence_fd);
    air_api.close_fd(fd);
    apctx.read_fence_fd = merged;
    Ok(())
}

/// Factory callback used by `AWindowHandler` to construct a `VlcASurfaceTexture`.
pub type SurfaceTextureFactoryFn =
    Arc<dyn Fn(&mut AWindowHandler, bool) -> VlcResult<VlcASurfaceTexture> + Send + Sync>;

/// Layout update hook invoked when `AWindowHandler_setVideoLayout` succeeds.
pub type VideoLayoutSetterFn =
    Arc<dyn Fn(i32, i32, &VoutDisplayPlace) -> VlcResult<()> + Send + Sync>;

/// Handle managing Android video/subtitle `ANativeWindow` instances, capabilities,
/// NDK `AImageReader`/`ASurfaceControl` API tables, and layout updates.
///
/// Mirrors `AWindowHandler` in `utils.h`.
pub struct AWindowHandler {
    pub wnd: Option<VlcWindowRef>,
    pub events: AwhEvents,
    windows: [Option<ANativeWindowHandle>; AWindowId::Max.as_index()],
    capabilities: u32,
    air_api: Option<Arc<AImageReaderApi>>,
    asc_api: Option<Arc<ASurfaceControlApi>>,
    video_layout: Option<(i32, i32, VoutDisplayPlace)>,
    layout_setter: Option<VideoLayoutSetterFn>,
    surface_texture_factory: Option<SurfaceTextureFactoryFn>,
}

impl fmt::Debug for AWindowHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AWindowHandler")
            .field("wnd", &self.wnd)
            .field("events", &self.events)
            .field("windows", &self.windows)
            .field("capabilities", &self.capabilities)
            .field("has_air_api", &self.air_api.is_some())
            .field("has_asc_api", &self.asc_api.is_some())
            .field("video_layout", &self.video_layout)
            .finish()
    }
}

impl AWindowHandler {
    /// Create a new `AWindowHandler` associated with a window and event callbacks.
    ///
    /// Mirrors `AWindowHandler_new`.
    pub fn new(wnd: Option<VlcWindowRef>, events: Option<AwhEvents>, capabilities: u32) -> Self {
        Self {
            wnd,
            events: events.unwrap_or_default(),
            windows: [None, None],
            capabilities,
            air_api: None,
            asc_api: None,
            video_layout: None,
            layout_setter: None,
            surface_texture_factory: None,
        }
    }

    /// Create a new `AWindowHandler` directly from pre-existing video and subtitle
    /// `ANativeWindow` handles.
    ///
    /// Mirrors `AWindowHandler_newFromANWs`.
    pub fn new_from_anws(
        video: Option<ANativeWindowHandle>,
        subtitle: Option<ANativeWindowHandle>,
    ) -> Self {
        Self {
            wnd: None,
            events: AwhEvents::default(),
            windows: [video, subtitle],
            capabilities: 0,
            air_api: None,
            asc_api: None,
            video_layout: None,
            layout_setter: None,
            surface_texture_factory: None,
        }
    }

    /// Attach an `AImageReaderApi` implementation.
    pub fn set_aimage_reader_api(&mut self, api: Arc<AImageReaderApi>) {
        self.air_api = Some(api);
    }

    /// Attach an `ASurfaceControlApi` implementation.
    pub fn set_asurface_control_api(&mut self, api: Arc<ASurfaceControlApi>) {
        self.asc_api = Some(api);
    }

    /// Configure the video layout callback.
    pub fn set_layout_callback(&mut self, setter: VideoLayoutSetterFn) {
        self.layout_setter = Some(setter);
    }

    /// Configure the `SurfaceTexture` factory callback.
    pub fn set_surface_texture_factory(&mut self, factory: SurfaceTextureFactoryFn) {
        self.surface_texture_factory = Some(factory);
    }

    /// Register or replace a native window for `id`.
    pub fn set_anative_window(&mut self, id: AWindowId, window: Option<ANativeWindowHandle>) {
        if id != AWindowId::Max {
            self.windows[id.as_index()] = window;
        }
    }

    /// Mirrors `AWindowHandler_getAImageReaderApi`.
    pub fn get_aimage_reader_api(&self) -> Option<&Arc<AImageReaderApi>> {
        self.air_api.as_ref()
    }

    /// Mirrors `AWindowHandler_getASurfaceControlApi`.
    pub fn get_asurface_control_api(&self) -> Option<&Arc<ASurfaceControlApi>> {
        self.asc_api.as_ref()
    }

    /// Mirrors `AWindowHandler_getANativeWindow`.
    pub fn get_anative_window(&self, id: AWindowId) -> Option<&ANativeWindowHandle> {
        if id == AWindowId::Max {
            return None;
        }
        self.windows[id.as_index()].as_ref()
    }

    /// Mirrors `AWindowHandler_releaseANativeWindow`.
    pub fn release_anative_window(&mut self, id: AWindowId) {
        if id != AWindowId::Max {
            self.windows[id.as_index()] = None;
        }
    }

    /// Mirrors `AWindowHandler_getCapabilities`.
    pub fn get_capabilities(&self) -> u32 {
        self.capabilities
    }

    /// Returns the last applied video layout, if any.
    pub fn current_video_layout(&self) -> Option<(i32, i32, VoutDisplayPlace)> {
        self.video_layout
    }

    /// Mirrors `AWindowHandler_setVideoLayout`.
    ///
    /// Should only succeed when `AWH_CAPS_SET_VIDEO_LAYOUT` is advertised in capabilities.
    pub fn set_video_layout(
        &mut self,
        i_display_width: i32,
        i_display_height: i32,
        place: &VoutDisplayPlace,
    ) -> VlcResult<()> {
        if (self.capabilities & AWH_CAPS_SET_VIDEO_LAYOUT) == 0 {
            return Err(VlcError::Unsupported(
                "AWH_CAPS_SET_VIDEO_LAYOUT capability is not supported".into(),
            ));
        }
        if i_display_width <= 0 || i_display_height <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid display dimensions: {i_display_width}x{i_display_height}"
            )));
        }
        if let Some(setter) = &self.layout_setter {
            setter(i_display_width, i_display_height, place)?;
        }
        self.video_layout = Some((i_display_width, i_display_height, *place));
        Ok(())
    }

    /// Dispatch a window size change event if registered.
    pub fn notify_window_size(&self, width: u32, height: u32) {
        if let (Some(wnd), Some(cb)) = (&self.wnd, &self.events.on_new_window_size) {
            cb(wnd, width, height);
        }
    }

    /// Dispatch a mouse coordinate event if registered.
    pub fn notify_mouse_coords(&self, coords: &AwhMouseCoords) {
        if let (Some(wnd), Some(cb)) = (&self.wnd, &self.events.on_new_mouse_coords) {
            cb(wnd, coords);
        }
    }
}

/// Free-function aliases mirroring the C symbols in `utils.h`.

pub fn a_window_handler_new(
    wnd: Option<VlcWindowRef>,
    events: Option<AwhEvents>,
    capabilities: u32,
) -> AWindowHandler {
    AWindowHandler::new(wnd, events, capabilities)
}

pub fn a_window_handler_destroy(mut awh: AWindowHandler) {
    awh.release_anative_window(AWindowId::Video);
    awh.release_anative_window(AWindowId::Subtitles);
}

pub fn a_window_handler_new_from_anws(
    video: Option<ANativeWindowHandle>,
    subtitle: Option<ANativeWindowHandle>,
) -> AWindowHandler {
    AWindowHandler::new_from_anws(video, subtitle)
}

pub fn a_window_handler_get_aimage_reader_api(
    awh: &AWindowHandler,
) -> Option<&Arc<AImageReaderApi>> {
    awh.get_aimage_reader_api()
}

pub fn a_window_handler_get_asurface_control_api(
    awh: &AWindowHandler,
) -> Option<&Arc<ASurfaceControlApi>> {
    awh.get_asurface_control_api()
}

pub fn a_window_handler_get_anative_window(
    awh: &AWindowHandler,
    id: AWindowId,
) -> Option<&ANativeWindowHandle> {
    awh.get_anative_window(id)
}

pub fn a_window_handler_release_anative_window(awh: &mut AWindowHandler, id: AWindowId) {
    awh.release_anative_window(id);
}

pub fn a_window_handler_get_capabilities(awh: &AWindowHandler) -> u32 {
    awh.get_capabilities()
}

pub fn a_window_handler_set_video_layout(
    awh: &mut AWindowHandler,
    i_display_width: i32,
    i_display_height: i32,
    place: &VoutDisplayPlace,
) -> VlcResult<()> {
    awh.set_video_layout(i_display_width, i_display_height, place)
}

/// Create a new `VlcASurfaceTexture` object from `AWindowHandler`.
///
/// Mirrors `vlc_asurfacetexture_New`.
pub fn vlc_asurfacetexture_new(
    awh: &mut AWindowHandler,
    single_buffer: bool,
) -> VlcResult<VlcASurfaceTexture> {
    if let Some(factory) = awh.surface_texture_factory.clone() {
        return factory(awh, single_buffer);
    }
    Ok(VlcASurfaceTexture::new(
        awh.get_anative_window(AWindowId::Video).cloned(),
        None,
        single_buffer,
        Arc::new(DefaultSurfaceTextureOps::default()),
    ))
}

/// Default deterministic pure-Rust `VlcASurfaceTextureOps` implementation.
#[derive(Debug, Default)]
pub struct DefaultSurfaceTextureOps {
    pub next_frame_seq: AtomicU64,
    pub destroyed_flag: AtomicBool,
}

impl VlcASurfaceTextureOps for DefaultSurfaceTextureOps {
    fn attach_to_gl_context(
        &self,
        surface: &mut VlcASurfaceTextureState,
        tex_name: u32,
    ) -> VlcResult<()> {
        if surface.destroyed {
            return Err(VlcError::InvalidArg("SurfaceTexture already destroyed".into()));
        }
        if tex_name == 0 {
            return Err(VlcError::InvalidArg("GL texture name must be non-zero".into()));
        }
        surface.attached_tex_name = Some(tex_name);
        Ok(())
    }

    fn detach_from_gl_context(&self, surface: &mut VlcASurfaceTextureState) {
        surface.attached_tex_name = None;
    }

    fn update_tex_image(&self, surface: &mut VlcASurfaceTextureState) -> VlcResult<[f32; 16]> {
        if surface.destroyed {
            return Err(VlcError::InvalidArg("SurfaceTexture already destroyed".into()));
        }
        if surface.attached_tex_name.is_none() {
            return Err(VlcError::Generic(
                "SurfaceTexture not attached to a GL context".into(),
            ));
        }
        self.next_frame_seq.fetch_add(1, Ordering::Relaxed);
        surface.has_image = true;
        Ok(surface.transform_mtx)
    }

    fn release_tex_image(&self, surface: &mut VlcASurfaceTextureState) {
        surface.has_image = false;
    }

    fn destroy(&self, surface: &mut VlcASurfaceTextureState) {
        surface.has_image = false;
        surface.attached_tex_name = None;
        surface.window = None;
        surface.jsurface = None;
        surface.destroyed = true;
        self.destroyed_flag.store(true, Ordering::Release);
    }
}

/// In-memory `SyncFenceVTable` managing virtual sync fence descriptors deterministically.
#[derive(Debug)]
pub struct MemorySyncFenceTable {
    next_fd: AtomicI32,
    fences: Mutex<HashMap<i32, String>>,
}

impl Default for MemorySyncFenceTable {
    fn default() -> Self {
        Self::new()
    }
}

impl MemorySyncFenceTable {
    pub fn new() -> Self {
        Self {
            next_fd: AtomicI32::new(100),
            fences: Mutex::new(HashMap::new()),
        }
    }

    pub fn insert_fence(&self, label: impl Into<String>) -> i32 {
        let fd = self.next_fd.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut map) = self.fences.lock() {
            map.insert(fd, label.into());
        }
        fd
    }

    pub fn is_open(&self, fd: i32) -> bool {
        self.fences
            .lock()
            .map(|map| map.contains_key(&fd))
            .unwrap_or(false)
    }

    pub fn fence_label(&self, fd: i32) -> Option<String> {
        self.fences
            .lock()
            .ok()
            .and_then(|map| map.get(&fd).cloned())
    }
}

impl SyncFenceVTable for MemorySyncFenceTable {
    fn sync_merge(&self, name: &str, fd1: i32, fd2: i32) -> VlcResult<i32> {
        if fd1 < 0 || fd2 < 0 {
            return Err(VlcError::InvalidArg("cannot merge negative fence fd".into()));
        }
        let merged_fd = self.next_fd.fetch_add(1, Ordering::Relaxed);
        let mut map = self
            .fences
            .lock()
            .map_err(|_| VlcError::Generic("fence table lock poisoned".into()))?;
        let l1 = map.get(&fd1).cloned().unwrap_or_else(|| format!("fd:{fd1}"));
        let l2 = map.get(&fd2).cloned().unwrap_or_else(|| format!("fd:{fd2}"));
        map.insert(merged_fd, format!("{name}({l1}+{l2})"));
        Ok(merged_fd)
    }

    fn dup_fd(&self, fd: i32) -> VlcResult<i32> {
        if fd < 0 {
            return Err(VlcError::InvalidArg("cannot dup negative fence fd".into()));
        }
        let duped = self.next_fd.fetch_add(1, Ordering::Relaxed);
        let mut map = self
            .fences
            .lock()
            .map_err(|_| VlcError::Generic("fence table lock poisoned".into()))?;
        let label = map
            .get(&fd)
            .cloned()
            .unwrap_or_else(|| format!("dup:{fd}"));
        map.insert(duped, label);
        Ok(duped)
    }

    fn close_fd(&self, fd: i32) {
        if fd >= 0 {
            if let Ok(mut map) = self.fences.lock() {
                map.remove(&fd);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyImageReader;
    impl AImageReaderVTable for DummyImageReader {
        fn new_with_usage(
            &self,
            _w: i32,
            _h: i32,
            _f: i32,
            _u: u64,
            _m: i32,
        ) -> VlcResult<AImageReaderHandle> {
            Ok(AImageReaderHandle { id: 1 })
        }
        fn delete(&self, _reader: &AImageReaderHandle) {}
        fn get_window(&self, _reader: &AImageReaderHandle) -> VlcResult<ANativeWindowHandle> {
            Ok(ANativeWindowHandle::new(1, 1920, 1080, 1))
        }
        fn acquire_next_image_async(
            &self,
            _reader: &AImageReaderHandle,
        ) -> VlcResult<(AImageHandle, i32)> {
            Ok((AImageHandle { id: 1 }, -1))
        }
        fn set_image_listener(
            &self,
            _reader: &AImageReaderHandle,
            _listener: Option<AImageReaderImageListener>,
        ) -> VlcResult<()> {
            Ok(())
        }
    }

    struct DummyImage;
    impl AImageVTable for DummyImage {
        fn delete_async(&self, _image: &AImageHandle, _release_fence_fd: i32) {}
        fn get_hardware_buffer(&self, _image: &AImageHandle) -> VlcResult<AHardwareBufferHandle> {
            Ok(AHardwareBufferHandle { id: 1 })
        }
        fn get_timestamp(&self, _image: &AImageHandle) -> VlcResult<i64> {
            Ok(0)
        }
        fn get_crop_rect(&self, _image: &AImageHandle) -> VlcResult<AImageCropRect> {
            Ok(ARect::default())
        }
        fn get_width(&self, _image: &AImageHandle) -> VlcResult<i32> {
            Ok(1920)
        }
        fn get_height(&self, _image: &AImageHandle) -> VlcResult<i32> {
            Ok(1080)
        }
    }

    struct DummyHardwareBuffer;
    impl AHardwareBufferVTable for DummyHardwareBuffer {
        fn get_id(&self, buffer: &AHardwareBufferHandle) -> VlcResult<u64> {
            Ok(buffer.id)
        }
        fn describe(&self, _buffer: &AHardwareBufferHandle) -> AHardwareBufferDesc {
            AHardwareBufferDesc::default()
        }
    }

    fn make_test_air_api(fences: Arc<MemorySyncFenceTable>) -> Arc<AImageReaderApi> {
        Arc::new(AImageReaderApi {
            image_reader: Arc::new(DummyImageReader),
            image: Arc::new(DummyImage),
            sync_fence: fences,
            hardware_buffer: Arc::new(DummyHardwareBuffer),
        })
    }

    #[test]
    fn awindow_handler_windows_and_layout_caps() {
        let video = ANativeWindowHandle::new(10, 1920, 1080, 1);
        let subs = ANativeWindowHandle::new(20, 1920, 1080, 1);
        let mut awh = a_window_handler_new_from_anws(Some(video.clone()), Some(subs.clone()));
        assert_eq!(a_window_handler_get_capabilities(&awh), 0);
        assert_eq!(
            a_window_handler_get_anative_window(&awh, AWindowId::Video),
            Some(&video)
        );
        assert_eq!(
            a_window_handler_get_anative_window(&awh, AWindowId::Subtitles),
            Some(&subs)
        );
        assert_eq!(
            a_window_handler_get_anative_window(&awh, AWindowId::Max),
            None
        );

        let place = VoutDisplayPlace {
            x: 0,
            y: 120,
            width: 1920,
            height: 840,
        };
        assert!(a_window_handler_set_video_layout(&mut awh, 1920, 1080, &place).is_err());

        let mut awh_caps = a_window_handler_new(
            Some(VlcWindowRef {
                id: 1,
                title: "main".into(),
            }),
            None,
            AWH_CAPS_SET_VIDEO_LAYOUT | AWH_CAPS_SURFACE_VIEW,
        );
        assert_eq!(
            a_window_handler_get_capabilities(&awh_caps),
            AWH_CAPS_SET_VIDEO_LAYOUT | AWH_CAPS_SURFACE_VIEW
        );
        a_window_handler_set_video_layout(&mut awh_caps, 1920, 1080, &place).unwrap();
        assert_eq!(awh_caps.current_video_layout(), Some((1920, 1080, place)));

        a_window_handler_release_anative_window(&mut awh, AWindowId::Video);
        assert_eq!(
            a_window_handler_get_anative_window(&awh, AWindowId::Video),
            None
        );
    }

    #[test]
    fn android_picture_ctx_fence_dup_and_merge() {
        let fences = Arc::new(MemorySyncFenceTable::new());
        let air_api = make_test_air_api(Arc::clone(&fences));
        let vctx = VlcVideoContext::new_awindow(AndroidVideoContext {
            air_api: Some(air_api),
            ..AndroidVideoContext::default()
        });

        let mut apctx = AndroidPictureCtx::new(Some(vctx));
        assert_eq!(android_picture_ctx_get_fence_fd(&apctx).unwrap(), -1);

        let out_fd = fences.insert_fence("acquire");
        apctx.fence_fd = out_fd;
        let duped = android_picture_ctx_get_fence_fd(&apctx).unwrap();
        assert_ne!(duped, out_fd);
        assert!(duped >= 0);
        assert!(fences.is_open(out_fd));
        assert!(fences.is_open(duped));

        let read_fd1 = fences.insert_fence("r1");
        let read_fd2 = fences.insert_fence("r2");
        android_picture_ctx_set_read_fence(&mut apctx, read_fd1).unwrap();
        assert_eq!(apctx.read_fence_fd, read_fd1);

        android_picture_ctx_set_read_fence(&mut apctx, read_fd2).unwrap();
        assert_ne!(apctx.read_fence_fd, read_fd1);
        assert_ne!(apctx.read_fence_fd, read_fd2);
        assert!(!fences.is_open(read_fd1));
        assert!(!fences.is_open(read_fd2));
        assert!(fences.is_open(apctx.read_fence_fd));
        assert_eq!(
            fences.fence_label(apctx.read_fence_fd).as_deref(),
            Some("vlc_read_fence(r1+r2)")
        );
    }

    #[test]
    fn surface_texture_lifecycle_and_events() {
        let resize_log = Arc::new(Mutex::new(Vec::<(u32, u32)>::new()));
        let mouse_log = Arc::new(Mutex::new(Vec::<AwhMouseCoords>::new()));
        let resize_cb_log = Arc::clone(&resize_log);
        let mouse_cb_log = Arc::clone(&mouse_log);

        let events = AwhEvents {
            on_new_window_size: Some(Arc::new(move |_wnd, w, h| {
                resize_cb_log.lock().unwrap().push((w, h));
            })),
            on_new_mouse_coords: Some(Arc::new(move |_wnd, coords| {
                mouse_cb_log.lock().unwrap().push(*coords);
            })),
        };

        let mut awh = a_window_handler_new(
            Some(VlcWindowRef {
                id: 7,
                title: "video".into(),
            }),
            Some(events),
            AWH_CAPS_SET_VIDEO_LAYOUT,
        );
        awh.notify_window_size(1280, 720);
        let coords = AwhMouseCoords {
            i_action: 1,
            i_button: 0,
            i_x: 320,
            i_y: 240,
        };
        awh.notify_mouse_coords(&coords);
        assert_eq!(*resize_log.lock().unwrap(), vec![(1280, 720)]);
        assert_eq!(*mouse_log.lock().unwrap(), vec![coords]);

        let mut st = vlc_asurfacetexture_new(&mut awh, false).unwrap();
        assert!(surface_texture_update_tex_image(&mut st).is_err());
        surface_texture_attach_to_gl_context(&mut st, 42).unwrap();
        let mtx = surface_texture_update_tex_image(&mut st).unwrap();
        assert_eq!(mtx[0], 1.0);
        assert!(st.state.has_image);
        surface_texture_release_tex_image(&mut st);
        assert!(!st.state.has_image);
        surface_texture_detach_from_gl_context(&mut st);
        assert_eq!(st.state.attached_tex_name, None);
        vlc_asurfacetexture_delete(st);
    }
}
