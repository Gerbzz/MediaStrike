//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/textureproviderobserver.hpp`.
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2025 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version.
//!
//! `TextureProviderObserver` observes a Qt Quick / Scene Graph texture provider and
//! exposes its texture properties atomically/lock-minimally so QML or UI consumers
//! can inspect texture metadata without blocking the rendering thread.

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Sentinel comparison key when no texture is bound (`m_comparisonKey = -1` upstream).
pub const INVALID_COMPARISON_KEY: i64 = -1;

/// 2D integer size mirroring Qt's `QSize`.
///
/// Default construction matches `QSize()` (`width = -1, height = -1`), which is invalid.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct QSize {
    pub width: i32,
    pub height: i32,
}

impl QSize {
    /// Invalid default size (`width = -1, height = -1`), matching `QSize()`.
    pub const INVALID: Self = Self {
        width: -1,
        height: -1,
    };

    /// Zero size (`0 x 0`).
    pub const ZERO: Self = Self {
        width: 0,
        height: 0,
    };

    /// Creates a new `QSize` with the given dimensions.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Returns `true` if both `width` and `height` are `>= 0`.
    pub const fn is_valid(self) -> bool {
        self.width >= 0 && self.height >= 0
    }

    /// Returns `true` if either `width < 1` or `height < 1`.
    pub const fn is_empty(self) -> bool {
        self.width < 1 || self.height < 1
    }

    /// Returns `true` if both `width == 0` and `height == 0`.
    pub const fn is_null(self) -> bool {
        self.width == 0 && self.height == 0
    }

    /// Returns the width component.
    pub const fn width(self) -> i32 {
        self.width
    }

    /// Returns the height component.
    pub const fn height(self) -> i32 {
        self.height
    }
}

impl Default for QSize {
    fn default() -> Self {
        Self::INVALID
    }
}

/// Floating-point rectangle mirroring Qt's `QRectF`.
///
/// Default construction matches `QRectF()` (`0.0, 0.0, 0.0, 0.0`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct QRectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl QRectF {
    /// Unit normalized texture rectangle `(0.0, 0.0, 1.0, 1.0)`.
    pub const UNIT: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };

    /// Creates a new `QRectF`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if `width == 0.0 && height == 0.0`.
    pub fn is_null(self) -> bool {
        self.width == 0.0 && self.height == 0.0
    }

    /// Returns `true` if `width <= 0.0 || height <= 0.0`.
    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    /// Returns `true` if both `width > 0.0` and `height > 0.0`.
    pub fn is_valid(self) -> bool {
        self.width > 0.0 && self.height > 0.0
    }
}

/// Lock-free 64-bit atomic wrapper for `QSize` (`(i32, i32)`).
#[derive(Debug)]
struct AtomicSize {
    packed: AtomicU64,
}

impl AtomicSize {
    const fn new(size: QSize) -> Self {
        Self {
            packed: AtomicU64::new(Self::pack(size)),
        }
    }

    const fn pack(size: QSize) -> u64 {
        ((size.width as u32 as u64) << 32) | (size.height as u32 as u64)
    }

    const fn unpack(raw: u64) -> QSize {
        QSize {
            width: (raw >> 32) as u32 as i32,
            height: raw as u32 as i32,
        }
    }

    fn load(&self, order: Ordering) -> QSize {
        Self::unpack(self.packed.load(order))
    }

    fn store(&self, size: QSize, order: Ordering) {
        self.packed.store(Self::pack(size), order);
    }

    fn swap(&self, size: QSize, order: Ordering) -> QSize {
        Self::unpack(self.packed.swap(Self::pack(size), order))
    }
}

/// Thread-safe atomic-style wrapper for `QRectF`.
#[derive(Debug)]
struct AtomicRectF {
    inner: Mutex<QRectF>,
}

impl AtomicRectF {
    fn new(rect: QRectF) -> Self {
        Self {
            inner: Mutex::new(rect),
        }
    }

    fn load(&self, _order: Ordering) -> QRectF {
        *self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn store(&self, rect: QRectF, _order: Ordering) {
        *self.inner.lock().unwrap_or_else(|e| e.into_inner()) = rect;
    }

    fn swap(&self, rect: QRectF, _order: Ordering) -> QRectF {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let prev = *guard;
        *guard = rect;
        prev
    }
}

/// Snapshot of a `QSGTexture` / `QSGDynamicTexture` exposed by a texture provider.
#[derive(Debug, Clone, PartialEq)]
pub struct TextureDescriptor {
    /// Scene graph texture size (`QSGTexture::textureSize()`).
    pub texture_size: QSize,
    /// Native RHI texture pixel size (`QRhiTexture::pixelSize()`), if available.
    /// When `None`, derived from `texture_size` and `normalized_texture_sub_rect`.
    pub native_texture_size: Option<QSize>,
    /// Normalized texture sub-rectangle (`QSGTexture::normalizedTextureSubRect()`).
    pub normalized_texture_sub_rect: QRectF,
    /// Opaque comparison key (`QSGTexture::comparisonKey()`).
    pub comparison_key: i64,
    /// Whether the texture contains an alpha channel.
    pub has_alpha_channel: bool,
    /// Whether mipmaps are generated/available.
    pub has_mipmaps: bool,
    /// Whether the texture resides inside a texture atlas.
    pub is_atlas_texture: bool,
    /// Whether the texture is a `QSGDynamicTexture`.
    pub is_dynamic: bool,
}

impl TextureDescriptor {
    /// Computes the effective native texture size, falling back to
    /// `texture_size / normalized_texture_sub_rect` when RHI pixel size is absent.
    pub fn effective_native_texture_size(&self) -> QSize {
        if let Some(native) = self.native_texture_size {
            return native;
        }
        let ntsr = self.normalized_texture_sub_rect;
        if self.texture_size.is_valid() && ntsr.width > 0.0 && ntsr.height > 0.0 {
            QSize::new(
                (self.texture_size.width as f64 / ntsr.width) as i32,
                (self.texture_size.height as f64 / ntsr.height) as i32,
            )
        } else {
            QSize::INVALID
        }
    }
}

impl Default for TextureDescriptor {
    fn default() -> Self {
        Self {
            texture_size: QSize::INVALID,
            native_texture_size: None,
            normalized_texture_sub_rect: QRectF::UNIT,
            comparison_key: INVALID_COMPARISON_KEY,
            has_alpha_channel: false,
            has_mipmaps: false,
            is_atlas_texture: false,
            is_dynamic: false,
        }
    }
}

/// Abstract scene-graph texture provider mirroring `QSGTextureProvider`.
pub trait TextureProvider: Send + Sync {
    /// Unique provider identity for pointer/identity comparisons.
    fn provider_id(&self) -> u64;

    /// Returns the currently bound texture descriptor, or `None` if unavailable.
    fn texture(&self) -> Option<TextureDescriptor>;
}

/// Abstract texture-provider item mirroring `QQuickItem` texture provider methods.
pub trait TextureSource: Send + Sync {
    /// Unique item identity (`const QQuickItem*` identity).
    fn source_id(&self) -> u64;

    /// Mirrors `QQuickItem::isTextureProvider()`.
    fn is_texture_provider(&self) -> bool;

    /// Mirrors `QQuickItem::window()`, returning the window identity if attached.
    fn window_id(&self) -> Option<u64>;

    /// Mirrors `QQuickItem::textureProvider()`, called on the rendering thread.
    fn texture_provider(&self) -> Option<Arc<dyn TextureProvider>>;
}

/// Signals emitted by `TextureProviderObserver`, mirroring Qt `signals:`.
#[derive(Debug, Clone, PartialEq)]
pub enum TextureObserverEvent {
    TextureChanged,
    NotifyAllChangesChanged,
    SourceChanged,
    TextureSizeChanged(QSize),
    NativeTextureSizeChanged(QSize),
    NormalizedTextureSubRectChanged(QRectF),
    HasAlphaChannelChanged(bool),
    HasMipmapsChanged(bool),
    IsAtlasTextureChanged(bool),
    IsValidChanged(bool),
    IsDynamicChanged(bool),
    ComparisonKeyChanged(i64),
}

/// Listener callback type for `TextureObserverEvent`.
pub type TextureObserverListener = Arc<dyn Fn(&TextureObserverEvent) + Send + Sync>;

struct ConnectionState {
    source: Option<Arc<dyn TextureSource>>,
    provider: Option<Arc<dyn TextureProvider>>,
    window_id: Option<u64>,
    window_sample_connected: bool,
    pending_window_retry: bool,
}

impl ConnectionState {
    const fn new() -> Self {
        Self {
            source: None,
            provider: None,
            window_id: None,
            window_sample_connected: false,
            pending_window_retry: false,
        }
    }
}

/// Observes a `TextureSource` (`QQuickItem`) and its `TextureProvider` (`QSGTextureProvider`),
/// exposing scene-graph texture properties safely across rendering and GUI threads.
///
/// Mirrors `class TextureProviderObserver` from `modules/gui/qt/util/textureproviderobserver.hpp`.
pub struct TextureProviderObserver {
    conn: Mutex<ConnectionState>,
    listeners: Mutex<Vec<TextureObserverListener>>,

    texture_is_dynamic: AtomicBool,
    notify_all_changes: AtomicBool,
    texture_size: AtomicSize,
    old_texture_size: AtomicSize,
    native_texture_size: AtomicSize,
    old_native_texture_size: AtomicSize,
    comparison_key: AtomicI64,
    old_comparison_key: AtomicI64,
    normalized_texture_sub_rect: AtomicRectF,
    old_normalized_texture_sub_rect: AtomicRectF,

    has_alpha_channel: AtomicBool,
    has_mipmaps: AtomicBool,
    is_atlas_texture: AtomicBool,
    is_valid: AtomicBool,
    pending_notify_texture_change: AtomicBool,
}

impl TextureProviderObserver {
    /// Creates a new `TextureProviderObserver` with default invalid/unset properties
    /// and `notify_all_changes = true`, matching the upstream constructor and member defaults.
    pub fn new() -> Self {
        Self {
            conn: Mutex::new(ConnectionState::new()),
            listeners: Mutex::new(Vec::new()),
            texture_is_dynamic: AtomicBool::new(false),
            notify_all_changes: AtomicBool::new(true),
            texture_size: AtomicSize::new(QSize::INVALID),
            old_texture_size: AtomicSize::new(QSize::INVALID),
            native_texture_size: AtomicSize::new(QSize::INVALID),
            old_native_texture_size: AtomicSize::new(QSize::INVALID),
            comparison_key: AtomicI64::new(INVALID_COMPARISON_KEY),
            old_comparison_key: AtomicI64::new(INVALID_COMPARISON_KEY),
            normalized_texture_sub_rect: AtomicRectF::new(QRectF::default()),
            old_normalized_texture_sub_rect: AtomicRectF::new(QRectF::default()),
            has_alpha_channel: AtomicBool::new(false),
            has_mipmaps: AtomicBool::new(false),
            is_atlas_texture: AtomicBool::new(false),
            is_valid: AtomicBool::new(false),
            pending_notify_texture_change: AtomicBool::new(false),
        }
    }

    /// Registers a signal listener to observe emitted `TextureObserverEvent`s.
    pub fn subscribe(&self, listener: TextureObserverListener) {
        self.listeners
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(listener);
    }

    fn emit(&self, event: TextureObserverEvent) {
        let snapshot: Vec<TextureObserverListener> = self
            .listeners
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        for listener in &snapshot {
            listener(&event);
        }
    }

    /// Returns the currently observed source item, if any.
    pub fn source(&self) -> Option<Arc<dyn TextureSource>> {
        self.conn
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .source
            .clone()
    }

    /// Sets or replaces the observed texture provider item (`setSource(source, enforce)`).
    ///
    /// Returns `Err(VlcError::InvalidArg)` if `source` is `Some` and `!source.is_texture_provider()`.
    pub fn set_source(
        &self,
        source: Option<Arc<dyn TextureSource>>,
        enforce: bool,
    ) -> VlcResult<()> {
        if let Some(ref src) = source {
            if !src.is_texture_provider() {
                return Err(VlcError::InvalidArg(
                    "source item must be a texture provider".into(),
                ));
            }
        }

        let had_provider = {
            let mut state = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let same_source = match (&state.source, &source) {
                (None, None) => true,
                (Some(a), Some(b)) => a.source_id() == b.source_id(),
                _ => false,
            };
            if !enforce && same_source {
                return Ok(());
            }

            state.window_id = None;
            state.window_sample_connected = false;
            state.pending_window_retry = false;

            let had_provider = state.provider.take().is_some();
            state.source = source.clone();
            if let Some(ref src) = state.source {
                state.window_id = src.window_id();
            }
            had_provider
        };

        if had_provider {
            self.reset_properties(Ordering::SeqCst);
        }

        self.emit(TextureObserverEvent::SourceChanged);
        self.adjust_sample_and_notify_connection();
        Ok(())
    }

    /// Returns whether `notifyAllChanges` is enabled.
    pub fn notify_all_changes(&self) -> bool {
        self.notify_all_changes.load(Ordering::Acquire)
    }

    /// Updates `notifyAllChanges` and adjusts the dynamic sampling connection if changed.
    pub fn set_notify_all_changes(&self, notify: bool) {
        if self.notify_all_changes.swap(notify, Ordering::SeqCst) != notify {
            self.emit(TextureObserverEvent::NotifyAllChangesChanged);
            self.adjust_sample_and_notify_connection();
        }
    }

    /// Scene graph texture size (`textureSize()`).
    pub fn texture_size(&self) -> QSize {
        self.texture_size.load(Ordering::Acquire)
    }

    /// Native texture size (`nativeTextureSize()`).
    pub fn native_texture_size(&self) -> QSize {
        self.native_texture_size.load(Ordering::Acquire)
    }

    /// Texture comparison key (`comparisonKey()`).
    pub fn comparison_key(&self) -> i64 {
        self.comparison_key.load(Ordering::Acquire)
    }

    /// Normalized texture sub-rectangle (`normalizedTextureSubRect()`).
    pub fn normalized_texture_sub_rect(&self) -> QRectF {
        self.normalized_texture_sub_rect.load(Ordering::Acquire)
    }

    /// Whether the observed texture has an alpha channel (`hasAlphaChannel()`).
    pub fn has_alpha_channel(&self) -> bool {
        self.has_alpha_channel.load(Ordering::Acquire)
    }

    /// Whether the observed texture has mipmaps (`hasMipmaps()`).
    pub fn has_mipmaps(&self) -> bool {
        self.has_mipmaps.load(Ordering::Acquire)
    }

    /// Whether the observed texture is an atlas texture (`isAtlasTexture()`).
    pub fn is_atlas_texture(&self) -> bool {
        self.is_atlas_texture.load(Ordering::Acquire)
    }

    /// Whether a valid texture is currently observed (`isValid()`).
    pub fn is_valid(&self) -> bool {
        self.is_valid.load(Ordering::Acquire)
    }

    /// Whether the observed texture is dynamic (`isDynamic()`).
    pub fn is_dynamic(&self) -> bool {
        self.texture_is_dynamic.load(Ordering::Acquire)
    }

    /// Returns `true` if the per-frame `QQuickWindow::afterAnimating` sampling connection
    /// is currently active (`notifyAllChanges && isDynamic && window != null`).
    pub fn is_sample_and_notify_connected(&self) -> bool {
        self.conn
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .window_sample_connected
    }

    /// Simulates the `QQuickItem::windowChanged` notification for the active source.
    pub fn on_source_window_changed(&self) {
        {
            let mut state = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            state.window_id = state.source.as_ref().and_then(|s| s.window_id());
        }
        self.adjust_sample_and_notify_connection();
    }

    /// Simulates `QQuickWindow::beforeSynchronizing` on the rendering thread for `expected_window_id`.
    ///
    /// Resolves `source.texture_provider()` when the source's current window matches
    /// `expected_window_id`, then calls `update_properties()`. If the window changed
    /// in-flight, retries once before bailing out to `set_source(None, false)`.
    pub fn synchronize_before_rendering(&self, expected_window_id: u64) -> VlcResult<()> {
        let action = {
            let mut state = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let Some(src) = state.source.clone() else {
                return Ok(());
            };

            if src.window_id() != Some(expected_window_id) {
                if state.pending_window_retry {
                    state.pending_window_retry = false;
                    SyncAction::BailOut
                } else {
                    state.pending_window_retry = true;
                    SyncAction::Retry(src)
                }
            } else {
                state.pending_window_retry = false;
                let Some(provider) = src.texture_provider() else {
                    return Err(VlcError::NoObj);
                };
                let same_provider = state
                    .provider
                    .as_ref()
                    .is_some_and(|p| p.provider_id() == provider.provider_id());
                if !same_provider {
                    state.provider = Some(provider);
                }
                SyncAction::Update
            }
        };

        match action {
            SyncAction::Update => {
                self.update_properties();
                Ok(())
            }
            SyncAction::Retry(src) => self.set_source(Some(src), true),
            SyncAction::BailOut => self.set_source(None, false),
        }
    }

    /// Simulates `QObject::destroyed` on the bound `QSGTextureProvider`.
    pub fn on_provider_destroyed(&self) {
        let _ = self.set_source(None, false);
    }

    /// Simulates `QQuickWindow::afterAnimating` on the GUI thread.
    ///
    /// Only triggers `sample_and_notify_properties()` when the connection is active.
    pub fn on_window_after_animating(&self) {
        if self.is_sample_and_notify_connected() {
            self.sample_and_notify_properties();
        }
    }

    /// Public slot: samples atomic properties and emits change signals for dynamic textures
    /// (safe to call from any thread).
    pub fn sample_and_notify_properties(&self) {
        let order = Ordering::Acquire;

        let texture_size = self.texture_size.load(order);
        if self.old_texture_size.swap(texture_size, order) != texture_size {
            self.emit(TextureObserverEvent::TextureSizeChanged(texture_size));
        }

        let native_texture_size = self.native_texture_size.load(order);
        if self.old_native_texture_size.swap(native_texture_size, order) != native_texture_size {
            self.emit(TextureObserverEvent::NativeTextureSizeChanged(
                native_texture_size,
            ));
        }

        let comparison_key = self.comparison_key.load(order);
        if self.old_comparison_key.swap(comparison_key, order) != comparison_key {
            self.emit(TextureObserverEvent::ComparisonKeyChanged(comparison_key));
        }

        let normalized_sub_rect = self.normalized_texture_sub_rect.load(order);
        if self
            .old_normalized_texture_sub_rect
            .swap(normalized_sub_rect, order)
            != normalized_sub_rect
        {
            self.emit(TextureObserverEvent::NormalizedTextureSubRectChanged(
                normalized_sub_rect,
            ));
        }

        if self.pending_notify_texture_change.swap(false, order) {
            self.emit(TextureObserverEvent::TextureChanged);
        }
    }

    /// Updates observed properties from the current `TextureProvider`'s texture.
    ///
    /// Intended to be invoked from the rendering thread when `textureChanged` fires.
    pub fn update_properties(&self) {
        let order = Ordering::Relaxed;
        let provider = self
            .conn
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .provider
            .clone();

        let Some(texture) = provider.and_then(|p| p.texture()) else {
            self.reset_properties(order);
            return;
        };

        let texture_is_dynamic = texture.is_dynamic;
        let dynamic_changed = self
            .texture_is_dynamic
            .swap(texture_is_dynamic, order)
            != texture_is_dynamic;
        if dynamic_changed {
            self.emit(TextureObserverEvent::IsDynamicChanged(texture_is_dynamic));
            self.adjust_sample_and_notify_connection();
        }

        let texture_size = texture.texture_size;
        if !texture_is_dynamic {
            if self.texture_size.swap(texture_size, order) != texture_size {
                self.emit(TextureObserverEvent::TextureSizeChanged(texture_size));
            }
        } else {
            self.texture_size.store(texture_size, order);
        }

        let native_texture_size = texture.effective_native_texture_size();
        if !texture_is_dynamic {
            if self.native_texture_size.swap(native_texture_size, order) != native_texture_size {
                self.emit(TextureObserverEvent::NativeTextureSizeChanged(
                    native_texture_size,
                ));
            }
        } else {
            self.native_texture_size.store(native_texture_size, order);
        }

        let normalized_sub_rect = texture.normalized_texture_sub_rect;
        if !texture_is_dynamic {
            if self
                .normalized_texture_sub_rect
                .swap(normalized_sub_rect, order)
                != normalized_sub_rect
            {
                self.emit(TextureObserverEvent::NormalizedTextureSubRectChanged(
                    normalized_sub_rect,
                ));
            }
        } else {
            self.normalized_texture_sub_rect
                .store(normalized_sub_rect, order);
        }

        let has_alpha = texture.has_alpha_channel;
        if self.has_alpha_channel.swap(has_alpha, order) != has_alpha {
            self.emit(TextureObserverEvent::HasAlphaChannelChanged(has_alpha));
        }

        let has_mipmaps = texture.has_mipmaps;
        if self.has_mipmaps.swap(has_mipmaps, order) != has_mipmaps {
            self.emit(TextureObserverEvent::HasMipmapsChanged(has_mipmaps));
        }

        let is_atlas = texture.is_atlas_texture;
        if self.is_atlas_texture.swap(is_atlas, order) != is_atlas {
            self.emit(TextureObserverEvent::IsAtlasTextureChanged(is_atlas));
        }

        if !self.is_valid.swap(true, order) {
            self.emit(TextureObserverEvent::IsValidChanged(true));
        }

        let comparison_key = texture.comparison_key;
        if !texture_is_dynamic {
            if self.comparison_key.swap(comparison_key, order) != comparison_key {
                self.emit(TextureObserverEvent::ComparisonKeyChanged(comparison_key));
            }
        } else {
            self.comparison_key.store(comparison_key, order);
        }

        if !texture_is_dynamic {
            self.old_texture_size.store(texture_size, order);
            self.old_native_texture_size
                .store(native_texture_size, order);
            self.old_normalized_texture_sub_rect
                .store(normalized_sub_rect, order);
            self.old_comparison_key.store(comparison_key, order);
            self.emit(TextureObserverEvent::TextureChanged);
        } else {
            self.pending_notify_texture_change.store(true, order);
        }
    }

    /// Resets all cached texture properties to their invalid/default values and emits
    /// change notifications for every field that changed.
    pub fn reset_properties(&self, memory_order: Ordering) {
        if self.texture_is_dynamic.swap(false, memory_order) {
            self.emit(TextureObserverEvent::IsDynamicChanged(false));
            self.adjust_sample_and_notify_connection();
        }

        if self.texture_size.swap(QSize::INVALID, memory_order) != QSize::INVALID {
            self.emit(TextureObserverEvent::TextureSizeChanged(QSize::INVALID));
        }

        if self
            .native_texture_size
            .swap(QSize::INVALID, memory_order)
            != QSize::INVALID
        {
            self.emit(TextureObserverEvent::NativeTextureSizeChanged(
                QSize::INVALID,
            ));
        }

        let default_rect = QRectF::default();
        if self
            .normalized_texture_sub_rect
            .swap(default_rect, memory_order)
            != default_rect
        {
            self.emit(TextureObserverEvent::NormalizedTextureSubRectChanged(
                default_rect,
            ));
        }

        if self.has_alpha_channel.swap(false, memory_order) {
            self.emit(TextureObserverEvent::HasAlphaChannelChanged(false));
        }

        if self.has_mipmaps.swap(false, memory_order) {
            self.emit(TextureObserverEvent::HasMipmapsChanged(false));
        }

        if self.is_atlas_texture.swap(false, memory_order) {
            self.emit(TextureObserverEvent::IsAtlasTextureChanged(false));
        }

        if self.is_valid.swap(false, memory_order) {
            self.emit(TextureObserverEvent::IsValidChanged(false));
        }

        if self
            .comparison_key
            .swap(INVALID_COMPARISON_KEY, memory_order)
            != INVALID_COMPARISON_KEY
        {
            self.emit(TextureObserverEvent::ComparisonKeyChanged(
                INVALID_COMPARISON_KEY,
            ));
        }

        self.old_texture_size.store(QSize::INVALID, memory_order);
        self.old_native_texture_size
            .store(QSize::INVALID, memory_order);
        self.old_normalized_texture_sub_rect
            .store(default_rect, memory_order);
        self.old_comparison_key
            .store(INVALID_COMPARISON_KEY, memory_order);

        self.pending_notify_texture_change
            .store(false, memory_order);
        self.emit(TextureObserverEvent::TextureChanged);
    }

    /// Updates whether the `QQuickWindow::afterAnimating` -> `sampleAndNotifyProperties()`
    /// connection should be active (`notify_all_changes && is_dynamic && window_id.is_some()`).
    pub fn adjust_sample_and_notify_connection(&self) {
        let order = Ordering::Acquire;
        let should_connect =
            self.notify_all_changes.load(order) && self.texture_is_dynamic.load(order);

        let mut state = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        state.window_sample_connected = should_connect && state.window_id.is_some();
    }
}

impl Default for TextureProviderObserver {
    fn default() -> Self {
        Self::new()
    }
}

enum SyncAction {
    Update,
    Retry(Arc<dyn TextureSource>),
    BailOut,
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockProvider {
        id: u64,
        tex: Mutex<Option<TextureDescriptor>>,
    }

    impl MockProvider {
        fn new(id: u64, tex: Option<TextureDescriptor>) -> Self {
            Self {
                id,
                tex: Mutex::new(tex),
            }
        }

        fn set_texture(&self, tex: Option<TextureDescriptor>) {
            *self.tex.lock().unwrap() = tex;
        }
    }

    impl TextureProvider for MockProvider {
        fn provider_id(&self) -> u64 {
            self.id
        }

        fn texture(&self) -> Option<TextureDescriptor> {
            self.tex.lock().unwrap().clone()
        }
    }

    struct MockSource {
        id: u64,
        is_provider: bool,
        window_id: Mutex<Option<u64>>,
        provider: Arc<MockProvider>,
    }

    impl TextureSource for MockSource {
        fn source_id(&self) -> u64 {
            self.id
        }

        fn is_texture_provider(&self) -> bool {
            self.is_provider
        }

        fn window_id(&self) -> Option<u64> {
            *self.window_id.lock().unwrap()
        }

        fn texture_provider(&self) -> Option<Arc<dyn TextureProvider>> {
            Some(self.provider.clone())
        }
    }

    #[test]
    fn defaults_and_atomic_size_roundtrip() {
        let observer = TextureProviderObserver::new();
        assert!(!observer.is_valid());
        assert!(!observer.is_dynamic());
        assert!(observer.notify_all_changes());
        assert_eq!(observer.texture_size(), QSize::INVALID);
        assert_eq!(observer.native_texture_size(), QSize::INVALID);
        assert_eq!(observer.comparison_key(), INVALID_COMPARISON_KEY);
        assert_eq!(observer.normalized_texture_sub_rect(), QRectF::default());
        assert!(!observer.texture_size().is_valid());

        let packed = AtomicSize::new(QSize::new(-42, 1080));
        assert_eq!(packed.load(Ordering::SeqCst), QSize::new(-42, 1080));
        let prev = packed.swap(QSize::new(1920, 1080), Ordering::SeqCst);
        assert_eq!(prev, QSize::new(-42, 1080));
        assert_eq!(packed.load(Ordering::SeqCst), QSize::new(1920, 1080));
    }

    #[test]
    fn static_texture_updates_and_resets_emit_immediately() {
        let observer = TextureProviderObserver::new();
        let events = Arc::new(Mutex::new(Vec::new()));
        let events_ref = events.clone();
        observer.subscribe(Arc::new(move |ev| {
            events_ref.lock().unwrap().push(ev.clone());
        }));

        let provider = Arc::new(MockProvider::new(
            10,
            Some(TextureDescriptor {
                texture_size: QSize::new(640, 360),
                native_texture_size: None,
                normalized_texture_sub_rect: QRectF::new(0.0, 0.0, 0.5, 0.5),
                comparison_key: 77,
                has_alpha_channel: true,
                has_mipmaps: false,
                is_atlas_texture: true,
                is_dynamic: false,
            }),
        ));
        let source = Arc::new(MockSource {
            id: 1,
            is_provider: true,
            window_id: Mutex::new(Some(100)),
            provider,
        });

        observer.set_source(Some(source), false).unwrap();
        observer.synchronize_before_rendering(100).unwrap();

        assert!(observer.is_valid());
        assert!(!observer.is_dynamic());
        assert_eq!(observer.texture_size(), QSize::new(640, 360));
        assert_eq!(observer.native_texture_size(), QSize::new(1280, 720));
        assert_eq!(observer.comparison_key(), 77);
        assert!(observer.has_alpha_channel());
        assert!(observer.is_atlas_texture());
        assert!(!observer.is_sample_and_notify_connected());

        {
            let log = events.lock().unwrap();
            assert!(log.contains(&TextureObserverEvent::SourceChanged));
            assert!(log.contains(&TextureObserverEvent::TextureSizeChanged(QSize::new(
                640, 360
            ))));
            assert!(log.contains(&TextureObserverEvent::NativeTextureSizeChanged(
                QSize::new(1280, 720)
            )));
            assert!(log.contains(&TextureObserverEvent::TextureChanged));
        }

        events.lock().unwrap().clear();
        observer.on_provider_destroyed();
        assert!(!observer.is_valid());
        assert_eq!(observer.texture_size(), QSize::INVALID);
        assert_eq!(observer.comparison_key(), INVALID_COMPARISON_KEY);
    }

    #[test]
    fn dynamic_texture_defers_notifications_until_sampled() {
        let observer = TextureProviderObserver::new();
        let events = Arc::new(Mutex::new(Vec::new()));
        let events_ref = events.clone();
        observer.subscribe(Arc::new(move |ev| {
            events_ref.lock().unwrap().push(ev.clone());
        }));

        let provider = Arc::new(MockProvider::new(
            20,
            Some(TextureDescriptor {
                texture_size: QSize::new(1920, 1080),
                native_texture_size: Some(QSize::new(1920, 1080)),
                normalized_texture_sub_rect: QRectF::UNIT,
                comparison_key: 42,
                has_alpha_channel: false,
                has_mipmaps: true,
                is_atlas_texture: false,
                is_dynamic: true,
            }),
        ));
        let source = Arc::new(MockSource {
            id: 2,
            is_provider: true,
            window_id: Mutex::new(Some(200)),
            provider: provider.clone(),
        });

        observer.set_source(Some(source), false).unwrap();
        observer.synchronize_before_rendering(200).unwrap();

        assert!(observer.is_dynamic());
        assert!(observer.is_sample_and_notify_connected());
        assert_eq!(observer.texture_size(), QSize::new(1920, 1080));

        // Dynamic updates must not emit TextureSizeChanged or TextureChanged until sampled.
        {
            let log = events.lock().unwrap();
            assert!(!log.contains(&TextureObserverEvent::TextureChanged));
            assert!(!log.contains(&TextureObserverEvent::TextureSizeChanged(QSize::new(
                1920, 1080
            ))));
        }

        // Frame-end sampling in GUI thread flushes the deferred notifications.
        observer.on_window_after_animating();
        {
            let log = events.lock().unwrap();
            assert!(log.contains(&TextureObserverEvent::TextureSizeChanged(QSize::new(
                1920, 1080
            ))));
            assert!(log.contains(&TextureObserverEvent::ComparisonKeyChanged(42)));
            assert!(log.contains(&TextureObserverEvent::TextureChanged));
        }

        // Disabling notify_all_changes tears down the afterAnimating connection.
        events.lock().unwrap().clear();
        provider.set_texture(Some(TextureDescriptor {
            texture_size: QSize::new(3840, 2160),
            native_texture_size: Some(QSize::new(3840, 2160)),
            normalized_texture_sub_rect: QRectF::UNIT,
            comparison_key: 43,
            has_alpha_channel: false,
            has_mipmaps: true,
            is_atlas_texture: false,
            is_dynamic: true,
        }));
        observer.set_notify_all_changes(false);
        assert!(!observer.is_sample_and_notify_connected());
        observer.update_properties();
        observer.on_window_after_animating();
        assert!(
            !events
                .lock()
                .unwrap()
                .contains(&TextureObserverEvent::TextureChanged)
        );
    }

    #[test]
    fn non_provider_source_is_rejected() {
        let observer = TextureProviderObserver::new();
        let provider = Arc::new(MockProvider::new(30, None));
        let non_provider = Arc::new(MockSource {
            id: 3,
            is_provider: false,
            window_id: Mutex::new(None),
            provider,
        });
        let err = observer.set_source(Some(non_provider), false).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert!(observer.source().is_none());
    }
}
