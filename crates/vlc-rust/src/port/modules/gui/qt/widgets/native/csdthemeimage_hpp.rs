//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/csdthemeimage.hpp`
//! (with state-machine semantics aligned to `modules/gui/qt/widgets/native/csdthemeimage.cpp`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) VideoLAN and authors
//! - Upstream license: LGPL-2.1-or-later / GPL-2.0-or-later (videolan/vlc Qt interface).
//!
//! Provides [`CsdThemeImage`] (and alias [`CSDThemeImage`]), the pure-Rust state
//! model for a client-side decoration (CSD) window-control button image item,
//! including [`ButtonType`], [`ButtonState`], [`CsdThemeProvider`], and scene-graph
//! paint-node updates.

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Upstream `VLC_QT_THEME_BUTTON_MAXIMIZE` constant.
pub const VLC_QT_THEME_BUTTON_MAXIMIZE: usize = 0;
/// Upstream `VLC_QT_THEME_BUTTON_MINIMIZE` constant.
pub const VLC_QT_THEME_BUTTON_MINIMIZE: usize = 1;
/// Upstream `VLC_QT_THEME_BUTTON_RESTORE` constant.
pub const VLC_QT_THEME_BUTTON_RESTORE: usize = 2;
/// Upstream `VLC_QT_THEME_BUTTON_CLOSE` constant.
pub const VLC_QT_THEME_BUTTON_CLOSE: usize = 3;
/// Upstream `VLC_QT_THEME_BUTTON_TYPE_COUNT` constant.
pub const VLC_QT_THEME_BUTTON_TYPE_COUNT: usize = 4;

/// Upstream `VLC_QT_THEME_BUTTON_STATE_DISABLED` constant.
pub const VLC_QT_THEME_BUTTON_STATE_DISABLED: usize = 0;
/// Upstream `VLC_QT_THEME_BUTTON_STATE_HOVERED` constant.
pub const VLC_QT_THEME_BUTTON_STATE_HOVERED: usize = 1;
/// Upstream `VLC_QT_THEME_BUTTON_STATE_NORMAL` constant.
pub const VLC_QT_THEME_BUTTON_STATE_NORMAL: usize = 2;
/// Upstream `VLC_QT_THEME_BUTTON_STATE_PRESSED` constant.
pub const VLC_QT_THEME_BUTTON_STATE_PRESSED: usize = 3;
/// Upstream `VLC_QT_THEME_BUTTON_STATE_COUNT` constant.
pub const VLC_QT_THEME_BUTTON_STATE_COUNT: usize = 4;

/// Client-side decoration button kind (`CSDThemeImage::ButtonType`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ButtonType {
    /// Maximize window button (`VLC_QT_THEME_BUTTON_MAXIMIZE`).
    Maximize = VLC_QT_THEME_BUTTON_MAXIMIZE,
    /// Minimize window button (`VLC_QT_THEME_BUTTON_MINIMIZE`).
    Minimize = VLC_QT_THEME_BUTTON_MINIMIZE,
    /// Restore window button (`VLC_QT_THEME_BUTTON_RESTORE`).
    Restore = VLC_QT_THEME_BUTTON_RESTORE,
    /// Close window button (`VLC_QT_THEME_BUTTON_CLOSE`, default in upstream header).
    #[default]
    Close = VLC_QT_THEME_BUTTON_CLOSE,
}

impl ButtonType {
    /// All button types in upstream enum order.
    pub const ALL: [Self; VLC_QT_THEME_BUTTON_TYPE_COUNT] = [
        Self::Maximize,
        Self::Minimize,
        Self::Restore,
        Self::Close,
    ];

    /// Converts a raw integer discriminant into [`ButtonType`].
    pub fn from_raw(raw: usize) -> VlcResult<Self> {
        match raw {
            VLC_QT_THEME_BUTTON_MAXIMIZE => Ok(Self::Maximize),
            VLC_QT_THEME_BUTTON_MINIMIZE => Ok(Self::Minimize),
            VLC_QT_THEME_BUTTON_RESTORE => Ok(Self::Restore),
            VLC_QT_THEME_BUTTON_CLOSE => Ok(Self::Close),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid CSD ButtonType discriminant: {raw}"
            ))),
        }
    }

    /// Returns the zero-based index corresponding to `vlc_qt_theme_csd_button_type`.
    pub const fn as_index(self) -> usize {
        self as usize
    }
}

impl TryFrom<usize> for ButtonType {
    type Error = VlcError;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        Self::from_raw(value)
    }
}

/// Client-side decoration button interaction state (`CSDThemeImage::ButtonState`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ButtonState {
    /// Disabled state (`VLC_QT_THEME_BUTTON_STATE_DISABLED`).
    Disabled = VLC_QT_THEME_BUTTON_STATE_DISABLED,
    /// Pointer-hovered state (`VLC_QT_THEME_BUTTON_STATE_HOVERED`).
    Hovered = VLC_QT_THEME_BUTTON_STATE_HOVERED,
    /// Default resting state (`VLC_QT_THEME_BUTTON_STATE_NORMAL`).
    #[default]
    Normal = VLC_QT_THEME_BUTTON_STATE_NORMAL,
    /// Pressed/active click state (`VLC_QT_THEME_BUTTON_STATE_PRESSED`).
    Pressed = VLC_QT_THEME_BUTTON_STATE_PRESSED,
}

impl ButtonState {
    /// All button states in upstream `m_imageSet` index order.
    pub const ALL: [Self; VLC_QT_THEME_BUTTON_STATE_COUNT] = [
        Self::Disabled,
        Self::Hovered,
        Self::Normal,
        Self::Pressed,
    ];

    /// Converts a raw integer discriminant into [`ButtonState`].
    pub fn from_raw(raw: usize) -> VlcResult<Self> {
        match raw {
            VLC_QT_THEME_BUTTON_STATE_DISABLED => Ok(Self::Disabled),
            VLC_QT_THEME_BUTTON_STATE_HOVERED => Ok(Self::Hovered),
            VLC_QT_THEME_BUTTON_STATE_NORMAL => Ok(Self::Normal),
            VLC_QT_THEME_BUTTON_STATE_PRESSED => Ok(Self::Pressed),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid CSD ButtonState discriminant: {raw}"
            ))),
        }
    }

    /// Returns the zero-based index into `image_set` (`m_imageSet`).
    pub const fn as_index(self) -> usize {
        self as usize
    }
}

impl TryFrom<usize> for ButtonState {
    type Error = VlcError;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        Self::from_raw(value)
    }
}

/// Raster image buffer mirroring Qt's `QImage` for CSD button rendering.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CsdImage {
    /// Image width in pixels (`0` denotes a null image).
    pub width: u32,
    /// Image height in pixels (`0` denotes a null image).
    pub height: u32,
    /// Whether the image carries an alpha channel (`QImage::hasAlphaChannel`).
    pub has_alpha_channel: bool,
    /// Tightly packed RGBA8888 pixel buffer (`width * height * 4` bytes).
    pub pixels: Vec<u8>,
}

impl CsdImage {
    /// Creates a null/empty [`CsdImage`].
    pub const fn null() -> Self {
        Self {
            width: 0,
            height: 0,
            has_alpha_channel: false,
            pixels: Vec::new(),
        }
    }

    /// Constructs a validated RGBA8888 [`CsdImage`].
    pub fn from_rgba(
        width: u32,
        height: u32,
        has_alpha_channel: bool,
        pixels: Vec<u8>,
    ) -> VlcResult<Self> {
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| VlcError::InvalidArg("CSD image dimensions overflow".to_string()))?;
        if pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "CSD image buffer length {} does not match {}x{}x4 ({})",
                pixels.len(),
                width,
                height,
                expected
            )));
        }
        Ok(Self {
            width,
            height,
            has_alpha_channel,
            pixels,
        })
    }

    /// Returns `true` when the image has zero area or empty pixel storage (`QImage::isNull`).
    pub fn is_null(&self) -> bool {
        self.width == 0 || self.height == 0 || self.pixels.is_empty()
    }
}

/// Abstract theme image provider mirroring `SystemPalette::getCSDImage`.
pub trait CsdThemeProvider: fmt::Debug + Send + Sync {
    /// Renders or fetches the CSD button image for the given configuration.
    fn get_csd_image(
        &self,
        button_type: ButtonType,
        state: ButtonState,
        maximized: bool,
        active: bool,
        banner_height: i32,
    ) -> CsdImage;
}

/// Texture filtering mode mirroring `QSGTexture::Filtering`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TextureFiltering {
    /// Nearest-neighbor filtering (`QSGTexture::Nearest`).
    Nearest,
    /// Bilinear filtering (`QSGTexture::Linear`).
    #[default]
    Linear,
}

/// Axis-aligned floating-point item rectangle mirroring `QRectF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CsdRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl CsdRect {
    /// Creates a new [`CsdRect`].
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Scene-graph image node mirroring `QSGImageNode` produced by `updatePaintNode`.
#[derive(Debug, Clone, PartialEq)]
pub struct CsdPaintNode {
    /// Mirrors `QSGImageNode::setOwnsTexture(true)`.
    pub owns_texture: bool,
    /// Active texture backing image (`None` before texture upload).
    pub texture: Option<CsdImage>,
    /// `QQuickWindow::TextureHasAlphaChannel` vs `TextureIsOpaque`.
    pub texture_has_alpha_channel: bool,
    /// `QQuickWindow::TextureCanUseAtlas`.
    pub texture_can_use_atlas: bool,
    /// Target bounding rectangle (`QSGImageNode::setRect`).
    pub rect: CsdRect,
    /// Texture sampling filter (`QSGImageNode::setFiltering`).
    pub filtering: TextureFiltering,
}

impl Default for CsdPaintNode {
    fn default() -> Self {
        Self {
            owns_texture: true,
            texture: None,
            texture_has_alpha_channel: false,
            texture_can_use_atlas: true,
            rect: CsdRect::default(),
            filtering: TextureFiltering::Linear,
        }
    }
}

/// Cumulative emission counters for signals declared on `CSDThemeImage`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CsdSignalCounters {
    pub request_content_update: u64,
    pub theme_changed: u64,
    pub button_type_changed: u64,
    pub button_state_changed: u64,
    pub banner_height_changed: u64,
    pub window_maximized_changed: u64,
    pub window_active_changed: u64,
    pub update_requested: u64,
}

/// Pure-Rust port of `CSDThemeImage` (`modules/gui/qt/widgets/native/csdthemeimage.hpp`).
///
/// Manages CSD window-control button properties, caches per-state [`CsdImage`]
/// sprites in `image_set`, coalesces asynchronous content-update requests, and
/// produces [`CsdPaintNode`] scene-graph updates.
#[derive(Debug, Clone)]
pub struct CsdThemeImage {
    image_set: Vec<CsdImage>,

    theme: Option<Arc<dyn CsdThemeProvider>>,
    button_type: ButtonType,
    button_state: ButtonState,
    maximized: bool,
    active: bool,
    banner_height: i32,

    need_content_update: bool,
    state_updated: bool,

    item_has_contents: bool,
    smooth: bool,
    bounding_rect: CsdRect,
    implicit_width: u32,
    implicit_height: u32,
    signals: CsdSignalCounters,
}

/// Upstream CamelCase type alias for `CSDThemeImage`.
pub type CSDThemeImage = CsdThemeImage;

impl Default for CsdThemeImage {
    fn default() -> Self {
        Self::new()
    }
}

impl CsdThemeImage {
    /// Constructs a new [`CsdThemeImage`] matching upstream defaults:
    /// - `button_type = ButtonType::Close`
    /// - `button_state = ButtonState::Normal`
    /// - `window_maximized = true`
    /// - `window_active = true`
    /// - `banner_height = -1`
    /// - `image_set` pre-sized to `VLC_QT_THEME_BUTTON_STATE_COUNT` (4).
    pub fn new() -> Self {
        Self {
            image_set: vec![CsdImage::null(); VLC_QT_THEME_BUTTON_STATE_COUNT],
            theme: None,
            button_type: ButtonType::Close,
            button_state: ButtonState::Normal,
            maximized: true,
            active: true,
            banner_height: -1,
            need_content_update: false,
            state_updated: false,
            item_has_contents: true,
            smooth: true,
            bounding_rect: CsdRect::default(),
            implicit_width: 0,
            implicit_height: 0,
            signals: CsdSignalCounters::default(),
        }
    }

    /// Returns the attached theme provider (`getTheme`).
    pub fn get_theme(&self) -> Option<&Arc<dyn CsdThemeProvider>> {
        self.theme.as_ref()
    }

    /// Returns the current button type (`getButtonType`).
    pub const fn get_button_type(&self) -> ButtonType {
        self.button_type
    }

    /// Returns the current button state (`getButtonState`).
    pub const fn get_button_state(&self) -> ButtonState {
        self.button_state
    }

    /// Returns the configured titlebar banner height in pixels (`getBannerHeight`).
    pub const fn get_banner_height(&self) -> i32 {
        self.banner_height
    }

    /// Returns whether the host window is maximized (`getWindowMaximized`).
    pub const fn get_window_maximized(&self) -> bool {
        self.maximized
    }

    /// Returns whether the host window is active/focused (`getWindowActive`).
    pub const fn get_window_active(&self) -> bool {
        self.active
    }

    /// Returns whether `ItemHasContents` is enabled on this item.
    pub const fn item_has_contents(&self) -> bool {
        self.item_has_contents
    }

    /// Returns whether smooth texture filtering is enabled (`QQuickItem::smooth`).
    pub const fn smooth(&self) -> bool {
        self.smooth
    }

    /// Enables or disables smooth (linear vs nearest) texture filtering.
    pub fn set_smooth(&mut self, smooth: bool) {
        self.smooth = smooth;
    }

    /// Returns the item bounding rectangle used by `update_paint_node`.
    pub const fn bounding_rect(&self) -> CsdRect {
        self.bounding_rect
    }

    /// Sets the item bounding rectangle (`QQuickItem::boundingRect`).
    pub fn set_bounding_rect(&mut self, rect: CsdRect) {
        self.bounding_rect = rect;
    }

    /// Returns the implicit `(width, height)` computed from the active state image.
    pub const fn implicit_size(&self) -> (u32, u32) {
        (self.implicit_width, self.implicit_height)
    }

    /// Returns whether a queued `update_content` pass is pending (`m_needContentUpdate`).
    pub const fn needs_content_update(&self) -> bool {
        self.need_content_update
    }

    /// Returns whether the active texture state needs re-upload (`m_stateUpdated`).
    pub const fn is_state_updated(&self) -> bool {
        self.state_updated
    }

    /// Returns a read-only view of the cached per-state image set (`m_imageSet`).
    pub fn image_set(&self) -> &[CsdImage] {
        &self.image_set
    }

    /// Returns cumulative signal emission counters for observability and testing.
    pub const fn signals(&self) -> &CsdSignalCounters {
        &self.signals
    }

    /// Sets the theme provider (`setTheme`), emitting `theme_changed` and queuing
    /// content refresh if the provider instance changed.
    pub fn set_theme(&mut self, theme: Option<Arc<dyn CsdThemeProvider>>) -> bool {
        let same = match (&self.theme, &theme) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if same {
            return false;
        }
        self.theme = theme;
        self.signals.theme_changed += 1;
        self.on_config_changed();
        true
    }

    /// Sets the CSD button type (`setButtonType`).
    pub fn set_button_type(&mut self, val: ButtonType) -> bool {
        if val == self.button_type {
            return false;
        }
        self.button_type = val;
        self.signals.button_type_changed += 1;
        self.on_config_changed();
        true
    }

    /// Sets the CSD button state (`setButtonState`), triggering a texture swap without
    /// re-rendering all state sprites from the theme.
    pub fn set_button_state(&mut self, val: ButtonState) -> bool {
        if val == self.button_state {
            return false;
        }
        self.button_state = val;
        self.state_updated = true;
        self.signals.button_state_changed += 1;
        self.signals.update_requested += 1;
        true
    }

    /// Sets the banner height (`setBannerHeight`).
    pub fn set_banner_height(&mut self, val: i32) -> bool {
        if val == self.banner_height {
            return false;
        }
        self.banner_height = val;
        self.signals.banner_height_changed += 1;
        self.on_config_changed();
        true
    }

    /// Sets whether the host window is maximized (`setWindowMaximized`).
    pub fn set_window_maximized(&mut self, maximized: bool) -> bool {
        if self.maximized == maximized {
            return false;
        }
        self.maximized = maximized;
        self.signals.window_maximized_changed += 1;
        self.on_config_changed();
        true
    }

    /// Sets whether the host window is active (`setWindowActive`).
    pub fn set_window_active(&mut self, active: bool) -> bool {
        if self.active == active {
            return false;
        }
        self.active = active;
        self.signals.window_active_changed += 1;
        self.on_config_changed();
        true
    }

    /// Coalesces theme/configuration changes into a single `request_content_update`
    /// signal (`CSDThemeImage::onConfigChanged`).
    pub fn on_config_changed(&mut self) {
        if !self.need_content_update {
            self.need_content_update = true;
            self.signals.request_content_update += 1;
        }
    }

    /// Slot handler (`CSDThemeImage::updateContent`) that refreshes all
    /// [`VLC_QT_THEME_BUTTON_STATE_COUNT`] cached images from the active theme.
    pub fn update_content(&mut self) {
        if self.image_set.len() != VLC_QT_THEME_BUTTON_STATE_COUNT {
            self.image_set
                .resize(VLC_QT_THEME_BUTTON_STATE_COUNT, CsdImage::null());
        }

        match &self.theme {
            Some(theme) => {
                for state in ButtonState::ALL {
                    self.image_set[state.as_index()] = theme.get_csd_image(
                        self.button_type,
                        state,
                        self.maximized,
                        self.active,
                        self.banner_height,
                    );
                }
            }
            None => {
                for slot in &mut self.image_set {
                    *slot = CsdImage::null();
                }
            }
        }

        self.need_content_update = false;
        self.state_updated = true;
        self.signals.update_requested += 1;
    }

    /// Scene-graph synchronization pass (`CSDThemeImage::updatePaintNode`).
    ///
    /// Returns `None` when no theme is attached, `banner_height <= 0`, the active
    /// state image is null, or no texture is present on the resulting node.
    pub fn update_paint_node(&mut self, old_node: Option<CsdPaintNode>) -> Option<CsdPaintNode> {
        if self.theme.is_none() || self.banner_height <= 0 {
            return None;
        }

        let mut image_node = match old_node {
            None => {
                self.state_updated = true;
                CsdPaintNode {
                    owns_texture: true,
                    ..CsdPaintNode::default()
                }
            }
            Some(node) => node,
        };

        if self.state_updated {
            let image = self.image_set.get(self.button_state.as_index())?;
            if image.is_null() {
                return None;
            }

            self.implicit_width = image.width;
            self.implicit_height = image.height;

            image_node.texture_has_alpha_channel = image.has_alpha_channel;
            image_node.texture_can_use_atlas = true;
            image_node.texture = Some(image.clone());
            self.state_updated = false;
        }

        image_node.texture.as_ref()?;

        image_node.rect = self.bounding_rect;
        image_node.filtering = if self.smooth {
            TextureFiltering::Linear
        } else {
            TextureFiltering::Nearest
        };

        Some(image_node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Debug)]
    struct MockTheme {
        calls: AtomicUsize,
        null_for_disabled: bool,
    }

    impl MockTheme {
        fn new(null_for_disabled: bool) -> Self {
            Self {
                calls: AtomicUsize::new(0),
                null_for_disabled,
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
            if self.null_for_disabled && state == ButtonState::Disabled {
                return CsdImage::null();
            }
            let h = banner_height.max(1) as u32;
            let w = h;
            let tag = ((button_type.as_index() as u8) << 4)
                | (state.as_index() as u8)
                | (if maximized { 0x80 } else { 0 })
                | (if active { 0x40 } else { 0 });
            let pixels = vec![tag; (w * h * 4) as usize];
            CsdImage::from_rgba(w, h, state != ButtonState::Disabled, pixels)
                .expect("valid mock RGBA buffer")
        }
    }

    #[test]
    fn defaults_and_enum_discriminants_match_upstream() {
        let item = CsdThemeImage::new();
        assert_eq!(item.get_button_type(), ButtonType::Close);
        assert_eq!(item.get_button_state(), ButtonState::Normal);
        assert!(item.get_window_maximized());
        assert!(item.get_window_active());
        assert_eq!(item.get_banner_height(), -1);
        assert!(item.get_theme().is_none());
        assert!(item.item_has_contents());
        assert_eq!(item.image_set().len(), VLC_QT_THEME_BUTTON_STATE_COUNT);

        assert_eq!(ButtonType::Maximize.as_index(), VLC_QT_THEME_BUTTON_MAXIMIZE);
        assert_eq!(ButtonType::Minimize.as_index(), VLC_QT_THEME_BUTTON_MINIMIZE);
        assert_eq!(ButtonType::Restore.as_index(), VLC_QT_THEME_BUTTON_RESTORE);
        assert_eq!(ButtonType::Close.as_index(), VLC_QT_THEME_BUTTON_CLOSE);
        assert_eq!(ButtonType::from_raw(2).unwrap(), ButtonType::Restore);
        assert!(ButtonType::from_raw(99).is_err());

        assert_eq!(
            ButtonState::Disabled.as_index(),
            VLC_QT_THEME_BUTTON_STATE_DISABLED
        );
        assert_eq!(
            ButtonState::Hovered.as_index(),
            VLC_QT_THEME_BUTTON_STATE_HOVERED
        );
        assert_eq!(
            ButtonState::Normal.as_index(),
            VLC_QT_THEME_BUTTON_STATE_NORMAL
        );
        assert_eq!(
            ButtonState::Pressed.as_index(),
            VLC_QT_THEME_BUTTON_STATE_PRESSED
        );
        assert!(ButtonState::try_from(4).is_err());
    }

    #[test]
    fn property_setters_coalesce_config_updates_and_fast_path_state() {
        let mut item = CsdThemeImage::new();

        // Setting the same default values emits nothing.
        assert!(!item.set_button_type(ButtonType::Close));
        assert!(!item.set_button_state(ButtonState::Normal));
        assert!(!item.set_window_maximized(true));
        assert!(!item.set_window_active(true));
        assert!(!item.set_banner_height(-1));
        assert_eq!(item.signals().request_content_update, 0);

        // Multiple config changes coalesce into a single request_content_update.
        assert!(item.set_button_type(ButtonType::Maximize));
        assert!(item.set_banner_height(32));
        assert!(item.set_window_maximized(false));
        assert!(item.set_window_active(false));
        assert!(item.needs_content_update());
        assert_eq!(item.signals().button_type_changed, 1);
        assert_eq!(item.signals().banner_height_changed, 1);
        assert_eq!(item.signals().window_maximized_changed, 1);
        assert_eq!(item.signals().window_active_changed, 1);
        assert_eq!(item.signals().request_content_update, 1);

        // ButtonState change does not queue content regeneration; only flags state_updated.
        assert!(item.set_button_state(ButtonState::Hovered));
        assert_eq!(item.signals().button_state_changed, 1);
        assert_eq!(item.signals().update_requested, 1);
        assert_eq!(item.signals().request_content_update, 1);
        assert!(item.is_state_updated());
    }

    #[test]
    fn update_content_and_paint_node_lifecycle() {
        let mut item = CsdThemeImage::new();
        let theme = Arc::new(MockTheme::new(true));

        // Without theme or positive banner height, update_paint_node returns None.
        assert!(item.update_paint_node(None).is_none());
        let theme_provider: Arc<dyn CsdThemeProvider> = theme.clone();
        item.set_theme(Some(theme_provider));
        assert!(item.update_paint_node(None).is_none());

        item.set_banner_height(24);
        item.set_bounding_rect(CsdRect::new(10.0, 2.0, 24.0, 24.0));
        item.update_content();
        assert!(!item.needs_content_update());
        assert_eq!(theme.calls.load(Ordering::Relaxed), 4);

        let node = item
            .update_paint_node(None)
            .expect("paint node should be produced");
        assert!(node.owns_texture);
        assert!(node.texture_has_alpha_channel);
        assert!(node.texture_can_use_atlas);
        assert_eq!(node.filtering, TextureFiltering::Linear);
        assert_eq!(node.rect, CsdRect::new(10.0, 2.0, 24.0, 24.0));
        assert_eq!(item.implicit_size(), (24, 24));
        assert!(!item.is_state_updated());

        // Switching to Disabled (null in MockTheme) invalidates the paint node.
        item.set_button_state(ButtonState::Disabled);
        assert!(item.update_paint_node(Some(node)).is_none());

        // Switching to Pressed with nearest filtering updates texture & filtering.
        item.set_button_state(ButtonState::Pressed);
        item.set_smooth(false);
        let node2 = item
            .update_paint_node(None)
            .expect("pressed state should produce node");
        assert_eq!(node2.filtering, TextureFiltering::Nearest);
        let tex = node2.texture.as_ref().unwrap();
        assert_eq!(tex.width, 24);
        assert_eq!(tex.height, 24);
    }

    #[test]
    fn set_theme_deduplicates_pointer_and_clears_on_none() {
        let mut item = CsdThemeImage::new();
        let theme_a: Arc<dyn CsdThemeProvider> = Arc::new(MockTheme::new(false));
        let theme_b: Arc<dyn CsdThemeProvider> = Arc::new(MockTheme::new(false));

        assert!(item.set_theme(Some(theme_a.clone())));
        assert!(!item.set_theme(Some(theme_a)));
        assert_eq!(item.signals().theme_changed, 1);

        assert!(item.set_theme(Some(theme_b)));
        assert_eq!(item.signals().theme_changed, 2);

        item.set_banner_height(16);
        item.update_content();
        assert!(item.update_paint_node(None).is_some());

        assert!(item.set_theme(None));
        item.update_content();
        assert!(item.update_paint_node(None).is_none());
    }
}
