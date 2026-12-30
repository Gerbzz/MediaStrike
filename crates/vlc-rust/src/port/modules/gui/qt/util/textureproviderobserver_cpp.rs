//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/textureproviderobserver.cpp`
//! (and its companion declaration `modules/gui/qt/util/textureproviderobserver.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//! - Upstream path: `modules/gui/qt/util/textureproviderobserver.cpp`
//!
//! `TextureProviderObserver` observes a scene-graph texture provider item and
//! exposes atomic, thread-safe snapshots of its texture properties (`textureSize`,
//! `nativeTextureSize`, `normalizedTextureSubRect`, `comparisonKey`,
//! `hasAlphaChannel`, `hasMipmaps`, `isAtlasTexture`, `isValid`, `isDynamic`),
//! compressing change notifications for dynamic textures (`QSGDynamicTexture`)
//! to at most once per frame when `notify_all_changes` is enabled.

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

/// 2D integer size mirroring Qt's `QSize`.
///
/// Matches `QSize()` default construction where `width == -1` and `height == -1`
/// represents an invalid size.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TextureSize {
    pub width: i32,
    pub height: i32,
}

impl Default for TextureSize {
    fn default() -> Self {
        Self::invalid()
    }
}

impl TextureSize {
    /// Creates a new `TextureSize` with the given dimensions.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Returns an invalid `TextureSize` (`-1 x -1`), matching default `QSize()`.
    pub const fn invalid() -> Self {
        Self {
            width: -1,
            height: -1,
        }
    }

    /// Returns `true` if both width and height are non-negative (`QSize::isValid`).
    pub const fn is_valid(self) -> bool {
        self.width >= 0 && self.height >= 0
    }

    /// Returns `true` if either dimension is `<= 0` (`QSize::isEmpty`).
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    const fn pack(self) -> u64 {
        ((self.width as u32 as u64) << 32) | (self.height as u32 as u64)
    }

    const fn unpack(bits: u64) -> Self {
        Self {
            width: (bits >> 32) as u32 as i32,
            height: (bits & 0xFFFF_FFFF) as u32 as i32,
        }
    }
}

/// Lock-free atomic wrapper for `TextureSize` (mirrors `std::atomic<QSize>`).
#[derive(Debug)]
struct AtomicTextureSize {
    packed: AtomicU64,
}

impl AtomicTextureSize {
    const fn new(size: TextureSize) -> Self {
        Self {
            packed: AtomicU64::new(size.pack()),
        }
    }

    fn load(&self, order: Ordering) -> TextureSize {
        TextureSize::unpack(self.packed.load(order))
    }

    fn store(&self, size: TextureSize, order: Ordering) {
        self.packed.store(size.pack(), order);
    }

    fn swap(&self, size: TextureSize, order: Ordering) -> TextureSize {
        TextureSize::unpack(self.packed.swap(size.pack(), order))
    }
}

/// Normalized floating-point rectangle mirroring Qt's `QRectF`.
///
/// Default value is `(0.0, 0.0, 0.0, 0.0)`, matching `QRectF()`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct NormalizedRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Default for NormalizedRect {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        }
    }
}

impl NormalizedRect {
    /// Creates a new `NormalizedRect`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if `width > 0.0 && height > 0.0` (`QRectF::isValid`).
    pub fn is_valid(self) -> bool {
        self.width > 0.0 && self.height > 0.0
    }
}

/// Thread-safe atomic-style wrapper for `NormalizedRect` (mirrors `std::atomic<QRectF>`).
#[derive(Debug)]
struct AtomicNormalizedRect {
    inner: Mutex<NormalizedRect>,
}

impl AtomicNormalizedRect {
    fn new(rect: NormalizedRect) -> Self {
        Self {
            inner: Mutex::new(rect),
        }
    }

    fn load(&self, _order: Ordering) -> NormalizedRect {
        *self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn store(&self, rect: NormalizedRect, _order: Ordering) {
        *self.inner.lock().unwrap_or_else(|e| e.into_inner()) = rect;
    }

    fn swap(&self, rect: NormalizedRect, _order: Ordering) -> NormalizedRect {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let prev = *guard;
        *guard = rect;
        prev
    }
}

/// Signals emitted by `TextureProviderObserver`.
#[derive(Debug, Clone, PartialEq)]
pub enum ObserverSignal {
    TextureChanged,
    NotifyAllChangesChanged(bool),
    SourceChanged,
    TextureSizeChanged(TextureSize),
    NativeTextureSizeChanged(TextureSize),
    NormalizedTextureSubRectChanged(NormalizedRect),
    HasAlphaChannelChanged(bool),
    HasMipmapsChanged(bool),
    IsAtlasTextureChanged(bool),
    IsValidChanged(bool),
    IsDynamicChanged(bool),
    ComparisonKeyChanged(i64),
}

type SlotFn = Arc<dyn Fn() + Send + Sync>;

struct SignalEntry {
    id: u64,
    owner_tag: u64,
    single_shot: bool,
    callback: SlotFn,
}

/// Lightweight signal hub modeling Qt's signal/slot connection and `disconnect` semantics.
pub struct SignalHub {
    next_id: AtomicU64,
    entries: Mutex<Vec<SignalEntry>>,
}

impl Default for SignalHub {
    fn default() -> Self {
        Self::new()
    }
}

impl SignalHub {
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            entries: Mutex::new(Vec::new()),
        }
    }

    /// Connects a callback under `owner_tag`. Returns the connection ID.
    pub fn connect(
        &self,
        owner_tag: u64,
        single_shot: bool,
        callback: impl Fn() + Send + Sync + 'static,
    ) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(SignalEntry {
            id,
            owner_tag,
            single_shot,
            callback: Arc::new(callback),
        });
        id
    }

    /// Connects only if `owner_tag` has no existing connection on this hub (`Qt::UniqueConnection`).
    pub fn connect_unique(
        &self,
        owner_tag: u64,
        callback: impl Fn() + Send + Sync + 'static,
    ) -> Option<u64> {
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        if guard.iter().any(|e| e.owner_tag == owner_tag) {
            return None;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        guard.push(SignalEntry {
            id,
            owner_tag,
            single_shot: false,
            callback: Arc::new(callback),
        });
        Some(id)
    }

    /// Disconnects a specific connection by ID. Returns `true` if a connection was removed.
    pub fn disconnect_id(&self, connection_id: u64) -> bool {
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let before = guard.len();
        guard.retain(|e| e.id != connection_id);
        guard.len() != before
    }

    /// Disconnects all connections associated with `owner_tag`.
    pub fn disconnect_owner(&self, owner_tag: u64) -> usize {
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let before = guard.len();
        guard.retain(|e| e.owner_tag != owner_tag);
        before - guard.len()
    }

    /// Invokes all connected callbacks outside the internal lock.
    pub fn emit(&self) {
        let callbacks: Vec<SlotFn> = {
            let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            let cbs: Vec<SlotFn> = guard.iter().map(|e| Arc::clone(&e.callback)).collect();
            guard.retain(|e| !e.single_shot);
            cbs
        };
        for cb in callbacks {
            cb();
        }
    }
}

/// Abstraction over `QSGTexture` / `QSGDynamicTexture` / `QRhiTexture`.
pub trait SgTexture: Send + Sync {
    /// Scene-graph texture size (`QSGTexture::textureSize()`).
    fn texture_size(&self) -> TextureSize;

    /// Normalized texture sub-rectangle (`QSGTexture::normalizedTextureSubRect()`).
    fn normalized_texture_sub_rect(&self) -> NormalizedRect;

    /// Whether the texture carries an alpha channel (`QSGTexture::hasAlphaChannel()`).
    fn has_alpha_channel(&self) -> bool;

    /// Whether the texture has mipmaps (`QSGTexture::hasMipmaps()`).
    fn has_mipmaps(&self) -> bool;

    /// Whether the texture is sub-allocated inside a texture atlas (`QSGTexture::isAtlasTexture()`).
    fn is_atlas_texture(&self) -> bool;

    /// Comparison key (`QSGTexture::comparisonKey()`).
    fn comparison_key(&self) -> i64;

    /// Whether the texture is a `QSGDynamicTexture`.
    fn is_dynamic(&self) -> bool {
        false
    }

    /// Optional RHI backend pixel size (`QSGTexture::rhiTexture()->pixelSize()`).
    fn rhi_pixel_size(&self) -> Option<TextureSize> {
        None
    }
}

/// Abstraction over `QSGTextureProvider`.
pub trait SgTextureProvider: Send + Sync {
    /// Returns the currently held scene-graph texture, if any.
    fn texture(&self) -> Option<Arc<dyn SgTexture>>;

    /// Signal hub fired when the provider's texture changes (`QSGTextureProvider::textureChanged`).
    fn texture_changed_hub(&self) -> &SignalHub;

    /// Signal hub fired when the provider is destroyed (`QObject::destroyed`).
    fn destroyed_hub(&self) -> &SignalHub;
}

/// Abstraction over `QQuickWindow`.
pub trait QuickWindow: Send + Sync {
    /// Signal hub fired before scene-graph synchronization (`QQuickWindow::beforeSynchronizing`).
    fn before_synchronizing_hub(&self) -> &SignalHub;

    /// Signal hub fired after GUI animations (`QQuickWindow::afterAnimating`).
    fn after_animating_hub(&self) -> &SignalHub;
}

/// Abstraction over `QQuickItem` acting as a texture provider source.
pub trait QuickItem: Send + Sync {
    /// Whether this item is a texture provider (`QQuickItem::isTextureProvider()`).
    fn is_texture_provider(&self) -> bool;

    /// Current window hosting this item (`QQuickItem::window()`).
    fn window(&self) -> Option<Arc<dyn QuickWindow>>;

    /// Scene-graph texture provider (`QQuickItem::textureProvider()`), called during sync.
    fn texture_provider(&self) -> Option<Arc<dyn SgTextureProvider>>;

    /// Signal hub fired when `window()` changes (`QQuickItem::windowChanged`).
    fn window_changed_hub(&self) -> &SignalHub;
}

/// Diagnostic level matching `qmlDebug` / `qmlWarning` messages in `setSource`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DiagnosticLevel {
    Debug,
    Warning,
}

/// Diagnostic record emitted during source/window edge cases.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ObserverDiagnostic {
    pub level: DiagnosticLevel,
    pub message: String,
}

struct WindowSampleConnection {
    window: Weak<dyn QuickWindow>,
    connection_id: u64,
}

#[derive(Default)]
struct ConnectionState {
    source: Option<Arc<dyn QuickItem>>,
    provider: Option<Arc<dyn SgTextureProvider>>,
    window: Option<Arc<dyn QuickWindow>>,
    window_sample_connection: Option<WindowSampleConnection>,
}

type SignalListener = Arc<dyn Fn(&ObserverSignal) + Send + Sync>;

static NEXT_OBSERVER_TAG: AtomicU64 = AtomicU64::new(1);

/// Observes a `QuickItem` texture provider and exposes atomic texture properties.
///
/// Direct Rust port of VLC's `TextureProviderObserver`.
pub struct TextureProviderObserver {
    observer_tag: u64,
    self_weak: Weak<Self>,
    connections: Mutex<ConnectionState>,
    listeners: Mutex<Vec<SignalListener>>,
    queued_tasks: Mutex<VecDeque<Box<dyn FnOnce(&Arc<Self>) + Send>>>,
    diagnostics: Mutex<Vec<ObserverDiagnostic>>,

    texture_is_dynamic: AtomicBool,
    notify_all_changes: AtomicBool,
    texture_size: AtomicTextureSize,
    old_texture_size: AtomicTextureSize,
    native_texture_size: AtomicTextureSize,
    old_native_texture_size: AtomicTextureSize,
    comparison_key: AtomicI64,
    old_comparison_key: AtomicI64,
    normalized_texture_sub_rect: AtomicNormalizedRect,
    old_normalized_texture_sub_rect: AtomicNormalizedRect,

    has_alpha_channel: AtomicBool,
    has_mipmaps: AtomicBool,
    is_atlas_texture: AtomicBool,
    is_valid: AtomicBool,
    pending_notify_texture_change: AtomicBool,
}

impl TextureProviderObserver {
    /// Constructs a new `TextureProviderObserver` wrapped in `Arc`.
    ///
    /// Mirrors `TextureProviderObserver::TextureProviderObserver(QObject *parent)`,
    /// which binds `notifyAllChangesChanged` and `isDynamicChanged` to
    /// `adjustSampleAndNotifyConnection()`.
    pub fn new() -> Arc<Self> {
        Arc::new_cyclic(|weak| Self {
            observer_tag: NEXT_OBSERVER_TAG.fetch_add(1, Ordering::Relaxed),
            self_weak: weak.clone(),
            connections: Mutex::new(ConnectionState::default()),
            listeners: Mutex::new(Vec::new()),
            queued_tasks: Mutex::new(VecDeque::new()),
            diagnostics: Mutex::new(Vec::new()),

            texture_is_dynamic: AtomicBool::new(false),
            notify_all_changes: AtomicBool::new(true),
            texture_size: AtomicTextureSize::new(TextureSize::invalid()),
            old_texture_size: AtomicTextureSize::new(TextureSize::invalid()),
            native_texture_size: AtomicTextureSize::new(TextureSize::invalid()),
            old_native_texture_size: AtomicTextureSize::new(TextureSize::invalid()),
            comparison_key: AtomicI64::new(-1),
            old_comparison_key: AtomicI64::new(-1),
            normalized_texture_sub_rect: AtomicNormalizedRect::new(NormalizedRect::default()),
            old_normalized_texture_sub_rect: AtomicNormalizedRect::new(NormalizedRect::default()),

            has_alpha_channel: AtomicBool::new(false),
            has_mipmaps: AtomicBool::new(false),
            is_atlas_texture: AtomicBool::new(false),
            is_valid: AtomicBool::new(false),
            pending_notify_texture_change: AtomicBool::new(false),
        })
    }

    /// Registers a listener for `ObserverSignal` notifications.
    pub fn add_signal_listener(&self, listener: impl Fn(&ObserverSignal) + Send + Sync + 'static) {
        let mut guard = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(Arc::new(listener));
    }

    /// Returns and clears accumulated diagnostics (`qmlDebug` / `qmlWarning`).
    pub fn take_diagnostics(&self) -> Vec<ObserverDiagnostic> {
        let mut guard = self.diagnostics.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }

    /// Returns whether `notifyAllChanges` is enabled (defaults to `true`).
    pub fn notify_all_changes(&self) -> bool {
        self.notify_all_changes.load(Ordering::Acquire)
    }

    /// Sets `notifyAllChanges` (`MEMBER m_notifyAllChanges NOTIFY notifyAllChangesChanged`).
    pub fn set_notify_all_changes(self: &Arc<Self>, notify_all: bool) {
        let prev = self.notify_all_changes.swap(notify_all, Ordering::AcqRel);
        if prev != notify_all {
            self.emit_signal(ObserverSignal::NotifyAllChangesChanged(notify_all));
            self.adjust_sample_and_notify_connection();
        }
    }

    /// Returns the currently observed source item, if any.
    pub fn source(&self) -> Option<Arc<dyn QuickItem>> {
        let guard = self.connections.lock().unwrap_or_else(|e| e.into_inner());
        guard.source.clone()
    }

    /// Sets or clears the observed source item (`TextureProviderObserver::setSource`).
    ///
    /// Returns `Err(VlcError::InvalidArg)` if `source` is `Some(item)` and
    /// `!item.is_texture_provider()`.
    pub fn try_set_source(
        self: &Arc<Self>,
        source: Option<Arc<dyn QuickItem>>,
        enforce: bool,
    ) -> VlcResult<()> {
        if let Some(ref src) = source {
            if !src.is_texture_provider() {
                return Err(VlcError::InvalidArg(
                    "source item must be a texture provider".to_string(),
                ));
            }
        }

        let (prev_window, prev_source, prev_provider, prev_sample_conn) = {
            let mut guard = self.connections.lock().unwrap_or_else(|e| e.into_inner());
            let same_source = match (&guard.source, &source) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            };
            if !enforce && same_source {
                return Ok(());
            }

            let prev_window = guard.window.take();
            let prev_sample_conn = guard.window_sample_connection.take();
            let prev_source = guard.source.take();
            let prev_provider = guard.provider.take();
            (prev_window, prev_source, prev_provider, prev_sample_conn)
        };

        if let Some(conn) = prev_sample_conn {
            if let Some(win) = conn.window.upgrade() {
                win.after_animating_hub().disconnect_id(conn.connection_id);
            }
        }

        if let Some(win) = prev_window {
            win.before_synchronizing_hub()
                .disconnect_owner(self.observer_tag);
            win.after_animating_hub()
                .disconnect_owner(self.observer_tag);
        }

        if let Some(src) = prev_source {
            src.window_changed_hub()
                .disconnect_owner(self.observer_tag);

            if let Some(prov) = prev_provider {
                prov.texture_changed_hub()
                    .disconnect_owner(self.observer_tag);
                prov.destroyed_hub().disconnect_owner(self.observer_tag);

                // Reset properties when switching away from a captured provider:
                // updating properties for a new source is asynchronous and may never occur.
                self.reset_properties(Ordering::SeqCst);
            }
        }

        {
            let mut guard = self.connections.lock().unwrap_or_else(|e| e.into_inner());
            guard.source = source.clone();
        }
        self.emit_signal(ObserverSignal::SourceChanged);

        if let Some(src) = source {
            let current_window = src.window();
            {
                let mut guard = self.connections.lock().unwrap_or_else(|e| e.into_inner());
                guard.window = current_window.clone();
            }

            if current_window.is_some() {
                self.adjust_sample_and_notify_connection();
            }

            let weak_self = Arc::downgrade(self);
            let weak_src = Arc::downgrade(&src);
            src.window_changed_hub()
                .connect(self.observer_tag, false, move || {
                    let Some(obs) = weak_self.upgrade() else {
                        return;
                    };
                    let Some(src_strong) = weak_src.upgrade() else {
                        return;
                    };
                    let new_win = src_strong.window();
                    {
                        let mut guard = obs.connections.lock().unwrap_or_else(|e| e.into_inner());
                        guard.window = new_win;
                    }
                    obs.adjust_sample_and_notify_connection();
                });

            let has_window = src.window().is_some();
            if has_window {
                self.schedule_provider_capture(&src, enforce);
            } else {
                let weak_self = Arc::downgrade(self);
                let weak_src = Arc::downgrade(&src);
                src.window_changed_hub()
                    .connect(self.observer_tag, true, move || {
                        let Some(obs) = weak_self.upgrade() else {
                            return;
                        };
                        let Some(src_strong) = weak_src.upgrade() else {
                            return;
                        };
                        let is_current = {
                            let guard = obs.connections.lock().unwrap_or_else(|e| e.into_inner());
                            guard
                                .source
                                .as_ref()
                                .is_some_and(|cur| Arc::ptr_eq(cur, &src_strong))
                        };
                        if is_current && src_strong.window().is_some() {
                            obs.schedule_provider_capture(&src_strong, enforce);
                        }
                    });
            }
        }

        Ok(())
    }

    /// Convenience wrapper around [`Self::try_set_source`] matching `setSource`.
    pub fn set_source(self: &Arc<Self>, source: Option<Arc<dyn QuickItem>>, enforce: bool) {
        if let Err(err) = self.try_set_source(source, enforce) {
            self.push_diagnostic(DiagnosticLevel::Warning, err.to_string());
        }
    }

    /// Drains any queued `QMetaObject::invokeMethod(..., Qt::QueuedConnection)`
    /// retries generated during `beforeSynchronizing`.
    pub fn process_queued_events(self: &Arc<Self>) -> usize {
        let mut count = 0;
        loop {
            let task = {
                let mut guard = self.queued_tasks.lock().unwrap_or_else(|e| e.into_inner());
                guard.pop_front()
            };
            let Some(task) = task else {
                break;
            };
            task(self);
            count += 1;
        }
        count
    }

    /// Returns the scene-graph texture size (`textureSize()`).
    pub fn texture_size(&self) -> TextureSize {
        self.texture_size.load(Ordering::Acquire)
    }

    /// Returns the native texture size (`nativeTextureSize()`).
    pub fn native_texture_size(&self) -> TextureSize {
        self.native_texture_size.load(Ordering::Acquire)
    }

    /// Returns whether the texture has an alpha channel (`hasAlphaChannel()`).
    pub fn has_alpha_channel(&self) -> bool {
        self.has_alpha_channel.load(Ordering::Acquire)
    }

    /// Returns whether the texture has mipmaps (`hasMipmaps()`).
    pub fn has_mipmaps(&self) -> bool {
        self.has_mipmaps.load(Ordering::Acquire)
    }

    /// Returns whether the texture is an atlas texture (`isAtlasTexture()`).
    pub fn is_atlas_texture(&self) -> bool {
        self.is_atlas_texture.load(Ordering::Acquire)
    }

    /// Returns whether a valid texture is currently observed (`isValid()`).
    pub fn is_valid(&self) -> bool {
        self.is_valid.load(Ordering::Acquire)
    }

    /// Returns whether the texture is a `QSGDynamicTexture` (`isDynamic()`).
    pub fn is_dynamic(&self) -> bool {
        self.texture_is_dynamic.load(Ordering::Acquire)
    }

    /// Returns the texture comparison key (`comparisonKey()`), or `-1` when invalid.
    pub fn comparison_key(&self) -> i64 {
        self.comparison_key.load(Ordering::Acquire)
    }

    /// Returns the normalized texture sub-rectangle (`normalizedTextureSubRect()`).
    pub fn normalized_texture_sub_rect(&self) -> NormalizedRect {
        self.normalized_texture_sub_rect.load(Ordering::Acquire)
    }

    /// Updates cached properties from the active `SgTextureProvider`
    /// (`TextureProviderObserver::updateProperties()`).
    pub fn update_properties(&self) {
        let memory_order = Ordering::Relaxed;

        let provider = {
            let guard = self.connections.lock().unwrap_or_else(|e| e.into_inner());
            guard.provider.clone()
        };

        if let Some(texture) = provider.and_then(|p| p.texture()) {
            let texture_is_dynamic = texture.is_dynamic();
            if self
                .texture_is_dynamic
                .swap(texture_is_dynamic, memory_order)
                != texture_is_dynamic
            {
                self.emit_signal(ObserverSignal::IsDynamicChanged(texture_is_dynamic));
                self.adjust_sample_and_notify_connection();
            }

            let texture_size = texture.texture_size();
            if !texture_is_dynamic {
                if self.texture_size.swap(texture_size, memory_order) != texture_size {
                    self.emit_signal(ObserverSignal::TextureSizeChanged(texture_size));
                }
            } else {
                self.texture_size.store(texture_size, memory_order);
            }

            let native_texture_size = if let Some(rhi_size) = texture.rhi_pixel_size() {
                if !texture_is_dynamic {
                    if self.native_texture_size.swap(rhi_size, memory_order) != rhi_size {
                        self.emit_signal(ObserverSignal::NativeTextureSizeChanged(rhi_size));
                    }
                } else {
                    self.native_texture_size.store(rhi_size, memory_order);
                }
                rhi_size
            } else {
                let ntsr = texture.normalized_texture_sub_rect();
                let size = TextureSize::new(
                    (texture_size.width as f64 / ntsr.width) as i32,
                    (texture_size.height as f64 / ntsr.height) as i32,
                );
                if !texture_is_dynamic {
                    if self.native_texture_size.swap(size, memory_order) != size {
                        self.emit_signal(ObserverSignal::NativeTextureSizeChanged(size));
                    }
                } else {
                    self.native_texture_size.store(size, memory_order);
                }
                size
            };

            let normalized_texture_sub_rect = texture.normalized_texture_sub_rect();
            if !texture_is_dynamic {
                if self
                    .normalized_texture_sub_rect
                    .swap(normalized_texture_sub_rect, memory_order)
                    != normalized_texture_sub_rect
                {
                    self.emit_signal(ObserverSignal::NormalizedTextureSubRectChanged(
                        normalized_texture_sub_rect,
                    ));
                }
            } else {
                self.normalized_texture_sub_rect
                    .store(normalized_texture_sub_rect, memory_order);
            }

            let has_alpha_channel = texture.has_alpha_channel();
            if self.has_alpha_channel.swap(has_alpha_channel, memory_order) != has_alpha_channel {
                self.emit_signal(ObserverSignal::HasAlphaChannelChanged(has_alpha_channel));
            }

            let has_mipmaps = texture.has_mipmaps();
            if self.has_mipmaps.swap(has_mipmaps, memory_order) != has_mipmaps {
                self.emit_signal(ObserverSignal::HasMipmapsChanged(has_mipmaps));
            }

            let is_atlas_texture = texture.is_atlas_texture();
            if self.is_atlas_texture.swap(is_atlas_texture, memory_order) != is_atlas_texture {
                self.emit_signal(ObserverSignal::IsAtlasTextureChanged(is_atlas_texture));
            }

            if !self.is_valid.swap(true, memory_order) {
                self.emit_signal(ObserverSignal::IsValidChanged(true));
            }

            let comparison_key = texture.comparison_key();
            if !texture_is_dynamic {
                if self.comparison_key.swap(comparison_key, memory_order) != comparison_key {
                    self.emit_signal(ObserverSignal::ComparisonKeyChanged(comparison_key));
                }
            } else {
                self.comparison_key.store(comparison_key, memory_order);
            }

            if !texture_is_dynamic {
                self.old_texture_size.store(texture_size, memory_order);
                self.old_native_texture_size
                    .store(native_texture_size, memory_order);
                self.old_normalized_texture_sub_rect
                    .store(normalized_texture_sub_rect, memory_order);
                self.old_comparison_key.store(comparison_key, memory_order);

                self.emit_signal(ObserverSignal::TextureChanged);
            } else {
                self.pending_notify_texture_change
                    .store(true, memory_order);
            }

            return;
        }

        self.reset_properties(memory_order);
    }

    /// Resets all texture properties to invalid/default values and notifies listeners
    /// (`TextureProviderObserver::resetProperties`).
    pub fn reset_properties(&self, memory_order: Ordering) {
        if self.texture_is_dynamic.swap(false, memory_order) {
            self.emit_signal(ObserverSignal::IsDynamicChanged(false));
            self.adjust_sample_and_notify_connection();
        }

        let default_size = TextureSize::default();
        if self.texture_size.swap(default_size, memory_order) != default_size {
            self.emit_signal(ObserverSignal::TextureSizeChanged(default_size));
        }

        if self.native_texture_size.swap(default_size, memory_order) != default_size {
            self.emit_signal(ObserverSignal::NativeTextureSizeChanged(default_size));
        }

        let default_rect = NormalizedRect::default();
        if self
            .normalized_texture_sub_rect
            .swap(default_rect, memory_order)
            != default_rect
        {
            self.emit_signal(ObserverSignal::NormalizedTextureSubRectChanged(
                default_rect,
            ));
        }

        if self.has_alpha_channel.swap(false, memory_order) {
            self.emit_signal(ObserverSignal::HasAlphaChannelChanged(false));
        }

        if self.has_mipmaps.swap(false, memory_order) {
            self.emit_signal(ObserverSignal::HasMipmapsChanged(false));
        }

        if self.is_atlas_texture.swap(false, memory_order) {
            self.emit_signal(ObserverSignal::IsAtlasTextureChanged(false));
        }

        if self.is_valid.swap(false, memory_order) {
            self.emit_signal(ObserverSignal::IsValidChanged(false));
        }

        if self.comparison_key.swap(-1, memory_order) != -1 {
            self.emit_signal(ObserverSignal::ComparisonKeyChanged(-1));
        }

        self.old_texture_size.store(default_size, memory_order);
        self.old_native_texture_size
            .store(default_size, memory_order);
        self.old_normalized_texture_sub_rect
            .store(default_rect, memory_order);
        self.old_comparison_key.store(-1, memory_order);

        self.pending_notify_texture_change
            .store(false, memory_order);
        self.emit_signal(ObserverSignal::TextureChanged);
    }

    /// Samples dynamic properties and emits change notifications for any values
    /// that differ since the previous sample (`sampleAndNotifyProperties`).
    ///
    /// Thread-safe and intended to run on the GUI thread (`afterAnimating`).
    pub fn sample_and_notify_properties(&self) {
        let memory_order = Ordering::Acquire;

        let texture_size = self.texture_size.load(memory_order);
        if self.old_texture_size.swap(texture_size, memory_order) != texture_size {
            self.emit_signal(ObserverSignal::TextureSizeChanged(texture_size));
        }

        let native_texture_size = self.native_texture_size.load(memory_order);
        if self
            .old_native_texture_size
            .swap(native_texture_size, memory_order)
            != native_texture_size
        {
            self.emit_signal(ObserverSignal::NativeTextureSizeChanged(
                native_texture_size,
            ));
        }

        let comparison_key = self.comparison_key.load(memory_order);
        if self.old_comparison_key.swap(comparison_key, memory_order) != comparison_key {
            self.emit_signal(ObserverSignal::ComparisonKeyChanged(comparison_key));
        }

        let normalized_texture_sub_rect = self.normalized_texture_sub_rect.load(memory_order);
        if self
            .old_normalized_texture_sub_rect
            .swap(normalized_texture_sub_rect, memory_order)
            != normalized_texture_sub_rect
        {
            self.emit_signal(ObserverSignal::NormalizedTextureSubRectChanged(
                normalized_texture_sub_rect,
            ));
        }

        if self
            .pending_notify_texture_change
            .swap(false, memory_order)
        {
            self.emit_signal(ObserverSignal::TextureChanged);
        }
    }

    /// Attaches or detaches the `afterAnimating` sampling connection based on
    /// `notify_all_changes`, `is_dynamic`, and `window`.
    fn adjust_sample_and_notify_connection(&self) {
        let memory_order = Ordering::Acquire;

        let prev_conn = {
            let mut guard = self.connections.lock().unwrap_or_else(|e| e.into_inner());
            guard.window_sample_connection.take()
        };
        if let Some(conn) = prev_conn {
            if let Some(win) = conn.window.upgrade() {
                win.after_animating_hub().disconnect_id(conn.connection_id);
            }
        }

        if self.notify_all_changes.load(memory_order) && self.texture_is_dynamic.load(memory_order)
        {
            let window = {
                let guard = self.connections.lock().unwrap_or_else(|e| e.into_inner());
                guard.window.clone()
            };
            if let Some(win) = window {
                if let Some(conn_id) =
                    win.after_animating_hub()
                        .connect_unique(self.observer_tag, {
                            let weak_self = self.self_weak.clone();
                            move || {
                                if let Some(obs) = weak_self.upgrade() {
                                    obs.sample_and_notify_properties();
                                }
                            }
                        })
                {
                    let mut guard = self.connections.lock().unwrap_or_else(|e| e.into_inner());
                    guard.window_sample_connection = Some(WindowSampleConnection {
                        window: Arc::downgrade(&win),
                        connection_id: conn_id,
                    });
                }
            }
        }
    }

    fn schedule_provider_capture(self: &Arc<Self>, src: &Arc<dyn QuickItem>, enforce: bool) {
        let Some(window) = src.window() else {
            return;
        };
        let weak_self = Arc::downgrade(self);
        let weak_src = Arc::downgrade(src);
        let weak_win = Arc::downgrade(&window);

        window
            .before_synchronizing_hub()
            .connect(self.observer_tag, true, move || {
                let Some(obs) = weak_self.upgrade() else {
                    return;
                };
                let Some(captured_src) = weak_src.upgrade() else {
                    return;
                };
                let Some(captured_win) = weak_win.upgrade() else {
                    return;
                };

                let current_source_matches = {
                    let guard = obs.connections.lock().unwrap_or_else(|e| e.into_inner());
                    guard
                        .source
                        .as_ref()
                        .is_some_and(|cur| Arc::ptr_eq(cur, &captured_src))
                };
                if !current_source_matches {
                    return;
                }

                let current_win = captured_src.window();
                let window_matches = current_win
                    .as_ref()
                    .is_some_and(|w| Arc::ptr_eq(w, &captured_win));
                if !window_matches {
                    if enforce {
                        obs.push_diagnostic(
                            DiagnosticLevel::Warning,
                            "source item changed its window again, bailing out.".to_string(),
                        );
                    } else {
                        obs.push_diagnostic(
                            DiagnosticLevel::Debug,
                            "source item's window is not matching with the captured one. Trying again..."
                                .to_string(),
                        );
                    }
                    let src_for_retry = Arc::clone(&captured_src);
                    let mut guard = obs.queued_tasks.lock().unwrap_or_else(|e| e.into_inner());
                    guard.push_back(Box::new(move |obs_arc| {
                        if enforce {
                            obs_arc.set_source(None, false);
                        } else {
                            obs_arc.set_source(Some(src_for_retry), true);
                        }
                    }));
                    return;
                }

                let Some(provider) = captured_src.texture_provider() else {
                    return;
                };

                let already_captured = {
                    let guard = obs.connections.lock().unwrap_or_else(|e| e.into_inner());
                    guard
                        .provider
                        .as_ref()
                        .is_some_and(|cur| Arc::ptr_eq(cur, &provider))
                };
                if already_captured {
                    obs.update_properties();
                    return;
                }

                {
                    let mut guard = obs.connections.lock().unwrap_or_else(|e| e.into_inner());
                    guard.provider = Some(Arc::clone(&provider));
                }

                let weak_obs_update = Arc::downgrade(&obs);
                provider
                    .texture_changed_hub()
                    .connect(obs.observer_tag, false, move || {
                        if let Some(obs_strong) = weak_obs_update.upgrade() {
                            obs_strong.update_properties();
                        }
                    });

                let weak_obs_destroy = Arc::downgrade(&obs);
                provider
                    .destroyed_hub()
                    .connect(obs.observer_tag, false, move || {
                        if let Some(obs_strong) = weak_obs_destroy.upgrade() {
                            obs_strong.set_source(None, false);
                        }
                    });

                obs.update_properties();
            });
    }

    fn emit_signal(&self, signal: ObserverSignal) {
        let listeners: Vec<SignalListener> = {
            let guard = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
            guard.clone()
        };
        for listener in listeners {
            listener(&signal);
        }
    }

    fn push_diagnostic(&self, level: DiagnosticLevel, message: String) {
        let mut guard = self.diagnostics.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(ObserverDiagnostic { level, message });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockTexture {
        size: TextureSize,
        sub_rect: NormalizedRect,
        alpha: bool,
        mipmaps: bool,
        atlas: bool,
        key: i64,
        dynamic: bool,
        rhi_size: Option<TextureSize>,
    }

    impl SgTexture for MockTexture {
        fn texture_size(&self) -> TextureSize {
            self.size
        }

        fn normalized_texture_sub_rect(&self) -> NormalizedRect {
            self.sub_rect
        }

        fn has_alpha_channel(&self) -> bool {
            self.alpha
        }

        fn has_mipmaps(&self) -> bool {
            self.mipmaps
        }

        fn is_atlas_texture(&self) -> bool {
            self.atlas
        }

        fn comparison_key(&self) -> i64 {
            self.key
        }

        fn is_dynamic(&self) -> bool {
            self.dynamic
        }

        fn rhi_pixel_size(&self) -> Option<TextureSize> {
            self.rhi_size
        }
    }

    struct MockProvider {
        texture: Mutex<Option<Arc<dyn SgTexture>>>,
        texture_changed: SignalHub,
        destroyed: SignalHub,
    }

    impl MockProvider {
        fn new(tex: Option<Arc<dyn SgTexture>>) -> Arc<Self> {
            Arc::new(Self {
                texture: Mutex::new(tex),
                texture_changed: SignalHub::new(),
                destroyed: SignalHub::new(),
            })
        }

        fn set_texture(&self, tex: Option<Arc<dyn SgTexture>>) {
            *self.texture.lock().unwrap() = tex;
            self.texture_changed.emit();
        }
    }

    impl SgTextureProvider for MockProvider {
        fn texture(&self) -> Option<Arc<dyn SgTexture>> {
            self.texture.lock().unwrap().clone()
        }

        fn texture_changed_hub(&self) -> &SignalHub {
            &self.texture_changed
        }

        fn destroyed_hub(&self) -> &SignalHub {
            &self.destroyed
        }
    }

    struct MockWindow {
        before_sync: SignalHub,
        after_anim: SignalHub,
    }

    impl MockWindow {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                before_sync: SignalHub::new(),
                after_anim: SignalHub::new(),
            })
        }
    }

    impl QuickWindow for MockWindow {
        fn before_synchronizing_hub(&self) -> &SignalHub {
            &self.before_sync
        }

        fn after_animating_hub(&self) -> &SignalHub {
            &self.after_anim
        }
    }

    struct MockItem {
        is_provider: bool,
        window: Mutex<Option<Arc<dyn QuickWindow>>>,
        provider: Mutex<Option<Arc<dyn SgTextureProvider>>>,
        window_changed: SignalHub,
    }

    impl MockItem {
        fn new(
            is_provider: bool,
            window: Option<Arc<dyn QuickWindow>>,
            provider: Option<Arc<dyn SgTextureProvider>>,
        ) -> Arc<Self> {
            Arc::new(Self {
                is_provider,
                window: Mutex::new(window),
                provider: Mutex::new(provider),
                window_changed: SignalHub::new(),
            })
        }

        fn set_window(&self, window: Option<Arc<dyn QuickWindow>>) {
            *self.window.lock().unwrap() = window;
            self.window_changed.emit();
        }
    }

    impl QuickItem for MockItem {
        fn is_texture_provider(&self) -> bool {
            self.is_provider
        }

        fn window(&self) -> Option<Arc<dyn QuickWindow>> {
            self.window.lock().unwrap().clone()
        }

        fn texture_provider(&self) -> Option<Arc<dyn SgTextureProvider>> {
            self.provider.lock().unwrap().clone()
        }

        fn window_changed_hub(&self) -> &SignalHub {
            &self.window_changed
        }
    }

    #[test]
    fn static_texture_properties_and_legacy_native_size() {
        let obs = TextureProviderObserver::new();
        assert!(!obs.is_valid());
        assert_eq!(obs.texture_size(), TextureSize::invalid());
        assert_eq!(obs.comparison_key(), -1);
        assert!(obs.notify_all_changes());

        let signals = Arc::new(Mutex::new(Vec::new()));
        let signals_clone = Arc::clone(&signals);
        obs.add_signal_listener(move |sig| {
            signals_clone.lock().unwrap().push(sig.clone());
        });

        let tex = Arc::new(MockTexture {
            size: TextureSize::new(512, 256),
            sub_rect: NormalizedRect::new(0.0, 0.0, 0.5, 0.25),
            alpha: true,
            mipmaps: false,
            atlas: true,
            key: 42,
            dynamic: false,
            rhi_size: None,
        });
        let provider = MockProvider::new(Some(tex));
        let window = MockWindow::new();
        let item = MockItem::new(true, Some(window.clone()), Some(provider.clone()));

        obs.try_set_source(Some(item), false).unwrap();
        window.before_synchronizing_hub().emit();

        assert!(obs.is_valid());
        assert!(!obs.is_dynamic());
        assert_eq!(obs.texture_size(), TextureSize::new(512, 256));
        assert_eq!(obs.native_texture_size(), TextureSize::new(1024, 1024));
        assert!(obs.has_alpha_channel());
        assert!(!obs.has_mipmaps());
        assert!(obs.is_atlas_texture());
        assert_eq!(obs.comparison_key(), 42);

        let emitted = signals.lock().unwrap();
        assert!(emitted.contains(&ObserverSignal::SourceChanged));
        assert!(emitted.contains(&ObserverSignal::TextureSizeChanged(TextureSize::new(512, 256))));
        assert!(emitted.contains(&ObserverSignal::NativeTextureSizeChanged(TextureSize::new(
            1024, 1024
        ))));
        assert!(emitted.contains(&ObserverSignal::TextureChanged));
    }

    #[test]
    fn dynamic_texture_batches_notifications_until_after_animating() {
        let obs = TextureProviderObserver::new();
        let signals = Arc::new(Mutex::new(Vec::new()));
        let signals_clone = Arc::clone(&signals);
        obs.add_signal_listener(move |sig| {
            signals_clone.lock().unwrap().push(sig.clone());
        });

        let tex1 = Arc::new(MockTexture {
            size: TextureSize::new(640, 360),
            sub_rect: NormalizedRect::new(0.0, 0.0, 1.0, 1.0),
            alpha: false,
            mipmaps: false,
            atlas: false,
            key: 100,
            dynamic: true,
            rhi_size: Some(TextureSize::new(640, 360)),
        });
        let provider = MockProvider::new(Some(tex1));
        let window = MockWindow::new();
        let item = MockItem::new(true, Some(window.clone()), Some(provider.clone()));

        obs.try_set_source(Some(item), false).unwrap();
        window.before_synchronizing_hub().emit();

        // Atomic getters reflect updated values immediately, while TextureSizeChanged and
        // TextureChanged are deferred until `afterAnimating` samples them.
        assert!(obs.is_dynamic());
        assert_eq!(obs.texture_size(), TextureSize::new(640, 360));
        assert!(!signals
            .lock()
            .unwrap()
            .contains(&ObserverSignal::TextureChanged));

        // Update twice within the same frame; only the latest sampled state should notify once.
        let tex2 = Arc::new(MockTexture {
            size: TextureSize::new(1280, 720),
            sub_rect: NormalizedRect::new(0.0, 0.0, 1.0, 1.0),
            alpha: false,
            mipmaps: false,
            atlas: false,
            key: 101,
            dynamic: true,
            rhi_size: Some(TextureSize::new(1920, 1080)),
        });
        provider.set_texture(Some(tex2));

        window.after_animating_hub().emit();

        let emitted = signals.lock().unwrap();
        assert!(emitted.contains(&ObserverSignal::TextureSizeChanged(TextureSize::new(
            1280, 720
        ))));
        assert!(emitted.contains(&ObserverSignal::NativeTextureSizeChanged(TextureSize::new(
            1920, 1080
        ))));
        assert!(emitted.contains(&ObserverSignal::ComparisonKeyChanged(101)));
        assert_eq!(
            emitted
                .iter()
                .filter(|s| matches!(s, ObserverSignal::TextureChanged))
                .count(),
            1
        );
    }

    #[test]
    fn window_mismatch_retries_once_then_bails_out_and_provider_destroy_resets() {
        let obs = TextureProviderObserver::new();
        let non_provider = MockItem::new(false, None, None);
        assert!(obs.try_set_source(Some(non_provider), false).is_err());

        let win1 = MockWindow::new();
        let win2 = MockWindow::new();
        let provider = MockProvider::new(Some(Arc::new(MockTexture {
            size: TextureSize::new(100, 100),
            sub_rect: NormalizedRect::new(0.0, 0.0, 1.0, 1.0),
            alpha: false,
            mipmaps: false,
            atlas: false,
            key: 7,
            dynamic: false,
            rhi_size: Some(TextureSize::new(100, 100)),
        })));
        let item = MockItem::new(true, Some(win1.clone()), Some(provider.clone()));

        obs.try_set_source(Some(item.clone()), false).unwrap();

        // Item moves to win2 before win1 fires beforeSynchronizing.
        item.set_window(Some(win2.clone()));
        win1.before_synchronizing_hub().emit();

        // Queued retry runs with enforce = true on win2.
        assert_eq!(obs.process_queued_events(), 1);
        assert!(obs.source().is_some());

        // Move back to win1 again; retry with enforce = true should bail out and clear source.
        item.set_window(Some(win1));
        win2.before_synchronizing_hub().emit();
        assert_eq!(obs.process_queued_events(), 1);
        assert!(obs.source().is_none());

        let diags = obs.take_diagnostics();
        assert_eq!(diags.len(), 2);
        assert_eq!(diags[0].level, DiagnosticLevel::Debug);
        assert_eq!(diags[1].level, DiagnosticLevel::Warning);

        // Attach cleanly and verify provider destruction resets properties.
        obs.try_set_source(Some(item), false).unwrap();
        let active_win = obs.source().unwrap().window().unwrap();
        active_win.before_synchronizing_hub().emit();
        assert!(obs.is_valid());

        provider.destroyed_hub().emit();
        assert!(!obs.is_valid());
        assert!(obs.source().is_none());
        assert_eq!(obs.comparison_key(), -1);
    }
}
