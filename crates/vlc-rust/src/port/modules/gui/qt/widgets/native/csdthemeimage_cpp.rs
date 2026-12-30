//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/csdthemeimage.cpp`
//! (and its companion header `modules/gui/qt/widgets/native/csdthemeimage.hpp`).
//!
//! SPDX-License-Identifier: LGPL-2.1-or-later OR GPL-2.0-or-later
//! Upstream VLC authors and VideoLAN.

use crate::prelude::*;
use std::ops::{BitOr, BitOrAssign};
use std::sync::Arc;

/// Upstream `vlc_qt_theme_csd_button_type` numeric constants (`qtthemeprovider.hpp`).
pub const VLC_QT_THEME_BUTTON_MAXIMIZE: usize = 0;
pub const VLC_QT_THEME_BUTTON_MINIMIZE: usize = 1;
pub const VLC_QT_THEME_BUTTON_RESTORE: usize = 2;
pub const VLC_QT_THEME_BUTTON_CLOSE: usize = 3;
pub const VLC_QT_THEME_BUTTON_TYPE_COUNT: usize = 4;

/// Upstream `vlc_qt_theme_csd_button_state` numeric constants (`qtthemeprovider.hpp`).
pub const VLC_QT_THEME_BUTTON_STATE_DISABLED: usize = 0;
pub const VLC_QT_THEME_BUTTON_STATE_HOVERED: usize = 1;
pub const VLC_QT_THEME_BUTTON_STATE_NORMAL: usize = 2;
pub const VLC_QT_THEME_BUTTON_STATE_PRESSED: usize = 3;
pub const VLC_QT_THEME_BUTTON_STATE_COUNT: usize = 4;

/// Client-side decoration button type (`CSDThemeImage::ButtonType`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ButtonType {
    Maximize = VLC_QT_THEME_BUTTON_MAXIMIZE,
    Minimize = VLC_QT_THEME_BUTTON_MINIMIZE,
    Restore = VLC_QT_THEME_BUTTON_RESTORE,
    #[default]
    Close = VLC_QT_THEME_BUTTON_CLOSE,
}

impl ButtonType {
    pub const ALL: [Self; VLC_QT_THEME_BUTTON_TYPE_COUNT] = [
        Self::Maximize,
        Self::Minimize,
        Self::Restore,
        Self::Close,
    ];

    pub const fn as_usize(self) -> usize {
        self as usize
    }
}

impl TryFrom<usize> for ButtonType {
    type Error = VlcError;

    fn try_from(value: usize) -> VlcResult<Self> {
        match value {
            VLC_QT_THEME_BUTTON_MAXIMIZE => Ok(Self::Maximize),
            VLC_QT_THEME_BUTTON_MINIMIZE => Ok(Self::Minimize),
            VLC_QT_THEME_BUTTON_RESTORE => Ok(Self::Restore),
            VLC_QT_THEME_BUTTON_CLOSE => Ok(Self::Close),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid CSD button type index: {value}"
            ))),
        }
    }
}

/// Client-side decoration button interaction state (`CSDThemeImage::ButtonState`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ButtonState {
    Disabled = VLC_QT_THEME_BUTTON_STATE_DISABLED,
    Hovered = VLC_QT_THEME_BUTTON_STATE_HOVERED,
    #[default]
    Normal = VLC_QT_THEME_BUTTON_STATE_NORMAL,
    Pressed = VLC_QT_THEME_BUTTON_STATE_PRESSED,
}

impl ButtonState {
    pub const ALL: [Self; VLC_QT_THEME_BUTTON_STATE_COUNT] = [
        Self::Disabled,
        Self::Hovered,
        Self::Normal,
        Self::Pressed,
    ];

    pub const fn as_usize(self) -> usize {
        self as usize
    }
}

impl TryFrom<usize> for ButtonState {
    type Error = VlcError;

    fn try_from(value: usize) -> VlcResult<Self> {
        match value {
            VLC_QT_THEME_BUTTON_STATE_DISABLED => Ok(Self::Disabled),
            VLC_QT_THEME_BUTTON_STATE_HOVERED => Ok(Self::Hovered),
            VLC_QT_THEME_BUTTON_STATE_NORMAL => Ok(Self::Normal),
            VLC_QT_THEME_BUTTON_STATE_PRESSED => Ok(Self::Pressed),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid CSD button state index: {value}"
            ))),
        }
    }
}

/// Pure-Rust representation of `QImage` returned by `SystemPalette::getCSDImage`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CsdImage {
    width: u32,
    height: u32,
    has_alpha_channel: bool,
    pixels: Vec<u8>,
}

impl CsdImage {
    /// Returns an empty/null image (`QImage::isNull() == true`).
    pub fn null() -> Self {
        Self::default()
    }

    /// Constructs a new RGBA8888/RGB888 image buffer, validating pixel byte length.
    pub fn new(
        width: u32,
        height: u32,
        has_alpha_channel: bool,
        pixels: Vec<u8>,
    ) -> VlcResult<Self> {
        if width == 0 || height == 0 {
            return Ok(Self::null());
        }
        let bpp: usize = if has_alpha_channel { 4 } else { 3 };
        let expected_len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(bpp))
            .ok_or(VlcError::NoMem)?;
        if pixels.len() != expected_len {
            return Err(VlcError::InvalidArg(format!(
                "pixel buffer size {} does not match {}x{}x{}",
                pixels.len(),
                width,
                height,
                bpp
            )));
        }
        Ok(Self {
            width,
            height,
            has_alpha_channel,
            pixels,
        })
    }

    pub fn is_null(&self) -> bool {
        self.width == 0 || self.height == 0 || self.pixels.is_empty()
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn has_alpha_channel(&self) -> bool {
        self.has_alpha_channel
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}

/// Texture creation flags mirroring `QQuickWindow::CreateTextureOptions`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CreateTextureOptions(pub u32);

impl CreateTextureOptions {
    pub const NONE: Self = Self(0);
    pub const HAS_ALPHA_CHANNEL: Self = Self(1 << 0);
    pub const IS_OPAQUE: Self = Self(1 << 1);
    pub const CAN_USE_ATLAS: Self = Self(1 << 2);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl BitOr for CreateTextureOptions {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for CreateTextureOptions {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Scene-graph texture filtering mode (`QSGTexture::Filtering`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TextureFiltering {
    #[default]
    Nearest,
    Linear,
}

/// 2D floating-point rectangle (`QRectF`).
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
}

/// 2D floating-point size (`QSizeF` / `QQuickItem::implicitSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SizeF {
    pub width: f64,
    pub height: f64,
}

impl SizeF {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Uploaded GPU texture handle mirroring `QSGTexture`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CsdTexture {
    pub width: u32,
    pub height: u32,
    pub options: CreateTextureOptions,
    pub pixels: Vec<u8>,
}

/// Scene-graph image node mirroring `QSGImageNode`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CsdImageNode {
    owns_texture: bool,
    texture: Option<CsdTexture>,
    rect: RectF,
    filtering: TextureFiltering,
}

impl CsdImageNode {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_owns_texture(&mut self, owns: bool) {
        self.owns_texture = owns;
    }

    pub fn owns_texture(&self) -> bool {
        self.owns_texture
    }

    pub fn set_texture(&mut self, texture: Option<CsdTexture>) {
        self.texture = texture;
    }

    pub fn texture(&self) -> Option<&CsdTexture> {
        self.texture.as_ref()
    }

    pub fn set_rect(&mut self, rect: RectF) {
        self.rect = rect;
    }

    pub fn rect(&self) -> RectF {
        self.rect
    }

    pub fn set_filtering(&mut self, filtering: TextureFiltering) {
        self.filtering = filtering;
    }

    pub fn filtering(&self) -> TextureFiltering {
        self.filtering
    }
}

/// Abstraction over `QQuickWindow` node/texture creation used in `updatePaintNode`.
pub trait SceneGraphWindow {
    fn create_image_node(&self) -> CsdImageNode;
    fn create_texture_from_image(
        &self,
        image: &CsdImage,
        options: CreateTextureOptions,
    ) -> Option<CsdTexture>;
}

/// Default CPU-backed `SceneGraphWindow` implementation for headless/native rendering.
#[derive(Debug, Copy, Clone, Default)]
pub struct DefaultSceneGraphWindow;

impl SceneGraphWindow for DefaultSceneGraphWindow {
    fn create_image_node(&self) -> CsdImageNode {
        CsdImageNode::new()
    }

    fn create_texture_from_image(
        &self,
        image: &CsdImage,
        options: CreateTextureOptions,
    ) -> Option<CsdTexture> {
        if image.is_null() {
            return None;
        }
        Some(CsdTexture {
            width: image.width(),
            height: image.height(),
            options,
            pixels: image.pixels().to_vec(),
        })
    }
}

/// Theme provider interface mirroring `SystemPalette::getCSDImage` and its
/// `hasCSDImageChanged` signal subscription lifecycle.
pub trait CsdThemeProvider: Send + Sync {
    fn get_csd_image(
        &self,
        button_type: ButtonType,
        state: ButtonState,
        maximized: bool,
        active: bool,
        banner_height: i32,
    ) -> CsdImage;

    fn on_csd_signal_connected(&self) {}

    fn on_csd_signal_disconnected(&self) {}
}

/// Signals emitted by `CSDThemeImage`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CsdThemeSignal {
    RequestContentUpdate,
    ThemeChanged,
    ButtonTypeChanged,
    ButtonStateChanged,
    BannerHeightChanged,
    WindowMaximizedChanged,
    WindowActiveChanged,
}

/// Pure-Rust port of `CSDThemeImage` (`QQuickItem` subclass).
///
/// Caches all `VLC_QT_THEME_BUTTON_STATE_COUNT` button state images for the current
/// configuration and updates the scene-graph `CsdImageNode` when state or theme changes.
pub struct CSDThemeImage {
    item_has_contents: bool,
    image_set: Vec<CsdImage>,

    theme: Option<Arc<dyn CsdThemeProvider>>,
    button_type: ButtonType,
    button_state: ButtonState,
    maximized: bool,
    active: bool,
    banner_height: i32,

    need_content_update: bool,
    state_updated: bool,

    // QQuickItem visual/layout state mirrored for updatePaintNode
    bounding_rect: RectF,
    implicit_size: SizeF,
    smooth: bool,
    update_count: usize,
    queued_content_update: bool,
    emitted_signals: Vec<CsdThemeSignal>,
}

/// Idiomatic Rust type alias for [`CSDThemeImage`].
pub type CsdThemeImage = CSDThemeImage;

impl Default for CSDThemeImage {
    fn default() -> Self {
        Self::new()
    }
}

impl CSDThemeImage {
    /// Constructs a new `CSDThemeImage` matching `CSDThemeImage::CSDThemeImage(QQuickItem *parent)`.
    pub fn new() -> Self {
        Self {
            // setFlag(ItemHasContents, true);
            item_has_contents: true,
            // m_imageSet.resize(VLC_QT_THEME_BUTTON_STATE_COUNT);
            image_set: vec![CsdImage::null(); VLC_QT_THEME_BUTTON_STATE_COUNT],
            theme: None,
            button_type: ButtonType::Close,
            button_state: ButtonState::Normal,
            maximized: true,
            active: true,
            banner_height: -1,
            need_content_update: false,
            state_updated: false,
            bounding_rect: RectF::default(),
            implicit_size: SizeF::default(),
            smooth: false,
            update_count: 0,
            queued_content_update: false,
            emitted_signals: Vec::new(),
        }
    }

    pub fn item_has_contents(&self) -> bool {
        self.item_has_contents
    }

    pub fn get_theme(&self) -> Option<&Arc<dyn CsdThemeProvider>> {
        self.theme.as_ref()
    }

    pub fn get_button_type(&self) -> ButtonType {
        self.button_type
    }

    pub fn get_button_state(&self) -> ButtonState {
        self.button_state
    }

    pub fn get_banner_height(&self) -> i32 {
        self.banner_height
    }

    pub fn get_window_maximized(&self) -> bool {
        self.maximized
    }

    pub fn get_window_active(&self) -> bool {
        self.active
    }

    pub fn implicit_size(&self) -> SizeF {
        self.implicit_size
    }

    pub fn bounding_rect(&self) -> RectF {
        self.bounding_rect
    }

    pub fn set_bounding_rect(&mut self, rect: RectF) {
        self.bounding_rect = rect;
    }

    pub fn smooth(&self) -> bool {
        self.smooth
    }

    pub fn set_smooth(&mut self, smooth: bool) {
        self.smooth = smooth;
    }

    pub fn need_content_update(&self) -> bool {
        self.need_content_update
    }

    pub fn state_updated(&self) -> bool {
        self.state_updated
    }

    pub fn update_count(&self) -> usize {
        self.update_count
    }

    pub fn has_queued_content_update(&self) -> bool {
        self.queued_content_update
    }

    pub fn image_set(&self) -> &[CsdImage] {
        &self.image_set
    }

    /// Drains and returns signals emitted since the previous call.
    pub fn take_signals(&mut self) -> Vec<CsdThemeSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    /// Mirrors `QQuickItem::update()`.
    pub fn update(&mut self) {
        self.update_count = self.update_count.saturating_add(1);
    }

    /// Mirrors `QQuickItem::setImplicitSize(qreal width, qreal height)`.
    fn set_implicit_size(&mut self, width: f64, height: f64) {
        self.implicit_size = SizeF::new(width, height);
    }

    /// Mirrors `CSDThemeImage::updateContent()`.
    ///
    /// Fetches images for all `VLC_QT_THEME_BUTTON_STATE_COUNT` states from `m_theme`
    /// (or resets them to null images if no theme is bound), clears `m_needContentUpdate`,
    /// marks `m_stateUpdated = true`, and schedules `update()`.
    pub fn update_content(&mut self) {
        self.queued_content_update = false;
        if let Some(theme) = &self.theme {
            for (i, state) in ButtonState::ALL.iter().copied().enumerate() {
                self.image_set[i] = theme.get_csd_image(
                    self.button_type,
                    state,
                    self.maximized,
                    self.active,
                    self.banner_height,
                );
            }
        } else {
            for slot in &mut self.image_set {
                *slot = CsdImage::null();
            }
        }
        self.need_content_update = false;
        self.state_updated = true;
        self.update();
    }

    /// Executes a pending `Qt::QueuedConnection` `requestContentUpdate` -> `updateContent()`
    /// delivery, returning `true` if a queued update ran.
    pub fn flush_queued_updates(&mut self) -> bool {
        if self.queued_content_update {
            self.update_content();
            true
        } else {
            false
        }
    }

    /// Mirrors `CSDThemeImage::updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *)`.
    pub fn update_paint_node(
        &mut self,
        old_node: Option<CsdImageNode>,
        window: &dyn SceneGraphWindow,
    ) -> Option<CsdImageNode> {
        if self.theme.is_none() || self.banner_height <= 0 {
            drop(old_node);
            return None;
        }

        let mut image_node = match old_node {
            None => {
                let mut node = window.create_image_node();
                node.set_owns_texture(true);
                self.state_updated = true;
                node
            }
            Some(node) => node,
        };

        if self.state_updated {
            let idx = self.button_state.as_usize();
            if self.image_set[idx].is_null() {
                drop(image_node);
                return None;
            }

            let width = self.image_set[idx].width() as f64;
            let height = self.image_set[idx].height() as f64;
            self.set_implicit_size(width, height);

            let image = &self.image_set[idx];
            let mut flags = if image.has_alpha_channel() {
                CreateTextureOptions::HAS_ALPHA_CHANNEL
            } else {
                CreateTextureOptions::IS_OPAQUE
            };
            flags |= CreateTextureOptions::CAN_USE_ATLAS;

            let texture = window.create_texture_from_image(image, flags);
            image_node.set_texture(texture);

            self.state_updated = false;
        }

        if image_node.texture().is_none() {
            drop(image_node);
            return None;
        }

        image_node.set_rect(self.bounding_rect);
        image_node.set_filtering(if self.smooth {
            TextureFiltering::Linear
        } else {
            TextureFiltering::Nearest
        });
        Some(image_node)
    }

    /// Convenience wrapper over [`Self::update_paint_node`] using [`DefaultSceneGraphWindow`].
    pub fn update_paint_node_default(
        &mut self,
        old_node: Option<CsdImageNode>,
    ) -> Option<CsdImageNode> {
        let window = DefaultSceneGraphWindow;
        self.update_paint_node(old_node, &window)
    }

    /// Mirrors `CSDThemeImage::setWindowActive(bool active)`.
    pub fn set_window_active(&mut self, active: bool) {
        if self.active == active {
            return;
        }
        self.active = active;
        self.emitted_signals.push(CsdThemeSignal::WindowActiveChanged);
        self.on_config_changed();
    }

    /// Mirrors `CSDThemeImage::setWindowMaximized(bool maximized)`.
    pub fn set_window_maximized(&mut self, maximized: bool) {
        if self.maximized == maximized {
            return;
        }
        self.maximized = maximized;
        self.emitted_signals
            .push(CsdThemeSignal::WindowMaximizedChanged);
        self.on_config_changed();
    }

    /// Mirrors `CSDThemeImage::setTheme(SystemPalette *val)`.
    pub fn set_theme(&mut self, val: Option<Arc<dyn CsdThemeProvider>>) {
        let same = match (&self.theme, &val) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if same {
            return;
        }
        if let Some(prev) = &self.theme {
            prev.on_csd_signal_disconnected();
        }
        self.theme = val;
        if let Some(next) = &self.theme {
            next.on_csd_signal_connected();
        }
        self.emitted_signals.push(CsdThemeSignal::ThemeChanged);
        self.on_config_changed();
    }

    /// Mirrors `CSDThemeImage::setButtonType(ButtonType val)`.
    pub fn set_button_type(&mut self, val: ButtonType) {
        if val == self.button_type {
            return;
        }
        self.button_type = val;
        self.emitted_signals.push(CsdThemeSignal::ButtonTypeChanged);
        self.on_config_changed();
    }

    /// Mirrors `CSDThemeImage::setButtonState(ButtonState val)`.
    pub fn set_button_state(&mut self, val: ButtonState) {
        if val == self.button_state {
            return;
        }
        self.button_state = val;
        self.state_updated = true;
        self.emitted_signals.push(CsdThemeSignal::ButtonStateChanged);
        self.update();
    }

    /// Mirrors `CSDThemeImage::setBannerHeight(int val)`.
    pub fn set_banner_height(&mut self, val: i32) {
        if val == self.banner_height {
            return;
        }
        self.banner_height = val;
        self.emitted_signals
            .push(CsdThemeSignal::BannerHeightChanged);
        self.on_config_changed();
    }

    /// Slot target for `SystemPalette::hasCSDImageChanged`.
    pub fn notify_theme_csd_image_changed(&mut self) {
        self.on_config_changed();
    }

    /// Mirrors `CSDThemeImage::onConfigChanged()`.
    pub fn on_config_changed(&mut self) {
        if !self.need_content_update {
            self.need_content_update = true;
            self.queued_content_update = true;
            self.emitted_signals
                .push(CsdThemeSignal::RequestContentUpdate);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct MockTheme {
        connected: AtomicUsize,
        disconnected: AtomicUsize,
        calls: AtomicUsize,
    }

    impl MockTheme {
        fn new() -> Self {
            Self {
                connected: AtomicUsize::new(0),
                disconnected: AtomicUsize::new(0),
                calls: AtomicUsize::new(0),
            }
        }
    }

    impl CsdThemeProvider for MockTheme {
        fn get_csd_image(
            &self,
            button_type: ButtonType,
            state: ButtonState,
            maximized: bool,
            active: bool,
            banner_height: i32,
        ) -> CsdImage {
            self.calls.fetch_add(1, Ordering::Relaxed);
            if banner_height <= 0 || state == ButtonState::Disabled {
                return CsdImage::null();
            }
            let alpha = button_type != ButtonType::Minimize;
            let bpp = if alpha { 4 } else { 3 };
            let size = (banner_height as u32).max(1);
            let tag = ((button_type.as_usize() as u8) << 4)
                | ((state.as_usize() as u8) << 2)
                | ((maximized as u8) << 1)
                | (active as u8);
            let pixels = vec![tag; (size as usize) * (size as usize) * bpp];
            CsdImage::new(size, size, alpha, pixels).unwrap()
        }

        fn on_csd_signal_connected(&self) {
            self.connected.fetch_add(1, Ordering::Relaxed);
        }

        fn on_csd_signal_disconnected(&self) {
            self.disconnected.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[test]
    fn defaults_and_enum_conversions_match_upstream() {
        let item = CSDThemeImage::new();
        assert!(item.item_has_contents());
        assert_eq!(item.get_button_type(), ButtonType::Close);
        assert_eq!(item.get_button_state(), ButtonState::Normal);
        assert!(item.get_window_maximized());
        assert!(item.get_window_active());
        assert_eq!(item.get_banner_height(), -1);
        assert_eq!(item.image_set().len(), VLC_QT_THEME_BUTTON_STATE_COUNT);

        assert_eq!(ButtonType::try_from(0).unwrap(), ButtonType::Maximize);
        assert_eq!(ButtonType::try_from(3).unwrap(), ButtonType::Close);
        assert!(ButtonType::try_from(99).is_err());

        assert_eq!(ButtonState::try_from(0).unwrap(), ButtonState::Disabled);
        assert_eq!(ButtonState::try_from(3).unwrap(), ButtonState::Pressed);
        assert!(ButtonState::try_from(4).is_err());
    }

    #[test]
    fn config_changes_coalesce_and_state_change_updates_without_refetch() {
        let theme = Arc::new(MockTheme::new());
        let mut item = CSDThemeImage::new();

        item.set_theme(Some(theme.clone()));
        item.set_banner_height(24);
        item.set_window_active(false);
        item.set_window_maximized(false);
        item.set_button_type(ButtonType::Maximize);

        let signals = item.take_signals();
        // Coalesced RequestContentUpdate emitted only once despite multiple config changes.
        let req_count = signals
            .iter()
            .filter(|s| **s == CsdThemeSignal::RequestContentUpdate)
            .count();
        assert_eq!(req_count, 1);
        assert!(item.need_content_update());
        assert_eq!(theme.connected.load(Ordering::Relaxed), 1);

        assert!(item.flush_queued_updates());
        assert!(!item.need_content_update());
        assert!(item.state_updated());
        assert_eq!(
            theme.calls.load(Ordering::Relaxed),
            VLC_QT_THEME_BUTTON_STATE_COUNT
        );

        let updates_before = item.update_count();
        item.set_button_state(ButtonState::Hovered);
        assert_eq!(item.update_count(), updates_before + 1);
        assert!(!item.need_content_update());
        assert!(item.state_updated());
        // Changing buttonState alone must not re-query theme images.
        assert_eq!(
            theme.calls.load(Ordering::Relaxed),
            VLC_QT_THEME_BUTTON_STATE_COUNT
        );

        // Replacing theme disconnects the previous theme signal.
        item.set_theme(None);
        assert_eq!(theme.disconnected.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn update_paint_node_builds_updates_and_invalidates_nodes() {
        let theme = Arc::new(MockTheme::new());
        let mut item = CSDThemeImage::new();
        item.set_bounding_rect(RectF::new(10.0, 2.0, 24.0, 24.0));
        item.set_smooth(true);

        // Missing theme or non-positive bannerHeight returns None.
        assert!(item.update_paint_node_default(None).is_none());

        item.set_theme(Some(theme));
        assert!(item.update_paint_node_default(None).is_none());

        item.set_banner_height(24);
        assert!(item.flush_queued_updates());

        let node = item
            .update_paint_node_default(None)
            .expect("node created for non-null normal image");
        assert!(node.owns_texture());
        assert_eq!(node.rect(), RectF::new(10.0, 2.0, 24.0, 24.0));
        assert_eq!(node.filtering(), TextureFiltering::Linear);
        assert_eq!(item.implicit_size(), SizeF::new(24.0, 24.0));
        let tex = node.texture().expect("texture attached");
        assert_eq!(
            tex.options,
            CreateTextureOptions::HAS_ALPHA_CHANNEL | CreateTextureOptions::CAN_USE_ATLAS
        );
        assert!(!item.state_updated());

        // Switching to opaque Minimize button updates texture flags on reuse.
        item.set_button_type(ButtonType::Minimize);
        assert!(item.flush_queued_updates());
        item.set_smooth(false);
        let node = item
            .update_paint_node_default(Some(node))
            .expect("node reused and updated");
        assert_eq!(node.filtering(), TextureFiltering::Nearest);
        assert_eq!(
            node.texture().unwrap().options,
            CreateTextureOptions::IS_OPAQUE | CreateTextureOptions::CAN_USE_ATLAS
        );

        // Disabled state produces a null image, dropping the node and returning None.
        item.set_button_state(ButtonState::Disabled);
        assert!(item.update_paint_node_default(Some(node)).is_none());
    }
}
