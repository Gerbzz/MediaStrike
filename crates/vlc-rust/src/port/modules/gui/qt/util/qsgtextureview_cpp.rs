//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/qsgtextureview.cpp`
//! (and its paired header `modules/gui/qt/util/qsgtextureview.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2024 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::thread::{self, ThreadId};

/// Integer 2D size mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Default for Size {
    fn default() -> Self {
        Self {
            width: -1,
            height: -1,
        }
    }
}

impl Size {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    pub const fn is_null(self) -> bool {
        self.width == 0 && self.height == 0
    }

    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    pub const fn is_valid(self) -> bool {
        self.width >= 0 && self.height >= 0
    }
}

/// Floating-point 2D size mirroring `QSizeF`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct SizeF {
    pub width: f64,
    pub height: f64,
}

impl Default for SizeF {
    fn default() -> Self {
        Self {
            width: -1.0,
            height: -1.0,
        }
    }
}

impl SizeF {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub const fn is_null(self) -> bool {
        self.width == 0.0 && self.height == 0.0
    }

    pub const fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    pub fn is_valid(self) -> bool {
        self.width >= 0.0 && self.height >= 0.0 && !self.width.is_nan() && !self.height.is_nan()
    }
}

impl From<Size> for SizeF {
    fn from(s: Size) -> Self {
        Self {
            width: s.width as f64,
            height: s.height as f64,
        }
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
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn is_null(self) -> bool {
        self.width == 0 && self.height == 0
    }

    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    pub const fn is_valid(self) -> bool {
        self.width > 0 && self.height > 0
    }

    pub const fn size(self) -> Size {
        Size::new(self.width, self.height)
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
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn is_null(self) -> bool {
        self.width == 0.0 && self.height == 0.0
    }

    pub const fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    pub fn is_valid(self) -> bool {
        self.width > 0.0 && self.height > 0.0 && !self.width.is_nan() && !self.height.is_nan()
    }
}

impl From<Rect> for RectF {
    fn from(r: Rect) -> Self {
        Self {
            x: r.x as f64,
            y: r.y as f64,
            width: r.width as f64,
            height: r.height as f64,
        }
    }
}

/// Mirrors `QSGTexture::Filtering`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TextureFiltering {
    #[default]
    None,
    Nearest,
    Linear,
}

/// Mirrors `QSGTexture::AnisotropyLevel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TextureAnisotropyLevel {
    #[default]
    None,
    X2,
    X4,
    X8,
    X16,
}

/// Mirrors `QSGTexture::WrapMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TextureWrapMode {
    Repeat,
    #[default]
    ClampToEdge,
    MirroredRepeat,
}

/// Opaque handle mirroring `QRhiTexture *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct RhiTextureHandle {
    pub id: u64,
    pub size: Size,
    pub has_mipmaps: bool,
}

/// Mirrors `QRhi *` context passed during texture operation commits.
#[derive(Debug, Clone, Default)]
pub struct RhiContext {
    pub backend_name: String,
    pub committed_batches: u64,
}

/// Mirrors `QRhiResourceUpdateBatch *` passed to `removedFromAtlas` and `commitTextureOperations`.
#[derive(Debug, Clone, Default)]
pub struct RhiResourceUpdateBatch {
    pub detached_count: u64,
    pub operations_committed: u64,
}

/// Opaque signal connection identifier returned when connecting to `updateRequested`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ConnectionId(pub u64);

/// Callback type for `updateRequested()` signals.
pub type SignalSlot = Arc<dyn Fn() + Send + Sync>;

/// Callback type for dispatching queued cross-thread invocations (mirroring `Qt::QueuedConnection`).
pub type QueuedDispatcher = Arc<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>;

/// Thread-safe ordered signal hub mimicking Qt5+ deterministic signal-to-slot ordering.
#[derive(Default)]
pub struct SignalHub {
    next_id: AtomicU64,
    slots: Mutex<Vec<(ConnectionId, SignalSlot)>>,
}

impl SignalHub {
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            slots: Mutex::new(Vec::new()),
        }
    }

    pub fn connect(&self, slot: SignalSlot) -> ConnectionId {
        let id = ConnectionId(self.next_id.fetch_add(1, Ordering::Relaxed));
        let mut guard = self.slots.lock().expect("signal hub mutex poisoned");
        guard.push((id, slot));
        id
    }

    pub fn disconnect(&self, id: ConnectionId) {
        let mut guard = self.slots.lock().expect("signal hub mutex poisoned");
        guard.retain(|(existing_id, _)| *existing_id != id);
    }

    /// Emits the signal outside the internal mutex lock in FIFO connection order.
    pub fn emit(&self) {
        let snapshot: Vec<SignalSlot> = {
            let guard = self.slots.lock().expect("signal hub mutex poisoned");
            guard.iter().map(|(_, cb)| Arc::clone(cb)).collect()
        };
        for cb in snapshot {
            cb();
        }
    }
}

/// Trait mirroring `QSGTexture` / `QSGDynamicTexture` for pure-Rust scene-graph views.
pub trait QsgTexture: Send + Sync {
    fn thread_id(&self) -> ThreadId;
    fn filtering(&self) -> TextureFiltering;
    fn mipmap_filtering(&self) -> TextureFiltering;
    fn anisotropy_level(&self) -> TextureAnisotropyLevel;
    fn horizontal_wrap_mode(&self) -> TextureWrapMode;
    fn vertical_wrap_mode(&self) -> TextureWrapMode;

    fn comparison_key(&self) -> i64;
    fn rhi_texture(&self) -> Option<RhiTextureHandle>;
    fn texture_size(&self) -> Size;
    fn has_alpha_channel(&self) -> bool;
    fn has_mipmaps(&self) -> bool;

    fn normalized_texture_sub_rect(&self) -> RectF;
    fn is_atlas_texture(&self) -> bool;

    fn removed_from_atlas(
        &self,
        batch: Option<&mut RhiResourceUpdateBatch>,
    ) -> Option<Arc<dyn QsgTexture>>;

    fn commit_texture_operations(
        &self,
        rhi: &mut RhiContext,
        resource_updates: &mut RhiResourceUpdateBatch,
    );

    /// Equivalent to `qobject_cast<QSGDynamicTexture*>(texture) != nullptr`.
    fn is_dynamic_texture(&self) -> bool {
        false
    }

    /// Mirrors `QSGDynamicTexture::updateTexture()`.
    fn update_texture(&self) -> bool {
        false
    }

    /// Equivalent to `qobject_cast<QSGTextureView*>(texture) || texture->inherits("QSGLayer")`.
    fn emits_update_requested(&self) -> bool {
        false
    }

    fn connect_update_requested(&self, _slot: SignalSlot) -> Option<ConnectionId> {
        None
    }

    fn disconnect_update_requested(&self, _id: ConnectionId) {}
}

#[derive(Debug, Default)]
struct TextureSamplerState {
    filtering: TextureFiltering,
    mipmap_filtering: TextureFiltering,
    anisotropy_level: TextureAnisotropyLevel,
    horizontal_wrap_mode: TextureWrapMode,
    vertical_wrap_mode: TextureWrapMode,
}

#[derive(Debug, Default)]
struct RectState {
    rect: Rect,
    pending_update_request_rect_change: bool,
    normal_rect: Option<RectF>,
    normal_rect_changed: bool,
}

type QueuedTask = Box<dyn FnOnce() + Send>;

struct QsgTextureViewInner {
    object_thread: Mutex<ThreadId>,
    texture: Mutex<Option<Arc<dyn QsgTexture>>>,
    texture_connections: Mutex<Vec<ConnectionId>>,
    sampler_state: Mutex<TextureSamplerState>,
    rect_state: Mutex<RectState>,
    detach_from_atlas_pending: AtomicBool,
    update_requested_hub: SignalHub,
    queued_tasks: Mutex<VecDeque<QueuedTask>>,
    queued_dispatcher: Mutex<Option<QueuedDispatcher>>,
}

impl Drop for QsgTextureViewInner {
    fn drop(&mut self) {
        let tex = self.texture.lock().ok().and_then(|mut g| g.take());
        if let Some(tex) = tex {
            if let Ok(mut conns) = self.texture_connections.lock() {
                for id in conns.drain(..) {
                    tex.disconnect_update_requested(id);
                }
            }
        }
    }
}

/// Pure-Rust port of `QSGTextureView` (`QSGDynamicTexture` subclass).
///
/// Wraps a source `QsgTexture` to expose a sub-rectangle (`rect`) and synchronized
/// sampler/atlas state, compressing cross-thread `set_rect` update requests and
/// forwarding `updateRequested` signals from dynamic layers or nested views.
#[derive(Clone)]
pub struct QsgTextureView {
    inner: Arc<QsgTextureViewInner>,
}

impl Default for QsgTextureView {
    fn default() -> Self {
        Self::new(None)
    }
}

impl QsgTextureView {
    /// Constructs a `QSGTextureView` and binds `texture` if provided.
    pub fn new(texture: Option<Arc<dyn QsgTexture>>) -> Self {
        let view = Self {
            inner: Arc::new(QsgTextureViewInner {
                object_thread: Mutex::new(thread::current().id()),
                texture: Mutex::new(None),
                texture_connections: Mutex::new(Vec::new()),
                sampler_state: Mutex::new(TextureSamplerState::default()),
                rect_state: Mutex::new(RectState::default()),
                detach_from_atlas_pending: AtomicBool::new(false),
                update_requested_hub: SignalHub::new(),
                queued_tasks: Mutex::new(VecDeque::new()),
                queued_dispatcher: Mutex::new(None),
            }),
        };
        if texture.is_some() {
            view.set_texture(texture);
        }
        view
    }

    /// Returns the `ThreadId` that owns this view object (mirroring `QObject::thread()`).
    pub fn object_thread(&self) -> ThreadId {
        *self
            .inner
            .object_thread
            .lock()
            .expect("object_thread mutex poisoned")
    }

    /// Moves logical thread affinity of this view (mirroring `QObject::moveToThread()`).
    pub fn set_object_thread(&self, thread_id: ThreadId) {
        *self
            .inner
            .object_thread
            .lock()
            .expect("object_thread mutex poisoned") = thread_id;
    }

    /// Installs an optional custom dispatcher for queued cross-thread invocations.
    pub fn set_queued_dispatcher(&self, dispatcher: Option<QueuedDispatcher>) {
        *self
            .inner
            .queued_dispatcher
            .lock()
            .expect("queued_dispatcher mutex poisoned") = dispatcher;
    }

    /// Executes any queued cross-thread tasks stored on this view.
    pub fn process_queued_events(&self) -> usize {
        let tasks: Vec<QueuedTask> = {
            let mut guard = self
                .inner
                .queued_tasks
                .lock()
                .expect("queued_tasks mutex poisoned");
            guard.drain(..).collect()
        };
        let count = tasks.len();
        for task in tasks {
            task();
        }
        count
    }

    /// Returns the current target texture.
    pub fn texture(&self) -> Option<Arc<dyn QsgTexture>> {
        self.inner
            .texture
            .lock()
            .expect("texture mutex poisoned")
            .clone()
    }

    /// Sets or replaces the target texture, re-synchronizing sampler state and signal wiring.
    pub fn set_texture(&self, texture: Option<Arc<dyn QsgTexture>>) {
        let current = self.texture();
        let same_texture = match (&current, &texture) {
            (Some(a), Some(b)) => std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b)),
            (None, None) => true,
            _ => false,
        };

        if same_texture {
            if current.is_some() && self.reset_state() {
                self.emit_update_requested();
            }
            return;
        }

        if let Some(old_tex) = current {
            let old_conns: Vec<ConnectionId> = {
                let mut guard = self
                    .inner
                    .texture_connections
                    .lock()
                    .expect("texture_connections mutex poisoned");
                guard.drain(..).collect()
            };
            for id in old_conns {
                old_tex.disconnect_update_requested(id);
            }
        }

        {
            let mut guard = self.inner.texture.lock().expect("texture mutex poisoned");
            *guard = texture.clone();
        }

        if let Some(new_tex) = texture {
            self.reset_state();

            if new_tex.emits_update_requested() {
                // Connect in strict deterministic order: reset_state -> adjust_normal_rect -> emit update_requested.
                let mut conns = Vec::with_capacity(3);

                let weak1 = Arc::downgrade(&self.inner);
                if let Some(id) = new_tex.connect_update_requested(Arc::new(move || {
                    if let Some(inner) = weak1.upgrade() {
                        let view = QsgTextureView { inner };
                        view.reset_state();
                    }
                })) {
                    conns.push(id);
                }

                let weak2 = Arc::downgrade(&self.inner);
                if let Some(id) = new_tex.connect_update_requested(Arc::new(move || {
                    if let Some(inner) = weak2.upgrade() {
                        let view = QsgTextureView { inner };
                        view.adjust_normal_rect();
                    }
                })) {
                    conns.push(id);
                }

                let weak3 = Arc::downgrade(&self.inner);
                if let Some(id) = new_tex.connect_update_requested(Arc::new(move || {
                    if let Some(inner) = weak3.upgrade() {
                        let view = QsgTextureView { inner };
                        view.emit_update_requested();
                    }
                })) {
                    conns.push(id);
                }

                let mut guard = self
                    .inner
                    .texture_connections
                    .lock()
                    .expect("texture_connections mutex poisoned");
                *guard = conns;
            }

            self.adjust_normal_rect();
        } else {
            let mut rect_guard = self
                .inner
                .rect_state
                .lock()
                .expect("rect_state mutex poisoned");
            rect_guard.normal_rect = None;
        }

        self.emit_update_requested();
    }

    /// Recomputes normalized sub-rectangle under `rect_state` lock.
    pub fn adjust_normal_rect(&self) -> bool {
        let Some(tex) = self.texture() else {
            return false;
        };
        let mut rect_guard = self
            .inner
            .rect_state
            .lock()
            .expect("rect_state mutex poisoned");
        Self::adjust_normal_rect_without_locking(&mut rect_guard, tex.as_ref())
    }

    fn adjust_normal_rect_without_locking(rect_state: &mut RectState, tex: &dyn QsgTexture) -> bool {
        debug_assert_eq!(
            thread::current().id(),
            tex.thread_id(),
            "adjust_normal_rect_without_locking must run on the texture's owning thread"
        );

        if !rect_state.rect.is_valid() {
            return false;
        }

        let size = SizeF::from(tex.texture_size());
        if size.is_valid() && size.width > 0.0 && size.height > 0.0 {
            rect_state.normal_rect = Some(RectF::new(
                rect_state.rect.x as f64 / size.width,
                rect_state.rect.y as f64 / size.height,
                rect_state.rect.width as f64 / size.width,
                rect_state.rect.height as f64 / size.height,
            ));
            rect_state.normal_rect_changed = true;
            return true;
        }

        false
    }

    /// Thread-safe getter for the configured sub-texture rectangle.
    pub fn rect(&self) -> Rect {
        self.inner
            .rect_state
            .lock()
            .expect("rect_state mutex poisoned")
            .rect
    }

    /// Thread-safe setter for the sub-texture rectangle with cross-thread update compression.
    pub fn set_rect(&self, rect: Rect) {
        let tex = self.texture();
        let mut rect_guard = self
            .inner
            .rect_state
            .lock()
            .expect("rect_state mutex poisoned");

        if rect_guard.rect == rect {
            return;
        }

        rect_guard.rect = rect;

        let thread_is_objects_thread = thread::current().id() == self.object_thread();

        if thread_is_objects_thread {
            if let Some(ref tex_ref) = tex {
                if rect_guard.rect.is_valid() {
                    Self::adjust_normal_rect_without_locking(&mut rect_guard, tex_ref.as_ref());
                } else {
                    rect_guard.normal_rect = None;
                }

                drop(rect_guard);
                self.emit_update_requested();
                return;
            }
        }
        {
            rect_guard.normal_rect = None;

            if !thread_is_objects_thread && !rect_guard.pending_update_request_rect_change {
                rect_guard.pending_update_request_rect_change = true;
                drop(rect_guard);

                let weak = Arc::downgrade(&self.inner);
                let task: QueuedTask = Box::new(move || {
                    let Some(inner) = weak.upgrade() else {
                        return;
                    };
                    let view = QsgTextureView { inner };
                    let mut request_update = false;
                    if view.texture().is_some() {
                        let mut guard = view
                            .inner
                            .rect_state
                            .lock()
                            .expect("rect_state mutex poisoned");
                        if guard.pending_update_request_rect_change {
                            request_update = true;
                            guard.pending_update_request_rect_change = false;
                        }
                    }
                    if request_update {
                        view.emit_update_requested();
                    }
                });

                let dispatcher = self
                    .inner
                    .queued_dispatcher
                    .lock()
                    .expect("queued_dispatcher mutex poisoned")
                    .clone();
                if let Some(dispatch) = dispatcher {
                    dispatch(task);
                } else {
                    self.inner
                        .queued_tasks
                        .lock()
                        .expect("queued_tasks mutex poisoned")
                        .push_back(task);
                }
            }
        }
    }

    /// Synchronizes sampler parameters from the target texture.
    ///
    /// Returns `true` if any state changed, and `false` otherwise.
    /// Does not emit `updateRequested()` itself.
    pub fn reset_state(&self) -> bool {
        let Some(tex) = self.texture() else {
            return false;
        };

        let mut sampler = self
            .inner
            .sampler_state
            .lock()
            .expect("sampler_state mutex poisoned");
        let mut change_made = false;

        let new_filtering = tex.filtering();
        if sampler.filtering != new_filtering {
            sampler.filtering = new_filtering;
            change_made = true;
        }

        // Workaround matching upstream: disable mipmap filtering if underlying texture has no mipmaps.
        if tex.has_mipmaps() {
            let new_mipmap_filtering = tex.mipmap_filtering();
            if sampler.mipmap_filtering != new_mipmap_filtering {
                sampler.mipmap_filtering = new_mipmap_filtering;
                change_made = true;
            }
        } else if sampler.mipmap_filtering != TextureFiltering::None {
            sampler.mipmap_filtering = TextureFiltering::None;
            change_made = true;
        }

        let new_anisotropy = tex.anisotropy_level();
        if sampler.anisotropy_level != new_anisotropy {
            sampler.anisotropy_level = new_anisotropy;
            change_made = true;
        }

        let new_h_wrap = tex.horizontal_wrap_mode();
        if sampler.horizontal_wrap_mode != new_h_wrap {
            sampler.horizontal_wrap_mode = new_h_wrap;
            change_made = true;
        }

        let new_v_wrap = tex.vertical_wrap_mode();
        if sampler.vertical_wrap_mode != new_v_wrap {
            // Note: upstream qsgtextureview.cpp line 271 mistakenly calls setHorizontalWrapMode(newVWrapMode).
            sampler.vertical_wrap_mode = new_v_wrap;
            change_made = true;
        }

        change_made
    }

    pub fn filtering(&self) -> TextureFiltering {
        self.inner
            .sampler_state
            .lock()
            .expect("sampler_state mutex poisoned")
            .filtering
    }

    pub fn set_filtering(&self, filtering: TextureFiltering) {
        self.inner
            .sampler_state
            .lock()
            .expect("sampler_state mutex poisoned")
            .filtering = filtering;
    }

    pub fn mipmap_filtering(&self) -> TextureFiltering {
        self.inner
            .sampler_state
            .lock()
            .expect("sampler_state mutex poisoned")
            .mipmap_filtering
    }

    pub fn set_mipmap_filtering(&self, mipmap_filtering: TextureFiltering) {
        self.inner
            .sampler_state
            .lock()
            .expect("sampler_state mutex poisoned")
            .mipmap_filtering = mipmap_filtering;
    }

    pub fn anisotropy_level(&self) -> TextureAnisotropyLevel {
        self.inner
            .sampler_state
            .lock()
            .expect("sampler_state mutex poisoned")
            .anisotropy_level
    }

    pub fn set_anisotropy_level(&self, anisotropy_level: TextureAnisotropyLevel) {
        self.inner
            .sampler_state
            .lock()
            .expect("sampler_state mutex poisoned")
            .anisotropy_level = anisotropy_level;
    }

    pub fn horizontal_wrap_mode(&self) -> TextureWrapMode {
        self.inner
            .sampler_state
            .lock()
            .expect("sampler_state mutex poisoned")
            .horizontal_wrap_mode
    }

    pub fn set_horizontal_wrap_mode(&self, wrap_mode: TextureWrapMode) {
        self.inner
            .sampler_state
            .lock()
            .expect("sampler_state mutex poisoned")
            .horizontal_wrap_mode = wrap_mode;
    }

    pub fn vertical_wrap_mode(&self) -> TextureWrapMode {
        self.inner
            .sampler_state
            .lock()
            .expect("sampler_state mutex poisoned")
            .vertical_wrap_mode
    }

    pub fn set_vertical_wrap_mode(&self, wrap_mode: TextureWrapMode) {
        self.inner
            .sampler_state
            .lock()
            .expect("sampler_state mutex poisoned")
            .vertical_wrap_mode = wrap_mode;
    }

    pub fn comparison_key(&self) -> i64 {
        self.texture().map_or(0, |tex| tex.comparison_key())
    }

    pub fn rhi_texture(&self) -> Option<RhiTextureHandle> {
        self.texture().and_then(|tex| tex.rhi_texture())
    }

    pub fn texture_size(&self) -> Size {
        let rect_guard = self
            .inner
            .rect_state
            .lock()
            .expect("rect_state mutex poisoned");
        if rect_guard.rect.is_null() {
            drop(rect_guard);
            self.texture()
                .map_or_else(Size::default, |tex| tex.texture_size())
        } else {
            rect_guard.rect.size()
        }
    }

    pub fn has_alpha_channel(&self) -> bool {
        self.texture().is_some_and(|tex| tex.has_alpha_channel())
    }

    pub fn has_mipmaps(&self) -> bool {
        self.texture().is_some_and(|tex| tex.has_mipmaps())
    }

    pub fn normalized_texture_sub_rect(&self) -> RectF {
        let Some(tex) = self.texture() else {
            return RectF::default();
        };

        let normal_rect = {
            let mut rect_guard = self
                .inner
                .rect_state
                .lock()
                .expect("rect_state mutex poisoned");
            if rect_guard.normal_rect.is_none() {
                Self::adjust_normal_rect_without_locking(&mut rect_guard, tex.as_ref());
            }
            rect_guard.normal_rect
        };

        let mut sub_rect = tex.normalized_texture_sub_rect();
        if let Some(nr) = normal_rect {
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

    pub fn is_atlas_texture(&self) -> bool {
        self.texture().is_some_and(|tex| tex.is_atlas_texture())
    }

    pub fn removed_from_atlas(
        &self,
        batch: Option<&mut RhiResourceUpdateBatch>,
    ) -> Option<Arc<dyn QsgTexture>> {
        let tex = self.texture()?;
        let detached = tex.removed_from_atlas(batch)?;
        self.set_texture(Some(detached));
        Some(Arc::new(self.clone()))
    }

    pub fn commit_texture_operations(
        &self,
        rhi: &mut RhiContext,
        resource_updates: &mut RhiResourceUpdateBatch,
    ) {
        if self.texture().is_some() {
            if self
                .inner
                .detach_from_atlas_pending
                .swap(false, Ordering::AcqRel)
                && self.is_atlas_texture()
            {
                let _ = self.removed_from_atlas(Some(resource_updates));
            }

            if let Some(current_tex) = self.texture() {
                current_tex.commit_texture_operations(rhi, resource_updates);
            }
        }
    }

    pub fn update_texture(&self) -> bool {
        let mut ret = false;

        if let Some(tex) = self.texture() {
            if tex.is_dynamic_texture() && tex.update_texture() {
                ret = true;
            }

            let request_update = {
                let mut rect_guard = self
                    .inner
                    .rect_state
                    .lock()
                    .expect("rect_state mutex poisoned");
                if rect_guard.pending_update_request_rect_change {
                    rect_guard.pending_update_request_rect_change = false;
                    true
                } else {
                    false
                }
            };
            if request_update {
                self.emit_update_requested();
            }

            let mut rect_guard = self
                .inner
                .rect_state
                .lock()
                .expect("rect_state mutex poisoned");
            if rect_guard.normal_rect_changed {
                ret = true;
                rect_guard.normal_rect_changed = false;
            }
        }

        ret
    }

    /// Schedules atlas detachment upon the next `commit_texture_operations()` call.
    pub fn request_detach_from_atlas(&self) {
        self.inner
            .detach_from_atlas_pending
            .store(true, Ordering::Release);
    }

    pub fn has_pending_rect_update_request(&self) -> bool {
        self.inner
            .rect_state
            .lock()
            .expect("rect_state mutex poisoned")
            .pending_update_request_rect_change
    }

    pub fn connect_update_requested(&self, slot: SignalSlot) -> ConnectionId {
        self.inner.update_requested_hub.connect(slot)
    }

    pub fn disconnect_update_requested(&self, id: ConnectionId) {
        self.inner.update_requested_hub.disconnect(id);
    }

    fn emit_update_requested(&self) {
        self.inner.update_requested_hub.emit();
    }
}

impl QsgTexture for QsgTextureView {
    fn thread_id(&self) -> ThreadId {
        self.object_thread()
    }

    fn filtering(&self) -> TextureFiltering {
        QsgTextureView::filtering(self)
    }

    fn mipmap_filtering(&self) -> TextureFiltering {
        QsgTextureView::mipmap_filtering(self)
    }

    fn anisotropy_level(&self) -> TextureAnisotropyLevel {
        QsgTextureView::anisotropy_level(self)
    }

    fn horizontal_wrap_mode(&self) -> TextureWrapMode {
        QsgTextureView::horizontal_wrap_mode(self)
    }

    fn vertical_wrap_mode(&self) -> TextureWrapMode {
        QsgTextureView::vertical_wrap_mode(self)
    }

    fn comparison_key(&self) -> i64 {
        QsgTextureView::comparison_key(self)
    }

    fn rhi_texture(&self) -> Option<RhiTextureHandle> {
        QsgTextureView::rhi_texture(self)
    }

    fn texture_size(&self) -> Size {
        QsgTextureView::texture_size(self)
    }

    fn has_alpha_channel(&self) -> bool {
        QsgTextureView::has_alpha_channel(self)
    }

    fn has_mipmaps(&self) -> bool {
        QsgTextureView::has_mipmaps(self)
    }

    fn normalized_texture_sub_rect(&self) -> RectF {
        QsgTextureView::normalized_texture_sub_rect(self)
    }

    fn is_atlas_texture(&self) -> bool {
        QsgTextureView::is_atlas_texture(self)
    }

    fn removed_from_atlas(
        &self,
        batch: Option<&mut RhiResourceUpdateBatch>,
    ) -> Option<Arc<dyn QsgTexture>> {
        QsgTextureView::removed_from_atlas(self, batch)
    }

    fn commit_texture_operations(
        &self,
        rhi: &mut RhiContext,
        resource_updates: &mut RhiResourceUpdateBatch,
    ) {
        QsgTextureView::commit_texture_operations(self, rhi, resource_updates);
    }

    fn is_dynamic_texture(&self) -> bool {
        true
    }

    fn update_texture(&self) -> bool {
        QsgTextureView::update_texture(self)
    }

    fn emits_update_requested(&self) -> bool {
        true
    }

    fn connect_update_requested(&self, slot: SignalSlot) -> Option<ConnectionId> {
        Some(QsgTextureView::connect_update_requested(self, slot))
    }

    fn disconnect_update_requested(&self, id: ConnectionId) {
        QsgTextureView::disconnect_update_requested(self, id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct MockTexture {
        thread_id: ThreadId,
        key: i64,
        size: Size,
        filtering: Mutex<TextureFiltering>,
        mipmap_filtering: Mutex<TextureFiltering>,
        anisotropy: TextureAnisotropyLevel,
        h_wrap: TextureWrapMode,
        v_wrap: TextureWrapMode,
        has_alpha: bool,
        has_mipmaps: bool,
        sub_rect: RectF,
        is_atlas: bool,
        is_dynamic: bool,
        dynamic_dirty: AtomicBool,
        emits_updates: bool,
        hub: SignalHub,
        commits: AtomicUsize,
    }

    impl MockTexture {
        fn new(key: i64, size: Size) -> Self {
            Self {
                thread_id: thread::current().id(),
                key,
                size,
                filtering: Mutex::new(TextureFiltering::Linear),
                mipmap_filtering: Mutex::new(TextureFiltering::Linear),
                anisotropy: TextureAnisotropyLevel::X4,
                h_wrap: TextureWrapMode::Repeat,
                v_wrap: TextureWrapMode::MirroredRepeat,
                has_alpha: true,
                has_mipmaps: false,
                sub_rect: RectF::new(0.0, 0.0, 1.0, 1.0),
                is_atlas: false,
                is_dynamic: false,
                dynamic_dirty: AtomicBool::new(false),
                emits_updates: false,
                hub: SignalHub::new(),
                commits: AtomicUsize::new(0),
            }
        }
    }

    impl QsgTexture for MockTexture {
        fn thread_id(&self) -> ThreadId {
            self.thread_id
        }
        fn filtering(&self) -> TextureFiltering {
            *self.filtering.lock().unwrap()
        }
        fn mipmap_filtering(&self) -> TextureFiltering {
            *self.mipmap_filtering.lock().unwrap()
        }
        fn anisotropy_level(&self) -> TextureAnisotropyLevel {
            self.anisotropy
        }
        fn horizontal_wrap_mode(&self) -> TextureWrapMode {
            self.h_wrap
        }
        fn vertical_wrap_mode(&self) -> TextureWrapMode {
            self.v_wrap
        }
        fn comparison_key(&self) -> i64 {
            self.key
        }
        fn rhi_texture(&self) -> Option<RhiTextureHandle> {
            Some(RhiTextureHandle {
                id: self.key as u64,
                size: self.size,
                has_mipmaps: self.has_mipmaps,
            })
        }
        fn texture_size(&self) -> Size {
            self.size
        }
        fn has_alpha_channel(&self) -> bool {
            self.has_alpha
        }
        fn has_mipmaps(&self) -> bool {
            self.has_mipmaps
        }
        fn normalized_texture_sub_rect(&self) -> RectF {
            self.sub_rect
        }
        fn is_atlas_texture(&self) -> bool {
            self.is_atlas
        }
        fn removed_from_atlas(
            &self,
            batch: Option<&mut RhiResourceUpdateBatch>,
        ) -> Option<Arc<dyn QsgTexture>> {
            if !self.is_atlas {
                return None;
            }
            if let Some(b) = batch {
                b.detached_count += 1;
            }
            let mut detached = MockTexture::new(self.key + 1000, self.size);
            detached.is_atlas = false;
            detached.sub_rect = RectF::new(0.0, 0.0, 1.0, 1.0);
            Some(Arc::new(detached))
        }
        fn commit_texture_operations(
            &self,
            rhi: &mut RhiContext,
            resource_updates: &mut RhiResourceUpdateBatch,
        ) {
            self.commits.fetch_add(1, Ordering::Relaxed);
            rhi.committed_batches += 1;
            resource_updates.operations_committed += 1;
        }
        fn is_dynamic_texture(&self) -> bool {
            self.is_dynamic
        }
        fn update_texture(&self) -> bool {
            self.dynamic_dirty.swap(false, Ordering::AcqRel)
        }
        fn emits_update_requested(&self) -> bool {
            self.emits_updates
        }
        fn connect_update_requested(&self, slot: SignalSlot) -> Option<ConnectionId> {
            if self.emits_updates {
                Some(self.hub.connect(slot))
            } else {
                None
            }
        }
        fn disconnect_update_requested(&self, id: ConnectionId) {
            self.hub.disconnect(id);
        }
    }

    #[test]
    fn test_subrect_normalization_and_atlas_composition() {
        let mut atlas = MockTexture::new(1, Size::new(200, 100));
        atlas.is_atlas = true;
        atlas.sub_rect = RectF::new(0.5, 0.0, 0.5, 1.0);
        let tex = Arc::new(atlas);

        let view = QsgTextureView::new(Some(tex));
        assert_eq!(view.texture_size(), Size::new(200, 100));

        view.set_rect(Rect::new(50, 25, 100, 50));
        assert_eq!(view.texture_size(), Size::new(100, 50));

        let norm = view.normalized_texture_sub_rect();
        assert!((norm.x - 0.625).abs() < 1e-9);
        assert!((norm.y - 0.25).abs() < 1e-9);
        assert!((norm.width - 0.25).abs() < 1e-9);
        assert!((norm.height - 0.5).abs() < 1e-9);

        view.set_rect(Rect::new(0, 0, 0, 0));
        assert_eq!(view.texture_size(), Size::new(200, 100));
        assert_eq!(
            view.normalized_texture_sub_rect(),
            RectF::new(0.5, 0.0, 0.5, 1.0)
        );
    }

    #[test]
    fn test_reset_state_and_mipmap_workaround() {
        let mut mock = MockTexture::new(2, Size::new(64, 64));
        mock.has_mipmaps = false;
        *mock.mipmap_filtering.lock().unwrap() = TextureFiltering::Linear;
        let tex = Arc::new(mock);

        let view = QsgTextureView::new(Some(tex.clone()));
        assert_eq!(view.filtering(), TextureFiltering::Linear);
        // Must force mipmap_filtering to None when has_mipmaps() is false.
        assert_eq!(view.mipmap_filtering(), TextureFiltering::None);
        assert_eq!(view.anisotropy_level(), TextureAnisotropyLevel::X4);
        assert_eq!(view.horizontal_wrap_mode(), TextureWrapMode::Repeat);
        assert_eq!(view.vertical_wrap_mode(), TextureWrapMode::MirroredRepeat);

        // Second call with identical source state must report no changes.
        assert!(!view.reset_state());

        // Calling set_texture with the same texture refreshes changed state and emits updateRequested.
        let updates = Arc::new(AtomicUsize::new(0));
        let updates_clone = Arc::clone(&updates);
        view.connect_update_requested(Arc::new(move || {
            updates_clone.fetch_add(1, Ordering::Relaxed);
        }));
        *tex.filtering.lock().unwrap() = TextureFiltering::Nearest;
        view.set_texture(Some(tex));
        assert_eq!(view.filtering(), TextureFiltering::Nearest);
        assert_eq!(updates.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn test_cross_thread_set_rect_compression_and_update_texture() {
        let mut mock = MockTexture::new(3, Size::new(100, 100));
        mock.is_dynamic = true;
        mock.dynamic_dirty.store(true, Ordering::Release);
        let view = QsgTextureView::new(Some(Arc::new(mock)));

        let updates = Arc::new(AtomicUsize::new(0));
        let updates_clone = Arc::clone(&updates);
        view.connect_update_requested(Arc::new(move || {
            updates_clone.fetch_add(1, Ordering::Relaxed);
        }));

        let view_bg = view.clone();
        thread::spawn(move || {
            view_bg.set_rect(Rect::new(0, 0, 20, 20));
            view_bg.set_rect(Rect::new(10, 10, 40, 40));
        })
        .join()
        .unwrap();

        assert!(view.has_pending_rect_update_request());
        assert_eq!(updates.load(Ordering::Relaxed), 0);

        // update_texture() fast-tracks the compressed pending rect update request.
        assert!(view.update_texture());
        assert!(!view.has_pending_rect_update_request());
        assert_eq!(updates.load(Ordering::Relaxed), 1);

        // Draining the already-consumed queued task must not emit a duplicate signal.
        assert_eq!(view.process_queued_events(), 1);
        assert_eq!(updates.load(Ordering::Relaxed), 1);

        let sub = view.normalized_texture_sub_rect();
        assert!((sub.x - 0.1).abs() < 1e-9);
        assert!((sub.width - 0.4).abs() < 1e-9);
        // adjust_normal_rect_without_locking marked normal_rect_changed = true.
        assert!(view.update_texture());
        assert!(!view.update_texture());
    }

    #[test]
    fn test_nested_view_signal_chaining_and_disconnect() {
        let mut layer = MockTexture::new(4, Size::new(128, 128));
        layer.emits_updates = true;
        let layer = Arc::new(layer);

        let view = QsgTextureView::new(Some(layer.clone()));
        view.set_rect(Rect::new(0, 0, 64, 64));

        let updates = Arc::new(AtomicUsize::new(0));
        let updates_clone = Arc::clone(&updates);
        view.connect_update_requested(Arc::new(move || {
            updates_clone.fetch_add(1, Ordering::Relaxed);
        }));

        *layer.filtering.lock().unwrap() = TextureFiltering::Nearest;
        layer.hub.emit();
        assert_eq!(view.filtering(), TextureFiltering::Nearest);
        assert_eq!(updates.load(Ordering::Relaxed), 1);

        // Clearing texture must disconnect from the previous layer's signal hub.
        view.set_texture(None);
        assert_eq!(updates.load(Ordering::Relaxed), 2);
        layer.hub.emit();
        assert_eq!(updates.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn test_detach_from_atlas_on_commit() {
        let mut atlas = MockTexture::new(5, Size::new(256, 256));
        atlas.is_atlas = true;
        atlas.sub_rect = RectF::new(0.25, 0.25, 0.5, 0.5);
        let atlas = Arc::new(atlas);

        let view = QsgTextureView::new(Some(atlas.clone()));
        assert!(view.is_atlas_texture());

        view.request_detach_from_atlas();
        let mut rhi = RhiContext::default();
        let mut batch = RhiResourceUpdateBatch::default();
        view.commit_texture_operations(&mut rhi, &mut batch);

        assert!(!view.is_atlas_texture());
        assert_eq!(view.comparison_key(), 1005);
        assert_eq!(batch.detached_count, 1);
        assert_eq!(batch.operations_committed, 1);
        assert_eq!(rhi.committed_batches, 1);
        // Old atlas texture should not have received the post-detach commit.
        assert_eq!(atlas.commits.load(Ordering::Relaxed), 0);
    }
}
