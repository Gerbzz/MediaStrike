//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/textureproviderindirection.hpp`.
//!
//! Upstream provenance:
//! - Path: `modules/gui/qt/util/textureproviderindirection.hpp` (paired with `textureproviderindirection.cpp`)
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with upstream LGPL-2.1-or-later / GPL-2.0-or-later codebase)
//!
//! Provides [`QsgTextureViewProvider`] and [`TextureProviderIndirection`], enabling
//! a Qt Quick item to proxy another item's `QSGTextureProvider` through a
//! `QSGTextureView` with independent sub-rectangle cropping (`texture_sub_rect`),
//! sampler settings (`filtering`, `mipmap_filtering`, `anisotropy_level`,
//! `horizontal_wrap_mode`, `vertical_wrap_mode`), and atlas detachment
//! (`detach_atlas_textures`).

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};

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

    /// Returns `true` if both dimensions are strictly positive.
    pub const fn is_positive(self) -> bool {
        self.width > 0 && self.height > 0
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

    /// Returns `true` if width and height are strictly positive and all fields are finite.
    pub fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }
}

/// Texture wrap mode mirroring `QSGTexture::WrapMode` and `TextureProviderIndirection::_WrapMode`.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WrapMode {
    Repeat = 0,
    #[default]
    ClampToEdge = 1,
    MirroredRepeat = 2,
}

impl WrapMode {
    /// Converts a raw discriminant back into [`WrapMode`].
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Repeat),
            1 => Some(Self::ClampToEdge),
            2 => Some(Self::MirroredRepeat),
            _ => None,
        }
    }
}

impl TryFrom<u8> for WrapMode {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        Self::from_u8(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid WrapMode discriminant: {value}")))
    }
}

/// Texture filtering mode mirroring `QSGTexture::Filtering` and `TextureProviderIndirection::_Filtering`.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Filtering {
    #[default]
    None = 0,
    Nearest = 1,
    Linear = 2,
}

impl Filtering {
    /// Converts a raw discriminant back into [`Filtering`].
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::None),
            1 => Some(Self::Nearest),
            2 => Some(Self::Linear),
            _ => None,
        }
    }
}

impl TryFrom<u8> for Filtering {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        Self::from_u8(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid Filtering discriminant: {value}"))
        })
    }
}

/// Texture anisotropy level mirroring `QSGTexture::AnisotropyLevel` and
/// `TextureProviderIndirection::_AnisotropyLevel`.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AnisotropyLevel {
    #[default]
    AnisotropyNone = 0,
    Anisotropy2x = 1,
    Anisotropy4x = 2,
    Anisotropy8x = 3,
    Anisotropy16x = 4,
}

impl AnisotropyLevel {
    /// Converts a raw discriminant back into [`AnisotropyLevel`].
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::AnisotropyNone),
            1 => Some(Self::Anisotropy2x),
            2 => Some(Self::Anisotropy4x),
            3 => Some(Self::Anisotropy8x),
            4 => Some(Self::Anisotropy16x),
            _ => None,
        }
    }
}

impl TryFrom<u8> for AnisotropyLevel {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        Self::from_u8(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid AnisotropyLevel discriminant: {value}"))
        })
    }
}

/// Type alias matching QML-exposed `TextureProviderIndirection::_WrapMode`.
pub type IndirectionWrapMode = WrapMode;
/// Type alias matching QML-exposed `TextureProviderIndirection::_Filtering`.
pub type IndirectionFiltering = Filtering;
/// Type alias matching QML-exposed `TextureProviderIndirection::_AnisotropyLevel`.
pub type IndirectionAnisotropyLevel = AnisotropyLevel;

/// Sampler state associated with a scene-graph texture or texture view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct TextureSamplerState {
    pub filtering: Filtering,
    pub mipmap_filtering: Filtering,
    pub anisotropy_level: AnisotropyLevel,
    pub horizontal_wrap_mode: WrapMode,
    pub vertical_wrap_mode: WrapMode,
}

/// Scene-graph texture interface mirroring `QSGTexture`.
pub trait QsgTexture: Send + Sync {
    /// Returns a sorting/batching key for this texture.
    fn comparison_key(&self) -> i64;

    /// Returns the texture dimensions in pixels.
    fn texture_size(&self) -> Size;

    /// Returns `true` if the texture contains an alpha channel.
    fn has_alpha_channel(&self) -> bool;

    /// Returns `true` if the texture has mipmaps.
    fn has_mipmaps(&self) -> bool;

    /// Returns the normalized `[0, 1]` sub-rectangle within the underlying texture.
    fn normalized_texture_sub_rect(&self) -> RectF;

    /// Returns `true` if the texture resides inside a texture atlas.
    fn is_atlas_texture(&self) -> bool {
        false
    }

    /// Returns a standalone detached texture if this texture is in an atlas.
    fn removed_from_atlas(&self) -> Option<Arc<dyn QsgTexture>> {
        None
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
        AnisotropyLevel::AnisotropyNone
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

/// Thread-safe signal hub supporting snapshot emission without holding locks across callbacks.
struct SignalList<T: ?Sized> {
    next_id: AtomicU64,
    emit_count: AtomicUsize,
    entries: Mutex<Vec<(u64, Arc<T>)>>,
}

impl<T: ?Sized> Default for SignalList<T> {
    fn default() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            emit_count: AtomicUsize::new(0),
            entries: Mutex::new(Vec::new()),
        }
    }
}

impl<T: ?Sized> SignalList<T> {
    fn connect(&self, cb: Arc<T>) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.push((id, cb));
        id
    }

    fn disconnect(&self, id: u64) -> bool {
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let before = guard.len();
        guard.retain(|(entry_id, _)| *entry_id != id);
        guard.len() != before
    }

    fn clear(&self) {
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.clear();
    }

    fn snapshot(&self) -> Vec<Arc<T>> {
        self.emit_count.fetch_add(1, Ordering::AcqRel);
        let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.iter().map(|(_, cb)| Arc::clone(cb)).collect()
    }

    fn count(&self) -> usize {
        self.emit_count.load(Ordering::Acquire)
    }
}

type VoidSignal = SignalList<dyn Fn() + Send + Sync>;

/// Scene-graph texture provider interface mirroring `QSGTextureProvider`.
pub trait QsgTextureProvider: Send + Sync {
    /// Returns the currently provided texture, if any.
    fn texture(&self) -> Option<Arc<dyn QsgTexture>>;

    /// Registers a callback invoked when `textureChanged()` is emitted.
    /// Returns a subscription identifier for [`Self::unsubscribe_texture_changed`].
    fn subscribe_texture_changed(&self, cb: Arc<dyn Fn() + Send + Sync>) -> u64;

    /// Unregisters a previously registered `textureChanged()` callback.
    fn unsubscribe_texture_changed(&self, id: u64) -> bool;
}

/// Qt Quick item interface mirroring the `QQuickItem` contract required by
/// [`TextureProviderIndirection`].
pub trait QuickItem: Send + Sync {
    /// Returns `true` if this item provides a scene-graph texture (`QQuickItem::isTextureProvider`).
    fn is_texture_provider(&self) -> bool;

    /// Returns this item's texture provider (`QQuickItem::textureProvider`).
    fn texture_provider(&self) -> Option<Arc<dyn QsgTextureProvider>>;

    /// Returns whether the item defaults to smooth (linear) filtering (`QQuickItem::smooth`).
    fn smooth(&self) -> bool {
        true
    }
}

#[derive(Default)]
struct ViewInner {
    texture: Option<Arc<dyn QsgTexture>>,
    state: TextureSamplerState,
}

#[derive(Default)]
struct ViewRectState {
    rect: Rect,
    normal_rect: Option<RectF>,
}

/// Sub-rectangle view wrapper modeling `QSGTextureView` (`util/qsgtextureview.hpp`).
pub struct QsgTextureView {
    inner: RwLock<ViewInner>,
    rect_state: Mutex<ViewRectState>,
    detach_from_atlas_pending: AtomicBool,
    update_requested: VoidSignal,
}

impl Default for QsgTextureView {
    fn default() -> Self {
        Self::new()
    }
}

impl QsgTextureView {
    /// Creates an empty texture view.
    pub fn new() -> Self {
        Self {
            inner: RwLock::new(ViewInner::default()),
            rect_state: Mutex::new(ViewRectState::default()),
            detach_from_atlas_pending: AtomicBool::new(false),
            update_requested: VoidSignal::default(),
        }
    }

    /// Returns the currently attached target texture, if any.
    pub fn texture(&self) -> Option<Arc<dyn QsgTexture>> {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .texture
            .clone()
    }

    /// Sets or clears the target texture and synchronizes inherited sampler state.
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
            let mut rect_guard = self.rect_state.lock().unwrap_or_else(|e| e.into_inner());
            Self::recompute_normal_rect(&mut rect_guard, tex.as_ref());
        } else {
            let mut rect_guard = self.rect_state.lock().unwrap_or_else(|e| e.into_inner());
            rect_guard.normal_rect = None;
        }

        self.emit_update_requested();
    }

    /// Synchronizes sampler state from the attached target texture (`resetState`).
    pub fn reset_state(&self) -> bool {
        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        let Some(tex) = guard.texture.as_ref().map(Arc::clone) else {
            return false;
        };

        let mut changed = false;

        let filtering = tex.filtering();
        if guard.state.filtering != filtering {
            guard.state.filtering = filtering;
            changed = true;
        }

        let mipmap_filtering = if tex.has_mipmaps() {
            tex.mipmap_filtering()
        } else {
            Filtering::None
        };
        if guard.state.mipmap_filtering != mipmap_filtering {
            guard.state.mipmap_filtering = mipmap_filtering;
            changed = true;
        }

        let anisotropy = tex.anisotropy_level();
        if guard.state.anisotropy_level != anisotropy {
            guard.state.anisotropy_level = anisotropy;
            changed = true;
        }

        let h_wrap = tex.horizontal_wrap_mode();
        if guard.state.horizontal_wrap_mode != h_wrap {
            guard.state.horizontal_wrap_mode = h_wrap;
            changed = true;
        }

        let v_wrap = tex.vertical_wrap_mode();
        if guard.state.vertical_wrap_mode != v_wrap {
            guard.state.vertical_wrap_mode = v_wrap;
            changed = true;
        }

        changed
    }

    /// Returns the view's current sub-rectangle.
    pub fn rect(&self) -> Rect {
        self.rect_state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .rect
    }

    /// Sets the view's sub-rectangle and emits `updateRequested` when a target texture is attached.
    pub fn set_rect(&self, rect: Rect) {
        let tex = self.texture();
        let emit = {
            let mut guard = self.rect_state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.rect == rect {
                return;
            }
            guard.rect = rect;
            if let Some(ref t) = tex {
                if guard.rect.is_valid() {
                    Self::recompute_normal_rect(&mut guard, t.as_ref());
                } else {
                    guard.normal_rect = None;
                }
                true
            } else {
                guard.normal_rect = None;
                false
            }
        };

        if emit {
            self.emit_update_requested();
        }
    }

    /// Requests detachment from an atlas on the next commit/update pass.
    pub fn request_detach_from_atlas(&self) {
        self.detach_from_atlas_pending.store(true, Ordering::Release);
    }

    /// Returns `true` if atlas detachment has been requested and not yet consumed.
    pub fn is_detach_from_atlas_pending(&self) -> bool {
        self.detach_from_atlas_pending.load(Ordering::Acquire)
    }

    /// Applies any pending atlas detachment when the target texture resides in an atlas.
    pub fn apply_pending_detach_from_atlas(&self) -> bool {
        if !self
            .detach_from_atlas_pending
            .swap(false, Ordering::AcqRel)
        {
            return false;
        }
        let Some(tex) = self.texture() else {
            return false;
        };
        if !tex.is_atlas_texture() {
            return false;
        }
        if let Some(detached) = tex.removed_from_atlas() {
            self.set_texture(Some(detached));
            return true;
        }
        false
    }

    /// Sets the texture filtering mode.
    pub fn set_filtering(&self, filter: Filtering) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .state
            .filtering = filter;
    }

    /// Sets the mipmap filtering mode.
    pub fn set_mipmap_filtering(&self, filter: Filtering) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .state
            .mipmap_filtering = filter;
    }

    /// Sets the anisotropy level.
    pub fn set_anisotropy_level(&self, level: AnisotropyLevel) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .state
            .anisotropy_level = level;
    }

    /// Sets the horizontal wrap mode.
    pub fn set_horizontal_wrap_mode(&self, wrap: WrapMode) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .state
            .horizontal_wrap_mode = wrap;
    }

    /// Sets the vertical wrap mode.
    pub fn set_vertical_wrap_mode(&self, wrap: WrapMode) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .state
            .vertical_wrap_mode = wrap;
    }

    /// Returns a snapshot of the sampler state.
    pub fn sampler_state(&self) -> TextureSamplerState {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .state
    }

    fn subscribe_update_requested(&self, cb: Arc<dyn Fn() + Send + Sync>) -> u64 {
        self.update_requested.connect(cb)
    }

    fn emit_update_requested(&self) {
        for cb in self.update_requested.snapshot() {
            cb();
        }
    }

    fn recompute_normal_rect(guard: &mut ViewRectState, tex: &dyn QsgTexture) {
        if !guard.rect.is_valid() {
            guard.normal_rect = None;
            return;
        }
        let size = tex.texture_size();
        if size.is_positive() {
            guard.normal_rect = Some(RectF::new(
                guard.rect.x as f64 / size.width as f64,
                guard.rect.y as f64 / size.height as f64,
                guard.rect.width as f64 / size.width as f64,
                guard.rect.height as f64 / size.height as f64,
            ));
        } else {
            guard.normal_rect = None;
        }
    }
}

impl QsgTexture for QsgTextureView {
    fn comparison_key(&self) -> i64 {
        self.texture().map(|t| t.comparison_key()).unwrap_or(0)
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
        if guard.normal_rect.is_none() && guard.rect.is_valid() {
            Self::recompute_normal_rect(&mut guard, tex.as_ref());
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

    fn removed_from_atlas(&self) -> Option<Arc<dyn QsgTexture>> {
        let tex = self.texture()?;
        let detached = tex.removed_from_atlas()?;
        self.set_texture(Some(Arc::clone(&detached)));
        Some(detached)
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

struct ProviderSubscription {
    provider: Arc<dyn QsgTextureProvider>,
    subscription_id: u64,
}

/// Pure-Rust port of `QSGTextureViewProvider` (`modules/gui/qt/util/textureproviderindirection.hpp`).
///
/// Wraps an upstream [`QsgTextureProvider`] and exposes its texture through an
/// internal [`QsgTextureView`] with independent rectangle cropping, sampler
/// overrides, and atlas-detachment requests.
pub struct QsgTextureViewProvider {
    texture_view: Arc<QsgTextureView>,
    source_provider: Mutex<Option<ProviderSubscription>>,
    texture_changed: Arc<VoidSignal>,
    _view_update_sub: u64,
}

impl Default for QsgTextureViewProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl QsgTextureViewProvider {
    /// Creates a new `QSGTextureViewProvider` and wires `QSGTextureView::updateRequested`
    /// to `QSGTextureProvider::textureChanged`.
    pub fn new() -> Self {
        let texture_view = Arc::new(QsgTextureView::new());
        let texture_changed = Arc::new(VoidSignal::default());
        let signal_ref = Arc::clone(&texture_changed);
        let view_update_sub = texture_view.subscribe_update_requested(Arc::new(move || {
            for cb in signal_ref.snapshot() {
                cb();
            }
        }));

        Self {
            texture_view,
            source_provider: Mutex::new(None),
            texture_changed,
            _view_update_sub: view_update_sub,
        }
    }

    /// Returns a reference to the internal [`QsgTextureView`].
    pub fn texture_view(&self) -> &Arc<QsgTextureView> {
        &self.texture_view
    }

    /// Returns the proxied [`QsgTexture`] when both a source texture provider and
    /// a target texture are present (`QSGTextureViewProvider::texture`).
    pub fn texture(&self) -> Option<Arc<dyn QsgTexture>> {
        let has_provider = self
            .source_provider
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some();
        if has_provider && self.texture_view.texture().is_some() {
            Some(Arc::clone(&self.texture_view) as Arc<dyn QsgTexture>)
        } else {
            None
        }
    }

    /// Sets or clears the upstream [`QsgTextureProvider`] (`setTextureProvider`).
    ///
    /// Disconnects any previous provider's `textureChanged` listener, connects the
    /// new provider's `textureChanged` signal to [`Self::adjust_texture`], and
    /// synchronizes immediately.
    pub fn set_texture_provider(&self, texture_provider: Option<Arc<dyn QsgTextureProvider>>) {
        let old_sub = {
            let mut guard = self
                .source_provider
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let same = match (&*guard, &texture_provider) {
                (Some(existing), Some(incoming)) => Arc::ptr_eq(&existing.provider, incoming),
                (None, None) => true,
                _ => false,
            };
            if same {
                return;
            }
            guard.take()
        };

        if let Some(prev) = old_sub {
            prev.provider
                .unsubscribe_texture_changed(prev.subscription_id);
        }

        if let Some(provider) = texture_provider {
            let view_weak = Arc::downgrade(&self.texture_view);
            let provider_weak = Arc::downgrade(&provider);
            let sub_id = provider.subscribe_texture_changed(Arc::new(move || {
                if let (Some(view), Some(prov)) = (view_weak.upgrade(), provider_weak.upgrade()) {
                    view.set_texture(prov.texture());
                }
            }));

            let mut guard = self
                .source_provider
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            *guard = Some(ProviderSubscription {
                provider,
                subscription_id: sub_id,
            });
        }

        self.adjust_texture();
    }

    /// Synchronizes the internal `QsgTextureView` target texture with the current
    /// upstream provider (`adjustTexture`).
    pub fn adjust_texture(&self) {
        let tex = {
            let guard = self
                .source_provider
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            guard.as_ref().and_then(|sub| sub.provider.texture())
        };
        // `QsgTextureView::set_texture` triggers `updateRequested` -> `textureChanged` implicitly.
        self.texture_view.set_texture(tex);
    }

    /// Sets the cropped pixel sub-rectangle on the underlying view (`setRect`).
    pub fn set_rect(&self, rect: Rect) {
        self.texture_view.set_rect(rect);
    }

    /// Sets mipmap filtering on the underlying view (`setMipmapFiltering`).
    ///
    /// Preserves VLC's OpenGL compatibility guard: if `filter != Filtering::None`
    /// and a target texture is attached without mipmaps, the change is ignored.
    pub fn set_mipmap_filtering(&self, filter: Filtering) {
        if self.texture_view.mipmap_filtering() == filter {
            return;
        }

        if filter != Filtering::None {
            if let Some(target) = self.texture_view.texture() {
                if !target.has_mipmaps() {
                    return;
                }
            }
        }

        self.texture_view.set_mipmap_filtering(filter);
        self.emit_texture_changed();
    }

    /// Sets texture filtering on the underlying view (`setFiltering`).
    pub fn set_filtering(&self, filter: Filtering) {
        if self.texture_view.filtering() == filter {
            return;
        }
        self.texture_view.set_filtering(filter);
        self.emit_texture_changed();
    }

    /// Sets anisotropic filtering level on the underlying view (`setAnisotropyLevel`).
    pub fn set_anisotropy_level(&self, level: AnisotropyLevel) {
        if self.texture_view.anisotropy_level() == level {
            return;
        }
        self.texture_view.set_anisotropy_level(level);
        self.emit_texture_changed();
    }

    /// Sets horizontal wrap mode on the underlying view (`setHorizontalWrapMode`).
    pub fn set_horizontal_wrap_mode(&self, hwrap: WrapMode) {
        if self.texture_view.horizontal_wrap_mode() == hwrap {
            return;
        }
        self.texture_view.set_horizontal_wrap_mode(hwrap);
        self.emit_texture_changed();
    }

    /// Sets vertical wrap mode on the underlying view (`setVerticalWrapMode`).
    pub fn set_vertical_wrap_mode(&self, vwrap: WrapMode) {
        if self.texture_view.vertical_wrap_mode() == vwrap {
            return;
        }
        self.texture_view.set_vertical_wrap_mode(vwrap);
        self.emit_texture_changed();
    }

    /// Requests detaching the target texture from any texture atlas (`requestDetachFromAtlas`).
    pub fn request_detach_from_atlas(&self) {
        self.texture_view.request_detach_from_atlas();
    }

    /// Returns the number of times `textureChanged()` has been emitted.
    pub fn texture_changed_count(&self) -> usize {
        self.texture_changed.count()
    }

    fn emit_texture_changed(&self) {
        for cb in self.texture_changed.snapshot() {
            cb();
        }
    }
}

impl Drop for QsgTextureViewProvider {
    fn drop(&mut self) {
        if let Some(sub) = self
            .source_provider
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            sub.provider
                .unsubscribe_texture_changed(sub.subscription_id);
        }
        self.texture_changed.clear();
    }
}

impl QsgTextureProvider for QsgTextureViewProvider {
    fn texture(&self) -> Option<Arc<dyn QsgTexture>> {
        QsgTextureViewProvider::texture(self)
    }

    fn subscribe_texture_changed(&self, cb: Arc<dyn Fn() + Send + Sync>) -> u64 {
        self.texture_changed.connect(cb)
    }

    fn unsubscribe_texture_changed(&self, id: u64) -> bool {
        self.texture_changed.disconnect(id)
    }
}

type SourceCallback = dyn Fn(Option<&Arc<dyn QuickItem>>) + Send + Sync;
type RectCallback = dyn Fn(Rect) + Send + Sync;
type AnisotropyCallback = dyn Fn(AnisotropyLevel) + Send + Sync;
type FilteringCallback = dyn Fn(Filtering) + Send + Sync;
type WrapModeCallback = dyn Fn(WrapMode) + Send + Sync;
type BoolCallback = dyn Fn(bool) + Send + Sync;

struct IndirectionInner {
    parent: Mutex<Option<Weak<dyn QuickItem>>>,
    source: Mutex<Option<Weak<dyn QuickItem>>>,
    rect: Mutex<Rect>,
    texture_provider: Mutex<Option<Arc<QsgTextureViewProvider>>>,

    smooth: AtomicBool,
    anisotropy_level: AtomicU8,
    filtering: AtomicU8,
    horizontal_wrap_mode: AtomicU8,
    vertical_wrap_mode: AtomicU8,
    mipmap_filtering: AtomicU8,
    detach_atlas_textures: AtomicBool,

    source_changed: SignalList<SourceCallback>,
    rect_changed: SignalList<RectCallback>,
    anisotropy_level_changed: SignalList<AnisotropyCallback>,
    filtering_changed: SignalList<FilteringCallback>,
    mipmap_filtering_changed: SignalList<FilteringCallback>,
    horizontal_wrap_mode_changed: SignalList<WrapModeCallback>,
    vertical_wrap_mode_changed: SignalList<WrapModeCallback>,
    detach_atlas_textures_changed: SignalList<BoolCallback>,
}

impl IndirectionInner {
    fn new(parent: Option<Weak<dyn QuickItem>>, smooth: bool) -> Self {
        let initial_filtering = if smooth {
            Filtering::Linear
        } else {
            Filtering::Nearest
        };

        Self {
            parent: Mutex::new(parent),
            source: Mutex::new(None),
            rect: Mutex::new(Rect::default()),
            texture_provider: Mutex::new(None),
            smooth: AtomicBool::new(smooth),
            anisotropy_level: AtomicU8::new(AnisotropyLevel::AnisotropyNone as u8),
            filtering: AtomicU8::new(initial_filtering as u8),
            horizontal_wrap_mode: AtomicU8::new(WrapMode::ClampToEdge as u8),
            vertical_wrap_mode: AtomicU8::new(WrapMode::ClampToEdge as u8),
            // Enable mipmap filtering by default when the target texture supports mipmaps.
            mipmap_filtering: AtomicU8::new(Filtering::Linear as u8),
            detach_atlas_textures: AtomicBool::new(false),
            source_changed: SignalList::default(),
            rect_changed: SignalList::default(),
            anisotropy_level_changed: SignalList::default(),
            filtering_changed: SignalList::default(),
            mipmap_filtering_changed: SignalList::default(),
            horizontal_wrap_mode_changed: SignalList::default(),
            vertical_wrap_mode_changed: SignalList::default(),
            detach_atlas_textures_changed: SignalList::default(),
        }
    }

    fn filtering(&self) -> Filtering {
        Filtering::from_u8(self.filtering.load(Ordering::Acquire)).unwrap_or(Filtering::Linear)
    }

    fn mipmap_filtering(&self) -> Filtering {
        Filtering::from_u8(self.mipmap_filtering.load(Ordering::Acquire))
            .unwrap_or(Filtering::Linear)
    }

    fn anisotropy_level(&self) -> AnisotropyLevel {
        AnisotropyLevel::from_u8(self.anisotropy_level.load(Ordering::Acquire))
            .unwrap_or(AnisotropyLevel::AnisotropyNone)
    }

    fn horizontal_wrap_mode(&self) -> WrapMode {
        WrapMode::from_u8(self.horizontal_wrap_mode.load(Ordering::Acquire))
            .unwrap_or(WrapMode::ClampToEdge)
    }

    fn vertical_wrap_mode(&self) -> WrapMode {
        WrapMode::from_u8(self.vertical_wrap_mode.load(Ordering::Acquire))
            .unwrap_or(WrapMode::ClampToEdge)
    }

    fn detach_atlas_textures(&self) -> bool {
        self.detach_atlas_textures.load(Ordering::Acquire)
    }

    fn synchronize_provider_state(&self, provider: &QsgTextureViewProvider) {
        provider.set_filtering(self.filtering());
        provider.set_mipmap_filtering(self.mipmap_filtering());
        provider.set_anisotropy_level(self.anisotropy_level());
        provider.set_horizontal_wrap_mode(self.horizontal_wrap_mode());
        provider.set_vertical_wrap_mode(self.vertical_wrap_mode());

        if self.detach_atlas_textures() {
            provider.request_detach_from_atlas();
        }
    }

    fn adjust_provider_source(
        provider: &QsgTextureViewProvider,
        source: Option<&Arc<dyn QuickItem>>,
    ) {
        if let Some(src) = source {
            if src.is_texture_provider() {
                provider.set_texture_provider(src.texture_provider());
            } else {
                provider.set_texture_provider(None);
            }
        } else {
            provider.set_texture_provider(None);
        }
    }
}

/// Pure-Rust port of `TextureProviderIndirection`
/// (`modules/gui/qt/util/textureproviderindirection.hpp`).
///
/// Acts as a texture-provider `QQuickItem` proxy over a `source` item, exposing
/// independent sub-rectangle cropping (`texture_sub_rect`), atlas detachment
/// (`detach_atlas_textures`), and sampler configuration without mutating the
/// source texture provider directly.
pub struct TextureProviderIndirection {
    inner: Arc<IndirectionInner>,
}

impl Default for TextureProviderIndirection {
    fn default() -> Self {
        Self::new()
    }
}

impl TextureProviderIndirection {
    /// Wrap mode constants synchronized with `QSGTexture::WrapMode`.
    pub const REPEAT: WrapMode = WrapMode::Repeat;
    pub const CLAMP_TO_EDGE: WrapMode = WrapMode::ClampToEdge;
    pub const MIRRORED_REPEAT: WrapMode = WrapMode::MirroredRepeat;

    /// Filtering constants synchronized with `QSGTexture::Filtering`.
    pub const FILTERING_NONE: Filtering = Filtering::None;
    pub const NEAREST: Filtering = Filtering::Nearest;
    pub const LINEAR: Filtering = Filtering::Linear;

    /// Anisotropy constants synchronized with `QSGTexture::AnisotropyLevel`.
    pub const ANISOTROPY_NONE: AnisotropyLevel = AnisotropyLevel::AnisotropyNone;
    pub const ANISOTROPY_2X: AnisotropyLevel = AnisotropyLevel::Anisotropy2x;
    pub const ANISOTROPY_4X: AnisotropyLevel = AnisotropyLevel::Anisotropy4x;
    pub const ANISOTROPY_8X: AnisotropyLevel = AnisotropyLevel::Anisotropy8x;
    pub const ANISOTROPY_16X: AnisotropyLevel = AnisotropyLevel::Anisotropy16x;

    /// Creates a new `TextureProviderIndirection` with `smooth = true` and no parent.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(IndirectionInner::new(None, true)),
        }
    }

    /// Creates a new `TextureProviderIndirection` with an optional parent item and
    /// `smooth` hint (`m_filtering = smooth ? Linear : Nearest`).
    pub fn with_parent_and_smooth(
        parent: Option<Weak<dyn QuickItem>>,
        smooth: bool,
    ) -> Self {
        Self {
            inner: Arc::new(IndirectionInner::new(parent, smooth)),
        }
    }

    /// Returns the parent item if still alive.
    pub fn parent_item(&self) -> Option<Arc<dyn QuickItem>> {
        self.inner
            .parent
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .and_then(Weak::upgrade)
    }

    /// Returns whether `smooth` was enabled on this item.
    pub fn smooth(&self) -> bool {
        self.inner.smooth.load(Ordering::Acquire)
    }

    /// Returns `true` (`TextureProviderIndirection::isTextureProvider`).
    pub fn is_texture_provider(&self) -> bool {
        true
    }

    /// Returns whether the internal [`QsgTextureViewProvider`] has been lazily created.
    pub fn has_texture_provider(&self) -> bool {
        self.inner
            .texture_provider
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }

    /// Lazily initializes and returns the [`QsgTextureViewProvider`]
    /// (`TextureProviderIndirection::textureProvider`).
    pub fn texture_provider(&self) -> Arc<QsgTextureViewProvider> {
        {
            let guard = self
                .inner
                .texture_provider
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(ref existing) = *guard {
                return Arc::clone(existing);
            }
        }

        let provider = Arc::new(QsgTextureViewProvider::new());

        // Wire property signals to the lazily constructed provider.
        {
            let prov_weak = Arc::downgrade(&provider);
            self.inner.source_changed.connect(Arc::new(move |src| {
                if let Some(p) = prov_weak.upgrade() {
                    IndirectionInner::adjust_provider_source(&p, src);
                }
            }));
        }
        {
            let prov_weak = Arc::downgrade(&provider);
            self.inner.rect_changed.connect(Arc::new(move |rect| {
                if let Some(p) = prov_weak.upgrade() {
                    p.set_rect(rect);
                }
            }));
        }
        {
            let prov_weak = Arc::downgrade(&provider);
            self.inner
                .filtering_changed
                .connect(Arc::new(move |filter| {
                    if let Some(p) = prov_weak.upgrade() {
                        p.set_filtering(filter);
                    }
                }));
        }
        {
            let prov_weak = Arc::downgrade(&provider);
            self.inner
                .mipmap_filtering_changed
                .connect(Arc::new(move |filter| {
                    if let Some(p) = prov_weak.upgrade() {
                        p.set_mipmap_filtering(filter);
                    }
                }));
        }
        {
            let prov_weak = Arc::downgrade(&provider);
            self.inner
                .anisotropy_level_changed
                .connect(Arc::new(move |level| {
                    if let Some(p) = prov_weak.upgrade() {
                        p.set_anisotropy_level(level);
                    }
                }));
        }
        {
            let prov_weak = Arc::downgrade(&provider);
            self.inner
                .horizontal_wrap_mode_changed
                .connect(Arc::new(move |mode| {
                    if let Some(p) = prov_weak.upgrade() {
                        p.set_horizontal_wrap_mode(mode);
                    }
                }));
        }
        {
            let prov_weak = Arc::downgrade(&provider);
            self.inner
                .vertical_wrap_mode_changed
                .connect(Arc::new(move |mode| {
                    if let Some(p) = prov_weak.upgrade() {
                        p.set_vertical_wrap_mode(mode);
                    }
                }));
        }
        {
            let prov_weak = Arc::downgrade(&provider);
            self.inner
                .detach_atlas_textures_changed
                .connect(Arc::new(move |detach| {
                    if detach {
                        if let Some(p) = prov_weak.upgrade() {
                            p.request_detach_from_atlas();
                        }
                    }
                }));
        }

        // Re-synchronize sampler state whenever the provider's texture changes.
        {
            let inner_weak = Arc::downgrade(&self.inner);
            let prov_weak = Arc::downgrade(&provider);
            provider.subscribe_texture_changed(Arc::new(move || {
                if let (Some(inner), Some(p)) = (inner_weak.upgrade(), prov_weak.upgrade()) {
                    inner.synchronize_provider_state(&p);
                }
            }));
        }

        // Store the provider (guarding against concurrent initialization).
        let provider = {
            let mut guard = self
                .inner
                .texture_provider
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(ref existing) = *guard {
                return Arc::clone(existing);
            }
            *guard = Some(Arc::clone(&provider));
            provider
        };

        // Initial adjustments matching TextureProviderIndirection::textureProvider().
        let src = self.source();
        IndirectionInner::adjust_provider_source(&provider, src.as_ref());
        let rect = self.texture_sub_rect();
        if rect.is_valid() {
            provider.set_rect(rect);
        }
        self.inner.synchronize_provider_state(&provider);

        provider
    }

    /// Returns the currently assigned source item if still alive.
    pub fn source(&self) -> Option<Arc<dyn QuickItem>> {
        self.inner
            .source
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .and_then(Weak::upgrade)
    }

    /// Sets or clears the `source` item.
    ///
    /// Upstream contract: `source` must be a texture provider (`is_texture_provider()`);
    /// if the source's inner texture provider changes, re-setting `source` triggers
    /// `sourceChanged` to rebind the provider.
    pub fn set_source(&self, source: Option<Arc<dyn QuickItem>>) -> VlcResult<()> {
        if let Some(ref item) = source {
            if !item.is_texture_provider() {
                return Err(VlcError::InvalidArg(
                    "TextureProviderIndirection source item is not a texture provider".into(),
                ));
            }
        }

        {
            let mut guard = self.inner.source.lock().unwrap_or_else(|e| e.into_inner());
            *guard = source.as_ref().map(Arc::downgrade);
        }

        for cb in self.inner.source_changed.snapshot() {
            cb(source.as_ref());
        }
        Ok(())
    }

    /// Returns the configured `textureSubRect`.
    pub fn texture_sub_rect(&self) -> Rect {
        *self.inner.rect.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Sets `textureSubRect` and emits `rectChanged`.
    pub fn set_texture_sub_rect(&self, rect: Rect) {
        {
            let mut guard = self.inner.rect.lock().unwrap_or_else(|e| e.into_inner());
            if *guard == rect {
                return;
            }
            *guard = rect;
        }
        for cb in self.inner.rect_changed.snapshot() {
            cb(rect);
        }
    }

    /// Resets `textureSubRect` to null/default and emits `rectChanged` (`resetTextureSubRect`).
    pub fn reset_texture_sub_rect(&self) {
        let empty = Rect::default();
        {
            let mut guard = self.inner.rect.lock().unwrap_or_else(|e| e.into_inner());
            *guard = empty;
        }
        for cb in self.inner.rect_changed.snapshot() {
            cb(empty);
        }
    }

    /// Returns `detachAtlasTextures`.
    pub fn detach_atlas_textures(&self) -> bool {
        self.inner.detach_atlas_textures()
    }

    /// Sets `detachAtlasTextures` and emits `detachAtlasTexturesChanged`.
    pub fn set_detach_atlas_textures(&self, detach: bool) {
        let prev = self
            .inner
            .detach_atlas_textures
            .swap(detach, Ordering::AcqRel);
        if prev == detach {
            return;
        }
        for cb in self.inner.detach_atlas_textures_changed.snapshot() {
            cb(detach);
        }
    }

    /// Returns `anisotropyLevel`.
    pub fn anisotropy_level(&self) -> AnisotropyLevel {
        self.inner.anisotropy_level()
    }

    /// Sets `anisotropyLevel` and emits `anisotropyLevelChanged`.
    pub fn set_anisotropy_level(&self, level: AnisotropyLevel) {
        let prev = self
            .inner
            .anisotropy_level
            .swap(level as u8, Ordering::AcqRel);
        if prev == level as u8 {
            return;
        }
        for cb in self.inner.anisotropy_level_changed.snapshot() {
            cb(level);
        }
    }

    /// Returns `horizontalWrapMode`.
    pub fn horizontal_wrap_mode(&self) -> WrapMode {
        self.inner.horizontal_wrap_mode()
    }

    /// Sets `horizontalWrapMode` and emits `horizontalWrapModeChanged`.
    pub fn set_horizontal_wrap_mode(&self, mode: WrapMode) {
        let prev = self
            .inner
            .horizontal_wrap_mode
            .swap(mode as u8, Ordering::AcqRel);
        if prev == mode as u8 {
            return;
        }
        for cb in self.inner.horizontal_wrap_mode_changed.snapshot() {
            cb(mode);
        }
    }

    /// Returns `verticalWrapMode`.
    pub fn vertical_wrap_mode(&self) -> WrapMode {
        self.inner.vertical_wrap_mode()
    }

    /// Sets `verticalWrapMode` and emits `verticalWrapModeChanged`.
    pub fn set_vertical_wrap_mode(&self, mode: WrapMode) {
        let prev = self
            .inner
            .vertical_wrap_mode
            .swap(mode as u8, Ordering::AcqRel);
        if prev == mode as u8 {
            return;
        }
        for cb in self.inner.vertical_wrap_mode_changed.snapshot() {
            cb(mode);
        }
    }

    /// Returns `filtering`.
    pub fn filtering(&self) -> Filtering {
        self.inner.filtering()
    }

    /// Sets `filtering` and emits `filteringChanged`.
    pub fn set_filtering(&self, filtering: Filtering) {
        let prev = self
            .inner
            .filtering
            .swap(filtering as u8, Ordering::AcqRel);
        if prev == filtering as u8 {
            return;
        }
        for cb in self.inner.filtering_changed.snapshot() {
            cb(filtering);
        }
    }

    /// Returns `mipmapFiltering`.
    pub fn mipmap_filtering(&self) -> Filtering {
        self.inner.mipmap_filtering()
    }

    /// Sets `mipmapFiltering` and emits `mipmapFilteringChanged`.
    pub fn set_mipmap_filtering(&self, filtering: Filtering) {
        let prev = self
            .inner
            .mipmap_filtering
            .swap(filtering as u8, Ordering::AcqRel);
        if prev == filtering as u8 {
            return;
        }
        for cb in self.inner.mipmap_filtering_changed.snapshot() {
            cb(filtering);
        }
    }

    /// Scene-graph invalidation slot (`invalidateSceneGraph`).
    pub fn invalidate_scene_graph(&self) {
        let mut guard = self
            .inner
            .texture_provider
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        guard.take();
    }

    /// Releases graphics resources (`QQuickItem::releaseResources`).
    pub fn release_resources(&self) {
        let mut guard = self
            .inner
            .texture_provider
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        guard.take();
    }

    /// Subscribes to `sourceChanged`.
    pub fn on_source_changed(&self, cb: Arc<SourceCallback>) -> u64 {
        self.inner.source_changed.connect(cb)
    }

    /// Subscribes to `rectChanged`.
    pub fn on_rect_changed(&self, cb: Arc<RectCallback>) -> u64 {
        self.inner.rect_changed.connect(cb)
    }

    /// Subscribes to `anisotropyLevelChanged`.
    pub fn on_anisotropy_level_changed(&self, cb: Arc<AnisotropyCallback>) -> u64 {
        self.inner.anisotropy_level_changed.connect(cb)
    }

    /// Subscribes to `filteringChanged`.
    pub fn on_filtering_changed(&self, cb: Arc<FilteringCallback>) -> u64 {
        self.inner.filtering_changed.connect(cb)
    }

    /// Subscribes to `mipmapFilteringChanged`.
    pub fn on_mipmap_filtering_changed(&self, cb: Arc<FilteringCallback>) -> u64 {
        self.inner.mipmap_filtering_changed.connect(cb)
    }

    /// Subscribes to `horizontalWrapModeChanged`.
    pub fn on_horizontal_wrap_mode_changed(&self, cb: Arc<WrapModeCallback>) -> u64 {
        self.inner.horizontal_wrap_mode_changed.connect(cb)
    }

    /// Subscribes to `verticalWrapModeChanged`.
    pub fn on_vertical_wrap_mode_changed(&self, cb: Arc<WrapModeCallback>) -> u64 {
        self.inner.vertical_wrap_mode_changed.connect(cb)
    }

    /// Subscribes to `detachAtlasTexturesChanged`.
    pub fn on_detach_atlas_textures_changed(&self, cb: Arc<BoolCallback>) -> u64 {
        self.inner.detach_atlas_textures_changed.connect(cb)
    }
}

impl Drop for TextureProviderIndirection {
    fn drop(&mut self) {
        self.release_resources();
    }
}

impl QuickItem for TextureProviderIndirection {
    fn is_texture_provider(&self) -> bool {
        true
    }

    fn texture_provider(&self) -> Option<Arc<dyn QsgTextureProvider>> {
        Some(TextureProviderIndirection::texture_provider(self))
    }

    fn smooth(&self) -> bool {
        TextureProviderIndirection::smooth(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockTexture {
        key: i64,
        size: Size,
        mipmaps: bool,
        atlas: bool,
        sub_rect: RectF,
    }

    impl MockTexture {
        fn new(key: i64, width: i32, height: i32, mipmaps: bool) -> Arc<Self> {
            Arc::new(Self {
                key,
                size: Size::new(width, height),
                mipmaps,
                atlas: false,
                sub_rect: RectF::unit(),
            })
        }
    }

    impl QsgTexture for MockTexture {
        fn comparison_key(&self) -> i64 {
            self.key
        }

        fn texture_size(&self) -> Size {
            self.size
        }

        fn has_alpha_channel(&self) -> bool {
            true
        }

        fn has_mipmaps(&self) -> bool {
            self.mipmaps
        }

        fn normalized_texture_sub_rect(&self) -> RectF {
            self.sub_rect
        }

        fn is_atlas_texture(&self) -> bool {
            self.atlas
        }

        fn removed_from_atlas(&self) -> Option<Arc<dyn QsgTexture>> {
            if self.atlas {
                Some(Arc::new(Self {
                    key: self.key + 1000,
                    size: self.size,
                    mipmaps: self.mipmaps,
                    atlas: false,
                    sub_rect: RectF::unit(),
                }))
            } else {
                None
            }
        }
    }

    struct MockProvider {
        texture: Mutex<Option<Arc<dyn QsgTexture>>>,
        signals: VoidSignal,
    }

    impl MockProvider {
        fn new(texture: Option<Arc<dyn QsgTexture>>) -> Arc<Self> {
            Arc::new(Self {
                texture: Mutex::new(texture),
                signals: VoidSignal::default(),
            })
        }

        fn set_texture(&self, texture: Option<Arc<dyn QsgTexture>>) {
            *self.texture.lock().unwrap() = texture;
            for cb in self.signals.snapshot() {
                cb();
            }
        }
    }

    impl QsgTextureProvider for MockProvider {
        fn texture(&self) -> Option<Arc<dyn QsgTexture>> {
            self.texture.lock().unwrap().clone()
        }

        fn subscribe_texture_changed(&self, cb: Arc<dyn Fn() + Send + Sync>) -> u64 {
            self.signals.connect(cb)
        }

        fn unsubscribe_texture_changed(&self, id: u64) -> bool {
            self.signals.disconnect(id)
        }
    }

    struct MockQuickItem {
        is_provider: bool,
        provider: Mutex<Option<Arc<dyn QsgTextureProvider>>>,
    }

    impl MockQuickItem {
        fn new(is_provider: bool, provider: Option<Arc<dyn QsgTextureProvider>>) -> Arc<Self> {
            Arc::new(Self {
                is_provider,
                provider: Mutex::new(provider),
            })
        }

        fn replace_provider(&self, provider: Option<Arc<dyn QsgTextureProvider>>) {
            *self.provider.lock().unwrap() = provider;
        }
    }

    impl QuickItem for MockQuickItem {
        fn is_texture_provider(&self) -> bool {
            self.is_provider
        }

        fn texture_provider(&self) -> Option<Arc<dyn QsgTextureProvider>> {
            self.provider.lock().unwrap().clone()
        }
    }

    #[test]
    fn enum_discriminants_and_indirection_defaults_match_upstream() {
        assert_eq!(WrapMode::Repeat as u8, 0);
        assert_eq!(WrapMode::ClampToEdge as u8, 1);
        assert_eq!(WrapMode::MirroredRepeat as u8, 2);
        assert_eq!(WrapMode::try_from(2).unwrap(), WrapMode::MirroredRepeat);
        assert!(WrapMode::try_from(9).is_err());

        assert_eq!(Filtering::None as u8, 0);
        assert_eq!(Filtering::Nearest as u8, 1);
        assert_eq!(Filtering::Linear as u8, 2);
        assert_eq!(Filtering::try_from(1).unwrap(), Filtering::Nearest);
        assert!(Filtering::try_from(5).is_err());

        assert_eq!(AnisotropyLevel::AnisotropyNone as u8, 0);
        assert_eq!(AnisotropyLevel::Anisotropy16x as u8, 4);
        assert_eq!(
            AnisotropyLevel::try_from(3).unwrap(),
            AnisotropyLevel::Anisotropy8x
        );
        assert!(AnisotropyLevel::try_from(7).is_err());

        let smooth_item = TextureProviderIndirection::new();
        assert!(smooth_item.is_texture_provider());
        assert_eq!(smooth_item.filtering(), Filtering::Linear);
        assert_eq!(smooth_item.mipmap_filtering(), Filtering::Linear);
        assert_eq!(smooth_item.horizontal_wrap_mode(), WrapMode::ClampToEdge);
        assert_eq!(smooth_item.vertical_wrap_mode(), WrapMode::ClampToEdge);
        assert_eq!(
            smooth_item.anisotropy_level(),
            AnisotropyLevel::AnisotropyNone
        );
        assert!(!smooth_item.detach_atlas_textures());

        let crisp_item = TextureProviderIndirection::with_parent_and_smooth(None, false);
        assert_eq!(crisp_item.filtering(), Filtering::Nearest);
    }

    #[test]
    fn provider_mipmap_guard_and_texture_lifecycle() {
        let view_provider = QsgTextureViewProvider::new();
        assert!(view_provider.texture().is_none());

        let no_mipmap_tex = MockTexture::new(11, 256, 256, false);
        let upstream = MockProvider::new(Some(no_mipmap_tex));
        view_provider.set_texture_provider(Some(Arc::clone(&upstream) as Arc<dyn QsgTextureProvider>));

        let view_tex = view_provider.texture().expect("view texture should be present");
        assert_eq!(view_tex.comparison_key(), 11);

        // Mipmap filtering must be refused when target texture has no mipmaps.
        view_provider.set_mipmap_filtering(Filtering::Linear);
        assert_eq!(view_tex.mipmap_filtering(), Filtering::None);

        // Replace upstream texture with one that has mipmaps; mipmap filtering is now accepted.
        let mipmap_tex = MockTexture::new(22, 512, 512, true);
        upstream.set_texture(Some(mipmap_tex));
        assert_eq!(view_tex.comparison_key(), 22);

        view_provider.set_mipmap_filtering(Filtering::Linear);
        assert_eq!(view_tex.mipmap_filtering(), Filtering::Linear);

        // Clearing upstream texture yields None from QsgTextureViewProvider::texture().
        upstream.set_texture(None);
        assert!(view_provider.texture().is_none());
    }

    #[test]
    fn indirection_lazy_provider_sync_and_sub_rect() {
        let mut atlas_tex = MockTexture::new(7, 200, 100, true);
        Arc::get_mut(&mut atlas_tex).unwrap().atlas = true;
        let upstream = MockProvider::new(Some(atlas_tex));
        let source_item =
            MockQuickItem::new(true, Some(Arc::clone(&upstream) as Arc<dyn QsgTextureProvider>));

        let indirection = TextureProviderIndirection::new();
        indirection
            .set_source(Some(Arc::clone(&source_item) as Arc<dyn QuickItem>))
            .unwrap();
        indirection.set_texture_sub_rect(Rect::new(50, 25, 100, 50));
        indirection.set_horizontal_wrap_mode(WrapMode::Repeat);
        indirection.set_vertical_wrap_mode(WrapMode::MirroredRepeat);
        indirection.set_anisotropy_level(AnisotropyLevel::Anisotropy4x);
        indirection.set_detach_atlas_textures(true);

        assert!(!indirection.has_texture_provider());
        let provider = indirection.texture_provider();
        assert!(indirection.has_texture_provider());

        let tex = provider.texture().expect("indirection should expose texture");
        assert_eq!(tex.texture_size(), Size::new(100, 50));
        let norm = tex.normalized_texture_sub_rect();
        assert!((norm.x - 0.25).abs() < 1e-9);
        assert!((norm.y - 0.25).abs() < 1e-9);
        assert!((norm.width - 0.5).abs() < 1e-9);
        assert!((norm.height - 0.5).abs() < 1e-9);

        assert_eq!(tex.filtering(), Filtering::Linear);
        assert_eq!(tex.mipmap_filtering(), Filtering::Linear);
        assert_eq!(tex.horizontal_wrap_mode(), WrapMode::Repeat);
        assert_eq!(tex.vertical_wrap_mode(), WrapMode::MirroredRepeat);
        assert_eq!(tex.anisotropy_level(), AnisotropyLevel::Anisotropy4x);
        assert!(provider.texture_view().is_detach_from_atlas_pending());

        // Live property updates propagate to the active provider.
        indirection.set_filtering(Filtering::Nearest);
        assert_eq!(tex.filtering(), Filtering::Nearest);

        indirection.reset_texture_sub_rect();
        assert_eq!(tex.texture_size(), Size::new(200, 100));
        let reset_norm = tex.normalized_texture_sub_rect();
        assert_eq!(reset_norm, RectF::unit());
    }

    #[test]
    fn source_validation_rebind_and_cleanup() {
        let indirection = TextureProviderIndirection::new();

        let non_provider = MockQuickItem::new(false, None);
        let err = indirection
            .set_source(Some(non_provider as Arc<dyn QuickItem>))
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let prov1 = MockProvider::new(Some(MockTexture::new(1, 64, 64, false)));
        let prov2 = MockProvider::new(Some(MockTexture::new(2, 128, 128, false)));
        let source_item = MockQuickItem::new(true, Some(prov1 as Arc<dyn QsgTextureProvider>));

        indirection
            .set_source(Some(Arc::clone(&source_item) as Arc<dyn QuickItem>))
            .unwrap();
        let view_provider = indirection.texture_provider();
        assert_eq!(view_provider.texture().unwrap().comparison_key(), 1);

        // Upstream note: re-setting the same source rebinds when its internal provider changes.
        source_item.replace_provider(Some(prov2 as Arc<dyn QsgTextureProvider>));
        indirection
            .set_source(Some(Arc::clone(&source_item) as Arc<dyn QuickItem>))
            .unwrap();
        assert_eq!(view_provider.texture().unwrap().comparison_key(), 2);

        // Dropping the source clears weak references cleanly; scene-graph invalidation releases provider.
        drop(source_item);
        assert!(indirection.source().is_none());

        indirection.invalidate_scene_graph();
        assert!(!indirection.has_texture_provider());
    }
}
