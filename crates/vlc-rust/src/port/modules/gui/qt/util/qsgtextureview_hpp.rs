//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/qsgtextureview.hpp`.
//!
//! Upstream provenance:
//! - Path: `modules/gui/qt/util/qsgtextureview.hpp` (paired with `qsgtextureview.cpp`)
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with upstream LGPL-2.1-or-later / GPL-2.0-or-later codebase)
//!
//! Provides [`QsgTextureView`], a dynamic scene-graph texture wrapper that
//! exposes a sub-rectangle view (`rect` / `normalized_texture_sub_rect`) over a
//! target [`QsgTexture`], synchronizes sampler state via [`QsgTextureView::reset_state`],
//! compresses cross-thread rectangle change notifications, and supports deferred
//! atlas detachment on [`QsgTextureView::commit_texture_operations`].

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::ThreadId;

use crate::prelude::*;

/// Integer 2D size mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    /// Creates a new integer size.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Returns `true` if both dimensions are zero.
    pub const fn is_null(self) -> bool {
        self.width == 0 && self.height == 0
    }

    /// Returns `true` if either dimension is zero or negative.
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Returns `true` if both dimensions are non-negative (`QSize::isValid`).
    pub const fn is_valid(self) -> bool {
        self.width >= 0 && self.height >= 0
    }

    /// Converts to a floating-point [`SizeF`].
    pub const fn to_size_f(self) -> SizeF {
        SizeF {
            width: self.width as f64,
            height: self.height as f64,
        }
    }
}

/// Floating-point 2D size mirroring `QSizeF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SizeF {
    pub width: f64,
    pub height: f64,
}

impl SizeF {
    /// Creates a new floating-point size.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns `true` if both dimensions are non-negative and finite.
    pub fn is_valid(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }

    /// Returns `true` if both dimensions are strictly positive and finite.
    pub fn is_positive(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }
}

/// Integer 2D rectangle mirroring `QRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    /// Creates a new integer rectangle.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if width and height are both zero (`QRect::isNull`).
    pub const fn is_null(self) -> bool {
        self.width == 0 && self.height == 0
    }

    /// Returns `true` if width and height are strictly positive (`QRect::isValid`).
    pub const fn is_valid(self) -> bool {
        self.width > 0 && self.height > 0
    }

    /// Returns the rectangle's [`Size`].
    pub const fn size(self) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }
}

/// Floating-point 2D rectangle mirroring `QRectF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct RectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectF {
    /// Creates a new floating-point rectangle.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Full normalized unit texture sub-rectangle `(0, 0, 1, 1)`.
    pub const fn unit() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        }
    }

    /// Returns `true` if width and height are zero.
    pub fn is_null(self) -> bool {
        self.width == 0.0 && self.height == 0.0
    }

    /// Returns `true` if width and height are strictly positive and finite.
    pub fn is_valid(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.x.is_finite()
            && self.y.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }
}

/// Texture filtering mode mirroring `QSGTexture::Filtering`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Filtering {
    #[default]
    None,
    Nearest,
    Linear,
}

/// Texture wrap mode mirroring `QSGTexture::WrapMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WrapMode {
    Repeat,
    #[default]
    ClampToEdge,
    MirroredRepeat,
}

/// Texture anisotropy level mirroring `QSGTexture::AnisotropyLevel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AnisotropyLevel {
    #[default]
    None,
    X2,
    X4,
    X8,
    X16,
}

/// Sampler state inherited from `QSGTexture`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct TextureState {
    pub filtering: Filtering,
    pub mipmap_filtering: Filtering,
    pub anisotropy_level: AnisotropyLevel,
    pub horizontal_wrap_mode: WrapMode,
    pub vertical_wrap_mode: WrapMode,
}

/// Opaque handle mirroring `QRhiTexture*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct RhiTextureHandle {
    pub id: u64,
}

/// Opaque RHI context mirroring `QRhi*`.
#[derive(Debug, Clone, Default)]
pub struct RhiContext {
    pub id: u64,
    pub frame_index: u64,
}

/// Recorded operation inside a [`RhiResourceUpdateBatch`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RhiOperation {
    DetachFromAtlas { source_key: i64 },
    CommitTexture { comparison_key: i64 },
}

/// Resource update batch mirroring `QRhiResourceUpdateBatch`.
#[derive(Debug, Clone, Default)]
pub struct RhiResourceUpdateBatch {
    pub operations: Vec<RhiOperation>,
}

impl RhiResourceUpdateBatch {
    /// Creates an empty update batch.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends an operation to the batch.
    pub fn push(&mut self, op: RhiOperation) {
        self.operations.push(op);
    }
}

/// Listener callback type for `updateRequested()` signal notifications.
pub type UpdateRequestedCallback = Box<dyn FnMut() + Send>;

/// Scene-graph texture interface mirroring `QSGTexture` and `QSGDynamicTexture`.
pub trait QsgTexture: Send + Sync {
    /// Returns a key suitable for sorting/batching materials using this texture.
    fn comparison_key(&self) -> i64;

    /// Returns the underlying RHI texture handle, if any.
    fn rhi_texture(&self) -> Option<RhiTextureHandle>;

    /// Returns the texture dimensions in pixels.
    fn texture_size(&self) -> Size;

    /// Returns `true` if the texture contains an alpha channel.
    fn has_alpha_channel(&self) -> bool;

    /// Returns `true` if the texture has mipmap levels.
    fn has_mipmaps(&self) -> bool;

    /// Returns the normalized `[0, 1]` sub-rectangle within the underlying texture/atlas.
    fn normalized_texture_sub_rect(&self) -> RectF;

    /// Returns `true` if this texture resides inside a texture atlas.
    fn is_atlas_texture(&self) -> bool;

    /// Returns a standalone copy removed from any atlas, if applicable.
    fn removed_from_atlas(
        &self,
        resource_updates: Option<&mut RhiResourceUpdateBatch>,
    ) -> Option<Arc<dyn QsgTexture>>;

    /// Commits pending GPU upload/update operations for this texture.
    fn commit_texture_operations(
        &self,
        rhi: &mut RhiContext,
        resource_updates: &mut RhiResourceUpdateBatch,
    );

    /// Updates a dynamic texture; returns `true` if texture contents changed.
    fn update_texture(&self) -> bool {
        false
    }

    /// Returns `true` if this texture behaves as a `QSGDynamicTexture`.
    fn is_dynamic(&self) -> bool {
        false
    }

    /// Returns `true` if this texture is a `QSGTextureView` or `QSGLayer` whose
    /// `updateRequested()` signal should propagate to a wrapping view.
    fn propagates_update_requested(&self) -> bool {
        false
    }

    /// Returns current texture filtering mode.
    fn filtering(&self) -> Filtering {
        Filtering::None
    }

    /// Returns current mipmap filtering mode.
    fn mipmap_filtering(&self) -> Filtering {
        Filtering::None
    }

    /// Returns current anisotropy level.
    fn anisotropy_level(&self) -> AnisotropyLevel {
        AnisotropyLevel::None
    }

    /// Returns horizontal wrap mode.
    fn horizontal_wrap_mode(&self) -> WrapMode {
        WrapMode::ClampToEdge
    }

    /// Returns vertical wrap mode.
    fn vertical_wrap_mode(&self) -> WrapMode {
        WrapMode::ClampToEdge
    }
}

/// Thread-safe sub-rectangle state protected by `m_rectMutex`.
#[derive(Debug, Clone, Default)]
struct RectState {
    rect: Rect,
    pending_update_request_rect_change: bool,
    normal_rect: Option<RectF>,
    normal_rect_changed: bool,
}

/// Target texture and inherited sampler state.
#[derive(Default)]
struct ViewInner {
    texture: Option<Arc<dyn QsgTexture>>,
    state: TextureState,
}

/// Pure-Rust port of `QSGTextureView` (`modules/gui/qt/util/qsgtextureview.hpp`).
///
/// Wraps an optional target [`QsgTexture`] and presents a cropped sub-rectangle
/// (`rect`) while preserving atlas compatibility, sampler state synchronization,
/// and thread-safe rectangle updates.
pub struct QsgTextureView {
    inner: RwLock<ViewInner>,
    rect_state: Mutex<RectState>,
    detach_from_atlas_pending: AtomicBool,
    owner_thread: ThreadId,
    update_requested_count: AtomicUsize,
    update_listeners: Mutex<Vec<UpdateRequestedCallback>>,
}

impl Default for QsgTextureView {
    fn default() -> Self {
        Self::new()
    }
}

impl QsgTextureView {
    /// Creates an empty `QsgTextureView` bound to the current thread as owner.
    pub fn new() -> Self {
        Self {
            inner: RwLock::new(ViewInner::default()),
            rect_state: Mutex::new(RectState::default()),
            detach_from_atlas_pending: AtomicBool::new(false),
            owner_thread: std::thread::current().id(),
            update_requested_count: AtomicUsize::new(0),
            update_listeners: Mutex::new(Vec::new()),
        }
    }

    /// Creates a `QsgTextureView` initialized with `texture` (`explicit QSGTextureView(QSGTexture*)`).
    pub fn with_texture(texture: Option<Arc<dyn QsgTexture>>) -> Self {
        let view = Self::new();
        view.set_texture(texture);
        view
    }

    /// Returns a cloned handle to the current target texture, if set.
    pub fn texture(&self) -> Option<Arc<dyn QsgTexture>> {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .texture
            .clone()
    }

    /// Sets or clears the target texture (`setTexture`).
    ///
    /// Resets sampler state via [`Self::reset_state`], recomputes the normalized
    /// sub-rectangle when a texture is present, and emits `updateRequested`.
    pub fn set_texture(&self, texture: Option<Arc<dyn QsgTexture>>) {
        let same_target = {
            let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
            match (&guard.texture, &texture) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
        };

        if same_target {
            if texture.is_some() && self.reset_state() {
                self.emit_update_requested();
            }
            return;
        }

        {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            guard.texture = texture.clone();
        }

        if let Some(ref tex) = texture {
            self.reset_state();
            self.adjust_normal_rect_with(tex.as_ref());
        } else {
            let mut rect_guard = self.rect_state.lock().unwrap_or_else(|e| e.into_inner());
            rect_guard.normal_rect = None;
        }

        self.emit_update_requested();
    }

    /// Synchronizes sampler state from the target texture (`resetState`).
    ///
    /// Returns `true` if any state changed, `false` otherwise. Does not emit
    /// `updateRequested` itself. Preserves VLC's workaround disabling mipmap
    /// filtering when `!target.has_mipmaps()`.
    pub fn reset_state(&self) -> bool {
        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        let Some(tex) = guard.texture.as_ref().map(Arc::clone) else {
            return false;
        };

        let mut change_made = false;

        let new_filtering = tex.filtering();
        if guard.state.filtering != new_filtering {
            guard.state.filtering = new_filtering;
            change_made = true;
        }

        // Work around Qt/OpenGL behavior where enabling mipmap filtering on a
        // texture without mipmaps prevents rendering.
        if tex.has_mipmaps() {
            let new_mipmap = tex.mipmap_filtering();
            if guard.state.mipmap_filtering != new_mipmap {
                guard.state.mipmap_filtering = new_mipmap;
                change_made = true;
            }
        } else if guard.state.mipmap_filtering != Filtering::None {
            guard.state.mipmap_filtering = Filtering::None;
            change_made = true;
        }

        let new_aniso = tex.anisotropy_level();
        if guard.state.anisotropy_level != new_aniso {
            guard.state.anisotropy_level = new_aniso;
            change_made = true;
        }

        let new_h_wrap = tex.horizontal_wrap_mode();
        if guard.state.horizontal_wrap_mode != new_h_wrap {
            guard.state.horizontal_wrap_mode = new_h_wrap;
            change_made = true;
        }

        let new_v_wrap = tex.vertical_wrap_mode();
        if guard.state.vertical_wrap_mode != new_v_wrap {
            guard.state.vertical_wrap_mode = new_v_wrap;
            change_made = true;
        }

        change_made
    }

    /// Returns a snapshot of the view's synchronized sampler state.
    pub fn sampler_state(&self) -> TextureState {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .state
    }

    /// Recomputes `normal_rect` under `rect_state` lock (`adjustNormalRect`).
    pub fn adjust_normal_rect(&self) -> bool {
        let Some(tex) = self.texture() else {
            return false;
        };
        self.adjust_normal_rect_with(tex.as_ref())
    }

    fn adjust_normal_rect_with(&self, tex: &dyn QsgTexture) -> bool {
        let mut guard = self.rect_state.lock().unwrap_or_else(|e| e.into_inner());
        Self::adjust_normal_rect_without_locking(&mut guard, tex)
    }

    fn adjust_normal_rect_without_locking(guard: &mut RectState, tex: &dyn QsgTexture) -> bool {
        if !guard.rect.is_valid() {
            return false;
        }

        let size = tex.texture_size().to_size_f();
        if size.is_positive() {
            guard.normal_rect = Some(RectF::new(
                guard.rect.x as f64 / size.width,
                guard.rect.y as f64 / size.height,
                guard.rect.width as f64 / size.width,
                guard.rect.height as f64 / size.height,
            ));
            guard.normal_rect_changed = true;
            return true;
        }

        false
    }

    /// Returns the sub-texture pixel rectangle (thread-safe).
    pub fn rect(&self) -> Rect {
        self.rect_state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .rect
    }

    /// Sets the sub-texture pixel rectangle (thread-safe).
    ///
    /// On the owner thread with an active texture, updates `normal_rect`
    /// immediately and emits `updateRequested` after unlocking. Off-thread
    /// calls invalidate `normal_rect` and mark a compressed pending update
    /// request to be flushed on [`Self::flush_pending_rect_update`] or
    /// [`Self::update_texture`].
    pub fn set_rect(&self, rect: Rect) {
        let tex = self.texture();
        let thread_is_owner = std::thread::current().id() == self.owner_thread;

        let mut emit_now = false;
        {
            let mut guard = self.rect_state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.rect == rect {
                return;
            }

            guard.rect = rect;

            if thread_is_owner {
                if let Some(ref t) = tex {
                    if guard.rect.is_valid() {
                        Self::adjust_normal_rect_without_locking(&mut guard, t.as_ref());
                    } else {
                        guard.normal_rect = None;
                    }
                    emit_now = true;
                } else {
                    guard.normal_rect = None;
                }
            } else {
                guard.normal_rect = None;
                if !guard.pending_update_request_rect_change {
                    guard.pending_update_request_rect_change = true;
                }
            }
        }

        if emit_now {
            self.emit_update_requested();
        }
    }

    /// Flushes a queued cross-thread rectangle update notification if a target
    /// texture is attached (modeling the queued `QMetaObject::invokeMethod` slot).
    /// Returns `true` if `updateRequested` was emitted.
    pub fn flush_pending_rect_update(&self) -> bool {
        if self.texture().is_none() {
            return false;
        }
        let should_emit = {
            let mut guard = self.rect_state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.pending_update_request_rect_change {
                guard.pending_update_request_rect_change = false;
                true
            } else {
                false
            }
        };
        if should_emit {
            self.emit_update_requested();
        }
        should_emit
    }

    /// Requests detachment from a texture atlas upon the next
    /// [`Self::commit_texture_operations`] call (`requestDetachFromAtlas`).
    pub fn request_detach_from_atlas(&self) {
        self.detach_from_atlas_pending.store(true, Ordering::Release);
    }

    /// Returns whether an atlas detachment is currently pending.
    pub fn is_detach_from_atlas_pending(&self) -> bool {
        self.detach_from_atlas_pending.load(Ordering::Acquire)
    }

    /// Registers a listener callback invoked whenever `updateRequested` is emitted.
    pub fn on_update_requested(&self, cb: UpdateRequestedCallback) {
        self.update_listeners
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(cb);
    }

    /// Returns how many times `updateRequested` has been emitted on this view.
    pub fn update_requested_count(&self) -> usize {
        self.update_requested_count.load(Ordering::Acquire)
    }

    /// Emits `updateRequested` to registered listeners. Must not be called while
    /// holding `rect_state` or `inner` locks.
    pub fn emit_update_requested(&self) {
        self.update_requested_count.fetch_add(1, Ordering::AcqRel);
        let mut listeners = self
            .update_listeners
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        for cb in listeners.iter_mut() {
            cb();
        }
    }

    /// Checked variant of [`QsgTexture::comparison_key`] returning [`VlcError::NoObj`]
    /// when no target texture is attached.
    pub fn checked_comparison_key(&self) -> VlcResult<i64> {
        self.texture()
            .map(|t| t.comparison_key())
            .ok_or(VlcError::NoObj)
    }

    /// Checked variant of [`QsgTexture::rhi_texture`] returning [`VlcError::NoObj`]
    /// when no target texture is attached.
    pub fn checked_rhi_texture(&self) -> VlcResult<Option<RhiTextureHandle>> {
        self.texture()
            .map(|t| t.rhi_texture())
            .ok_or(VlcError::NoObj)
    }

    /// Checked variant of [`QsgTexture::texture_size`] returning [`VlcError::NoObj`]
    /// when no target texture is attached.
    pub fn checked_texture_size(&self) -> VlcResult<Size> {
        let tex = self.texture().ok_or(VlcError::NoObj)?;
        let rect = self.rect();
        if rect.is_null() {
            Ok(tex.texture_size())
        } else {
            Ok(rect.size())
        }
    }
}

impl QsgTexture for QsgTextureView {
    fn comparison_key(&self) -> i64 {
        self.texture().map(|t| t.comparison_key()).unwrap_or(0)
    }

    fn rhi_texture(&self) -> Option<RhiTextureHandle> {
        self.texture().and_then(|t| t.rhi_texture())
    }

    fn texture_size(&self) -> Size {
        let Some(tex) = self.texture() else {
            return Size::default();
        };
        let guard = self.rect_state.lock().unwrap_or_else(|e| e.into_inner());
        if guard.rect.is_null() {
            tex.texture_size()
        } else {
            guard.rect.size()
        }
    }

    fn has_alpha_channel(&self) -> bool {
        self.texture()
            .map(|t| t.has_alpha_channel())
            .unwrap_or(false)
    }

    fn has_mipmaps(&self) -> bool {
        self.texture().map(|t| t.has_mipmaps()).unwrap_or(false)
    }

    fn normalized_texture_sub_rect(&self) -> RectF {
        let Some(tex) = self.texture() else {
            return RectF::default();
        };

        let mut guard = self.rect_state.lock().unwrap_or_else(|e| e.into_inner());
        if guard.normal_rect.is_none() {
            Self::adjust_normal_rect_without_locking(&mut guard, tex.as_ref());
        }

        let mut sub_rect = tex.normalized_texture_sub_rect();
        if let Some(nr) = guard.normal_rect {
            if nr.is_valid() {
                sub_rect = RectF::new(
                    sub_rect.x + nr.x * sub_rect.width,
                    sub_rect.y + nr.y * sub_rect.height,
                    nr.width * sub_rect.width,
                    nr.height * sub_rect.height,
                );
            }
        }
        sub_rect
    }

    fn is_atlas_texture(&self) -> bool {
        self.texture().map(|t| t.is_atlas_texture()).unwrap_or(false)
    }

    fn removed_from_atlas(
        &self,
        resource_updates: Option<&mut RhiResourceUpdateBatch>,
    ) -> Option<Arc<dyn QsgTexture>> {
        let tex = self.texture()?;
        let detached = tex.removed_from_atlas(resource_updates)?;
        self.set_texture(Some(Arc::clone(&detached)));
        Some(detached)
    }

    fn commit_texture_operations(
        &self,
        rhi: &mut RhiContext,
        resource_updates: &mut RhiResourceUpdateBatch,
    ) {
        if self.texture().is_none() {
            return;
        }

        if self.detach_from_atlas_pending.swap(false, Ordering::AcqRel) && self.is_atlas_texture()
        {
            let _ = self.removed_from_atlas(Some(resource_updates));
        }

        if let Some(tex) = self.texture() {
            tex.commit_texture_operations(rhi, resource_updates);
        }
    }

    fn update_texture(&self) -> bool {
        let Some(tex) = self.texture() else {
            return false;
        };

        let mut ret = false;
        if tex.is_dynamic() && tex.update_texture() {
            ret = true;
        }

        let mut request_update = false;
        {
            let mut guard = self.rect_state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.pending_update_request_rect_change {
                request_update = true;
                guard.pending_update_request_rect_change = false;
            }
            if guard.normal_rect_changed {
                ret = true;
                guard.normal_rect_changed = false;
            }
        }

        if request_update {
            self.emit_update_requested();
        }

        ret
    }

    fn is_dynamic(&self) -> bool {
        true
    }

    fn propagates_update_requested(&self) -> bool {
        true
    }

    fn filtering(&self) -> Filtering {
        self.sampler_state().filtering
    }

    fn mipmap_filtering(&self) -> Filtering {
        self.sampler_state().mipmap_filtering
    }

    fn anisotropy_level(&self) -> AnisotropyLevel {
        self.sampler_state().anisotropy_level
    }

    fn horizontal_wrap_mode(&self) -> WrapMode {
        self.sampler_state().horizontal_wrap_mode
    }

    fn vertical_wrap_mode(&self) -> WrapMode {
        self.sampler_state().vertical_wrap_mode
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    struct MockTexture {
        key: i64,
        size: Size,
        alpha: bool,
        mipmaps: AtomicBool,
        atlas: bool,
        sub_rect: RectF,
        filtering: Filtering,
        mipmap_filtering: Filtering,
        anisotropy: AnisotropyLevel,
        h_wrap: WrapMode,
        v_wrap: WrapMode,
        dynamic: bool,
        dynamic_dirty: AtomicBool,
        commits: AtomicU32,
        detached: Mutex<Option<Arc<dyn QsgTexture>>>,
    }

    impl MockTexture {
        fn new(key: i64, width: i32, height: i32) -> Self {
            Self {
                key,
                size: Size::new(width, height),
                alpha: true,
                mipmaps: AtomicBool::new(false),
                atlas: false,
                sub_rect: RectF::unit(),
                filtering: Filtering::Linear,
                mipmap_filtering: Filtering::None,
                anisotropy: AnisotropyLevel::None,
                h_wrap: WrapMode::ClampToEdge,
                v_wrap: WrapMode::ClampToEdge,
                dynamic: false,
                dynamic_dirty: AtomicBool::new(false),
                commits: AtomicU32::new(0),
                detached: Mutex::new(None),
            }
        }
    }

    impl QsgTexture for MockTexture {
        fn comparison_key(&self) -> i64 {
            self.key
        }

        fn rhi_texture(&self) -> Option<RhiTextureHandle> {
            Some(RhiTextureHandle { id: self.key as u64 })
        }

        fn texture_size(&self) -> Size {
            self.size
        }

        fn has_alpha_channel(&self) -> bool {
            self.alpha
        }

        fn has_mipmaps(&self) -> bool {
            self.mipmaps.load(Ordering::Acquire)
        }

        fn normalized_texture_sub_rect(&self) -> RectF {
            self.sub_rect
        }

        fn is_atlas_texture(&self) -> bool {
            self.atlas
        }

        fn removed_from_atlas(
            &self,
            resource_updates: Option<&mut RhiResourceUpdateBatch>,
        ) -> Option<Arc<dyn QsgTexture>> {
            let detached = self.detached.lock().unwrap().clone()?;
            if let Some(batch) = resource_updates {
                batch.push(RhiOperation::DetachFromAtlas {
                    source_key: self.key,
                });
            }
            Some(detached)
        }

        fn commit_texture_operations(
            &self,
            _rhi: &mut RhiContext,
            resource_updates: &mut RhiResourceUpdateBatch,
        ) {
            self.commits.fetch_add(1, Ordering::AcqRel);
            resource_updates.push(RhiOperation::CommitTexture {
                comparison_key: self.key,
            });
        }

        fn update_texture(&self) -> bool {
            self.dynamic_dirty.swap(false, Ordering::AcqRel)
        }

        fn is_dynamic(&self) -> bool {
            self.dynamic
        }

        fn filtering(&self) -> Filtering {
            self.filtering
        }

        fn mipmap_filtering(&self) -> Filtering {
            self.mipmap_filtering
        }

        fn anisotropy_level(&self) -> AnisotropyLevel {
            self.anisotropy
        }

        fn horizontal_wrap_mode(&self) -> WrapMode {
            self.h_wrap
        }

        fn vertical_wrap_mode(&self) -> WrapMode {
            self.v_wrap
        }
    }

    #[test]
    fn test_subrect_normalization_and_atlas_composition() {
        let mut atlas_tex = MockTexture::new(10, 200, 100);
        atlas_tex.atlas = true;
        atlas_tex.sub_rect = RectF::new(0.5, 0.25, 0.5, 0.5);
        let tex = Arc::new(atlas_tex);

        let view = QsgTextureView::with_texture(Some(tex));
        assert_eq!(view.texture_size(), Size::new(200, 100));
        assert_eq!(view.update_requested_count(), 1);

        view.set_rect(Rect::new(50, 25, 100, 50));
        assert_eq!(view.texture_size(), Size::new(100, 50));
        assert_eq!(view.update_requested_count(), 2);

        let sub = view.normalized_texture_sub_rect();
        assert!((sub.x - 0.625).abs() < 1e-9);
        assert!((sub.y - 0.375).abs() < 1e-9);
        assert!((sub.width - 0.25).abs() < 1e-9);
        assert!((sub.height - 0.25).abs() < 1e-9);

        assert!(view.update_texture());
        assert!(!view.update_texture());
    }

    #[test]
    fn test_reset_state_disables_mipmap_filtering_without_mipmaps() {
        let mut mock = MockTexture::new(1, 64, 64);
        mock.mipmap_filtering = Filtering::Linear;
        mock.anisotropy = AnisotropyLevel::X4;
        mock.h_wrap = WrapMode::Repeat;
        mock.v_wrap = WrapMode::MirroredRepeat;
        let tex = Arc::new(mock);

        let view = QsgTextureView::with_texture(Some(Arc::clone(&tex) as Arc<dyn QsgTexture>));
        assert_eq!(view.filtering(), Filtering::Linear);
        assert_eq!(view.mipmap_filtering(), Filtering::None);
        assert_eq!(view.anisotropy_level(), AnisotropyLevel::X4);
        assert_eq!(view.horizontal_wrap_mode(), WrapMode::Repeat);
        assert_eq!(view.vertical_wrap_mode(), WrapMode::MirroredRepeat);
        assert!(!view.reset_state());

        tex.mipmaps.store(true, Ordering::Release);
        view.set_texture(Some(tex));
        assert_eq!(view.mipmap_filtering(), Filtering::Linear);
        assert_eq!(view.update_requested_count(), 2);
    }

    #[test]
    fn test_detach_from_atlas_on_commit() {
        let detached = Arc::new(MockTexture::new(99, 128, 128));
        let mut atlas_tex = MockTexture::new(11, 128, 128);
        atlas_tex.atlas = true;
        *atlas_tex.detached.lock().unwrap() = Some(Arc::clone(&detached) as Arc<dyn QsgTexture>);
        let tex = Arc::new(atlas_tex);

        let view = QsgTextureView::with_texture(Some(tex));
        assert!(view.is_atlas_texture());

        view.request_detach_from_atlas();
        assert!(view.is_detach_from_atlas_pending());

        let mut rhi = RhiContext::default();
        let mut batch = RhiResourceUpdateBatch::new();
        view.commit_texture_operations(&mut rhi, &mut batch);

        assert!(!view.is_detach_from_atlas_pending());
        assert!(!view.is_atlas_texture());
        assert_eq!(view.comparison_key(), 99);
        assert_eq!(detached.commits.load(Ordering::Acquire), 1);
        assert_eq!(
            batch.operations,
            vec![
                RhiOperation::DetachFromAtlas { source_key: 11 },
                RhiOperation::CommitTexture { comparison_key: 99 },
            ]
        );
    }

    #[test]
    fn test_cross_thread_set_rect_compression_and_fast_track() {
        let tex = Arc::new(MockTexture::new(5, 100, 100));
        let view = Arc::new(QsgTextureView::with_texture(Some(tex)));
        let initial_signals = view.update_requested_count();

        let view_bg = Arc::clone(&view);
        std::thread::spawn(move || {
            view_bg.set_rect(Rect::new(10, 10, 20, 20));
            view_bg.set_rect(Rect::new(20, 20, 40, 40));
        })
        .join()
        .expect("worker thread panicked");

        assert_eq!(view.rect(), Rect::new(20, 20, 40, 40));
        // Off-thread set_rect compresses pending updateRequested until update_texture().
        assert_eq!(view.update_requested_count(), initial_signals);

        let _ = view.update_texture();
        assert_eq!(view.update_requested_count(), initial_signals + 1);

        let sub = view.normalized_texture_sub_rect();
        assert!((sub.x - 0.2).abs() < 1e-9);
        assert!((sub.y - 0.2).abs() < 1e-9);
        assert!((sub.width - 0.4).abs() < 1e-9);
        assert!((sub.height - 0.4).abs() < 1e-9);
    }

    #[test]
    fn test_empty_view_checked_errors() {
        let view = QsgTextureView::new();
        assert_eq!(view.checked_comparison_key(), Err(VlcError::NoObj));
        assert_eq!(view.checked_rhi_texture(), Err(VlcError::NoObj));
        assert_eq!(view.checked_texture_size(), Err(VlcError::NoObj));

        view.set_rect(Rect::new(0, 0, 16, 16));
        assert_eq!(view.update_requested_count(), 0);
        assert!(!view.flush_pending_rect_update());
        assert!(!view.update_texture());
    }
}
