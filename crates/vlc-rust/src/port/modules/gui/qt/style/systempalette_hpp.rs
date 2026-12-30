//! Pure-Rust port of `videolan/vlc` header `modules/gui/qt/style/systempalette.hpp`.
//!
//! Copyright (C) 2020 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU General Public License for more details.
//!
//! You should have received a copy of the GNU General Public License
//! along with this program; if not, write to the Free Software
//! Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Pure-Rust RGBA color equivalent to `QColor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Self = Self::from_rgb(0x00, 0x00, 0x00);
    pub const WHITE: Self = Self::from_rgb(0xFF, 0xFF, 0xFF);
    pub const RED: Self = Self::from_rgb(0xFF, 0x00, 0x00);
    pub const GREEN: Self = Self::from_rgb(0x00, 0xFF, 0x00);
    pub const MAGENTA: Self = Self::from_rgb(0xFF, 0x00, 0xFF);

    /// Construct an opaque RGB color.
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 0xFF }
    }

    /// Construct an RGBA color.
    pub const fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Construct a color from normalized floating-point RGBA components in `[0.0, 1.0]`.
    pub fn from_rgba_f(r: f64, g: f64, b: f64, a: f64) -> Self {
        let to_u8 = |v: f64| -> u8 { (v.clamp(0.0, 1.0) * 255.0).round() as u8 };
        Self {
            r: to_u8(r),
            g: to_u8(g),
            b: to_u8(b),
            a: to_u8(a),
        }
    }

    /// Parse `#RRGGBB` or `#AARRGGBB` hexadecimal color literals.
    pub fn from_hex(hex: &str) -> VlcResult<Self> {
        let s = hex.strip_prefix('#').unwrap_or(hex);
        match s.len() {
            6 => {
                let r = u8::from_str_radix(&s[0..2], 16)
                    .map_err(|_| VlcError::InvalidArg(format!("invalid red channel in {hex}")))?;
                let g = u8::from_str_radix(&s[2..4], 16)
                    .map_err(|_| VlcError::InvalidArg(format!("invalid green channel in {hex}")))?;
                let b = u8::from_str_radix(&s[4..6], 16)
                    .map_err(|_| VlcError::InvalidArg(format!("invalid blue channel in {hex}")))?;
                Ok(Self::from_rgb(r, g, b))
            }
            8 => {
                let a = u8::from_str_radix(&s[0..2], 16)
                    .map_err(|_| VlcError::InvalidArg(format!("invalid alpha channel in {hex}")))?;
                let r = u8::from_str_radix(&s[2..4], 16)
                    .map_err(|_| VlcError::InvalidArg(format!("invalid red channel in {hex}")))?;
                let g = u8::from_str_radix(&s[4..6], 16)
                    .map_err(|_| VlcError::InvalidArg(format!("invalid green channel in {hex}")))?;
                let b = u8::from_str_radix(&s[6..8], 16)
                    .map_err(|_| VlcError::InvalidArg(format!("invalid blue channel in {hex}")))?;
                Ok(Self::from_rgba(r, g, b, a))
            }
            _ => Err(VlcError::InvalidArg(format!("invalid hex color: {hex}"))),
        }
    }

    /// Return a copy of this color with its alpha scaled to `[0.0, 1.0]`.
    pub fn with_alpha_f(self, alpha: f32) -> Self {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        Self { a, ..self }
    }

    /// Pack into `0xAARRGGBB`.
    pub const fn to_argb_u32(self) -> u32 {
        ((self.a as u32) << 24)
            | ((self.r as u32) << 16)
            | ((self.g as u32) << 8)
            | (self.b as u32)
    }
}

/// Standard color definitions from `COLOR_DEFINITION(...)` in `systempalette.hpp`.
pub const ORANGE_500: Color = Color::from_rgb(0xFF, 0x88, 0x00);
pub const ORANGE_800: Color = Color::from_rgb(0xFF, 0x61, 0x0A);
pub const ORANGE_400: Color = Color::from_rgb(0xF8, 0x9A, 0x06);
pub const ORANGE_200: Color = Color::from_rgb(0xE2, 0x9A, 0x06);

pub const DARK_GREY_100: Color = Color::from_rgb(0x0F, 0x0F, 0x0F);
pub const DARK_GREY_200: Color = Color::from_rgb(0x1E, 0x1E, 0x1E);
pub const DARK_GREY_300: Color = Color::from_rgb(0x21, 0x21, 0x21);
pub const DARK_GREY_400: Color = Color::from_rgb(0x24, 0x24, 0x24);
pub const DARK_GREY_500: Color = Color::from_rgb(0x27, 0x27, 0x27);
pub const DARK_GREY_600: Color = Color::from_rgb(0x2A, 0x2A, 0x2A);
pub const DARK_GREY_700: Color = Color::from_rgb(0x2D, 0x2D, 0x2D);
pub const DARK_GREY_800: Color = Color::from_rgb(0x30, 0x30, 0x30);

pub const LIGHT_GREY_100: Color = Color::from_rgb(0xFA, 0xFA, 0xFA);
pub const LIGHT_GREY_200: Color = Color::from_rgb(0xF6, 0xF6, 0xF6);
pub const LIGHT_GREY_300: Color = Color::from_rgb(0xF2, 0xF2, 0xF2);
pub const LIGHT_GREY_400: Color = Color::from_rgb(0xED, 0xED, 0xED);
pub const LIGHT_GREY_500: Color = Color::from_rgb(0xE9, 0xE9, 0xE9);
pub const LIGHT_GREY_600: Color = Color::from_rgb(0xE5, 0xE5, 0xE5);
pub const LIGHT_GREY_700: Color = Color::from_rgb(0xE0, 0xE0, 0xE0);

pub const RED_500: Color = Color::from_rgb(0xFF, 0x00, 0x00);

/// Palette source selection (`ColorSchemeModel::ColorScheme`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum ColorScheme {
    System = 0,
    #[default]
    Day = 1,
    Night = 2,
}

/// Theme color state (`Theme::ColorState` / `vlc_qt_theme_color_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u8)]
pub enum ThemeColorState {
    #[default]
    Normal = 0,
    Disabled = 1,
    Pressed = 2,
    Hovered = 3,
    Focused = 4,
}

pub const VQTC_STATE_COUNT: usize = 5;

/// Theme color section (`Theme::ColorSection` / `vlc_qt_theme_color_section`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u8)]
pub enum ThemeColorSection {
    #[default]
    Fg = 0,
    Bg = 1,
    Decoration = 2,
}

pub const VQTC_SECTION_COUNT: usize = 3;

/// Theme color set (`Theme::ColorSet` / `vlc_qt_theme_color_set`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u16)]
pub enum ThemeColorSet {
    #[default]
    View = 0,
    Window = 1,
    Item = 2,
    Badge = 3,
    ButtonStandard = 4,
    ButtonAccent = 5,
    TabButton = 6,
    ToolButton = 7,
    Switch = 8,
    MenuBar = 9,
    Tooltip = 10,
    Slider = 11,
    ComboBox = 12,
    SpinBox = 13,
    TextField = 14,
}

pub const VQTC_SET_COUNT: usize = 15;

/// Theme color role name (`Theme::ColorName` / `vlc_qt_theme_color_name`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u8)]
pub enum ThemeColorName {
    #[default]
    Primary = 0,
    Secondary = 1,
    Highlight = 2,
    Link = 3,
    Positive = 4,
    Neutral = 5,
    Negative = 6,
    VisualFocus = 7,
    Border = 8,
    Accent = 9,
    Shadow = 10,
    Separator = 11,
    Indicator = 12,
}

pub const VQTC_NAME_COUNT: usize = 13;

/// Theme image category (`vlc_qt_theme_image_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum ThemeImageType {
    #[default]
    CsdButton = 0,
}

/// Client-side decoration button kind (`vlc_qt_theme_csd_button_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum CsdButtonType {
    #[default]
    Maximize = 0,
    Minimize = 1,
    Restore = 2,
    Close = 3,
}

pub const VLC_QT_THEME_BUTTON_TYPE_COUNT: usize = 4;

/// Client-side decoration button interaction state (`vlc_qt_theme_csd_button_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum CsdButtonState {
    Disabled = 0,
    Hovered = 1,
    #[default]
    Normal = 2,
    Pressed = 3,
}

pub const VLC_QT_THEME_BUTTON_STATE_COUNT: usize = 4;

/// Pixel format for `PaletteImage` returned by `get_csd_image`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PaletteImageFormat {
    #[default]
    Invalid,
    Argb32Premultiplied,
    Rgba8888Premultiplied,
    Rgb888,
}

/// Pure-Rust representation of `QImage` returned from CSD button queries.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PaletteImage {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub format: PaletteImageFormat,
    pub pixels: Vec<u8>,
}

impl PaletteImage {
    /// Returns `true` when the image carries no valid pixel dimensions or format.
    pub fn is_null(&self) -> bool {
        self.width == 0
            || self.height == 0
            || self.format == PaletteImageFormat::Invalid
            || self.pixels.is_empty()
    }
}

/// Request parameters forwarded to a theme provider for rendering a CSD button.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CsdImageSettings {
    pub window_scale_factor: f32,
    pub user_scale_factor: f32,
    pub button_type: CsdButtonType,
    pub state: CsdButtonState,
    pub maximized: bool,
    pub active: bool,
    pub banner_height: i32,
}

impl Default for CsdImageSettings {
    fn default() -> Self {
        Self {
            window_scale_factor: 1.0,
            user_scale_factor: 1.0,
            button_type: CsdButtonType::Maximize,
            state: CsdButtonState::Normal,
            maximized: false,
            active: true,
            banner_height: 0,
        }
    }
}

/// Client-side decoration layout metrics (`class CSDMetrics`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CsdMetrics {
    pub inter_nav_button_spacing: i32,
    pub csd_frame_margin_left: i32,
    pub csd_frame_margin_right: i32,
    pub csd_frame_margin_top: i32,
    pub csd_frame_margin_bottom: i32,
}

/// Main interface context handle placeholder (`MainCtx*`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MainCtxHandle {
    pub id: u64,
    pub device_pixel_ratio: u32,
    pub user_scale_factor_millis: u32,
    pub accent_color_pref: String,
}

impl MainCtxHandle {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            device_pixel_ratio: 1,
            user_scale_factor_millis: 1000,
            accent_color_pref: "default".to_string(),
        }
    }

    pub fn window_scale_factor(&self) -> f32 {
        self.device_pixel_ratio.max(1) as f32
    }

    pub fn user_scale_factor(&self) -> f32 {
        self.user_scale_factor_millis.max(1) as f32 / 1000.0
    }
}

/// Palette color entry emitted by an external `ThemeProvider`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ThemeColorEntry {
    pub set: ThemeColorSet,
    pub section: ThemeColorSection,
    pub name: ThemeColorName,
    pub state: ThemeColorState,
    pub color: Color,
}

/// Pure-Rust trait modeling `vlc_qt_theme_provider_t` operations used by `ExternalPaletteImpl`.
pub trait ThemeProvider: std::fmt::Debug {
    fn is_theme_dark(&self) -> bool {
        false
    }

    fn update_palette(&mut self) -> VlcResult<Vec<ThemeColorEntry>> {
        Err(VlcError::Generic("theme provider has no palette updater".into()))
    }

    fn support_theme_image(&self, _image_type: ThemeImageType) -> bool {
        false
    }

    fn get_theme_image(
        &mut self,
        _image_type: ThemeImageType,
        _settings: &CsdImageSettings,
    ) -> Option<PaletteImage> {
        None
    }

    fn get_theme_metrics(&self, _image_type: ThemeImageType) -> Option<CsdMetrics> {
        None
    }
}

/// Signal event counters for `SystemPalette` and `ExternalPaletteImpl`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PaletteSignalCounts {
    pub source_changed: u64,
    pub palette_changed: u64,
    pub has_csd_image_changed: u64,
    pub ctx_changed: u64,
    pub csd_metrics_changed: u64,
}

/// Pure-Rust port of `ExternalPaletteImpl`.
///
/// Bridges an external `ThemeProvider` into `SystemPalette`, caching CSD metrics
/// and forwarding palette/CSD queries.
#[derive(Debug)]
pub struct ExternalPaletteImpl {
    ctx: Option<MainCtxHandle>,
    provider: Option<Box<dyn ThemeProvider>>,
    csd_metrics: Option<CsdMetrics>,
    initialized: bool,
    palette_changed_count: u64,
    csd_metrics_changed_count: u64,
}

impl ExternalPaletteImpl {
    /// Construct a new `ExternalPaletteImpl` attached to an optional `MainCtxHandle`.
    pub fn new(ctx: Option<MainCtxHandle>, provider: Option<Box<dyn ThemeProvider>>) -> Self {
        Self {
            ctx,
            provider,
            csd_metrics: None,
            initialized: false,
            palette_changed_count: 0,
            csd_metrics_changed_count: 0,
        }
    }

    /// Initialize the external theme provider (`ExternalPaletteImpl::init`).
    pub fn init(&mut self) -> bool {
        if self.ctx.is_some() && self.provider.is_some() {
            self.initialized = true;
            true
        } else {
            self.initialized = false;
            false
        }
    }

    /// Returns `true` when the external theme reports a dark mode palette.
    pub fn is_theme_dark(&self) -> bool {
        self.provider
            .as_ref()
            .map(|p| p.is_theme_dark())
            .unwrap_or(false)
    }

    /// Query a CSD button image from the external provider (`ExternalPaletteImpl::getCSDImage`).
    pub fn get_csd_image(
        &mut self,
        button_type: CsdButtonType,
        state: CsdButtonState,
        maximized: bool,
        active: bool,
        banner_height: i32,
    ) -> PaletteImage {
        let Some(provider) = self.provider.as_mut() else {
            return PaletteImage::default();
        };
        let settings = CsdImageSettings {
            window_scale_factor: self
                .ctx
                .as_ref()
                .map(MainCtxHandle::window_scale_factor)
                .unwrap_or(1.0),
            user_scale_factor: self
                .ctx
                .as_ref()
                .map(MainCtxHandle::user_scale_factor)
                .unwrap_or(1.0),
            button_type,
            state,
            maximized,
            active,
            banner_height,
        };
        provider
            .get_theme_image(ThemeImageType::CsdButton, &settings)
            .unwrap_or_default()
    }

    /// Return the currently cached CSD metrics (`ExternalPaletteImpl::getCSDMetrics`).
    pub fn get_csd_metrics(&self) -> Option<&CsdMetrics> {
        self.csd_metrics.as_ref()
    }

    /// Return whether the external provider supplies CSD images (`ExternalPaletteImpl::hasCSDImages`).
    pub fn has_csd_images(&self) -> bool {
        self.provider
            .as_ref()
            .map(|p| p.support_theme_image(ThemeImageType::CsdButton))
            .unwrap_or(false)
    }

    /// Refresh palette entries from the external provider (`ExternalPaletteImpl::update`).
    pub fn update(&mut self) -> VlcResult<Vec<ThemeColorEntry>> {
        let Some(provider) = self.provider.as_mut() else {
            return Err(VlcError::Generic("no external theme provider".into()));
        };
        let entries = provider.update_palette()?;
        self.palette_changed_count = self.palette_changed_count.saturating_add(1);
        Ok(entries)
    }

    /// Refresh cached theme metrics (`ExternalPaletteImpl::updateMetrics`).
    pub fn update_metrics(&mut self, image_type: ThemeImageType) {
        if image_type != ThemeImageType::CsdButton {
            return;
        }
        self.csd_metrics = self
            .provider
            .as_ref()
            .and_then(|p| p.get_theme_metrics(ThemeImageType::CsdButton));
        self.csd_metrics_changed_count = self.csd_metrics_changed_count.saturating_add(1);
    }

    /// Number of times `paletteChanged` has fired on this implementation.
    pub fn palette_changed_count(&self) -> u64 {
        self.palette_changed_count
    }

    /// Number of times `CSDMetricsChanged` has fired on this implementation.
    pub fn csd_metrics_changed_count(&self) -> u64 {
        self.csd_metrics_changed_count
    }

    /// Whether `init()` succeeded.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }
}

/// Encode `(colorSet, section, name, state)` into the `quint64` key used by `SystemPalette::m_colorMap`.
pub const fn make_color_key(
    color_set: ThemeColorSet,
    section: ThemeColorSection,
    name: ThemeColorName,
    state: ThemeColorState,
) -> u64 {
    ((color_set as u64) << 16)
        + ((name as u64) << 8)
        + ((section as u64) << 4)
        + (state as u64)
}

/// Pure-Rust port of `class SystemPalette`.
#[derive(Debug)]
pub struct SystemPalette {
    // Standard color definitions used by light/dark themes
    orange500: Color,
    orange800: Color,
    orange400: Color,
    orange200: Color,

    dark_grey100: Color,
    dark_grey200: Color,
    dark_grey300: Color,
    dark_grey400: Color,
    dark_grey500: Color,
    dark_grey600: Color,
    dark_grey700: Color,
    dark_grey800: Color,

    light_grey100: Color,
    light_grey200: Color,
    light_grey300: Color,
    light_grey400: Color,
    light_grey500: Color,
    light_grey600: Color,
    light_grey700: Color,

    red500: Color,

    ctx: Option<MainCtxHandle>,
    source: ColorScheme,
    is_dark: bool,
    has_csd_image: bool,
    palette_priv: Option<ExternalPaletteImpl>,
    pending_external_provider: Option<Box<dyn ThemeProvider>>,
    color_map: BTreeMap<u64, Color>,
    signals: PaletteSignalCounts,
}

impl Default for SystemPalette {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemPalette {
    /// Construct a `SystemPalette` with VLC's default `Day` source and color constants.
    pub fn new() -> Self {
        Self {
            orange500: ORANGE_500,
            orange800: ORANGE_800,
            orange400: ORANGE_400,
            orange200: ORANGE_200,
            dark_grey100: DARK_GREY_100,
            dark_grey200: DARK_GREY_200,
            dark_grey300: DARK_GREY_300,
            dark_grey400: DARK_GREY_400,
            dark_grey500: DARK_GREY_500,
            dark_grey600: DARK_GREY_600,
            dark_grey700: DARK_GREY_700,
            dark_grey800: DARK_GREY_800,
            light_grey100: LIGHT_GREY_100,
            light_grey200: LIGHT_GREY_200,
            light_grey300: LIGHT_GREY_300,
            light_grey400: LIGHT_GREY_400,
            light_grey500: LIGHT_GREY_500,
            light_grey600: LIGHT_GREY_600,
            light_grey700: LIGHT_GREY_700,
            red500: RED_500,
            ctx: None,
            source: ColorScheme::Day,
            is_dark: false,
            has_csd_image: false,
            palette_priv: None,
            pending_external_provider: None,
            color_map: BTreeMap::new(),
            signals: PaletteSignalCounts::default(),
        }
    }

    /// Attach an optional external `ThemeProvider` used when `source == ColorScheme::System`.
    pub fn set_external_provider(&mut self, provider: Option<Box<dyn ThemeProvider>>) {
        self.pending_external_provider = provider;
    }

    // Standard color property getters generated by COLOR_DEFINITION in C++
    pub const fn orange500(&self) -> Color {
        self.orange500
    }
    pub const fn orange800(&self) -> Color {
        self.orange800
    }
    pub const fn orange400(&self) -> Color {
        self.orange400
    }
    pub const fn orange200(&self) -> Color {
        self.orange200
    }
    pub const fn dark_grey100(&self) -> Color {
        self.dark_grey100
    }
    pub const fn dark_grey200(&self) -> Color {
        self.dark_grey200
    }
    pub const fn dark_grey300(&self) -> Color {
        self.dark_grey300
    }
    pub const fn dark_grey400(&self) -> Color {
        self.dark_grey400
    }
    pub const fn dark_grey500(&self) -> Color {
        self.dark_grey500
    }
    pub const fn dark_grey600(&self) -> Color {
        self.dark_grey600
    }
    pub const fn dark_grey700(&self) -> Color {
        self.dark_grey700
    }
    pub const fn dark_grey800(&self) -> Color {
        self.dark_grey800
    }
    pub const fn light_grey100(&self) -> Color {
        self.light_grey100
    }
    pub const fn light_grey200(&self) -> Color {
        self.light_grey200
    }
    pub const fn light_grey300(&self) -> Color {
        self.light_grey300
    }
    pub const fn light_grey400(&self) -> Color {
        self.light_grey400
    }
    pub const fn light_grey500(&self) -> Color {
        self.light_grey500
    }
    pub const fn light_grey600(&self) -> Color {
        self.light_grey600
    }
    pub const fn light_grey700(&self) -> Color {
        self.light_grey700
    }
    pub const fn red500(&self) -> Color {
        self.red500
    }

    pub const fn source(&self) -> ColorScheme {
        self.source
    }

    pub const fn is_dark(&self) -> bool {
        self.is_dark
    }

    pub fn ctx(&self) -> Option<&MainCtxHandle> {
        self.ctx.as_ref()
    }

    pub fn has_csd_image(&self) -> bool {
        self.palette_priv
            .as_ref()
            .map(ExternalPaletteImpl::has_csd_images)
            .unwrap_or(false)
    }

    pub fn get_csd_metrics(&self) -> Option<&CsdMetrics> {
        self.palette_priv
            .as_ref()
            .and_then(ExternalPaletteImpl::get_csd_metrics)
    }

    pub fn get_csd_image(
        &mut self,
        button_type: CsdButtonType,
        state: CsdButtonState,
        maximized: bool,
        active: bool,
        banner_height: i32,
    ) -> PaletteImage {
        if !self.has_csd_image() {
            return PaletteImage::default();
        }
        match self.palette_priv.as_mut() {
            Some(priv_impl) => {
                priv_impl.get_csd_image(button_type, state, maximized, active, banner_height)
            }
            None => PaletteImage::default(),
        }
    }

    /// Store a color for `(color_set, section, name, state)`.
    pub fn set_color(
        &mut self,
        color_set: ThemeColorSet,
        section: ThemeColorSection,
        name: ThemeColorName,
        state: ThemeColorState,
        color: Color,
    ) {
        let key = make_color_key(color_set, section, name, state);
        self.color_map.insert(key, color);
    }

    /// Look up a color with VLC's fallback order:
    /// exact `(set, section, name, state)` -> `(set, section, name, Normal)` -> `(View, section, name, state)` -> `Color::MAGENTA`.
    pub fn get_color(
        &self,
        color_set: ThemeColorSet,
        section: ThemeColorSection,
        name: ThemeColorName,
        state: ThemeColorState,
    ) -> Color {
        let key = make_color_key(color_set, section, name, state);
        if let Some(&color) = self.color_map.get(&key) {
            return color;
        }

        let normal_key = make_color_key(color_set, section, name, ThemeColorState::Normal);
        if let Some(&color) = self.color_map.get(&normal_key) {
            return color;
        }

        if color_set != ThemeColorSet::View {
            self.get_color(ThemeColorSet::View, section, name, state)
        } else {
            Color::MAGENTA
        }
    }

    /// Apply accent-color preferences from `ctx` and populate the initial palette (`componentComplete`).
    pub fn component_complete(&mut self) {
        if let Some(ctx) = &self.ctx {
            let pref = ctx.accent_color_pref.as_str();
            if pref != "default" && pref != "system" {
                if let Ok(parsed) = Color::from_hex(pref) {
                    self.orange500 = parsed;
                    // Lighter by 150% in RGB space (matching QColor::lighter(150))
                    let scale = |c: u8| -> u8 { ((c as u16 * 150) / 100).min(255) as u8 };
                    self.orange800 = Color::from_rgba(
                        scale(parsed.r),
                        scale(parsed.g),
                        scale(parsed.b),
                        parsed.a,
                    );
                }
            }
        }
        self.update_palette();
    }

    /// Change the palette source (`SystemPalette::setSource`).
    pub fn set_source(&mut self, source: ColorScheme) {
        if self.source == source {
            return;
        }
        self.source = source;
        self.update_palette();
        self.signals.source_changed = self.signals.source_changed.saturating_add(1);
    }

    /// Attach or replace the main interface context (`SystemPalette::setCtx`).
    pub fn set_ctx(&mut self, ctx: Option<MainCtxHandle>) {
        if self.ctx == ctx {
            return;
        }
        self.ctx = ctx;
        self.signals.ctx_changed = self.signals.ctx_changed.saturating_add(1);
        self.update_palette();
    }

    /// Return emitted signal counters for inspection and testing.
    pub const fn signals(&self) -> PaletteSignalCounts {
        self.signals
    }

    /// Number of entries currently registered in `color_map`.
    pub fn color_count(&self) -> usize {
        self.color_map.len()
    }

    fn update_palette(&mut self) {
        self.palette_priv = None;
        match self.source {
            ColorScheme::System => self.make_system_palette(),
            ColorScheme::Day => self.make_light_palette(),
            ColorScheme::Night => self.make_dark_palette(),
        }
        self.signals.palette_changed = self.signals.palette_changed.saturating_add(1);

        let has_csd = self
            .palette_priv
            .as_ref()
            .map(ExternalPaletteImpl::has_csd_images)
            .unwrap_or(false);
        if self.has_csd_image != has_csd {
            self.has_csd_image = has_csd;
            self.signals.has_csd_image_changed = self.signals.has_csd_image_changed.saturating_add(1);
        }
    }

    fn make_light_palette(&mut self) {
        self.is_dark = false;
        self.color_map.clear();

        let cs = ThemeColorSet::View;
        self.set_color(cs, ThemeColorSection::Bg, ThemeColorName::Primary, ThemeColorState::Normal, self.light_grey100);
        self.set_color(cs, ThemeColorSection::Bg, ThemeColorName::Secondary, ThemeColorState::Normal, Color::WHITE);
        self.set_color(cs, ThemeColorSection::Fg, ThemeColorName::Primary, ThemeColorState::Normal, self.dark_grey300);
        self.set_color(cs, ThemeColorSection::Fg, ThemeColorName::Primary, ThemeColorState::Disabled, Color::BLACK.with_alpha_f(0.3));
        self.set_color(cs, ThemeColorSection::Fg, ThemeColorName::Secondary, ThemeColorState::Normal, Color::BLACK.with_alpha_f(0.7));
        self.set_color(cs, ThemeColorSection::Bg, ThemeColorName::Negative, ThemeColorState::Normal, Color::from_rgb(0xFD, 0xE7, 0xE9));
        self.set_color(cs, ThemeColorSection::Fg, ThemeColorName::Negative, ThemeColorState::Normal, Color::RED);
        self.set_color(cs, ThemeColorSection::Bg, ThemeColorName::Neutral, ThemeColorState::Normal, Color::from_rgb(0xE4, 0xDA, 0xB8));
        self.set_color(cs, ThemeColorSection::Fg, ThemeColorName::Neutral, ThemeColorState::Normal, self.orange800);
        self.set_color(cs, ThemeColorSection::Bg, ThemeColorName::Positive, ThemeColorState::Normal, Color::from_rgb(0xDF, 0xF6, 0xDD));
        self.set_color(cs, ThemeColorSection::Fg, ThemeColorName::Positive, ThemeColorState::Normal, Color::GREEN);
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::VisualFocus, ThemeColorState::Normal, Color::BLACK.with_alpha_f(0.0));
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::VisualFocus, ThemeColorState::Focused, Color::BLACK);
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::Border, ThemeColorState::Normal, Color::BLACK.with_alpha_f(0.4));
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::Border, ThemeColorState::Focused, Color::BLACK.with_alpha_f(0.7));
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::Border, ThemeColorState::Hovered, Color::BLACK.with_alpha_f(0.7));
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::Border, ThemeColorState::Disabled, Color::BLACK.with_alpha_f(0.0));
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::Separator, ThemeColorState::Normal, self.light_grey700);
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::Shadow, ThemeColorState::Normal, Color::BLACK.with_alpha_f(0.22));
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::Accent, ThemeColorState::Normal, self.orange800);
        self.set_color(cs, ThemeColorSection::Fg, ThemeColorName::Link, ThemeColorState::Normal, self.orange800);

        // Window banner & miniplayer
        let win = ThemeColorSet::Window;
        self.set_color(win, ThemeColorSection::Bg, ThemeColorName::Primary, ThemeColorState::Normal, self.light_grey400);
        self.set_color(win, ThemeColorSection::Bg, ThemeColorName::Secondary, ThemeColorState::Normal, self.light_grey400);
        self.set_color(win, ThemeColorSection::Decoration, ThemeColorName::Border, ThemeColorState::Normal, self.light_grey700);

        // Badges
        let badge = ThemeColorSet::Badge;
        self.set_color(badge, ThemeColorSection::Bg, ThemeColorName::Primary, ThemeColorState::Normal, Color::BLACK.with_alpha_f(0.6));
        self.set_color(badge, ThemeColorSection::Fg, ThemeColorName::Primary, ThemeColorState::Normal, Color::WHITE);
    }

    fn make_dark_palette(&mut self) {
        self.is_dark = true;
        self.color_map.clear();

        let cs = ThemeColorSet::View;
        self.set_color(cs, ThemeColorSection::Bg, ThemeColorName::Primary, ThemeColorState::Normal, self.dark_grey200);
        self.set_color(cs, ThemeColorSection::Bg, ThemeColorName::Secondary, ThemeColorState::Normal, self.dark_grey300);
        self.set_color(cs, ThemeColorSection::Fg, ThemeColorName::Primary, ThemeColorState::Normal, Color::WHITE);
        self.set_color(cs, ThemeColorSection::Fg, ThemeColorName::Primary, ThemeColorState::Disabled, Color::WHITE.with_alpha_f(0.3));
        self.set_color(cs, ThemeColorSection::Fg, ThemeColorName::Secondary, ThemeColorState::Normal, Color::WHITE.with_alpha_f(0.7));
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::VisualFocus, ThemeColorState::Normal, Color::WHITE.with_alpha_f(0.0));
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::VisualFocus, ThemeColorState::Focused, Color::WHITE);
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::Border, ThemeColorState::Normal, Color::WHITE.with_alpha_f(0.4));
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::Border, ThemeColorState::Focused, Color::WHITE.with_alpha_f(0.7));
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::Border, ThemeColorState::Hovered, Color::WHITE.with_alpha_f(0.7));
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::Border, ThemeColorState::Disabled, Color::WHITE.with_alpha_f(0.0));
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::Separator, ThemeColorState::Normal, self.dark_grey600);
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::Shadow, ThemeColorState::Normal, Color::BLACK.with_alpha_f(0.4));
        self.set_color(cs, ThemeColorSection::Decoration, ThemeColorName::Accent, ThemeColorState::Normal, self.orange500);
        self.set_color(cs, ThemeColorSection::Fg, ThemeColorName::Link, ThemeColorState::Normal, self.orange500);

        let win = ThemeColorSet::Window;
        self.set_color(win, ThemeColorSection::Bg, ThemeColorName::Primary, ThemeColorState::Normal, self.dark_grey100);
        self.set_color(win, ThemeColorSection::Bg, ThemeColorName::Secondary, ThemeColorState::Normal, self.dark_grey100);
        self.set_color(win, ThemeColorSection::Decoration, ThemeColorName::Border, ThemeColorState::Normal, self.dark_grey600);

        let badge = ThemeColorSet::Badge;
        self.set_color(badge, ThemeColorSection::Bg, ThemeColorName::Primary, ThemeColorState::Normal, Color::WHITE.with_alpha_f(0.6));
        self.set_color(badge, ThemeColorSection::Fg, ThemeColorName::Primary, ThemeColorState::Normal, Color::BLACK);
    }

    fn make_system_palette(&mut self) {
        if let Some(provider) = self.pending_external_provider.take() {
            let mut ext = ExternalPaletteImpl::new(self.ctx.clone(), Some(provider));
            if ext.init() {
                self.is_dark = ext.is_theme_dark();
                self.color_map.clear();
                if let Ok(entries) = ext.update() {
                    for e in entries {
                        self.set_color(e.set, e.section, e.name, e.state, e.color);
                    }
                }
                ext.update_metrics(ThemeImageType::CsdButton);
                if ext.get_csd_metrics().is_some() {
                    self.signals.csd_metrics_changed =
                        self.signals.csd_metrics_changed.saturating_add(1);
                }
                self.palette_priv = Some(ext);
                return;
            }
        }
        // Fallback to light palette when no external system provider is available.
        self.make_light_palette();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct MockThemeProvider {
        dark: bool,
        support_csd: bool,
    }

    impl ThemeProvider for MockThemeProvider {
        fn is_theme_dark(&self) -> bool {
            self.dark
        }

        fn update_palette(&mut self) -> VlcResult<Vec<ThemeColorEntry>> {
            Ok(vec![ThemeColorEntry {
                set: ThemeColorSet::View,
                section: ThemeColorSection::Bg,
                name: ThemeColorName::Primary,
                state: ThemeColorState::Normal,
                color: Color::from_rgb(0x12, 0x34, 0x56),
            }])
        }

        fn support_theme_image(&self, image_type: ThemeImageType) -> bool {
            self.support_csd && image_type == ThemeImageType::CsdButton
        }

        fn get_theme_image(
            &mut self,
            _image_type: ThemeImageType,
            settings: &CsdImageSettings,
        ) -> Option<PaletteImage> {
            if !self.support_csd {
                return None;
            }
            Some(PaletteImage {
                width: 16,
                height: settings.banner_height.max(16) as u32,
                stride: 64,
                format: PaletteImageFormat::Rgba8888Premultiplied,
                pixels: vec![0xFF; 64],
            })
        }

        fn get_theme_metrics(&self, image_type: ThemeImageType) -> Option<CsdMetrics> {
            if image_type == ThemeImageType::CsdButton {
                Some(CsdMetrics {
                    inter_nav_button_spacing: 6,
                    csd_frame_margin_left: 4,
                    csd_frame_margin_right: 4,
                    csd_frame_margin_top: 2,
                    csd_frame_margin_bottom: 4,
                })
            } else {
                None
            }
        }
    }

    #[test]
    fn color_definitions_and_hex_parsing_match_upstream() {
        assert_eq!(ORANGE_500, Color::from_hex("#FF8800").unwrap());
        assert_eq!(ORANGE_800, Color::from_hex("#FF610A").unwrap());
        assert_eq!(DARK_GREY_100, Color::from_hex("#0F0F0F").unwrap());
        assert_eq!(LIGHT_GREY_700, Color::from_hex("#E0E0E0").unwrap());
        assert_eq!(RED_500, Color::from_hex("#FF0000").unwrap());

        let pal = SystemPalette::new();
        assert_eq!(pal.orange500(), ORANGE_500);
        assert_eq!(pal.dark_grey800(), DARK_GREY_800);
        assert_eq!(pal.light_grey100(), LIGHT_GREY_100);
    }

    #[test]
    fn color_key_packing_and_fallback_hierarchy() {
        assert_eq!(
            make_color_key(
                ThemeColorSet::Window,
                ThemeColorSection::Bg,
                ThemeColorName::Secondary,
                ThemeColorState::Hovered,
            ),
            (1 << 16) + (1 << 8) + (1 << 4) + 3
        );

        let mut pal = SystemPalette::new();
        pal.set_source(ColorScheme::Day);
        pal.component_complete();
        assert!(!pal.is_dark());

        // Exact Window Bg Primary -> lightGrey400
        assert_eq!(
            pal.get_color(
                ThemeColorSet::Window,
                ThemeColorSection::Bg,
                ThemeColorName::Primary,
                ThemeColorState::Normal,
            ),
            LIGHT_GREY_400
        );
        // Unset Hovered state falls back to Normal within same set
        assert_eq!(
            pal.get_color(
                ThemeColorSet::Window,
                ThemeColorSection::Bg,
                ThemeColorName::Primary,
                ThemeColorState::Hovered,
            ),
            LIGHT_GREY_400
        );
        // Unset role in Window falls back to View
        assert_eq!(
            pal.get_color(
                ThemeColorSet::Window,
                ThemeColorSection::Fg,
                ThemeColorName::Link,
                ThemeColorState::Normal,
            ),
            ORANGE_800
        );
        // Completely missing role falls back to MAGENTA
        assert_eq!(
            pal.get_color(
                ThemeColorSet::Tooltip,
                ThemeColorSection::Decoration,
                ThemeColorName::Indicator,
                ThemeColorState::Normal,
            ),
            Color::MAGENTA
        );
    }

    #[test]
    fn switching_day_night_and_external_system_provider() {
        let mut pal = SystemPalette::new();
        pal.set_source(ColorScheme::Night);
        assert!(pal.is_dark());
        assert_eq!(
            pal.get_color(
                ThemeColorSet::View,
                ThemeColorSection::Bg,
                ThemeColorName::Primary,
                ThemeColorState::Normal,
            ),
            DARK_GREY_200
        );

        pal.set_ctx(Some(MainCtxHandle::new(42)));
        pal.set_external_provider(Some(Box::new(MockThemeProvider {
            dark: true,
            support_csd: true,
        })));
        pal.set_source(ColorScheme::System);

        assert!(pal.is_dark());
        assert!(pal.has_csd_image());
        assert_eq!(
            pal.get_csd_metrics().unwrap().inter_nav_button_spacing,
            6
        );
        let img = pal.get_csd_image(
            CsdButtonType::Close,
            CsdButtonState::Hovered,
            false,
            true,
            24,
        );
        assert!(!img.is_null());
        assert_eq!(img.height, 24);
        assert_eq!(
            pal.get_color(
                ThemeColorSet::View,
                ThemeColorSection::Bg,
                ThemeColorName::Primary,
                ThemeColorState::Normal,
            ),
            Color::from_rgb(0x12, 0x34, 0x56)
        );
    }
}
