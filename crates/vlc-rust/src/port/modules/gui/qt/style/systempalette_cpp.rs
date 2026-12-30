//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/style/systempalette.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/style/systempalette.cpp` (and companion declarations in `systempalette.hpp`,
//!   `qtthemeprovider.hpp`, `colorcontext.hpp`, and `util/color_scheme_model.hpp`).
//! - Copyright (C) 2020 VLC authors and VideoLAN.
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::BTreeMap;

use crate::prelude::*;

/// Total number of theme color states (`VQTC_STATE_COUNT`).
pub const VQTC_STATE_COUNT: usize = 5;
/// Total number of theme color sections (`VQTC_SECTION_COUNT`).
pub const VQTC_SECTION_COUNT: usize = 3;
/// Total number of theme color sets (`VQTC_SET_COUNT`).
pub const VQTC_SET_COUNT: usize = 15;
/// Total number of theme color names (`VQTC_NAME_COUNT`).
pub const VQTC_NAME_COUNT: usize = 13;

// Bit-packing invariants matching `makeKey()` in `systempalette.cpp`.
const _: () = assert!(VQTC_STATE_COUNT < (1 << 4));
const _: () = assert!(VQTC_SECTION_COUNT < (1 << 4));
const _: () = assert!(VQTC_NAME_COUNT < (1 << 8));
const _: () = assert!(VQTC_SET_COUNT < (1 << 16));

/// VLC four-character chroma codes handled by `ExternalPaletteImpl::getCSDImage`.
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");

/// GTK-based desktop environments recognized by `isGTKBasedEnvironment()`.
pub const GTK_BASED_ENVIRONMENTS: &[&str] = &[
    "GNOME",
    "X-CINNAMON",
    "UNITY",
    "MATE",
    "XFCE",
    "LXDE",
];

/// Color states (`Theme::ColorState` / `vlc_qt_theme_color_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u8)]
pub enum ColorState {
    #[default]
    Normal = 0,
    Disabled = 1,
    Pressed = 2,
    Hovered = 3,
    Focused = 4,
}

/// Color sections (`Theme::ColorSection` / `vlc_qt_theme_color_section`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum ColorSection {
    Fg = 0,
    Bg = 1,
    Decoration = 2,
}

/// Color sets (`Theme::ColorSet` / `vlc_qt_theme_color_set`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum ColorSet {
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

/// Color role names (`Theme::ColorName` / `vlc_qt_theme_color_name`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum ColorName {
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

/// Color scheme source (`ColorSchemeModel::ColorScheme`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorScheme {
    System,
    #[default]
    Day,
    Night,
}

/// Theme image type (`vlc_qt_theme_image_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ThemeImageType {
    CsdButton,
}

/// Client-side decoration button type (`vlc_qt_theme_csd_button_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum CsdButtonType {
    Maximize = 0,
    Minimize = 1,
    Restore = 2,
    Close = 3,
}

/// Client-side decoration button state (`vlc_qt_theme_csd_button_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum CsdButtonState {
    Disabled = 0,
    Hovered = 1,
    Normal = 2,
    Pressed = 3,
}

/// Image format mapped from VLC picture chromas (`QImage::Format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ThemeImageFormat {
    #[default]
    Invalid,
    Argb32Premultiplied,
    Rgba8888Premultiplied,
    Rgb888,
}

/// 8-bit RGBA color representation mirroring `QColor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const WHITE: Self = Self::from_rgba(255, 255, 255, 255);
    pub const BLACK: Self = Self::from_rgba(0, 0, 0, 255);
    pub const TRANSPARENT: Self = Self::from_rgba(0, 0, 0, 0);
    pub const RED: Self = Self::from_rgba(255, 0, 0, 255);
    pub const DARK_RED: Self = Self::from_rgba(128, 0, 0, 255);
    pub const GREEN: Self = Self::from_rgba(0, 255, 0, 255);
    pub const DARK_GREEN: Self = Self::from_rgba(0, 128, 0, 255);
    pub const DARK_YELLOW: Self = Self::from_rgba(128, 128, 0, 255);
    pub const MAGENTA: Self = Self::from_rgba(255, 0, 255, 255);

    pub const ORANGE_500: Self = Self::from_rgba(0xFF, 0x88, 0x00, 0xFF);
    pub const ORANGE_800: Self = Self::from_rgba(0xFF, 0x61, 0x0A, 0xFF);
    pub const ORANGE_400: Self = Self::from_rgba(0xF8, 0x9A, 0x06, 0xFF);
    pub const ORANGE_200: Self = Self::from_rgba(0xE2, 0x9A, 0x06, 0xFF);

    pub const DARK_GREY_100: Self = Self::from_rgba(0x0F, 0x0F, 0x0F, 0xFF);
    pub const DARK_GREY_200: Self = Self::from_rgba(0x1E, 0x1E, 0x1E, 0xFF);
    pub const DARK_GREY_300: Self = Self::from_rgba(0x21, 0x21, 0x21, 0xFF);
    pub const DARK_GREY_400: Self = Self::from_rgba(0x24, 0x24, 0x24, 0xFF);
    pub const DARK_GREY_500: Self = Self::from_rgba(0x27, 0x27, 0x27, 0xFF);
    pub const DARK_GREY_600: Self = Self::from_rgba(0x2A, 0x2A, 0x2A, 0xFF);
    pub const DARK_GREY_700: Self = Self::from_rgba(0x2D, 0x2D, 0x2D, 0xFF);
    pub const DARK_GREY_800: Self = Self::from_rgba(0x30, 0x30, 0x30, 0xFF);

    pub const LIGHT_GREY_100: Self = Self::from_rgba(0xFA, 0xFA, 0xFA, 0xFF);
    pub const LIGHT_GREY_200: Self = Self::from_rgba(0xF6, 0xF6, 0xF6, 0xFF);
    pub const LIGHT_GREY_300: Self = Self::from_rgba(0xF2, 0xF2, 0xF2, 0xFF);
    pub const LIGHT_GREY_400: Self = Self::from_rgba(0xED, 0xED, 0xED, 0xFF);
    pub const LIGHT_GREY_500: Self = Self::from_rgba(0xE9, 0xE9, 0xE9, 0xFF);
    pub const LIGHT_GREY_600: Self = Self::from_rgba(0xE5, 0xE5, 0xE5, 0xFF);
    pub const LIGHT_GREY_700: Self = Self::from_rgba(0xE0, 0xE0, 0xE0, 0xFF);

    pub const RED_500: Self = Self::from_rgba(0xFF, 0x00, 0x00, 0xFF);

    pub const fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_rgba_i32(r: i32, g: i32, b: i32, a: i32) -> Self {
        Self {
            r: r.clamp(0, 255) as u8,
            g: g.clamp(0, 255) as u8,
            b: b.clamp(0, 255) as u8,
            a: a.clamp(0, 255) as u8,
        }
    }

    pub fn from_rgba_f64(r: f64, g: f64, b: f64, a: f64) -> Self {
        fn unit_to_u8(v: f64) -> u8 {
            let clamped = if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
            (clamped * 255.0).round() as u8
        }
        Self {
            r: unit_to_u8(r),
            g: unit_to_u8(g),
            b: unit_to_u8(b),
            a: unit_to_u8(a),
        }
    }

    /// Parses `#RGB`, `#RRGGBB`, or `#AARRGGBB` hex color strings (like `QColor(const char*)`).
    pub fn from_hex(spec: &str) -> Option<Self> {
        let hex = spec.trim().strip_prefix('#')?;
        if !hex.is_ascii() {
            return None;
        }
        match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()?;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()?;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()?;
                Some(Self::from_rgba(r * 17, g * 17, b * 17, 255))
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(Self::from_rgba(r, g, b, 255))
            }
            8 => {
                let a = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let r = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let g = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let b = u8::from_str_radix(&hex[6..8], 16).ok()?;
                Some(Self::from_rgba(r, g, b, a))
            }
            _ => None,
        }
    }

    /// Returns a copy of this color with its alpha channel replaced by `alpha` (`[0.0, 1.0]`).
    pub fn with_alpha_f(self, alpha: f32) -> Self {
        let clamped = if alpha.is_nan() { 0.0 } else { alpha.clamp(0.0, 1.0) };
        Self {
            a: (clamped * 255.0).round() as u8,
            ..self
        }
    }

    /// Mirrors `QColor::lighter(int factor)` using HSV value scaling.
    pub fn lighter(self, factor: i32) -> Self {
        if factor <= 0 || factor == 100 {
            return self;
        }

        let r = self.r as f64 / 255.0;
        let g = self.g as f64 / 255.0;
        let b = self.b as f64 / 255.0;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        let h = if delta == 0.0 {
            0.0
        } else if (max - r).abs() < f64::EPSILON {
            60.0 * (((g - b) / delta).rem_euclid(6.0))
        } else if (max - g).abs() < f64::EPSILON {
            60.0 * (((b - r) / delta) + 2.0)
        } else {
            60.0 * (((r - g) / delta) + 4.0)
        };

        let mut s = if max == 0.0 { 0.0 } else { delta / max };
        let mut v = max * (factor as f64 / 100.0);
        if v > 1.0 {
            s -= v - 1.0;
            if s < 0.0 {
                s = 0.0;
            }
            v = 1.0;
        }

        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;

        let (rp, gp, bp) = if h < 60.0 {
            (c, x, 0.0)
        } else if h < 120.0 {
            (x, c, 0.0)
        } else if h < 180.0 {
            (0.0, c, x)
        } else if h < 240.0 {
            (0.0, x, c)
        } else if h < 300.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };

        Self::from_rgba(
            ((rp + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            ((gp + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            ((bp + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            self.a,
        )
    }
}

/// Mirrors `setColorAlpha(const QColor& c1, float alpha)`.
pub fn set_color_alpha(c1: Color, alpha: f32) -> Color {
    c1.with_alpha_f(alpha)
}

/// Parses `DesktopNames=` from a `.desktop` INI `[Desktop Entry]` section.
fn parse_desktop_names_from_ini(content: &str) -> Option<String> {
    let mut in_desktop_entry = false;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if in_desktop_entry {
            if let Some((key, val)) = line.split_once('=') {
                if key.trim() == "DesktopNames" {
                    let trimmed = val.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_string());
                    }
                }
            }
        }
    }
    None
}

/// Detects the Linux desktop environment using supplied environment lookup and file reader.
///
/// Mirrors `detectLinuxDesktopEnvironment()` in `systempalette.cpp`.
pub fn detect_linux_desktop_environment_with<FEnv, FRead>(
    mut env_var: FEnv,
    mut read_file: FRead,
) -> String
where
    FEnv: FnMut(&str) -> Option<String>,
    FRead: FnMut(&str) -> Option<String>,
{
    if let Some(xdg) = env_var("XDG_CURRENT_DESKTOP") {
        if !xdg.is_empty() {
            return xdg.to_ascii_uppercase();
        }
    }

    if let Some(kde) = env_var("KDE_FULL_SESSION") {
        if !kde.is_empty() {
            return "KDE".to_string();
        }
    }
    if let Some(gnome) = env_var("GNOME_DESKTOP_SESSION_ID") {
        if !gnome.is_empty() {
            return "GNOME".to_string();
        }
    }

    let mut desktop_session = env_var("DESKTOP_SESSION").unwrap_or_default();
    if let Some(slash) = desktop_session.rfind('/') {
        let desktop_file_path = format!("{desktop_session}.desktop");
        if let Some(contents) = read_file(&desktop_file_path) {
            if let Some(desktop_name) = parse_desktop_names_from_ini(&contents) {
                return desktop_name;
            }
        }
        desktop_session = desktop_session[slash + 1..].to_string();
    }

    match desktop_session.as_str() {
        "gnome" => "GNOME".to_string(),
        "xfce" => "XFCE".to_string(),
        "kde" => "KDE".to_string(),
        _ => "UNKNOWN".to_string(),
    }
}

/// Detects the current desktop environment from process environment variables and `.desktop` files.
pub fn detect_linux_desktop_environment() -> String {
    detect_linux_desktop_environment_with(
        |name| std::env::var(name).ok(),
        |path| std::fs::read_to_string(path).ok(),
    )
}

/// Checks whether the detected desktop environment is GTK-based (`isGTKBasedEnvironment()`).
pub fn is_gtk_based_environment_with<FEnv, FRead>(env_var: FEnv, read_file: FRead) -> bool
where
    FEnv: FnMut(&str) -> Option<String>,
    FRead: FnMut(&str) -> Option<String>,
{
    let detected = detect_linux_desktop_environment_with(env_var, read_file);
    detected
        .split(':')
        .any(|name| GTK_BASED_ENVIRONMENTS.contains(&name))
}

/// Checks whether the current process is running inside a GTK-based desktop environment.
pub fn is_gtk_based_environment() -> bool {
    is_gtk_based_environment_with(
        |name| std::env::var(name).ok(),
        |path| std::fs::read_to_string(path).ok(),
    )
}

/// Encodes `(color_set, section, name, state)` into a unique `u64` palette key (`makeKey()`).
pub const fn make_key(
    color_set: ColorSet,
    section: ColorSection,
    name: ColorName,
    state: ColorState,
) -> u64 {
    ((color_set as u64) << 16)
        + ((name as u64) << 8)
        + ((section as u64) << 4)
        + (state as u64)
}

/// Client-side decoration layout metrics (`CSDMetrics` / `vlc_qt_theme_metrics`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CsdMetrics {
    pub inter_nav_button_spacing: i32,
    pub csd_frame_margin_left: i32,
    pub csd_frame_margin_right: i32,
    pub csd_frame_margin_top: i32,
    pub csd_frame_margin_bottom: i32,
}

/// Parameters passed to a theme provider when requesting a CSD button image.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ThemeImageSetting {
    pub window_scale_factor: f32,
    pub user_scale_factor: f32,
    pub button_type: CsdButtonType,
    pub state: CsdButtonState,
    pub maximized: bool,
    pub active: bool,
    pub banner_height: i32,
}

/// Picture payload returned by a theme provider (`picture_t` + format mapping).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemePicture {
    pub chroma: VlcFourcc,
    pub visible_width: u32,
    pub visible_height: u32,
    pub pitch: usize,
    pub pixels: Vec<u8>,
}

/// Decoded image returned by `ExternalPaletteImpl::get_csd_image` and `SystemPalette::get_csd_image`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThemeImage {
    pub width: u32,
    pub height: u32,
    pub pitch: usize,
    pub format: ThemeImageFormat,
    pub pixels: Vec<u8>,
}

impl ThemeImage {
    pub fn is_null(&self) -> bool {
        self.format == ThemeImageFormat::Invalid || self.width == 0 || self.height == 0
    }
}

/// Safe color sink passed into theme providers (`setColorInt` / `setColorF`).
pub struct PaletteSink<'a> {
    colors: &'a mut BTreeMap<u64, Color>,
}

impl<'a> PaletteSink<'a> {
    pub fn new(colors: &'a mut BTreeMap<u64, Color>) -> Self {
        Self { colors }
    }

    pub fn set_color(
        &mut self,
        set: ColorSet,
        section: ColorSection,
        name: ColorName,
        state: ColorState,
        color: Color,
    ) {
        self.colors.insert(make_key(set, section, name, state), color);
    }

    /// Mirrors `setColorRBGAInt` in `systempalette.cpp`.
    #[allow(clippy::too_many_arguments)]
    pub fn set_color_rgba_int(
        &mut self,
        set: ColorSet,
        section: ColorSection,
        name: ColorName,
        state: ColorState,
        r: i32,
        g: i32,
        b: i32,
        a: i32,
    ) {
        self.set_color(set, section, name, state, Color::from_rgba_i32(r, g, b, a));
    }

    /// Mirrors `setColorRBGAFloat` in `systempalette.cpp`.
    #[allow(clippy::too_many_arguments)]
    pub fn set_color_rgba_float(
        &mut self,
        set: ColorSet,
        section: ColorSection,
        name: ColorName,
        state: ColorState,
        r: f64,
        g: f64,
        b: f64,
        a: f64,
    ) {
        self.set_color(set, section, name, state, Color::from_rgba_f64(r, g, b, a));
    }
}

/// Safe pure-Rust abstraction of VLC's `vlc_qt_theme_provider_t` module plugin.
pub trait ThemeProvider {
    fn is_theme_dark(&self) -> bool {
        false
    }

    fn support_theme_image(&self, _image_type: ThemeImageType) -> bool {
        false
    }

    fn update_palette(&mut self, _sink: &mut PaletteSink<'_>) -> VlcResult<()> {
        Err(VlcError::Generic("theme provider updatePalette unavailable".to_string()))
    }

    fn get_theme_image(
        &mut self,
        _image_type: ThemeImageType,
        _setting: &ThemeImageSetting,
    ) -> Option<ThemePicture> {
        None
    }

    fn get_theme_metrics(&self, _image_type: ThemeImageType) -> Option<CsdMetrics> {
        None
    }
}

/// Context metadata supplied by `MainCtx` for theme initialization.
#[derive(Debug, Clone, PartialEq)]
pub struct MainCtxInfo {
    pub window_scale_factor: f32,
    pub user_scale_factor: f32,
    pub is_windows: bool,
    pub preferred_provider_override: Option<String>,
}

impl Default for MainCtxInfo {
    fn default() -> Self {
        Self {
            window_scale_factor: 1.0,
            user_scale_factor: 1.0,
            is_windows: cfg!(target_os = "windows"),
            preferred_provider_override: None,
        }
    }
}

/// Wraps an external theme provider module (`ExternalPaletteImpl`).
pub struct ExternalPaletteImpl {
    ctx: MainCtxInfo,
    provider: Option<Box<dyn ThemeProvider>>,
    preferred_provider: Option<String>,
    csd_metrics: Option<CsdMetrics>,
    palette_changed_seq: u64,
    csd_metrics_changed_seq: u64,
}

impl ExternalPaletteImpl {
    pub fn new(ctx: MainCtxInfo, provider: Option<Box<dyn ThemeProvider>>) -> Self {
        Self {
            ctx,
            provider,
            preferred_provider: None,
            csd_metrics: None,
            palette_changed_seq: 0,
            csd_metrics_changed_seq: 0,
        }
    }

    /// Initializes provider selection (mirrors `ExternalPaletteImpl::init()`).
    pub fn init(&mut self) -> bool {
        if let Some(override_name) = &self.ctx.preferred_provider_override {
            self.preferred_provider = Some(override_name.clone());
        } else if !self.ctx.is_windows && is_gtk_based_environment() {
            self.preferred_provider = Some("qt-themeprovider-gtk".to_string());
        }
        self.provider.is_some()
    }

    pub fn preferred_provider(&self) -> Option<&str> {
        self.preferred_provider.as_deref()
    }

    pub fn is_theme_dark(&self) -> bool {
        self.provider
            .as_ref()
            .is_some_and(|p| p.is_theme_dark())
    }

    pub fn has_csd_images(&self) -> bool {
        self.provider
            .as_ref()
            .is_some_and(|p| p.support_theme_image(ThemeImageType::CsdButton))
    }

    /// Fetches a CSD button image and converts its VLC chroma format (`ExternalPaletteImpl::getCSDImage`).
    pub fn get_csd_image(
        &mut self,
        button_type: CsdButtonType,
        state: CsdButtonState,
        maximized: bool,
        active: bool,
        banner_height: i32,
    ) -> ThemeImage {
        let Some(provider) = self.provider.as_mut() else {
            return ThemeImage::default();
        };

        let setting = ThemeImageSetting {
            window_scale_factor: self.ctx.window_scale_factor,
            user_scale_factor: self.ctx.user_scale_factor,
            button_type,
            state,
            maximized,
            active,
            banner_height,
        };

        let Some(pic) = provider.get_theme_image(ThemeImageType::CsdButton, &setting) else {
            return ThemeImage::default();
        };

        let format = if pic.chroma == VLC_CODEC_ARGB {
            ThemeImageFormat::Argb32Premultiplied
        } else if pic.chroma == VLC_CODEC_RGBA {
            ThemeImageFormat::Rgba8888Premultiplied
        } else if pic.chroma == VLC_CODEC_RGB24 {
            ThemeImageFormat::Rgb888
        } else {
            ThemeImageFormat::Invalid
        };

        ThemeImage {
            width: pic.visible_width,
            height: pic.visible_height,
            pitch: pic.pitch,
            format,
            pixels: pic.pixels,
        }
    }

    pub fn get_csd_metrics(&self) -> Option<&CsdMetrics> {
        self.csd_metrics.as_ref()
    }

    pub fn update(&mut self, color_map: &mut BTreeMap<u64, Color>) -> VlcResult<()> {
        let Some(provider) = self.provider.as_mut() else {
            return Err(VlcError::Generic("missing theme provider".to_string()));
        };
        let mut sink = PaletteSink::new(color_map);
        provider.update_palette(&mut sink)
    }

    /// Refreshes cached metrics (`ExternalPaletteImpl::updateMetrics`).
    pub fn update_metrics(&mut self, image_type: ThemeImageType) {
        if let Some(provider) = self.provider.as_ref() {
            if image_type == ThemeImageType::CsdButton {
                self.csd_metrics = provider.get_theme_metrics(ThemeImageType::CsdButton);
                self.csd_metrics_changed_seq = self.csd_metrics_changed_seq.saturating_add(1);
            }
        }
    }

    /// Callback hook equivalent to `PaletteChangedCallback`.
    pub fn notify_palette_changed(&mut self) {
        self.palette_changed_seq = self.palette_changed_seq.saturating_add(1);
    }

    pub fn palette_changed_seq(&self) -> u64 {
        self.palette_changed_seq
    }

    pub fn csd_metrics_changed_seq(&self) -> u64 {
        self.csd_metrics_changed_seq
    }
}

/// Manages Qt theme color palettes (`SystemPalette`).
pub struct SystemPalette {
    pub orange500: Color,
    pub orange800: Color,
    pub orange400: Color,
    pub orange200: Color,

    pub dark_grey100: Color,
    pub dark_grey200: Color,
    pub dark_grey300: Color,
    pub dark_grey400: Color,
    pub dark_grey500: Color,
    pub dark_grey600: Color,
    pub dark_grey700: Color,
    pub dark_grey800: Color,

    pub light_grey100: Color,
    pub light_grey200: Color,
    pub light_grey300: Color,
    pub light_grey400: Color,
    pub light_grey500: Color,
    pub light_grey600: Color,
    pub light_grey700: Color,

    pub red500: Color,

    ctx: Option<MainCtxInfo>,
    provider_factory: Option<Box<dyn FnMut() -> Option<Box<dyn ThemeProvider>>>>,
    source: ColorScheme,
    is_dark: bool,
    has_csd_image: bool,
    palette_priv: Option<ExternalPaletteImpl>,
    color_map: BTreeMap<u64, Color>,

    source_changed_count: u64,
    palette_changed_count: u64,
    has_csd_image_changed_count: u64,
    ctx_changed_count: u64,
}

impl Default for SystemPalette {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemPalette {
    pub fn new() -> Self {
        Self {
            orange500: Color::ORANGE_500,
            orange800: Color::ORANGE_800,
            orange400: Color::ORANGE_400,
            orange200: Color::ORANGE_200,
            dark_grey100: Color::DARK_GREY_100,
            dark_grey200: Color::DARK_GREY_200,
            dark_grey300: Color::DARK_GREY_300,
            dark_grey400: Color::DARK_GREY_400,
            dark_grey500: Color::DARK_GREY_500,
            dark_grey600: Color::DARK_GREY_600,
            dark_grey700: Color::DARK_GREY_700,
            dark_grey800: Color::DARK_GREY_800,
            light_grey100: Color::LIGHT_GREY_100,
            light_grey200: Color::LIGHT_GREY_200,
            light_grey300: Color::LIGHT_GREY_300,
            light_grey400: Color::LIGHT_GREY_400,
            light_grey500: Color::LIGHT_GREY_500,
            light_grey600: Color::LIGHT_GREY_600,
            light_grey700: Color::LIGHT_GREY_700,
            red500: Color::RED_500,
            ctx: None,
            provider_factory: None,
            source: ColorScheme::Day,
            is_dark: false,
            has_csd_image: false,
            palette_priv: None,
            color_map: BTreeMap::new(),
            source_changed_count: 0,
            palette_changed_count: 0,
            has_csd_image_changed_count: 0,
            ctx_changed_count: 0,
        }
    }

    /// Configures a factory used by `make_system_palette()` to create an external provider.
    pub fn set_provider_factory<F>(&mut self, factory: F)
    where
        F: FnMut() -> Option<Box<dyn ThemeProvider>> + 'static,
    {
        self.provider_factory = Some(Box::new(factory));
    }

    /// Completes component initialization (`SystemPalette::componentComplete()`).
    pub fn component_complete(&mut self, accent_color: &str, system_accent: Option<Color>) {
        if accent_color == "default" {
            // Use default orange500 / orange800.
        } else if accent_color == "system" {
            if let Some(accent) = system_accent {
                self.orange500 = accent;
                self.orange800 = self.orange500.lighter(150);
            }
        } else if let Some(parsed) = Color::from_hex(accent_color) {
            self.orange500 = parsed;
            self.orange800 = self.orange500.lighter(150);
        }

        self.update_palette();
    }

    pub fn source(&self) -> ColorScheme {
        self.source
    }

    pub fn is_dark(&self) -> bool {
        self.is_dark
    }

    pub fn has_csd_image(&self) -> bool {
        self.palette_priv
            .as_ref()
            .is_some_and(|p| p.has_csd_images())
    }

    pub fn get_csd_metrics(&self) -> Option<&CsdMetrics> {
        self.palette_priv.as_ref().and_then(|p| p.get_csd_metrics())
    }

    pub fn get_csd_image(
        &mut self,
        button_type: CsdButtonType,
        state: CsdButtonState,
        maximized: bool,
        active: bool,
        banner_height: i32,
    ) -> ThemeImage {
        if !self.has_csd_image() {
            return ThemeImage::default();
        }
        match self.palette_priv.as_mut() {
            Some(priv_palette) => {
                priv_palette.get_csd_image(button_type, state, maximized, active, banner_height)
            }
            None => ThemeImage::default(),
        }
    }

    pub fn set_source(&mut self, source: ColorScheme) {
        if self.source == source {
            return;
        }
        self.source = source;
        self.update_palette();
        self.source_changed_count = self.source_changed_count.saturating_add(1);
    }

    pub fn set_ctx(&mut self, ctx: Option<MainCtxInfo>) {
        if self.ctx == ctx {
            return;
        }
        self.ctx = ctx;
        self.ctx_changed_count = self.ctx_changed_count.saturating_add(1);
        self.update_palette();
    }

    pub fn ctx(&self) -> Option<&MainCtxInfo> {
        self.ctx.as_ref()
    }

    pub fn source_changed_count(&self) -> u64 {
        self.source_changed_count
    }

    pub fn palette_changed_count(&self) -> u64 {
        self.palette_changed_count
    }

    pub fn has_csd_image_changed_count(&self) -> u64 {
        self.has_csd_image_changed_count
    }

    pub fn ctx_changed_count(&self) -> u64 {
        self.ctx_changed_count
    }

    pub fn update_palette(&mut self) {
        self.palette_priv = None;
        match self.source {
            ColorScheme::System => self.make_system_palette(),
            ColorScheme::Day => self.make_light_palette(),
            ColorScheme::Night => self.make_dark_palette(),
        }

        self.palette_changed_count = self.palette_changed_count.saturating_add(1);

        let has_csd = self
            .palette_priv
            .as_ref()
            .is_some_and(|p| p.has_csd_images());
        if self.has_csd_image != has_csd {
            self.has_csd_image = has_csd;
            self.has_csd_image_changed_count =
                self.has_csd_image_changed_count.saturating_add(1);
        }
    }

    pub fn refresh_csd_metrics(&mut self) {
        if let Some(priv_palette) = self.palette_priv.as_mut() {
            priv_palette.update_metrics(ThemeImageType::CsdButton);
        }
    }

    pub fn set_color(
        &mut self,
        color_set: ColorSet,
        section: ColorSection,
        name: ColorName,
        state: ColorState,
        color: Color,
    ) {
        let key = make_key(color_set, section, name, state);
        self.color_map.insert(key, color);
    }

    /// Resolves a color with fallback to `ColorState::Normal` and `ColorSet::View` (`SystemPalette::getColor`).
    pub fn get_color(
        &self,
        color_set: ColorSet,
        section: ColorSection,
        name: ColorName,
        state: ColorState,
    ) -> Color {
        let key = make_key(color_set, section, name, state);
        if let Some(&color) = self.color_map.get(&key) {
            return color;
        }
        // Fallback to the Normal state for the same color set/section/name.
        let normal_key = make_key(color_set, section, name, ColorState::Normal);
        if let Some(&color) = self.color_map.get(&normal_key) {
            return color;
        }
        // Fallback to the View color set, or magenta if nothing matches.
        if color_set != ColorSet::View {
            self.get_color(ColorSet::View, section, name, state)
        } else {
            Color::MAGENTA
        }
    }

    /// Populates the built-in Day/Light palette (`SystemPalette::makeLightPalette`).
    pub fn make_light_palette(&mut self) {
        self.is_dark = false;
        self.color_map.clear();

        // base set (View)
        {
            let cs = ColorSet::View;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, self.light_grey100);
            self.set_color(cs, ColorSection::Bg, ColorName::Secondary, ColorState::Normal, Color::WHITE);

            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, self.dark_grey300);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Disabled, set_color_alpha(Color::BLACK, 0.3));

            self.set_color(cs, ColorSection::Fg, ColorName::Secondary, ColorState::Normal, set_color_alpha(Color::BLACK, 0.7));

            self.set_color(cs, ColorSection::Bg, ColorName::Negative, ColorState::Normal, hex("#fde7e9"));
            self.set_color(cs, ColorSection::Fg, ColorName::Negative, ColorState::Normal, Color::RED);

            self.set_color(cs, ColorSection::Bg, ColorName::Neutral, ColorState::Normal, hex("#e4dab8"));
            self.set_color(cs, ColorSection::Fg, ColorName::Neutral, ColorState::Normal, self.orange800);

            self.set_color(cs, ColorSection::Bg, ColorName::Positive, ColorState::Normal, hex("#dff6dd"));
            self.set_color(cs, ColorSection::Fg, ColorName::Positive, ColorState::Normal, Color::GREEN);

            self.set_color(cs, ColorSection::Decoration, ColorName::VisualFocus, ColorState::Normal, set_color_alpha(Color::BLACK, 0.0));
            self.set_color(cs, ColorSection::Decoration, ColorName::VisualFocus, ColorState::Focused, Color::BLACK);

            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, set_color_alpha(Color::BLACK, 0.4));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Focused, set_color_alpha(Color::BLACK, 0.7));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Hovered, set_color_alpha(Color::BLACK, 0.7));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Disabled, set_color_alpha(Color::BLACK, 0.0));

            self.set_color(cs, ColorSection::Decoration, ColorName::Separator, ColorState::Normal, hex("#E0E0E0"));
            self.set_color(cs, ColorSection::Decoration, ColorName::Shadow, ColorState::Normal, set_color_alpha(Color::BLACK, 0.22));
            self.set_color(cs, ColorSection::Decoration, ColorName::Accent, ColorState::Normal, self.orange800);
            self.set_color(cs, ColorSection::Fg, ColorName::Link, ColorState::Normal, self.orange800);
        }

        // window banner & miniplayer
        {
            let cs = ColorSet::Window;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, self.light_grey400);
            self.set_color(cs, ColorSection::Bg, ColorName::Secondary, ColorState::Normal, self.light_grey400);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, hex("#E0E0E0"));
        }

        // badges
        {
            let cs = ColorSet::Badge;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, set_color_alpha(Color::BLACK, 0.6));
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, Color::WHITE);
        }

        // tab button
        {
            let cs = ColorSet::TabButton;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, set_color_alpha(self.light_grey300, 0.0));
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Focused, self.light_grey300);
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Hovered, self.light_grey300);

            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, set_color_alpha(Color::BLACK, 0.6));
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Focused, Color::BLACK);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Hovered, Color::BLACK);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Disabled, set_color_alpha(Color::BLACK, 0.2));
            self.set_color(cs, ColorSection::Fg, ColorName::Secondary, ColorState::Normal, Color::BLACK);
        }

        // tool button
        {
            let cs = ColorSet::ToolButton;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Hovered, set_color_alpha(Color::BLACK, 0.08));
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Pressed, set_color_alpha(Color::BLACK, 0.15));
            self.set_color(cs, ColorSection::Bg, ColorName::Secondary, ColorState::Normal, self.light_grey400);

            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, set_color_alpha(Color::BLACK, 0.6));
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Focused, Color::BLACK);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Hovered, Color::BLACK);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Pressed, Color::BLACK);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Disabled, set_color_alpha(Color::BLACK, 0.2));
            self.set_color(cs, ColorSection::Fg, ColorName::Secondary, ColorState::Normal, Color::BLACK);

            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Focused, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Hovered, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Disabled, Color::TRANSPARENT);
        }

        // menubar
        {
            let cs = ColorSet::MenuBar;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, set_color_alpha(self.light_grey700, 0.0));
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Focused, self.light_grey700);
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Hovered, self.light_grey700);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, Color::BLACK);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Disabled, set_color_alpha(Color::BLACK, 0.2));
        }

        // Item
        {
            let cs = ColorSet::Item;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, set_color_alpha(self.light_grey600, 0.0));
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Focused, set_color_alpha(self.light_grey600, 0.5));
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Hovered, set_color_alpha(self.light_grey600, 0.5));

            self.set_color(cs, ColorSection::Bg, ColorName::Highlight, ColorState::Normal, self.light_grey600);
            self.set_color(cs, ColorSection::Bg, ColorName::Highlight, ColorState::Focused, set_color_alpha(self.light_grey600, 0.8));
            self.set_color(cs, ColorSection::Bg, ColorName::Highlight, ColorState::Hovered, set_color_alpha(self.light_grey600, 0.8));
            self.set_color(cs, ColorSection::Fg, ColorName::Highlight, ColorState::Normal, Color::BLACK);

            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, Color::BLACK);
            self.set_color(cs, ColorSection::Fg, ColorName::Secondary, ColorState::Normal, set_color_alpha(Color::BLACK, 0.6));

            self.set_color(cs, ColorSection::Decoration, ColorName::Indicator, ColorState::Normal, hex("#9e9e9e"));
        }

        // Accent Buttons
        {
            let cs = ColorSet::ButtonAccent;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, self.orange800);
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Pressed, hex("#e65609"));
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Disabled, set_color_alpha(Color::BLACK, 0.2));

            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, Color::WHITE);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Disabled, set_color_alpha(Color::BLACK, 0.3));

            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Focused, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Hovered, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Disabled, Color::TRANSPARENT);
        }

        // Standard Buttons
        {
            let cs = ColorSet::ButtonStandard;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, Color::TRANSPARENT);

            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, set_color_alpha(Color::BLACK, 0.6));
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Focused, Color::BLACK);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Hovered, Color::BLACK);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Disabled, set_color_alpha(Color::BLACK, 0.3));

            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Focused, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Hovered, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Disabled, Color::TRANSPARENT);
        }

        // tooltip
        {
            let cs = ColorSet::Tooltip;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, self.light_grey200);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, Color::BLACK);
        }

        // slider
        {
            let cs = ColorSet::Slider;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, self.light_grey400);
            // Upstream passes `"#lightGrey400"` which is invalid hex in QColor and evaluates to black at 0.2 alpha.
            self.set_color(
                cs,
                ColorSection::Bg,
                ColorName::Secondary,
                ColorState::Normal,
                set_color_alpha(Color::from_hex("#lightGrey400").unwrap_or(Color::BLACK), 0.2),
            );
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, self.orange800);
            self.set_color(cs, ColorSection::Fg, ColorName::Positive, ColorState::Normal, hex("#0F7B0F"));
            self.set_color(cs, ColorSection::Fg, ColorName::Neutral, ColorState::Normal, hex("#9D5D00"));
            self.set_color(cs, ColorSection::Fg, ColorName::Negative, ColorState::Normal, hex("#C42B1C"));
        }

        // Combo box
        {
            let cs = ColorSet::ComboBox;
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, Color::BLACK);
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, set_color_alpha(Color::WHITE, 0.8));
            self.set_color(cs, ColorSection::Bg, ColorName::Secondary, ColorState::Normal, self.light_grey500);
        }

        // TextField
        {
            let cs = ColorSet::TextField;
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, set_color_alpha(Color::BLACK, 0.4));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Focused, self.orange800);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Hovered, set_color_alpha(Color::BLACK, 0.7));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Disabled, set_color_alpha(Color::BLACK, 0.0));

            self.set_color(cs, ColorSection::Bg, ColorName::Highlight, ColorState::Normal, self.dark_grey800);
            self.set_color(cs, ColorSection::Fg, ColorName::Highlight, ColorState::Normal, Color::WHITE);
        }

        // Switch
        {
            let cs = ColorSet::Switch;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, set_color_alpha(Color::BLACK, 0.05));
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, set_color_alpha(Color::BLACK, 0.55));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, set_color_alpha(Color::BLACK, 0.55));

            self.set_color(cs, ColorSection::Bg, ColorName::Secondary, ColorState::Normal, self.orange800);
            self.set_color(cs, ColorSection::Fg, ColorName::Secondary, ColorState::Normal, Color::WHITE);
        }

        // SpinBox
        {
            let cs = ColorSet::SpinBox;
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, set_color_alpha(Color::BLACK, 0.4));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Focused, self.orange800);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Hovered, set_color_alpha(Color::BLACK, 0.7));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Disabled, set_color_alpha(Color::BLACK, 0.0));

            self.set_color(cs, ColorSection::Bg, ColorName::Highlight, ColorState::Normal, self.dark_grey800);
            self.set_color(cs, ColorSection::Fg, ColorName::Highlight, ColorState::Normal, Color::WHITE);
        }
    }

    /// Populates the built-in Night/Dark palette (`SystemPalette::makeDarkPalette`).
    pub fn make_dark_palette(&mut self) {
        self.is_dark = true;
        self.color_map.clear();

        // base set (View)
        {
            let cs = ColorSet::View;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, self.dark_grey300);
            self.set_color(cs, ColorSection::Bg, ColorName::Secondary, ColorState::Normal, Color::BLACK);

            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, Color::WHITE);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Disabled, set_color_alpha(Color::WHITE, 0.3));

            self.set_color(cs, ColorSection::Fg, ColorName::Secondary, ColorState::Normal, set_color_alpha(Color::WHITE, 0.6));

            self.set_color(cs, ColorSection::Bg, ColorName::Negative, ColorState::Normal, Color::DARK_RED);
            self.set_color(cs, ColorSection::Fg, ColorName::Negative, ColorState::Normal, Color::RED);

            self.set_color(cs, ColorSection::Bg, ColorName::Neutral, ColorState::Normal, Color::DARK_YELLOW);
            self.set_color(cs, ColorSection::Fg, ColorName::Neutral, ColorState::Normal, self.orange500);

            self.set_color(cs, ColorSection::Bg, ColorName::Positive, ColorState::Normal, Color::DARK_GREEN);
            self.set_color(cs, ColorSection::Fg, ColorName::Positive, ColorState::Normal, Color::GREEN);

            self.set_color(cs, ColorSection::Decoration, ColorName::VisualFocus, ColorState::Normal, set_color_alpha(Color::WHITE, 0.0));
            self.set_color(cs, ColorSection::Decoration, ColorName::VisualFocus, ColorState::Focused, Color::WHITE);

            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, set_color_alpha(Color::WHITE, 0.4));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Focused, set_color_alpha(Color::WHITE, 0.7));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Hovered, set_color_alpha(Color::WHITE, 0.7));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Disabled, set_color_alpha(Color::WHITE, 0.0));

            self.set_color(cs, ColorSection::Decoration, ColorName::Shadow, ColorState::Normal, set_color_alpha(Color::BLACK, 0.22));
            self.set_color(cs, ColorSection::Decoration, ColorName::Separator, ColorState::Normal, self.dark_grey800);
            self.set_color(cs, ColorSection::Decoration, ColorName::Accent, ColorState::Normal, self.orange500);
            self.set_color(cs, ColorSection::Fg, ColorName::Link, ColorState::Normal, self.orange500);
        }

        // window banner & miniplayer
        {
            let cs = ColorSet::Window;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, Color::BLACK);
            self.set_color(cs, ColorSection::Bg, ColorName::Secondary, ColorState::Normal, Color::BLACK);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, self.dark_grey800);
        }

        // badges
        {
            let cs = ColorSet::Badge;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, set_color_alpha(Color::WHITE, 0.8));
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, Color::BLACK);
        }

        // tab button
        {
            let cs = ColorSet::TabButton;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, set_color_alpha(self.dark_grey800, 0.0));
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Focused, self.dark_grey800);
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Hovered, self.dark_grey800);

            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, set_color_alpha(Color::WHITE, 0.6));
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Focused, Color::WHITE);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Hovered, Color::WHITE);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Disabled, set_color_alpha(Color::WHITE, 0.2));
            self.set_color(cs, ColorSection::Fg, ColorName::Secondary, ColorState::Normal, Color::WHITE);
        }

        // tool button
        {
            let cs = ColorSet::ToolButton;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, set_color_alpha(self.dark_grey800, 0.0));
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Hovered, self.dark_grey800);
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Pressed, self.dark_grey100);
            self.set_color(cs, ColorSection::Bg, ColorName::Secondary, ColorState::Normal, Color::BLACK);

            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, set_color_alpha(Color::WHITE, 0.6));
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Focused, Color::WHITE);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Hovered, Color::WHITE);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Pressed, Color::WHITE);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Disabled, set_color_alpha(Color::WHITE, 0.2));
            self.set_color(cs, ColorSection::Fg, ColorName::Secondary, ColorState::Normal, Color::WHITE);

            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Focused, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Hovered, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Disabled, Color::TRANSPARENT);
        }

        // menubar
        {
            let cs = ColorSet::MenuBar;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, set_color_alpha(self.dark_grey800, 0.0));
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Focused, self.dark_grey800);
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Hovered, self.dark_grey800);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, Color::WHITE);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Disabled, set_color_alpha(Color::WHITE, 0.2));
        }

        // Item
        {
            let cs = ColorSet::Item;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, set_color_alpha(self.dark_grey800, 0.0));
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Focused, set_color_alpha(self.dark_grey800, 0.5));
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Hovered, set_color_alpha(self.dark_grey800, 0.5));

            self.set_color(cs, ColorSection::Bg, ColorName::Highlight, ColorState::Normal, self.dark_grey800);
            self.set_color(cs, ColorSection::Bg, ColorName::Highlight, ColorState::Focused, set_color_alpha(self.dark_grey800, 0.8));
            self.set_color(cs, ColorSection::Bg, ColorName::Highlight, ColorState::Hovered, set_color_alpha(self.dark_grey800, 0.8));
            self.set_color(cs, ColorSection::Fg, ColorName::Highlight, ColorState::Normal, Color::WHITE);

            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, Color::WHITE);
            self.set_color(cs, ColorSection::Fg, ColorName::Secondary, ColorState::Normal, set_color_alpha(Color::WHITE, 0.6));

            self.set_color(cs, ColorSection::Decoration, ColorName::Indicator, ColorState::Normal, hex("#666666"));
        }

        // Accent Buttons
        {
            let cs = ColorSet::ButtonAccent;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, self.orange500);
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Pressed, hex("#e67a30"));
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Disabled, set_color_alpha(Color::WHITE, 0.2));

            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, Color::WHITE);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Disabled, set_color_alpha(Color::WHITE, 0.3));

            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Focused, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Hovered, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Disabled, Color::TRANSPARENT);
        }

        // Standard Buttons
        {
            let cs = ColorSet::ButtonStandard;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, Color::TRANSPARENT);

            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, set_color_alpha(Color::WHITE, 0.6));
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Focused, Color::WHITE);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Hovered, Color::WHITE);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Disabled, set_color_alpha(Color::WHITE, 0.3));

            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Focused, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Hovered, Color::TRANSPARENT);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Disabled, Color::TRANSPARENT);
        }

        // tooltip
        {
            let cs = ColorSet::Tooltip;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, self.dark_grey200);
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, Color::WHITE);
        }

        // slider
        {
            let cs = ColorSet::Slider;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, set_color_alpha(hex("#929292"), 0.2));
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Focused, set_color_alpha(hex("#929292"), 0.4));
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Hovered, set_color_alpha(hex("#929292"), 0.4));

            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, self.orange500);
            self.set_color(cs, ColorSection::Fg, ColorName::Positive, ColorState::Normal, hex("#0F7B0F"));
            self.set_color(cs, ColorSection::Fg, ColorName::Neutral, ColorState::Normal, hex("#9D5D00"));
            self.set_color(cs, ColorSection::Fg, ColorName::Negative, ColorState::Normal, hex("#C42B1C"));
        }

        // Combo box
        {
            let cs = ColorSet::ComboBox;
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, Color::WHITE);
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, set_color_alpha(self.dark_grey300, 0.8));
            self.set_color(cs, ColorSection::Bg, ColorName::Secondary, ColorState::Normal, self.dark_grey500);
        }

        // TextField
        {
            let cs = ColorSet::TextField;
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, set_color_alpha(Color::WHITE, 0.4));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Focused, self.orange500);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Hovered, set_color_alpha(Color::WHITE, 0.7));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Disabled, set_color_alpha(Color::WHITE, 0.0));

            self.set_color(cs, ColorSection::Bg, ColorName::Highlight, ColorState::Normal, self.light_grey600);
            self.set_color(cs, ColorSection::Fg, ColorName::Highlight, ColorState::Normal, Color::BLACK);
        }

        // Switch
        {
            let cs = ColorSet::Switch;
            self.set_color(cs, ColorSection::Bg, ColorName::Primary, ColorState::Normal, set_color_alpha(Color::WHITE, 0.05));
            self.set_color(cs, ColorSection::Fg, ColorName::Primary, ColorState::Normal, set_color_alpha(Color::WHITE, 0.55));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, set_color_alpha(Color::WHITE, 0.55));

            self.set_color(cs, ColorSection::Bg, ColorName::Secondary, ColorState::Normal, self.orange500);
            self.set_color(cs, ColorSection::Fg, ColorName::Secondary, ColorState::Normal, Color::BLACK);
        }

        // Spinbox
        {
            let cs = ColorSet::SpinBox;
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Normal, set_color_alpha(Color::WHITE, 0.4));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Focused, self.orange500);
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Hovered, set_color_alpha(Color::WHITE, 0.7));
            self.set_color(cs, ColorSection::Decoration, ColorName::Border, ColorState::Disabled, set_color_alpha(Color::WHITE, 0.0));

            self.set_color(cs, ColorSection::Bg, ColorName::Highlight, ColorState::Normal, self.light_grey600);
            self.set_color(cs, ColorSection::Fg, ColorName::Highlight, ColorState::Normal, Color::BLACK);
        }
    }

    /// Initializes the external system theme provider or falls back (`SystemPalette::makeSystemPalette`).
    pub fn make_system_palette(&mut self) {
        let Some(ctx) = self.ctx.clone() else {
            self.make_light_palette();
            return;
        };

        let provider = self.provider_factory.as_mut().and_then(|f| f());
        let mut palette = ExternalPaletteImpl::new(ctx, provider);
        if !palette.init() {
            self.make_light_palette();
            return;
        }

        self.color_map.clear();
        if palette.update(&mut self.color_map).is_err() {
            if palette.is_theme_dark() {
                self.make_dark_palette();
            } else {
                self.make_light_palette();
            }
        } else {
            self.is_dark = palette.is_theme_dark();
        }

        self.palette_priv = Some(palette);
    }
}

fn hex(spec: &str) -> Color {
    Color::from_hex(spec).unwrap_or(Color::BLACK)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockThemeProvider {
        dark: bool,
        succeed_update: bool,
        support_csd: bool,
        chroma: VlcFourcc,
    }

    impl ThemeProvider for MockThemeProvider {
        fn is_theme_dark(&self) -> bool {
            self.dark
        }

        fn support_theme_image(&self, image_type: ThemeImageType) -> bool {
            self.support_csd && image_type == ThemeImageType::CsdButton
        }

        fn update_palette(&mut self, sink: &mut PaletteSink<'_>) -> VlcResult<()> {
            if !self.succeed_update {
                return Err(VlcError::Generic("provider update failed".to_string()));
            }
            sink.set_color_rgba_int(
                ColorSet::View,
                ColorSection::Bg,
                ColorName::Primary,
                ColorState::Normal,
                12,
                34,
                56,
                255,
            );
            sink.set_color_rgba_float(
                ColorSet::View,
                ColorSection::Fg,
                ColorName::Primary,
                ColorState::Normal,
                1.0,
                0.5,
                0.0,
                1.0,
            );
            Ok(())
        }

        fn get_theme_image(
            &mut self,
            image_type: ThemeImageType,
            _setting: &ThemeImageSetting,
        ) -> Option<ThemePicture> {
            if image_type != ThemeImageType::CsdButton {
                return None;
            }
            Some(ThemePicture {
                chroma: self.chroma,
                visible_width: 16,
                visible_height: 16,
                pitch: 64,
                pixels: vec![0xAA; 64 * 16],
            })
        }

        fn get_theme_metrics(&self, image_type: ThemeImageType) -> Option<CsdMetrics> {
            (image_type == ThemeImageType::CsdButton).then_some(CsdMetrics {
                inter_nav_button_spacing: 6,
                csd_frame_margin_left: 4,
                csd_frame_margin_right: 4,
                csd_frame_margin_top: 2,
                csd_frame_margin_bottom: 4,
            })
        }
    }

    #[test]
    fn key_encoding_and_color_fallback_chain() {
        let key = make_key(
            ColorSet::ButtonAccent,
            ColorSection::Bg,
            ColorName::Primary,
            ColorState::Pressed,
        );
        assert_eq!(
            key,
            ((ColorSet::ButtonAccent as u64) << 16)
                + ((ColorName::Primary as u64) << 8)
                + ((ColorSection::Bg as u64) << 4)
                + (ColorState::Pressed as u64)
        );

        let mut palette = SystemPalette::new();
        palette.make_light_palette();
        assert!(!palette.is_dark());

        // Exact match on ButtonAccent Bg Primary Pressed (#e65609).
        assert_eq!(
            palette.get_color(
                ColorSet::ButtonAccent,
                ColorSection::Bg,
                ColorName::Primary,
                ColorState::Pressed,
            ),
            Color::from_rgba(0xE6, 0x56, 0x09, 0xFF)
        );

        // Fallback to Normal state within same ColorSet (ButtonAccent Fg Primary Hovered -> Normal = White).
        assert_eq!(
            palette.get_color(
                ColorSet::ButtonAccent,
                ColorSection::Fg,
                ColorName::Primary,
                ColorState::Hovered,
            ),
            Color::WHITE
        );

        // Fallback to View ColorSet (Badge Decoration Separator Normal -> View #E0E0E0).
        assert_eq!(
            palette.get_color(
                ColorSet::Badge,
                ColorSection::Decoration,
                ColorName::Separator,
                ColorState::Normal,
            ),
            Color::from_rgba(0xE0, 0xE0, 0xE0, 0xFF)
        );

        // Unknown role on View falls back to Magenta.
        assert_eq!(
            palette.get_color(
                ColorSet::View,
                ColorSection::Decoration,
                ColorName::Indicator,
                ColorState::Normal,
            ),
            Color::MAGENTA
        );
    }

    #[test]
    fn linux_desktop_environment_and_gtk_detection() {
        assert!(is_gtk_based_environment_with(
            |k| (k == "XDG_CURRENT_DESKTOP").then(|| "ubuntu:GNOME".to_string()),
            |_| None
        ));
        assert!(!is_gtk_based_environment_with(
            |k| (k == "XDG_CURRENT_DESKTOP").then(|| "KDE".to_string()),
            |_| None
        ));
        assert!(!is_gtk_based_environment_with(
            |k| (k == "KDE_FULL_SESSION").then(|| "true".to_string()),
            |_| None
        ));
        assert!(is_gtk_based_environment_with(
            |k| (k == "DESKTOP_SESSION").then(|| "/usr/share/xsessions/cinnamon".to_string()),
            |p| {
                (p == "/usr/share/xsessions/cinnamon.desktop")
                    .then(|| "[Desktop Entry]\nName=Cinnamon\nDesktopNames=X-CINNAMON\n".to_string())
            }
        ));
        assert_eq!(
            detect_linux_desktop_environment_with(
                |k| (k == "DESKTOP_SESSION").then(|| "xfce".to_string()),
                |_| None
            ),
            "XFCE"
        );
    }

    #[test]
    fn component_complete_accent_and_dark_palette_switching() {
        let mut palette = SystemPalette::new();
        palette.component_complete("system", Some(Color::from_rgba(0x20, 0x60, 0xC0, 0xFF)));
        assert_eq!(palette.orange500, Color::from_rgba(0x20, 0x60, 0xC0, 0xFF));
        assert_ne!(palette.orange800, Color::ORANGE_800);

        palette.set_source(ColorScheme::Night);
        assert!(palette.is_dark());
        assert_eq!(
            palette.get_color(
                ColorSet::View,
                ColorSection::Bg,
                ColorName::Primary,
                ColorState::Normal,
            ),
            Color::DARK_GREY_300
        );
        assert_eq!(
            palette.get_color(
                ColorSet::View,
                ColorSection::Decoration,
                ColorName::Accent,
                ColorState::Normal,
            ),
            palette.orange500
        );
    }

    #[test]
    fn external_provider_update_fallback_csd_image_and_metrics() {
        // Case 1: Provider succeeds and supplies RGBA image + metrics.
        let mut palette = SystemPalette::new();
        palette.set_ctx(Some(MainCtxInfo::default()));
        palette.set_provider_factory(|| {
            Some(Box::new(MockThemeProvider {
                dark: true,
                succeed_update: true,
                support_csd: true,
                chroma: VLC_CODEC_RGBA,
            }))
        });
        palette.set_source(ColorScheme::System);
        assert!(palette.is_dark());
        assert!(palette.has_csd_image());
        assert_eq!(
            palette.get_color(
                ColorSet::View,
                ColorSection::Bg,
                ColorName::Primary,
                ColorState::Normal,
            ),
            Color::from_rgba(12, 34, 56, 255)
        );
        assert_eq!(
            palette.get_color(
                ColorSet::View,
                ColorSection::Fg,
                ColorName::Primary,
                ColorState::Normal,
            ),
            Color::from_rgba(255, 128, 0, 255)
        );
        let img = palette.get_csd_image(
            CsdButtonType::Close,
            CsdButtonState::Hovered,
            false,
            true,
            32,
        );
        assert_eq!(img.format, ThemeImageFormat::Rgba8888Premultiplied);
        assert_eq!(img.width, 16);
        assert_eq!(img.height, 16);
        palette.refresh_csd_metrics();
        assert_eq!(
            palette.get_csd_metrics().map(|m| m.inter_nav_button_spacing),
            Some(6)
        );

        // Case 2: Provider update fails while `isThemeDark()` is true -> falls back to Dark palette.
        let mut fallback_palette = SystemPalette::new();
        fallback_palette.set_ctx(Some(MainCtxInfo::default()));
        fallback_palette.set_provider_factory(|| {
            Some(Box::new(MockThemeProvider {
                dark: true,
                succeed_update: false,
                support_csd: false,
                chroma: VLC_CODEC_ARGB,
            }))
        });
        fallback_palette.set_source(ColorScheme::System);
        assert!(fallback_palette.is_dark());
        assert!(!fallback_palette.has_csd_image());
        assert_eq!(
            fallback_palette.get_color(
                ColorSet::View,
                ColorSection::Bg,
                ColorName::Primary,
                ColorState::Normal,
            ),
            Color::DARK_GREY_300
        );
    }
}
