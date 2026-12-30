//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/gui/qt/style/gtkthemeprovider/nav_button_provider_gtk.h`
//!
//! Provenance & Licensing:
//! - Copyright (C) 2022 VLC authors and VideoLAN — GPL-2.0-or-later / LGPL-2.1-or-later
//!   (upstream header `nav_button_provider_gtk.h`, derived from Chromium `ui/gtk/nav_button_provider_gtk.h`,
//!   Copyright 2017 The Chromium Authors, BSD-style license).
//!
//! Declares [`NavButtonProviderGtk`] (mirroring `gtk::NavButtonProviderGtk`), which renders and caches
//! GTK client-side-decoration (CSD) window navigation button images (`minimize`, `maximize`/`restore`,
//! `close`) across all [`VlcQtThemeCsdButtonState`] states along with per-button margins, header
//! top-area spacing, and inter-button spacing.

use std::collections::BTreeMap;
use std::ops::Neg;
use std::sync::Arc;

use crate::prelude::*;

/// Standard GTK header bar icon size (`GTK_ICON_SIZE_MENU`, 16 px).
pub const NAV_BUTTON_ICON_SIZE: i32 = 16;

/// Standard spacing between GTK header bar navigation buttons (from `GtkHeaderBar` spec).
pub const HEADER_SPACING: i32 = 6;

/// Default ARGB pixel format fourcc (`VLC_CODEC_ARGB`).
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");

/// Client-side-decoration button type (`enum vlc_qt_theme_csd_button_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(usize)]
pub enum VlcQtThemeCsdButtonType {
    Maximize = 0,
    Minimize = 1,
    Restore = 2,
    Close = 3,
}

impl VlcQtThemeCsdButtonType {
    /// Number of button types (`VLC_QT_THEME_BUTTON_TYPE_COUNT`).
    pub const COUNT: usize = 4;

    /// All button types in canonical order.
    pub const ALL: [Self; Self::COUNT] = [
        Self::Maximize,
        Self::Minimize,
        Self::Restore,
        Self::Close,
    ];

    /// GTK CSS style class associated with this button type.
    pub const fn style_class(self) -> &'static str {
        match self {
            Self::Minimize => "minimize",
            Self::Maximize | Self::Restore => "maximize",
            Self::Close => "close",
        }
    }

    /// Freedesktop symbolic icon name for this button type.
    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::Minimize => "window-minimize-symbolic",
            Self::Maximize => "window-maximize-symbolic",
            Self::Restore => "window-restore-symbolic",
            Self::Close => "window-close-symbolic",
        }
    }
}

/// Client-side-decoration button interaction state (`enum vlc_qt_theme_csd_button_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(usize)]
pub enum VlcQtThemeCsdButtonState {
    Disabled = 0,
    Hovered = 1,
    Normal = 2,
    Pressed = 3,
}

impl VlcQtThemeCsdButtonState {
    /// Number of button states (`VLC_QT_THEME_BUTTON_STATE_COUNT`).
    pub const COUNT: usize = 4;

    /// All button states in canonical order.
    pub const ALL: [Self; Self::COUNT] = [
        Self::Disabled,
        Self::Hovered,
        Self::Normal,
        Self::Pressed,
    ];
}

/// 2D non-negative integer size (`gtk::MySize` from `gtk_compat.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default, Hash)]
pub struct MySize {
    width: i32,
    height: i32,
}

impl MySize {
    /// Creates a new size, clamping negative dimensions to `0`.
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width: width.max(0),
            height: height.max(0),
        }
    }

    /// Returns `true` if either width or height is `0`.
    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    pub const fn width(self) -> i32 {
        self.width
    }

    pub const fn height(self) -> i32 {
        self.height
    }

    pub fn set_width(&mut self, width: i32) {
        self.width = width.max(0);
    }

    pub fn set_height(&mut self, height: i32) {
        self.height = height.max(0);
    }
}

/// Edge insets (`gtk::MyInset` from `gtk_compat.h`).
///
/// Mirrors the C++ default-initialized sentinel values (`-1` on all edges).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MyInset {
    top: i32,
    bottom: i32,
    left: i32,
    right: i32,
}

impl Default for MyInset {
    fn default() -> Self {
        Self {
            top: -1,
            bottom: -1,
            left: -1,
            right: -1,
        }
    }
}

impl MyInset {
    /// Creates an inset from `(left, right, top, bottom)` matching `MyInset(int l, int r, int t, int b)`.
    pub const fn new(left: i32, right: i32, top: i32, bottom: i32) -> Self {
        Self {
            top,
            bottom,
            left,
            right,
        }
    }

    /// Creates a uniform zero inset.
    pub const fn zero() -> Self {
        Self {
            top: 0,
            bottom: 0,
            left: 0,
            right: 0,
        }
    }

    pub const fn left(self) -> i32 {
        self.left
    }

    pub const fn right(self) -> i32 {
        self.right
    }

    pub const fn top(self) -> i32 {
        self.top
    }

    pub const fn bottom(self) -> i32 {
        self.bottom
    }

    /// Total horizontal inset (`left + right`).
    pub const fn width(self) -> i32 {
        self.left.saturating_add(self.right)
    }

    /// Total vertical inset (`top + bottom`).
    pub const fn height(self) -> i32 {
        self.top.saturating_add(self.bottom)
    }
}

impl Neg for MyInset {
    type Output = Self;

    fn neg(self) -> Self::Output {
        Self {
            top: -self.top,
            bottom: -self.bottom,
            left: -self.left,
            right: -self.right,
        }
    }
}

/// Owned pixel buffer backing a `VLCPicturePtr`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPicture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Reference-counted picture handle (`VLCPicturePtr` from `gtk_compat.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcPicturePtr {
    inner: Option<Arc<VlcPicture>>,
}

impl VlcPicturePtr {
    /// Creates an empty (null) picture pointer.
    pub const fn null() -> Self {
        Self { inner: None }
    }

    /// Allocates a new picture buffer with 4 bytes per pixel (`ARGB` / `RGBA`).
    ///
    /// Returns a null handle when `width <= 0`, `height <= 0`, or the byte size overflows.
    pub fn new(chroma: VlcFourcc, width: i32, height: i32) -> Self {
        if width <= 0 || height <= 0 {
            return Self::null();
        }
        let w = width as u32;
        let h = height as u32;
        let Some(byte_len) = (w as usize)
            .checked_mul(h as usize)
            .and_then(|px| px.checked_mul(4))
        else {
            return Self::null();
        };
        Self {
            inner: Some(Arc::new(VlcPicture {
                chroma,
                width: w,
                height: h,
                pixels: vec![0u8; byte_len],
            })),
        }
    }

    /// Allocates a picture filled with deterministic button glyph tint data.
    pub fn with_rgba(chroma: VlcFourcc, width: i32, height: i32, rgba: [u8; 4]) -> Self {
        if width <= 0 || height <= 0 {
            return Self::null();
        }
        let w = width as u32;
        let h = height as u32;
        let Some(px_count) = (w as usize).checked_mul(h as usize) else {
            return Self::null();
        };
        let Some(byte_len) = px_count.checked_mul(4) else {
            return Self::null();
        };
        let mut pixels = Vec::with_capacity(byte_len);
        for _ in 0..px_count {
            pixels.extend_from_slice(&rgba);
        }
        Self {
            inner: Some(Arc::new(VlcPicture {
                chroma,
                width: w,
                height: h,
                pixels,
            })),
        }
    }

    /// Returns a reference to the underlying picture if non-null (`VLCPicturePtr::get()`).
    pub fn get(&self) -> Option<&VlcPicture> {
        self.inner.as_deref()
    }

    /// Returns `true` if this handle is empty/null.
    pub fn is_null(&self) -> bool {
        self.inner.is_none()
    }
}

/// Abstract navigation button provider interface (`views::NavButtonProvider`).
pub trait NavButtonProvider {
    /// Re-renders cached button images and layout metrics for the given top-area height and window state.
    fn redraw_images(&mut self, top_area_height: i32, maximized: bool, active: bool);

    /// Returns the rendered image for `button_type` in `state`.
    fn get_image(
        &self,
        button_type: VlcQtThemeCsdButtonType,
        state: VlcQtThemeCsdButtonState,
    ) -> VlcResult<VlcPicturePtr>;

    /// Returns the computed margin inset for `button_type`.
    fn get_nav_button_margin(&self, button_type: VlcQtThemeCsdButtonType) -> VlcResult<MyInset>;

    /// Returns the scaled spacing inset around the header top area.
    fn get_top_area_spacing(&self) -> MyInset;

    /// Returns the scaled horizontal spacing between adjacent navigation buttons.
    fn get_inter_nav_button_spacing(&self) -> i32;
}

/// GTK theme style metrics used when rendering CSD navigation buttons without a live X11/Wayland display.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GtkNavStyleMetrics {
    pub header_padding: MyInset,
    pub button_size: MySize,
    pub button_margin: MyInset,
    pub inter_button_spacing: i32,
}

impl Default for GtkNavStyleMetrics {
    fn default() -> Self {
        Self {
            header_padding: MyInset::new(6, 6, 6, 6),
            button_size: MySize::new(24, 24),
            button_margin: MyInset::new(2, 2, 0, 0),
            inter_button_spacing: HEADER_SPACING,
        }
    }
}

/// Pure-Rust port of `gtk::NavButtonProviderGtk`.
///
/// Caches rendered CSD button images, per-button margins, top-area spacing, and
/// inter-button spacing computed for a GTK header bar.
#[derive(Debug, Clone, PartialEq)]
pub struct NavButtonProviderGtk {
    button_images: BTreeMap<VlcQtThemeCsdButtonType, BTreeMap<VlcQtThemeCsdButtonState, VlcPicturePtr>>,
    button_margins: BTreeMap<VlcQtThemeCsdButtonType, MyInset>,
    top_area_spacing: MyInset,
    inter_button_spacing: i32,
    style_metrics: GtkNavStyleMetrics,
}

impl Default for NavButtonProviderGtk {
    fn default() -> Self {
        Self::new()
    }
}

impl NavButtonProviderGtk {
    /// Constructs an unpopulated `NavButtonProviderGtk` (`NavButtonProviderGtk::NavButtonProviderGtk()`).
    pub fn new() -> Self {
        Self {
            button_images: BTreeMap::new(),
            button_margins: BTreeMap::new(),
            top_area_spacing: MyInset::default(),
            inter_button_spacing: 0,
            style_metrics: GtkNavStyleMetrics::default(),
        }
    }

    /// Constructs a `NavButtonProviderGtk` with custom GTK style metrics.
    pub fn with_metrics(style_metrics: GtkNavStyleMetrics) -> Self {
        Self {
            style_metrics,
            ..Self::new()
        }
    }

    /// Updates cached button images and layout spacing (`NavButtonProviderGtk::RedrawImages`).
    pub fn redraw_images(&mut self, top_area_height: i32, maximized: bool, active: bool) {
        self.button_images.clear();
        self.button_margins.clear();

        let header_padding = self.style_metrics.header_padding;
        let base_size = self.style_metrics.button_size;
        let base_margin = self.style_metrics.button_margin;

        let display_types = [
            VlcQtThemeCsdButtonType::Minimize,
            if maximized {
                VlcQtThemeCsdButtonType::Restore
            } else {
                VlcQtThemeCsdButtonType::Maximize
            },
            VlcQtThemeCsdButtonType::Close,
        ];

        let mut scale: f64 = 1.0;
        if top_area_height <= 0 {
            scale = 0.0;
        } else {
            for _ in display_types {
                let button_unconstrained_height =
                    base_size.height() + base_margin.top() + base_margin.bottom();
                let needed_height =
                    header_padding.top() + button_unconstrained_height + header_padding.bottom();
                if needed_height > top_area_height && needed_height > 0 {
                    scale = scale.min(top_area_height as f64 / needed_height as f64);
                }
            }
        }

        self.top_area_spacing = MyInset::new(
            (scale * header_padding.left() as f64).round() as i32,
            (scale * header_padding.right() as f64).round() as i32,
            (scale * header_padding.top() as f64).round() as i32,
            (scale * header_padding.bottom() as f64).round() as i32,
        );
        self.inter_button_spacing =
            (scale * self.style_metrics.inter_button_spacing as f64).round() as i32;

        for button_type in display_types {
            let button_height =
                scale * (base_size.height() + base_margin.top() + base_margin.bottom()) as f64;
            let available_height = top_area_height.max(0) as f64
                - scale * (header_padding.top() + header_padding.bottom()) as f64;
            let scaled_button_offset = (available_height - button_height) / 2.0;

            let scaled_size = MySize::new(
                (scale * base_size.width() as f64).round() as i32,
                (scale * base_size.height() as f64).round() as i32,
            );
            let scaled_margin = MyInset::new(
                (scale * base_margin.left() as f64).round() as i32,
                (scale * base_margin.right() as f64).round() as i32,
                (scale * (header_padding.top() + base_margin.top()) as f64 + scaled_button_offset)
                    .round() as i32,
                0,
            );
            self.button_margins.insert(button_type, scaled_margin);

            let mut state_map = BTreeMap::new();
            for state in VlcQtThemeCsdButtonState::ALL {
                let pic = if scaled_size.is_empty() {
                    VlcPicturePtr::null()
                } else {
                    let rgba = button_state_rgba(button_type, state, active);
                    VlcPicturePtr::with_rgba(
                        VLC_CODEC_ARGB,
                        scaled_size.width(),
                        scaled_size.height(),
                        rgba,
                    )
                };
                state_map.insert(state, pic);
            }
            self.button_images.insert(button_type, state_map);
        }
    }

    /// Retrieves a cached button image (`NavButtonProviderGtk::GetImage`).
    pub fn get_image(
        &self,
        button_type: VlcQtThemeCsdButtonType,
        state: VlcQtThemeCsdButtonState,
    ) -> VlcResult<VlcPicturePtr> {
        let states = self.button_images.get(&button_type).ok_or_else(|| {
            VlcError::NotFound(format!("missing nav button images for {button_type:?}"))
        })?;
        states.get(&state).cloned().ok_or_else(|| {
            VlcError::NotFound(format!(
                "missing nav button image for {button_type:?} in state {state:?}"
            ))
        })
    }

    /// Retrieves a cached button margin (`NavButtonProviderGtk::GetNavButtonMargin`).
    pub fn get_nav_button_margin(&self, button_type: VlcQtThemeCsdButtonType) -> VlcResult<MyInset> {
        self.button_margins.get(&button_type).copied().ok_or_else(|| {
            VlcError::NotFound(format!("missing nav button margin for {button_type:?}"))
        })
    }

    /// Returns the cached top-area spacing (`NavButtonProviderGtk::GetTopAreaSpacing`).
    pub const fn get_top_area_spacing(&self) -> MyInset {
        self.top_area_spacing
    }

    /// Returns the cached inter-button spacing (`NavButtonProviderGtk::GetInterNavButtonSpacing`).
    pub const fn get_inter_nav_button_spacing(&self) -> i32 {
        self.inter_button_spacing
    }

    /// Returns the active style metrics configuration.
    pub const fn style_metrics(&self) -> GtkNavStyleMetrics {
        self.style_metrics
    }
}

impl NavButtonProvider for NavButtonProviderGtk {
    fn redraw_images(&mut self, top_area_height: i32, maximized: bool, active: bool) {
        Self::redraw_images(self, top_area_height, maximized, active);
    }

    fn get_image(
        &self,
        button_type: VlcQtThemeCsdButtonType,
        state: VlcQtThemeCsdButtonState,
    ) -> VlcResult<VlcPicturePtr> {
        Self::get_image(self, button_type, state)
    }

    fn get_nav_button_margin(&self, button_type: VlcQtThemeCsdButtonType) -> VlcResult<MyInset> {
        Self::get_nav_button_margin(self, button_type)
    }

    fn get_top_area_spacing(&self) -> MyInset {
        Self::get_top_area_spacing(self)
    }

    fn get_inter_nav_button_spacing(&self) -> i32 {
        Self::get_inter_nav_button_spacing(self)
    }
}

const fn button_state_rgba(
    button_type: VlcQtThemeCsdButtonType,
    state: VlcQtThemeCsdButtonState,
    active: bool,
) -> [u8; 4] {
    let alpha = match (state, active) {
        (VlcQtThemeCsdButtonState::Disabled, _) => 96,
        (_, false) => 160,
        _ => 255,
    };
    match (button_type, state) {
        (VlcQtThemeCsdButtonType::Close, VlcQtThemeCsdButtonState::Hovered) => [alpha, 224, 64, 64],
        (VlcQtThemeCsdButtonType::Close, VlcQtThemeCsdButtonState::Pressed) => [alpha, 192, 32, 32],
        (_, VlcQtThemeCsdButtonState::Hovered) => [alpha, 210, 210, 210],
        (_, VlcQtThemeCsdButtonState::Pressed) => [alpha, 170, 170, 170],
        _ => [alpha, 235, 235, 235],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inset_defaults_and_negation_match_gtk_compat() {
        let def = MyInset::default();
        assert_eq!(
            (def.left(), def.right(), def.top(), def.bottom()),
            (-1, -1, -1, -1)
        );
        let inset = MyInset::new(4, 8, 2, 6);
        assert_eq!(inset.width(), 12);
        assert_eq!(inset.height(), 8);
        let neg = -inset;
        assert_eq!((neg.left(), neg.right(), neg.top(), neg.bottom()), (-4, -8, -2, -6));
    }

    #[test]
    fn redraw_populates_all_display_buttons_and_states() {
        let mut provider = NavButtonProviderGtk::new();
        provider.redraw_images(40, false, true);

        assert_eq!(provider.get_inter_nav_button_spacing(), HEADER_SPACING);
        assert_eq!(provider.get_top_area_spacing(), MyInset::new(6, 6, 6, 6));

        for btn in [
            VlcQtThemeCsdButtonType::Minimize,
            VlcQtThemeCsdButtonType::Maximize,
            VlcQtThemeCsdButtonType::Close,
        ] {
            let margin = provider.get_nav_button_margin(btn).expect("margin populated");
            assert_eq!(margin.left(), 2);
            assert_eq!(margin.right(), 2);
            for state in VlcQtThemeCsdButtonState::ALL {
                let pic = provider.get_image(btn, state).expect("image populated");
                let inner = pic.get().expect("non-null image for positive top_area_height");
                assert_eq!(inner.chroma, VLC_CODEC_ARGB);
                assert_eq!((inner.width, inner.height), (24, 24));
            }
        }

        // Restore is not populated when maximized == false.
        assert!(matches!(
            provider.get_nav_button_margin(VlcQtThemeCsdButtonType::Restore),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn redraw_maximized_switches_to_restore_and_scales_down_small_top_area() {
        let mut provider = NavButtonProviderGtk::new();
        provider.redraw_images(18, true, false);

        assert!(provider.get_nav_button_margin(VlcQtThemeCsdButtonType::Restore).is_ok());
        assert!(provider.get_nav_button_margin(VlcQtThemeCsdButtonType::Maximize).is_err());

        // needed_height = 6 + 24 + 6 = 36, top_area_height = 18 => scale = 0.5
        assert_eq!(provider.get_inter_nav_button_spacing(), 3);
        let pic = provider
            .get_image(VlcQtThemeCsdButtonType::Close, VlcQtThemeCsdButtonState::Normal)
            .expect("close normal image");
        let inner = pic.get().expect("non-null scaled image");
        assert_eq!((inner.width, inner.height), (12, 12));
        // Inactive window reduces alpha to 160 in ARGB.
        assert_eq!(inner.pixels[0], 160);
    }

    #[test]
    fn zero_height_top_area_yields_null_pictures() {
        let mut provider = NavButtonProviderGtk::new();
        provider.redraw_images(0, false, true);

        let pic = provider
            .get_image(VlcQtThemeCsdButtonType::Close, VlcQtThemeCsdButtonState::Normal)
            .expect("entry exists");
        assert!(pic.is_null());
        assert_eq!(provider.get_inter_nav_button_spacing(), 0);
    }
}
