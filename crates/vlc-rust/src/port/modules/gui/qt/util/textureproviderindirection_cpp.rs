//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/textureproviderindirection.cpp`
//! (and its companion declarations in `textureproviderindirection.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/util/textureproviderindirection.cpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Provides `QsgTextureViewProvider` (wrapping a `TextureViewState` over an upstream
//! `TextureProvider`) and `TextureProviderIndirection` (a scene-graph item proxy that
//! forwards texture sub-rectangles, filtering, mipmap filtering, anisotropy, wrap modes,
//! and atlas-detachment requests, plus deferred render-thread cleanup via
//! `TextureProviderCleaner`).

#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, Weak};

/// Texture wrap mode, synchronized with `QSGTexture::WrapMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum WrapMode {
    Repeat = 0,
    #[default]
    ClampToEdge = 1,
    MirroredRepeat = 2,
}

impl WrapMode {
    fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Repeat,
            2 => Self::MirroredRepeat,
            _ => Self::ClampToEdge,
        }
    }
}

/// Texture filtering mode, synchronized with `QSGTexture::Filtering`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum Filtering {
    #[default]
    None = 0,
    Nearest = 1,
    Linear = 2,
}

impl Filtering {
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Nearest,
            2 => Self::Linear,
            _ => Self::None,
        }
    }
}

/// Anisotropic filtering level, synchronized with `QSGTexture::AnisotropyLevel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum AnisotropyLevel {
    #[default]
    AnisotropyNone = 0,
    Anisotropy2x = 1,
    Anisotropy4x = 2,
    Anisotropy8x = 3,
    Anisotropy16x = 4,
}

impl AnisotropyLevel {
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Anisotropy2x,
            2 => Self::Anisotropy4x,
            3 => Self::Anisotropy8x,
            4 => Self::Anisotropy16x,
            _ => Self::AnisotropyNone,
        }
    }
}

/// Integer 2D rectangle matching `QRect` semantics (`is_valid()` iff `width > 0 && height > 0`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct TextureRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl TextureRect {
    /// Creates a new texture sub-rectangle.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Mirrors `QRect::isValid()`: returns `true` when both dimensions are strictly positive.
    pub const fn is_valid(self) -> bool {
        self.width > 0 && self.height > 0
    }
}

/// Render stage at which deferred cleanup jobs are scheduled, mirroring `QQuickWindow::RenderStage`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RenderStage {
    BeforeSynchronizingStage,
}

/// Descriptor for an underlying GPU/scene-graph texture (`QSGTexture`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextureHandle {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub has_alpha_channel: bool,
    pub has_mipmaps: bool,
    pub is_atlas_texture: bool,
}

impl TextureHandle {
    /// Creates a descriptor for a texture with the given ID and dimensions.
    pub const fn new(id: u64, width: u32, height: u32) -> Self {
        Self {
            id,
            width,
            height,
            has_alpha_channel: false,
            has_mipmaps: false,
            is_atlas_texture: false,
        }
    }

    /// Returns whether the texture provides mipmap levels.
    pub const fn has_mipmaps(&self) -> bool {
        self.has_mipmaps
    }
}

/// Subscription handle returned by signal connections; dropping does not auto-disconnect unless
/// explicitly removed via the provider's `disconnect_*` methods.
pub type ConnectionId = u64;

type Callback = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone)]
struct ListenerEntry {
    id: ConnectionId,
    cb: Callback,
}

/// Read/subscribe interface corresponding to `QSGTextureProvider`.
pub trait TextureProvider: Send + Sync {
    /// Stable provider identity used to detect no-op reassignments (`m_textureProvider == textureProvider`).
    fn provider_id(&self) -> u64;

    /// Returns the current texture provided by this source, if any.
    fn texture(&self) -> Option<TextureHandle>;

    /// Registers a callback invoked whenever `textureChanged()` is emitted.
    fn connect_texture_changed(&self, cb: Callback) -> ConnectionId;

    /// Unregisters a previously registered `textureChanged()` callback.
    fn disconnect_texture_changed(&self, id: ConnectionId);

    /// Registers a callback invoked when the provider is destroyed/torn down.
    fn connect_destroyed(&self, cb: Callback) -> ConnectionId;

    /// Unregisters a previously registered `destroyed()` callback.
    fn disconnect_destroyed(&self, id: ConnectionId);
}

/// Scene-graph item interface corresponding to the `QQuickItem` source contract used by
/// `TextureProviderIndirection`.
pub trait QuickItemSource: Send + Sync {
    /// Returns `true` if this item exposes a `TextureProvider`.
    fn is_texture_provider(&self) -> bool;

    /// Returns the item's `TextureProvider` when `is_texture_provider()` is `true`.
    fn texture_provider(&self) -> Option<Arc<dyn TextureProvider>>;
}

/// Runnable job interface corresponding to `QRunnable`.
pub trait RenderJob: Send + Sync {
    fn run(&self);
}

/// Window render-job scheduler interface mirroring `QQuickWindow::scheduleRenderJob`.
pub trait RenderWindow: Send + Sync {
    fn schedule_render_job(&self, job: Arc<dyn RenderJob>, stage: RenderStage);
}

/// Deferred cleanup job mirroring `TextureProviderCleaner` (`QRunnable`) in
/// `textureproviderindirection.cpp`.
pub struct TextureProviderCleaner {
    texture_provider: Mutex<Option<Arc<QsgTextureViewProvider>>>,
}

impl TextureProviderCleaner {
    /// Creates a cleaner taking ownership of the provider reference to dispose on the render thread.
    pub fn new(texture_provider: Arc<QsgTextureViewProvider>) -> Self {
        Self {
            texture_provider: Mutex::new(Some(texture_provider)),
        }
    }
}

impl RenderJob for TextureProviderCleaner {
    fn run(&self) {
        let provider = {
            let mut guard = self.texture_provider.lock().expect("cleaner mutex poisoned");
            guard.take()
        };
        if let Some(provider) = provider {
            provider.dispose();
        }
    }
}

/// Snapshot of the view state exposed by `QsgTextureViewProvider::texture()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextureViewSnapshot {
    pub target_texture: TextureHandle,
    pub rect: TextureRect,
    pub filtering: Filtering,
    pub mipmap_filtering: Filtering,
    pub anisotropy_level: AnisotropyLevel,
    pub horizontal_wrap_mode: WrapMode,
    pub vertical_wrap_mode: WrapMode,
    pub detach_from_atlas_pending: bool,
}

/// Internal state mirroring `QSGTextureView` fields driven by `QSGTextureViewProvider`.
#[derive(Debug, Clone, Default)]
struct TextureViewState {
    target_texture: Option<TextureHandle>,
    rect: TextureRect,
    filtering: Filtering,
    mipmap_filtering: Filtering,
    anisotropy_level: AnisotropyLevel,
    horizontal_wrap_mode: WrapMode,
    vertical_wrap_mode: WrapMode,
    detach_from_atlas_pending: bool,
}

impl TextureViewState {
    /// Mirrors `QSGTextureView::resetState()`: resets view filtering/wrap/anisotropy parameters
    /// when a target texture is assigned or updated.
    fn reset_state(&mut self) {
        self.filtering = Filtering::None;
        self.mipmap_filtering = Filtering::None;
        self.anisotropy_level = AnisotropyLevel::AnisotropyNone;
        self.horizontal_wrap_mode = WrapMode::ClampToEdge;
        self.vertical_wrap_mode = WrapMode::ClampToEdge;
        self.detach_from_atlas_pending = false;
    }

    /// Mirrors `QSGTextureView::setTexture()`: updates target texture and resets state.
    fn set_texture(&mut self, texture: Option<TextureHandle>) {
        self.target_texture = texture;
        self.reset_state();
    }
}

struct BoundProvider {
    provider: Arc<dyn TextureProvider>,
    texture_changed_conn: ConnectionId,
    destroyed_conn: ConnectionId,
}

/// Pure-Rust port of `QSGTextureViewProvider`.
///
/// Wraps a `TextureViewState` and forwards texture updates from a source `TextureProvider`,
/// enforcing the OpenGL-safe mipmap filtering guard and re-emitting `textureChanged` on state
/// changes.
pub struct QsgTextureViewProvider {
    id: u64,
    view: Mutex<TextureViewState>,
    source_provider: Mutex<Option<BoundProvider>>,
    texture_changed_listeners: Mutex<Vec<ListenerEntry>>,
    destroyed_listeners: Mutex<Vec<ListenerEntry>>,
    next_conn_id: AtomicU64,
    disposed: AtomicBool,
}

static NEXT_PROVIDER_ID: AtomicU64 = AtomicU64::new(1);

impl QsgTextureViewProvider {
    /// Creates a new `QsgTextureViewProvider` wrapped in `Arc` so signal subscriptions can hold
    /// weak self-references without cyclic leaks.
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            id: NEXT_PROVIDER_ID.fetch_add(1, Ordering::Relaxed),
            view: Mutex::new(TextureViewState::default()),
            source_provider: Mutex::new(None),
            texture_changed_listeners: Mutex::new(Vec::new()),
            destroyed_listeners: Mutex::new(Vec::new()),
            next_conn_id: AtomicU64::new(1),
            disposed: AtomicBool::new(false),
        })
    }

    /// Returns whether this provider has been disposed/cleaned up.
    pub fn is_disposed(&self) -> bool {
        self.disposed.load(Ordering::Acquire)
    }

    /// Disconnects upstream source subscriptions and emits `destroyed` listeners.
    pub fn dispose(&self) {
        if self.disposed.swap(true, Ordering::AcqRel) {
            return;
        }
        let prev = {
            let mut guard = self
                .source_provider
                .lock()
                .expect("source_provider mutex poisoned");
            guard.take()
        };
        if let Some(bound) = prev {
            bound
                .provider
                .disconnect_texture_changed(bound.texture_changed_conn);
            bound.provider.disconnect_destroyed(bound.destroyed_conn);
        }
        {
            let mut view = self.view.lock().expect("view mutex poisoned");
            view.set_texture(None);
        }
        let listeners = {
            let mut guard = self
                .destroyed_listeners
                .lock()
                .expect("destroyed_listeners mutex poisoned");
            std::mem::take(&mut *guard)
        };
        for entry in listeners {
            (entry.cb)();
        }
    }

    fn emit_texture_changed(&self) {
        let listeners = {
            let guard = self
                .texture_changed_listeners
                .lock()
                .expect("texture_changed_listeners mutex poisoned");
            guard.clone()
        };
        for entry in listeners {
            (entry.cb)();
        }
    }

    /// Mirrors `QSGTextureViewProvider::adjustTexture()`: syncs `m_textureView` with the current
    /// `m_textureProvider->texture()` (or `None`) and emits `textureChanged` implicitly.
    pub fn adjust_texture(&self) {
        let provider = {
            let guard = self
                .source_provider
                .lock()
                .expect("source_provider mutex poisoned");
            guard.as_ref().map(|b| Arc::clone(&b.provider))
        };
        let next_tex = provider.and_then(|p| p.texture());
        {
            let mut view = self.view.lock().expect("view mutex poisoned");
            view.set_texture(next_tex);
        }
        // In upstream Qt, `m_textureView.setTexture(...)` emits `updateRequested()`, which is
        // connected to `QSGTextureProvider::textureChanged`.
        self.emit_texture_changed();
    }

    /// Mirrors `QSGTextureViewProvider::texture()`: returns `Some` only when both
    /// `m_textureProvider` is set and `m_textureView.texture()` is non-null.
    pub fn texture(&self) -> Option<TextureViewSnapshot> {
        let has_provider = {
            let guard = self
                .source_provider
                .lock()
                .expect("source_provider mutex poisoned");
            guard.is_some()
        };
        if !has_provider {
            return None;
        }
        let view = self.view.lock().expect("view mutex poisoned");
        view.target_texture
            .as_ref()
            .map(|target| TextureViewSnapshot {
                target_texture: target.clone(),
                rect: view.rect,
                filtering: view.filtering,
                mipmap_filtering: view.mipmap_filtering,
                anisotropy_level: view.anisotropy_level,
                horizontal_wrap_mode: view.horizontal_wrap_mode,
                vertical_wrap_mode: view.vertical_wrap_mode,
                detach_from_atlas_pending: view.detach_from_atlas_pending,
            })
    }

    /// Mirrors `QSGTextureViewProvider::setTextureProvider(const QSGTextureProvider*)`.
    pub fn set_texture_provider(self: &Arc<Self>, texture_provider: Option<Arc<dyn TextureProvider>>) {
        let new_id = texture_provider.as_ref().map(|p| p.provider_id());
        let old_bound = {
            let mut guard = self
                .source_provider
                .lock()
                .expect("source_provider mutex poisoned");
            let current_id = guard.as_ref().map(|b| b.provider.provider_id());
            if current_id == new_id {
                return;
            }
            guard.take()
        };

        if let Some(old) = old_bound {
            old.provider
                .disconnect_texture_changed(old.texture_changed_conn);
            old.provider.disconnect_destroyed(old.destroyed_conn);
        }

        if let Some(provider) = texture_provider {
            let weak_self_changed = Arc::downgrade(self);
            let texture_changed_conn = provider.connect_texture_changed(Arc::new(move || {
                if let Some(this) = weak_self_changed.upgrade() {
                    this.adjust_texture();
                }
            }));

            let weak_self_destroyed = Arc::downgrade(self);
            let destroyed_conn = provider.connect_destroyed(Arc::new(move || {
                if let Some(this) = weak_self_destroyed.upgrade() {
                    this.set_texture_provider(None);
                }
            }));

            let mut guard = self
                .source_provider
                .lock()
                .expect("source_provider mutex poisoned");
            *guard = Some(BoundProvider {
                provider,
                texture_changed_conn,
                destroyed_conn,
            });
        }

        self.adjust_texture();
    }

    /// Mirrors `QSGTextureViewProvider::setRect(const QRect&)`.
    pub fn set_rect(&self, rect: TextureRect) {
        {
            let mut view = self.view.lock().expect("view mutex poisoned");
            view.rect = rect;
        }
        self.emit_texture_changed();
    }

    /// Mirrors `QSGTextureViewProvider::setMipmapFiltering(QSGTexture::Filtering)`.
    ///
    /// Preserves the upstream workaround: if `filter != Filtering::None` and a target texture is
    /// currently bound with `!target_texture.has_mipmaps()`, the change is ignored to avoid
    /// graphics backend issues (such as OpenGL). If no target texture is bound yet, the requested
    /// mipmap filtering is accepted.
    pub fn set_mipmap_filtering(&self, filter: Filtering) {
        {
            let mut view = self.view.lock().expect("view mutex poisoned");
            if view.mipmap_filtering == filter {
                return;
            }
            if filter != Filtering::None {
                if let Some(ref target_texture) = view.target_texture {
                    if !target_texture.has_mipmaps() {
                        return;
                    }
                }
            }
            view.mipmap_filtering = filter;
        }
        self.emit_texture_changed();
    }

    /// Mirrors `QSGTextureViewProvider::setFiltering(QSGTexture::Filtering)`.
    pub fn set_filtering(&self, filter: Filtering) {
        {
            let mut view = self.view.lock().expect("view mutex poisoned");
            if view.filtering == filter {
                return;
            }
            view.filtering = filter;
        }
        self.emit_texture_changed();
    }

    /// Mirrors `QSGTextureViewProvider::setAnisotropyLevel(QSGTexture::AnisotropyLevel)`.
    pub fn set_anisotropy_level(&self, level: AnisotropyLevel) {
        {
            let mut view = self.view.lock().expect("view mutex poisoned");
            if view.anisotropy_level == level {
                return;
            }
            view.anisotropy_level = level;
        }
        self.emit_texture_changed();
    }

    /// Mirrors `QSGTextureViewProvider::setHorizontalWrapMode(QSGTexture::WrapMode)`.
    pub fn set_horizontal_wrap_mode(&self, hwrap: WrapMode) {
        {
            let mut view = self.view.lock().expect("view mutex poisoned");
            if view.horizontal_wrap_mode == hwrap {
                return;
            }
            view.horizontal_wrap_mode = hwrap;
        }
        self.emit_texture_changed();
    }

    /// Mirrors `QSGTextureViewProvider::setVerticalWrapMode(QSGTexture::WrapMode)`.
    pub fn set_vertical_wrap_mode(&self, vwrap: WrapMode) {
        {
            let mut view = self.view.lock().expect("view mutex poisoned");
            if view.vertical_wrap_mode == vwrap {
                return;
            }
            view.vertical_wrap_mode = vwrap;
        }
        self.emit_texture_changed();
    }

    /// Mirrors `QSGTextureViewProvider::requestDetachFromAtlas()`.
    pub fn request_detach_from_atlas(&self) {
        let mut view = self.view.lock().expect("view mutex poisoned");
        view.detach_from_atlas_pending = true;
    }

    /// Returns the currently configured sub-rectangle of the view.
    pub fn rect(&self) -> TextureRect {
        self.view.lock().expect("view mutex poisoned").rect
    }

    /// Returns the currently configured filtering mode of the view.
    pub fn filtering(&self) -> Filtering {
        self.view.lock().expect("view mutex poisoned").filtering
    }

    /// Returns the currently configured mipmap filtering mode of the view.
    pub fn mipmap_filtering(&self) -> Filtering {
        self.view
            .lock()
            .expect("view mutex poisoned")
            .mipmap_filtering
    }

    /// Returns the currently configured anisotropy level of the view.
    pub fn anisotropy_level(&self) -> AnisotropyLevel {
        self.view
            .lock()
            .expect("view mutex poisoned")
            .anisotropy_level
    }

    /// Returns the currently configured horizontal wrap mode of the view.
    pub fn horizontal_wrap_mode(&self) -> WrapMode {
        self.view
            .lock()
            .expect("view mutex poisoned")
            .horizontal_wrap_mode
    }

    /// Returns the currently configured vertical wrap mode of the view.
    pub fn vertical_wrap_mode(&self) -> WrapMode {
        self.view
            .lock()
            .expect("view mutex poisoned")
            .vertical_wrap_mode
    }

    /// Returns whether atlas detachment has been requested on the view.
    pub fn is_detach_from_atlas_pending(&self) -> bool {
        self.view
            .lock()
            .expect("view mutex poisoned")
            .detach_from_atlas_pending
    }
}

impl TextureProvider for QsgTextureViewProvider {
    fn provider_id(&self) -> u64 {
        self.id
    }

    fn texture(&self) -> Option<TextureHandle> {
        self.texture().map(|snap| snap.target_texture)
    }

    fn connect_texture_changed(&self, cb: Callback) -> ConnectionId {
        let id = self.next_conn_id.fetch_add(1, Ordering::Relaxed);
        let mut guard = self
            .texture_changed_listeners
            .lock()
            .expect("texture_changed_listeners mutex poisoned");
        guard.push(ListenerEntry { id, cb });
        id
    }

    fn disconnect_texture_changed(&self, id: ConnectionId) {
        let mut guard = self
            .texture_changed_listeners
            .lock()
            .expect("texture_changed_listeners mutex poisoned");
        guard.retain(|entry| entry.id != id);
    }

    fn connect_destroyed(&self, cb: Callback) -> ConnectionId {
        let id = self.next_conn_id.fetch_add(1, Ordering::Relaxed);
        let mut guard = self
            .destroyed_listeners
            .lock()
            .expect("destroyed_listeners mutex poisoned");
        guard.push(ListenerEntry { id, cb });
        id
    }

    fn disconnect_destroyed(&self, id: ConnectionId) {
        let mut guard = self
            .destroyed_listeners
            .lock()
            .expect("destroyed_listeners mutex poisoned");
        guard.retain(|entry| entry.id != id);
    }
}

/// Pure-Rust port of `TextureProviderIndirection` (`QQuickItem` texture-provider proxy).
///
/// Always reports `is_texture_provider() == true`, lazily constructs a `QsgTextureViewProvider`,
/// propagates source/sub-rect/sampling/wrap/atlas-detach properties, re-synchronizes view state
/// whenever the underlying `textureChanged` fires, and coordinates render-thread cleanup via
/// `invalidate_scene_graph()` and `release_resources()`.
pub struct TextureProviderIndirection {
    window: Mutex<Option<Weak<dyn RenderWindow>>>,
    source: Mutex<Option<Arc<dyn QuickItemSource>>>,
    rect: Mutex<TextureRect>,
    texture_provider: Mutex<Option<Arc<QsgTextureViewProvider>>>,
    anisotropy_level: AtomicU8,
    filtering: AtomicU8,
    horizontal_wrap_mode: AtomicU8,
    vertical_wrap_mode: AtomicU8,
    mipmap_filtering: AtomicU8,
    detach_atlas_textures: AtomicBool,
}

impl TextureProviderIndirection {
    /// Creates a new `TextureProviderIndirection` wrapped in `Arc` (matching `QPointer(this)`
    /// weak-self semantics for signal lambdas).
    ///
    /// `smooth` mirrors `QQuickItem::smooth()` for the initial `m_filtering` default
    /// (`Linear` when `smooth` is `true`, `Nearest` otherwise).
    pub fn new(smooth: bool) -> Arc<Self> {
        let default_filtering = if smooth {
            Filtering::Linear
        } else {
            Filtering::Nearest
        };
        Arc::new(Self {
            window: Mutex::new(None),
            source: Mutex::new(None),
            rect: Mutex::new(TextureRect::default()),
            texture_provider: Mutex::new(None),
            anisotropy_level: AtomicU8::new(AnisotropyLevel::AnisotropyNone as u8),
            filtering: AtomicU8::new(default_filtering as u8),
            horizontal_wrap_mode: AtomicU8::new(WrapMode::ClampToEdge as u8),
            vertical_wrap_mode: AtomicU8::new(WrapMode::ClampToEdge as u8),
            mipmap_filtering: AtomicU8::new(Filtering::Linear as u8),
            detach_atlas_textures: AtomicBool::new(false),
        })
    }

    /// Associates a render window used for scheduling `TextureProviderCleaner` jobs on
    /// `release_resources()` and `Drop`.
    pub fn set_window(&self, window: Option<&Arc<dyn RenderWindow>>) {
        let mut guard = self.window.lock().expect("window mutex poisoned");
        *guard = window.map(Arc::downgrade);
    }

    /// Mirrors `TextureProviderIndirection::isTextureProvider()`: always returns `true`.
    pub const fn is_texture_provider(&self) -> bool {
        true
    }

    fn current_provider(&self) -> Option<Arc<QsgTextureViewProvider>> {
        self.texture_provider
            .lock()
            .expect("texture_provider mutex poisoned")
            .clone()
    }

    fn adjust_source(
        provider: &Arc<QsgTextureViewProvider>,
        source: Option<&Arc<dyn QuickItemSource>>,
    ) -> VlcResult<()> {
        if let Some(src) = source {
            if !src.is_texture_provider() {
                return Err(VlcError::InvalidArg(
                    "TextureProviderIndirection: source item is not a texture provider. \
                     Layering can be enabled for the source item in order to make it a texture provider."
                        .to_string(),
                ));
            }
            provider.set_texture_provider(src.texture_provider());
        } else {
            provider.set_texture_provider(None);
        }
        Ok(())
    }

    fn synchronize_state(&self, provider: &QsgTextureViewProvider) {
        provider.set_filtering(self.filtering());
        provider.set_mipmap_filtering(self.mipmap_filtering());
        provider.set_anisotropy_level(self.anisotropy_level());
        provider.set_horizontal_wrap_mode(self.horizontal_wrap_mode());
        provider.set_vertical_wrap_mode(self.vertical_wrap_mode());

        if self.detach_atlas_textures() {
            provider.request_detach_from_atlas();
        }
    }

    /// Mirrors `TextureProviderIndirection::textureProvider()`.
    ///
    /// Lazily constructs the `QsgTextureViewProvider`, connects `textureChanged` ->
    /// `synchronize_state`, applies the initial source, valid sub-rect, and synchronized state.
    /// Returns an error if a non-null `source` does not report `is_texture_provider() == true`.
    pub fn texture_provider(self: &Arc<Self>) -> VlcResult<Arc<QsgTextureViewProvider>> {
        if let Some(existing) = self.current_provider() {
            return Ok(existing);
        }

        let created = QsgTextureViewProvider::new();

        // When the target texture changes, the texture view may reset its state, so we need to
        // synchronize in that case.
        let weak_self = Arc::downgrade(self);
        let weak_provider = Arc::downgrade(&created);
        created.connect_texture_changed(Arc::new(move || {
            if let (Some(this), Some(provider)) = (weak_self.upgrade(), weak_provider.upgrade()) {
                this.synchronize_state(&provider);
            }
        }));

        let (provider, newly_installed) = {
            let mut guard = self
                .texture_provider
                .lock()
                .expect("texture_provider mutex poisoned");
            if let Some(ref existing) = *guard {
                (Arc::clone(existing), false)
            } else {
                *guard = Some(Arc::clone(&created));
                (created, true)
            }
        };

        if newly_installed {
            let src = self
                .source
                .lock()
                .expect("source mutex poisoned")
                .clone();
            if let Err(err) = Self::adjust_source(&provider, src.as_ref()) {
                // Roll back the failed initialization so callers do not cache a broken provider.
                let mut guard = self
                    .texture_provider
                    .lock()
                    .expect("texture_provider mutex poisoned");
                if guard
                    .as_ref()
                    .is_some_and(|p| Arc::ptr_eq(p, &provider))
                {
                    *guard = None;
                }
                return Err(err);
            }

            let rect = *self.rect.lock().expect("rect mutex poisoned");
            if rect.is_valid() {
                provider.set_rect(rect);
            }
            self.synchronize_state(&provider);
        }

        Ok(provider)
    }

    /// Sets the `source` item property (`Q_PROPERTY(const QQuickItem* source ...)`).
    pub fn set_source(&self, source: Option<Arc<dyn QuickItemSource>>) -> VlcResult<()> {
        if let Some(ref src) = source {
            if !src.is_texture_provider() {
                return Err(VlcError::InvalidArg(
                    "TextureProviderIndirection: source item is not a texture provider. \
                     Layering can be enabled for the source item in order to make it a texture provider."
                        .to_string(),
                ));
            }
        }
        {
            let mut guard = self.source.lock().expect("source mutex poisoned");
            *guard = source.clone();
        }
        if let Some(provider) = self.current_provider() {
            Self::adjust_source(&provider, source.as_ref())?;
        }
        Ok(())
    }

    /// Sets `textureSubRect` and propagates it to the active provider if initialized.
    pub fn set_texture_sub_rect(&self, rect: TextureRect) {
        {
            let mut guard = self.rect.lock().expect("rect mutex poisoned");
            *guard = rect;
        }
        if let Some(provider) = self.current_provider() {
            provider.set_rect(rect);
        }
    }

    /// Mirrors `TextureProviderIndirection::resetTextureSubRect()`.
    pub fn reset_texture_sub_rect(&self) {
        self.set_texture_sub_rect(TextureRect::default());
    }

    /// Returns the current `textureSubRect`.
    pub fn texture_sub_rect(&self) -> TextureRect {
        *self.rect.lock().expect("rect mutex poisoned")
    }

    /// Sets `filtering` and propagates it to the active provider if initialized.
    pub fn set_filtering(&self, filter: Filtering) {
        self.filtering.store(filter as u8, Ordering::Release);
        if let Some(provider) = self.current_provider() {
            provider.set_filtering(filter);
        }
    }

    /// Returns the configured `filtering`.
    pub fn filtering(&self) -> Filtering {
        Filtering::from_u8(self.filtering.load(Ordering::Acquire))
    }

    /// Sets `mipmapFiltering` and propagates it to the active provider if initialized.
    pub fn set_mipmap_filtering(&self, filter: Filtering) {
        self.mipmap_filtering.store(filter as u8, Ordering::Release);
        if let Some(provider) = self.current_provider() {
            provider.set_mipmap_filtering(filter);
        }
    }

    /// Returns the configured `mipmapFiltering`.
    pub fn mipmap_filtering(&self) -> Filtering {
        Filtering::from_u8(self.mipmap_filtering.load(Ordering::Acquire))
    }

    /// Sets `anisotropyLevel` and propagates it to the active provider if initialized.
    pub fn set_anisotropy_level(&self, level: AnisotropyLevel) {
        self.anisotropy_level.store(level as u8, Ordering::Release);
        if let Some(provider) = self.current_provider() {
            provider.set_anisotropy_level(level);
        }
    }

    /// Returns the configured `anisotropyLevel`.
    pub fn anisotropy_level(&self) -> AnisotropyLevel {
        AnisotropyLevel::from_u8(self.anisotropy_level.load(Ordering::Acquire))
    }

    /// Sets `horizontalWrapMode` and propagates it to the active provider if initialized.
    pub fn set_horizontal_wrap_mode(&self, hwrap: WrapMode) {
        self.horizontal_wrap_mode
            .store(hwrap as u8, Ordering::Release);
        if let Some(provider) = self.current_provider() {
            provider.set_horizontal_wrap_mode(hwrap);
        }
    }

    /// Returns the configured `horizontalWrapMode`.
    pub fn horizontal_wrap_mode(&self) -> WrapMode {
        WrapMode::from_u8(self.horizontal_wrap_mode.load(Ordering::Acquire))
    }

    /// Sets `verticalWrapMode` and propagates it to the active provider if initialized.
    pub fn set_vertical_wrap_mode(&self, vwrap: WrapMode) {
        self.vertical_wrap_mode
            .store(vwrap as u8, Ordering::Release);
        if let Some(provider) = self.current_provider() {
            provider.set_vertical_wrap_mode(vwrap);
        }
    }

    /// Returns the configured `verticalWrapMode`.
    pub fn vertical_wrap_mode(&self) -> WrapMode {
        WrapMode::from_u8(self.vertical_wrap_mode.load(Ordering::Acquire))
    }

    /// Sets `detachAtlasTextures` and triggers `requestDetachFromAtlas()` when `true`.
    pub fn set_detach_atlas_textures(&self, detach: bool) {
        self.detach_atlas_textures.store(detach, Ordering::Release);
        if detach {
            if let Some(provider) = self.current_provider() {
                provider.request_detach_from_atlas();
            }
        }
    }

    /// Returns the configured `detachAtlasTextures` flag.
    pub fn detach_atlas_textures(&self) -> bool {
        self.detach_atlas_textures.load(Ordering::Acquire)
    }

    /// Mirrors `TextureProviderIndirection::invalidateSceneGraph()` (called on the render thread):
    /// immediately tears down and drops the active `QsgTextureViewProvider`.
    pub fn invalidate_scene_graph(&self) {
        let provider = {
            let mut guard = self
                .texture_provider
                .lock()
                .expect("texture_provider mutex poisoned");
            guard.take()
        };
        if let Some(provider) = provider {
            provider.dispose();
        }
    }

    /// Mirrors `TextureProviderIndirection::releaseResources()` (called on the GUI thread):
    /// schedules `TextureProviderCleaner` on the associated window at `BeforeSynchronizingStage`.
    pub fn release_resources(&self) -> VlcResult<()> {
        let provider = {
            let mut guard = self
                .texture_provider
                .lock()
                .expect("texture_provider mutex poisoned");
            guard.take()
        };
        if let Some(provider) = provider {
            let window = self
                .window
                .lock()
                .expect("window mutex poisoned")
                .as_ref()
                .and_then(Weak::upgrade)
                .ok_or_else(|| {
                    VlcError::NoObj
                })?;
            window.schedule_render_job(
                Arc::new(TextureProviderCleaner::new(provider)),
                RenderStage::BeforeSynchronizingStage,
            );
        }
        Ok(())
    }
}

impl Drop for TextureProviderIndirection {
    fn drop(&mut self) {
        let provider = {
            let mut guard = self
                .texture_provider
                .lock()
                .expect("texture_provider mutex poisoned");
            guard.take()
        };
        if let Some(provider) = provider {
            let window = self
                .window
                .lock()
                .expect("window mutex poisoned")
                .as_ref()
                .and_then(Weak::upgrade);
            if let Some(window) = window {
                window.schedule_render_job(
                    Arc::new(TextureProviderCleaner::new(provider)),
                    RenderStage::BeforeSynchronizingStage,
                );
            } else {
                provider.dispose();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockTextureProvider {
        id: u64,
        texture: Mutex<Option<TextureHandle>>,
        changed: Mutex<Vec<ListenerEntry>>,
        destroyed: Mutex<Vec<ListenerEntry>>,
        next_id: AtomicU64,
    }

    impl MockTextureProvider {
        fn new(id: u64, tex: Option<TextureHandle>) -> Arc<Self> {
            Arc::new(Self {
                id,
                texture: Mutex::new(tex),
                changed: Mutex::new(Vec::new()),
                destroyed: Mutex::new(Vec::new()),
                next_id: AtomicU64::new(1),
            })
        }

        fn set_texture(&self, tex: Option<TextureHandle>) {
            *self.texture.lock().unwrap() = tex;
            let listeners = self.changed.lock().unwrap().clone();
            for entry in listeners {
                (entry.cb)();
            }
        }

        fn emit_destroyed(&self) {
            let listeners = std::mem::take(&mut *self.destroyed.lock().unwrap());
            for entry in listeners {
                (entry.cb)();
            }
        }
    }

    impl TextureProvider for MockTextureProvider {
        fn provider_id(&self) -> u64 {
            self.id
        }

        fn texture(&self) -> Option<TextureHandle> {
            self.texture.lock().unwrap().clone()
        }

        fn connect_texture_changed(&self, cb: Callback) -> ConnectionId {
            let id = self.next_id.fetch_add(1, Ordering::Relaxed);
            self.changed.lock().unwrap().push(ListenerEntry { id, cb });
            id
        }

        fn disconnect_texture_changed(&self, id: ConnectionId) {
            self.changed.lock().unwrap().retain(|e| e.id != id);
        }

        fn connect_destroyed(&self, cb: Callback) -> ConnectionId {
            let id = self.next_id.fetch_add(1, Ordering::Relaxed);
            self.destroyed.lock().unwrap().push(ListenerEntry { id, cb });
            id
        }

        fn disconnect_destroyed(&self, id: ConnectionId) {
            self.destroyed.lock().unwrap().retain(|e| e.id != id);
        }
    }

    struct MockQuickItem {
        is_provider: bool,
        provider: Option<Arc<dyn TextureProvider>>,
    }

    impl QuickItemSource for MockQuickItem {
        fn is_texture_provider(&self) -> bool {
            self.is_provider
        }

        fn texture_provider(&self) -> Option<Arc<dyn TextureProvider>> {
            self.provider.clone()
        }
    }

    #[derive(Default)]
    struct MockWindow {
        jobs: Mutex<Vec<(RenderStage, Arc<dyn RenderJob>)>>,
    }

    impl RenderWindow for MockWindow {
        fn schedule_render_job(&self, job: Arc<dyn RenderJob>, stage: RenderStage) {
            self.jobs.lock().unwrap().push((stage, job));
        }
    }

    #[test]
    fn mipmap_filtering_respects_target_texture_capabilities() {
        let provider = QsgTextureViewProvider::new();
        assert!(provider.texture().is_none());

        // Without a target texture yet, mipmap filtering may be accepted.
        provider.set_mipmap_filtering(Filtering::Linear);
        assert_eq!(provider.mipmap_filtering(), Filtering::Linear);

        // Attach a texture without mipmaps: non-None mipmap filtering must be rejected.
        let mut no_mip = TextureHandle::new(10, 640, 360);
        no_mip.has_mipmaps = false;
        let src = MockTextureProvider::new(100, Some(no_mip));
        provider.set_texture_provider(Some(src.clone()));

        assert_eq!(provider.mipmap_filtering(), Filtering::None);
        provider.set_mipmap_filtering(Filtering::Linear);
        assert_eq!(provider.mipmap_filtering(), Filtering::None);

        // Replace with a mipmapped texture: mipmap filtering is now accepted.
        let mut with_mip = TextureHandle::new(11, 640, 360);
        with_mip.has_mipmaps = true;
        src.set_texture(Some(with_mip));
        provider.set_mipmap_filtering(Filtering::Linear);
        assert_eq!(provider.mipmap_filtering(), Filtering::Linear);

        // Destroying upstream provider clears texture() safely.
        src.emit_destroyed();
        assert!(provider.texture().is_none());
    }

    #[test]
    fn indirection_synchronizes_state_on_source_and_texture_changes() {
        let mut tex = TextureHandle::new(42, 1920, 1080);
        tex.has_mipmaps = true;
        let mock_src_provider = MockTextureProvider::new(200, Some(tex));
        let item: Arc<dyn QuickItemSource> = Arc::new(MockQuickItem {
            is_provider: true,
            provider: Some(mock_src_provider.clone()),
        });

        let indirection = TextureProviderIndirection::new(true);
        assert!(indirection.is_texture_provider());
        indirection.set_filtering(Filtering::Nearest);
        indirection.set_anisotropy_level(AnisotropyLevel::Anisotropy8x);
        indirection.set_horizontal_wrap_mode(WrapMode::Repeat);
        indirection.set_vertical_wrap_mode(WrapMode::MirroredRepeat);
        indirection.set_detach_atlas_textures(true);
        indirection.set_texture_sub_rect(TextureRect::new(10, 20, 300, 200));
        indirection.set_source(Some(item)).unwrap();

        let view_provider = indirection.texture_provider().unwrap();
        let snap = view_provider.texture().expect("view snapshot must exist");
        assert_eq!(snap.rect, TextureRect::new(10, 20, 300, 200));
        assert_eq!(snap.filtering, Filtering::Nearest);
        assert_eq!(snap.mipmap_filtering, Filtering::Linear);
        assert_eq!(snap.anisotropy_level, AnisotropyLevel::Anisotropy8x);
        assert_eq!(snap.horizontal_wrap_mode, WrapMode::Repeat);
        assert_eq!(snap.vertical_wrap_mode, WrapMode::MirroredRepeat);
        assert!(snap.detach_from_atlas_pending);

        // When source texture changes, view resets and indirection re-synchronizes state.
        let mut next_tex = TextureHandle::new(43, 1280, 720);
        next_tex.has_mipmaps = true;
        mock_src_provider.set_texture(Some(next_tex));
        let snap2 = view_provider.texture().unwrap();
        assert_eq!(snap2.target_texture.id, 43);
        assert_eq!(snap2.filtering, Filtering::Nearest);
        assert_eq!(snap2.anisotropy_level, AnisotropyLevel::Anisotropy8x);

        // Resetting sub-rect clears back to invalid default rect.
        indirection.reset_texture_sub_rect();
        assert!(!indirection.texture_sub_rect().is_valid());
        assert!(!view_provider.rect().is_valid());
    }

    #[test]
    fn non_provider_source_is_rejected_and_release_schedules_cleaner() {
        let bad_item: Arc<dyn QuickItemSource> = Arc::new(MockQuickItem {
            is_provider: false,
            provider: None,
        });

        let indirection = TextureProviderIndirection::new(false);
        assert_eq!(indirection.filtering(), Filtering::Nearest);
        assert!(matches!(
            indirection.set_source(Some(bad_item)),
            Err(VlcError::InvalidArg(_))
        ));

        let window = Arc::new(MockWindow::default());
        let window_trait: Arc<dyn RenderWindow> = window.clone();
        indirection.set_window(Some(&window_trait));

        let view_provider = indirection.texture_provider().unwrap();
        assert!(!view_provider.is_disposed());

        indirection.release_resources().unwrap();
        assert!(!view_provider.is_disposed());

        let jobs = std::mem::take(&mut *window.jobs.lock().unwrap());
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].0, RenderStage::BeforeSynchronizingStage);
        jobs[0].1.run();
        assert!(view_provider.is_disposed());
    }

    #[test]
    fn invalidate_scene_graph_disposes_provider_immediately() {
        let indirection = TextureProviderIndirection::new(true);
        let view_provider = indirection.texture_provider().unwrap();
        assert!(!view_provider.is_disposed());

        indirection.invalidate_scene_graph();
        assert!(view_provider.is_disposed());
    }
}
