//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/style/systempalettethemeprovider.cpp`.
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! Also compatible with upstream LGPL-2.1-or-later / GPL-2.0-or-later provenance.

use std::collections::HashMap;

use crate::prelude::*;

/// Color state mirrored from `enum vlc_qt_theme_color_state` (`qtthemeprovider.hpp`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum VlcQtThemeColorState {
    Normal = 0,
    Disabled = 1,
    Pressed = 2,
    Hovered = 3,
    Focused = 4,
}

impl VlcQtThemeColorState {
    pub const COUNT: usize = 5;
}

/// Color section mirrored from `enum vlc_qt_theme_color_section` (`qtthemeprovider.hpp`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum VlcQtThemeColorSection {
    Fg = 0,
    Bg = 1,
    Decoration = 2,
}

impl VlcQtThemeColorSection {
    pub const COUNT: usize = 3;
}

/// Color set mirrored from `enum vlc_qt_theme_color_set` (`qtthemeprovider.hpp`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum VlcQtThemeColorSet {
    View = 0,
    Window = 1,
    Item = 2,
    Badge = 3,
    ButtonStandard = 4,
    ButtonAccent = 5,
    TabButton = 6,
    ToolButton = 7,
    Switch = 8,
    Menubar = 9,
    Tooltip = 10,
    Slider = 11,
    Combobox = 12,
    Spinbox = 13,
    Textfield = 14,
}

impl VlcQtThemeColorSet {
    pub const COUNT: usize = 15;
}

/// Color name mirrored from `enum vlc_qt_theme_color_name` (`qtthemeprovider.hpp`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum VlcQtThemeColorName {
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

impl VlcQtThemeColorName {
    pub const COUNT: usize = 13;
}

/// Qt `QPalette::ColorGroup` subset used by the theme provider.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PaletteColorGroup {
    Normal,
    Disabled,
    Inactive,
}

/// Qt `QPalette::ColorRole` subset used by the theme provider.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PaletteColorRole {
    WindowText,
    Button,
    Light,
    Dark,
    Mid,
    Text,
    ButtonText,
    Base,
    Window,
    Shadow,
    Highlight,
    HighlightedText,
    AlternateBase,
    ToolTipBase,
    ToolTipText,
    Accent,
}

/// Qt-compatible RGBA color (`QColor`) stored as normalized `[0.0, 1.0]` floats.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct QtColor {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

impl QtColor {
    pub const WHITE: Self = Self { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const BLACK: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const RED: Self = Self { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const DARK_RED: Self = Self { r: 0x80 as f32 / 255.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const GREEN: Self = Self { r: 0.0, g: 1.0, b: 0.0, a: 1.0 };
    pub const DARK_GREEN: Self = Self { r: 0.0, g: 0x80 as f32 / 255.0, b: 0.0, a: 1.0 };
    pub const DARK_YELLOW: Self = Self {
        r: 0x80 as f32 / 255.0,
        g: 0x80 as f32 / 255.0,
        b: 0.0,
        a: 1.0,
    };
    pub const TRANSPARENT: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

    pub fn from_rgb_f(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self {
            r: r.clamp(0.0, 1.0),
            g: g.clamp(0.0, 1.0),
            b: b.clamp(0.0, 1.0),
            a: a.clamp(0.0, 1.0),
        }
    }

    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self::from_rgba(r, g, b, 255)
    }

    pub fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: f32::from(r) / 255.0,
            g: f32::from(g) / 255.0,
            b: f32::from(b) / 255.0,
            a: f32::from(a) / 255.0,
        }
    }

    /// Parses `#RRGGBB`, `#AARRGGBB`, `#RGB`, or basic Qt named colors.
    pub fn from_str(spec: &str) -> VlcResult<Self> {
        let trimmed = spec.trim();
        if let Some(hex) = trimmed.strip_prefix('#') {
            if !hex.is_ascii() {
                return Err(VlcError::InvalidArg(format!("invalid non-ASCII hex color: {spec}")));
            }
            return match hex.len() {
                3 => {
                    let r = u8::from_str_radix(&hex[0..1], 16)
                        .map_err(|_| VlcError::InvalidArg(format!("invalid color: {spec}")))?;
                    let g = u8::from_str_radix(&hex[1..2], 16)
                        .map_err(|_| VlcError::InvalidArg(format!("invalid color: {spec}")))?;
                    let b = u8::from_str_radix(&hex[2..3], 16)
                        .map_err(|_| VlcError::InvalidArg(format!("invalid color: {spec}")))?;
                    Ok(Self::from_rgb(r * 17, g * 17, b * 17))
                }
                6 => {
                    let r = u8::from_str_radix(&hex[0..2], 16)
                        .map_err(|_| VlcError::InvalidArg(format!("invalid color: {spec}")))?;
                    let g = u8::from_str_radix(&hex[2..4], 16)
                        .map_err(|_| VlcError::InvalidArg(format!("invalid color: {spec}")))?;
                    let b = u8::from_str_radix(&hex[4..6], 16)
                        .map_err(|_| VlcError::InvalidArg(format!("invalid color: {spec}")))?;
                    Ok(Self::from_rgb(r, g, b))
                }
                8 => {
                    let a = u8::from_str_radix(&hex[0..2], 16)
                        .map_err(|_| VlcError::InvalidArg(format!("invalid color: {spec}")))?;
                    let r = u8::from_str_radix(&hex[2..4], 16)
                        .map_err(|_| VlcError::InvalidArg(format!("invalid color: {spec}")))?;
                    let g = u8::from_str_radix(&hex[4..6], 16)
                        .map_err(|_| VlcError::InvalidArg(format!("invalid color: {spec}")))?;
                    let b = u8::from_str_radix(&hex[6..8], 16)
                        .map_err(|_| VlcError::InvalidArg(format!("invalid color: {spec}")))?;
                    Ok(Self::from_rgba(r, g, b, a))
                }
                _ => Err(VlcError::InvalidArg(format!("unsupported hex color length: {spec}"))),
            };
        }

        match trimmed.to_ascii_lowercase().as_str() {
            "white" => Ok(Self::WHITE),
            "black" => Ok(Self::BLACK),
            "red" => Ok(Self::RED),
            "darkred" => Ok(Self::DARK_RED),
            "green" => Ok(Self::GREEN),
            "darkgreen" => Ok(Self::DARK_GREEN),
            "darkyellow" => Ok(Self::DARK_YELLOW),
            "blue" => Ok(Self::from_rgb(0, 0, 255)),
            "transparent" => Ok(Self::TRANSPARENT),
            _ => Err(VlcError::InvalidArg(format!("unknown color name: {spec}"))),
        }
    }

    pub const fn red_f(self) -> f32 {
        self.r
    }

    pub const fn green_f(self) -> f32 {
        self.g
    }

    pub const fn blue_f(self) -> f32 {
        self.b
    }

    pub const fn alpha_f(self) -> f32 {
        self.a
    }

    pub fn red(self) -> u8 {
        (self.r * 255.0).round().clamp(0.0, 255.0) as u8
    }

    pub fn green(self) -> u8 {
        (self.g * 255.0).round().clamp(0.0, 255.0) as u8
    }

    pub fn blue(self) -> u8 {
        (self.b * 255.0).round().clamp(0.0, 255.0) as u8
    }

    pub fn alpha(self) -> u8 {
        (self.a * 255.0).round().clamp(0.0, 255.0) as u8
    }

    pub fn to_rgba8(self) -> [u8; 4] {
        [self.red(), self.green(), self.blue(), self.alpha()]
    }

    pub fn set_alpha(&mut self, alpha: u8) {
        self.a = f32::from(alpha) / 255.0;
    }

    pub fn set_alpha_f(&mut self, alpha: f32) {
        self.a = alpha.clamp(0.0, 1.0);
    }

    /// Mirrors `QColor::lightness()` (`0..=255`).
    pub fn lightness(self) -> i32 {
        let max = self.r.max(self.g).max(self.b);
        let min = self.r.min(self.g).min(self.b);
        (((max + min) * 0.5) * 255.0).round() as i32
    }

    fn to_hsv(self) -> (f32, f32, f32) {
        let max = self.r.max(self.g).max(self.b);
        let min = self.r.min(self.g).min(self.b);
        let delta = max - min;
        let v = max;
        let s = if max == 0.0 { 0.0 } else { delta / max };
        let h = if delta == 0.0 {
            0.0
        } else if (max - self.r).abs() < f32::EPSILON {
            (self.g - self.b) / delta + if self.g < self.b { 6.0 } else { 0.0 }
        } else if (max - self.g).abs() < f32::EPSILON {
            (self.b - self.r) / delta + 2.0
        } else {
            (self.r - self.g) / delta + 4.0
        };
        (h, s, v)
    }

    fn from_hsv(h: f32, s: f32, v: f32, a: f32) -> Self {
        let s = s.clamp(0.0, 1.0);
        let v = v.clamp(0.0, 1.0);
        if s == 0.0 {
            return Self::from_rgb_f(v, v, v, a);
        }
        let h_wrapped = h.rem_euclid(6.0);
        let sector = h_wrapped.floor() as i32;
        let f = h_wrapped - sector as f32;
        let p = v * (1.0 - s);
        let q = v * (1.0 - s * f);
        let t = v * (1.0 - s * (1.0 - f));
        let (r, g, b) = match sector {
            0 => (v, t, p),
            1 => (q, v, p),
            2 => (p, v, t),
            3 => (p, q, v),
            4 => (t, p, v),
            _ => (v, p, q),
        };
        Self::from_rgb_f(r, g, b, a)
    }

    /// Mirrors `QColor::lighter(int factor = 150)`.
    pub fn lighter(self, factor: i32) -> Self {
        if factor <= 0 || factor == 100 {
            return self;
        }
        let (h, mut s, v) = self.to_hsv();
        let mut v_scaled = (v * factor as f32) / 100.0;
        if v_scaled > 1.0 {
            s -= v_scaled - 1.0;
            if s < 0.0 {
                s = 0.0;
            }
            v_scaled = 1.0;
        }
        Self::from_hsv(h, s, v_scaled, self.a)
    }

    /// Mirrors `QColor::darker(int factor = 200)`.
    pub fn darker(self, factor: i32) -> Self {
        if factor <= 0 || factor == 100 {
            return self;
        }
        let (h, s, v) = self.to_hsv();
        let v_scaled = (v * 100.0) / factor as f32;
        Self::from_hsv(h, s, v_scaled, self.a)
    }
}

/// Linearly blends `c1` and `c2` by `blend` (`c2 + (c1 - c2) * blend`).
pub fn blend_colors(c1: QtColor, c2: QtColor, blend: f32) -> QtColor {
    QtColor::from_rgb_f(
        c2.red_f() + (c1.red_f() - c2.red_f()) * blend,
        c2.green_f() + (c1.green_f() - c2.green_f()) * blend,
        c2.blue_f() + (c1.blue_f() - c2.blue_f()) * blend,
        c2.alpha_f() + (c1.alpha_f() - c2.alpha_f()) * blend,
    )
}

/// Mirror of `QPalette` mapping `(PaletteColorGroup, PaletteColorRole)` to `QtColor`.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemPalette {
    entries: HashMap<(PaletteColorGroup, PaletteColorRole), QtColor>,
}

impl SystemPalette {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn set_color(
        &mut self,
        group: PaletteColorGroup,
        role: PaletteColorRole,
        color: QtColor,
    ) {
        self.entries.insert((group, role), color);
    }

    pub fn color(&self, group: PaletteColorGroup, role: PaletteColorRole) -> QtColor {
        if let Some(&c) = self.entries.get(&(group, role)) {
            return c;
        }
        if group != PaletteColorGroup::Normal {
            if let Some(&c) = self.entries.get(&(PaletteColorGroup::Normal, role)) {
                return c;
            }
        }
        QtColor::BLACK
    }

    /// Typical Qt light system palette preset.
    pub fn default_light() -> Self {
        let mut p = Self::new();
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::WindowText, QtColor::from_rgb(0, 0, 0));
        p.set_color(PaletteColorGroup::Disabled, PaletteColorRole::WindowText, QtColor::from_rgb(120, 120, 120));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Button, QtColor::from_rgb(240, 240, 240));
        p.set_color(PaletteColorGroup::Disabled, PaletteColorRole::Button, QtColor::from_rgb(225, 225, 225));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Light, QtColor::from_rgb(255, 255, 255));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Dark, QtColor::from_rgb(160, 160, 160));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Mid, QtColor::from_rgb(200, 200, 200));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Text, QtColor::from_rgb(0, 0, 0));
        p.set_color(PaletteColorGroup::Disabled, PaletteColorRole::Text, QtColor::from_rgb(120, 120, 120));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::ButtonText, QtColor::from_rgb(0, 0, 0));
        p.set_color(PaletteColorGroup::Disabled, PaletteColorRole::ButtonText, QtColor::from_rgb(120, 120, 120));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Base, QtColor::from_rgb(255, 255, 255));
        p.set_color(PaletteColorGroup::Disabled, PaletteColorRole::Base, QtColor::from_rgb(240, 240, 240));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Window, QtColor::from_rgb(240, 240, 240));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Shadow, QtColor::from_rgb(105, 105, 105));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Highlight, QtColor::from_rgb(0, 120, 215));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::HighlightedText, QtColor::from_rgb(255, 255, 255));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::AlternateBase, QtColor::from_rgb(245, 245, 245));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::ToolTipBase, QtColor::from_rgb(255, 255, 220));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::ToolTipText, QtColor::from_rgb(0, 0, 0));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Accent, QtColor::from_rgb(0, 120, 215));
        p
    }

    /// Typical Qt dark system palette preset.
    pub fn default_dark() -> Self {
        let mut p = Self::new();
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::WindowText, QtColor::from_rgb(255, 255, 255));
        p.set_color(PaletteColorGroup::Disabled, PaletteColorRole::WindowText, QtColor::from_rgb(127, 127, 127));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Button, QtColor::from_rgb(53, 53, 53));
        p.set_color(PaletteColorGroup::Disabled, PaletteColorRole::Button, QtColor::from_rgb(42, 42, 42));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Light, QtColor::from_rgb(90, 90, 90));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Dark, QtColor::from_rgb(28, 28, 28));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Mid, QtColor::from_rgb(68, 68, 68));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Text, QtColor::from_rgb(255, 255, 255));
        p.set_color(PaletteColorGroup::Disabled, PaletteColorRole::Text, QtColor::from_rgb(127, 127, 127));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::ButtonText, QtColor::from_rgb(255, 255, 255));
        p.set_color(PaletteColorGroup::Disabled, PaletteColorRole::ButtonText, QtColor::from_rgb(127, 127, 127));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Base, QtColor::from_rgb(25, 25, 25));
        p.set_color(PaletteColorGroup::Disabled, PaletteColorRole::Base, QtColor::from_rgb(35, 35, 35));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Window, QtColor::from_rgb(53, 53, 53));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Shadow, QtColor::from_rgb(0, 0, 0));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Highlight, QtColor::from_rgb(42, 130, 218));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::HighlightedText, QtColor::from_rgb(0, 0, 0));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::AlternateBase, QtColor::from_rgb(42, 42, 42));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::ToolTipBase, QtColor::from_rgb(40, 40, 40));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::ToolTipText, QtColor::from_rgb(255, 255, 255));
        p.set_color(PaletteColorGroup::Normal, PaletteColorRole::Accent, QtColor::from_rgb(42, 130, 218));
        p
    }
}

impl Default for SystemPalette {
    fn default() -> Self {
        Self::default_light()
    }
}

/// Qt event subset handled by `SystemePaletteObserver::event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum QtPaletteEvent {
    ApplicationPaletteChange,
    Other,
}

/// Lookup key into the resolved theme color table.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ThemeColorKey {
    pub set: VlcQtThemeColorSet,
    pub section: VlcQtThemeColorSection,
    pub name: VlcQtThemeColorName,
    pub state: VlcQtThemeColorState,
}

/// Callback invoked for each `setColorInt` emission during `updatePalette`.
pub type SetColorIntCallback =
    Box<dyn FnMut(VlcQtThemeColorSet, VlcQtThemeColorSection, VlcQtThemeColorName, VlcQtThemeColorState, i32, i32, i32, i32)>;

/// Callback invoked when `QEvent::ApplicationPaletteChange` triggers `paletteUpdated`.
pub type PaletteUpdatedCallback = Box<dyn FnMut()>;

/// Port of `SystemePaletteObserver` from `systempalettethemeprovider.cpp`.
#[derive(Debug, Clone)]
pub struct SystemPaletteObserver {
    pub palette: SystemPalette,
    pub is_dark: bool,
}

impl SystemPaletteObserver {
    pub fn new(initial_palette: SystemPalette) -> Self {
        let mut observer = Self {
            palette: initial_palette,
            is_dark: false,
        };
        observer.recompute_dark_mode();
        observer
    }

    pub fn update_palette(&mut self, app_palette: SystemPalette) {
        self.palette = app_palette;
        self.recompute_dark_mode();
    }

    fn recompute_dark_mode(&mut self) {
        let col_bg = self
            .palette
            .color(PaletteColorGroup::Normal, PaletteColorRole::Base);
        let col_text = self
            .palette
            .color(PaletteColorGroup::Normal, PaletteColorRole::Text);
        self.is_dark = col_bg.lightness() < col_text.lightness();
    }

    /// Handles `QEvent::ApplicationPaletteChange`. Returns `true` if the palette updated.
    pub fn handle_event(&mut self, event: QtPaletteEvent, app_palette: Option<SystemPalette>) -> bool {
        if event == QtPaletteEvent::ApplicationPaletteChange {
            if let Some(pal) = app_palette {
                self.update_palette(pal);
            } else {
                self.recompute_dark_mode();
            }
            return true;
        }
        false
    }
}

/// Pure-Rust representation of `vlc_qt_theme_provider_t` configured for the system palette.
pub struct SystemPaletteThemeProvider {
    pub observer: SystemPaletteObserver,
    pub qt_accent_color: String,
    pub colors: HashMap<ThemeColorKey, [u8; 4]>,
    pub closed: bool,
    on_set_color_int: Option<SetColorIntCallback>,
    on_palette_updated: Option<PaletteUpdatedCallback>,
}

impl SystemPaletteThemeProvider {
    /// Port of `SystemPaletteThemeProviderOpen`.
    pub fn open(app_palette: SystemPalette, qt_accent_color: impl Into<String>) -> VlcResult<Self> {
        Ok(Self {
            observer: SystemPaletteObserver::new(app_palette),
            qt_accent_color: qt_accent_color.into(),
            colors: HashMap::new(),
            closed: false,
            on_set_color_int: None,
            on_palette_updated: None,
        })
    }

    pub fn set_color_callback(&mut self, cb: SetColorIntCallback) {
        self.on_set_color_int = Some(cb);
    }

    pub fn set_palette_updated_callback(&mut self, cb: PaletteUpdatedCallback) {
        self.on_palette_updated = Some(cb);
    }

    /// Port of `isThemeDark`.
    pub fn is_theme_dark(&self) -> bool {
        self.observer.is_dark
    }

    /// Dispatches a `QtPaletteEvent` to the observer and fires `paletteUpdated` if changed.
    pub fn dispatch_event(&mut self, event: QtPaletteEvent, app_palette: Option<SystemPalette>) -> bool {
        let changed = self.observer.handle_event(event, app_palette);
        if changed {
            if let Some(cb) = self.on_palette_updated.as_mut() {
                cb();
            }
        }
        changed
    }

    /// Looks up a previously emitted color in the provider's color table.
    pub fn get_color(
        &self,
        set: VlcQtThemeColorSet,
        section: VlcQtThemeColorSection,
        name: VlcQtThemeColorName,
        state: VlcQtThemeColorState,
    ) -> Option<[u8; 4]> {
        self.colors
            .get(&ThemeColorKey {
                set,
                section,
                name,
                state,
            })
            .copied()
    }

    fn set_qt_color(
        &mut self,
        set: VlcQtThemeColorSet,
        section: VlcQtThemeColorSection,
        name: VlcQtThemeColorName,
        state: VlcQtThemeColorState,
        c: QtColor,
    ) {
        let rgba = c.to_rgba8();
        self.colors.insert(
            ThemeColorKey {
                set,
                section,
                name,
                state,
            },
            rgba,
        );
        if let Some(cb) = self.on_set_color_int.as_mut() {
            cb(
                set,
                section,
                name,
                state,
                i32::from(rgba[0]),
                i32::from(rgba[1]),
                i32::from(rgba[2]),
                i32::from(rgba[3]),
            );
        }
    }

    fn set_qt_color_set(
        &mut self,
        set: VlcQtThemeColorSet,
        section: VlcQtThemeColorSection,
        name: VlcQtThemeColorName,
        role: PaletteColorRole,
    ) {
        let is_dark = self.observer.is_dark;
        let normal_color = self.observer.palette.color(PaletteColorGroup::Normal, role);
        let disabled_color = self.observer.palette.color(PaletteColorGroup::Disabled, role);

        self.set_qt_color(set, section, name, VlcQtThemeColorState::Normal, normal_color);
        self.set_qt_color(set, section, name, VlcQtThemeColorState::Disabled, disabled_color);
        self.set_qt_color(set, section, name, VlcQtThemeColorState::Hovered, normal_color);
        self.set_qt_color(set, section, name, VlcQtThemeColorState::Focused, normal_color);

        let pressed = if is_dark {
            normal_color.lighter(150)
        } else {
            normal_color.darker(110)
        };
        self.set_qt_color(set, section, name, VlcQtThemeColorState::Pressed, pressed);
    }

    fn set_qt_color_set_fg(
        &mut self,
        set: VlcQtThemeColorSet,
        name: VlcQtThemeColorName,
        role: PaletteColorRole,
    ) {
        self.set_qt_color_set(set, VlcQtThemeColorSection::Fg, name, role);
    }

    fn set_qt_color_set_bg(
        &mut self,
        set: VlcQtThemeColorSet,
        name: VlcQtThemeColorName,
        role: PaletteColorRole,
    ) {
        self.set_qt_color_set(set, VlcQtThemeColorSection::Bg, name, role);
    }

    fn set_qt_color_set_border(
        &mut self,
        set: VlcQtThemeColorSet,
        role_bg: PaletteColorRole,
        role_fg: PaletteColorRole,
        blend: f32,
    ) {
        let fg = self.observer.palette.color(PaletteColorGroup::Normal, role_fg);
        let bg = self.observer.palette.color(PaletteColorGroup::Normal, role_bg);
        self.set_qt_color(
            set,
            VlcQtThemeColorSection::Decoration,
            VlcQtThemeColorName::Border,
            VlcQtThemeColorState::Normal,
            blend_colors(bg, fg, blend),
        );
    }

    fn set_status_pair(
        &mut self,
        set: VlcQtThemeColorSet,
        name: VlcQtThemeColorName,
        bg: QtColor,
        fg: QtColor,
    ) {
        self.set_qt_color(
            set,
            VlcQtThemeColorSection::Bg,
            name,
            VlcQtThemeColorState::Normal,
            bg,
        );
        self.set_qt_color(
            set,
            VlcQtThemeColorSection::Fg,
            name,
            VlcQtThemeColorState::Normal,
            fg,
        );
    }

    fn set_status_button_states(
        &mut self,
        set: VlcQtThemeColorSet,
        name: VlcQtThemeColorName,
        normal: QtColor,
        hover: QtColor,
        pressed: QtColor,
        fg: QtColor,
    ) {
        self.set_qt_color(set, VlcQtThemeColorSection::Bg, name, VlcQtThemeColorState::Normal, normal);
        self.set_qt_color(set, VlcQtThemeColorSection::Bg, name, VlcQtThemeColorState::Hovered, hover);
        self.set_qt_color(set, VlcQtThemeColorSection::Bg, name, VlcQtThemeColorState::Focused, hover);
        self.set_qt_color(set, VlcQtThemeColorSection::Bg, name, VlcQtThemeColorState::Pressed, pressed);
        self.set_qt_color(set, VlcQtThemeColorSection::Fg, name, VlcQtThemeColorState::Normal, fg);
    }

    fn set_input_base(
        &mut self,
        set: VlcQtThemeColorSet,
        border_normal: QtColor,
        border_focused: QtColor,
    ) {
        self.set_qt_color_set_bg(set, VlcQtThemeColorName::Primary, PaletteColorRole::AlternateBase);
        self.set_qt_color_set_fg(set, VlcQtThemeColorName::Primary, PaletteColorRole::Text);
        self.set_qt_color(
            set,
            VlcQtThemeColorSection::Decoration,
            VlcQtThemeColorName::Border,
            VlcQtThemeColorState::Normal,
            border_normal,
        );
        self.set_qt_color(
            set,
            VlcQtThemeColorSection::Decoration,
            VlcQtThemeColorName::Border,
            VlcQtThemeColorState::Hovered,
            border_normal,
        );
        self.set_qt_color(
            set,
            VlcQtThemeColorSection::Decoration,
            VlcQtThemeColorName::Border,
            VlcQtThemeColorState::Focused,
            border_focused,
        );
    }

    /// Port of `updatePalette(vlc_qt_theme_provider_t* obj)`.
    pub fn update_palette(&mut self) -> VlcResult<()> {
        let is_dark = self.observer.is_dark;
        let palette = &self.observer.palette;

        let (accent, accent_pressed) = match self.qt_accent_color.as_str() {
            "default" => {
                let a = QtColor::from_str(if is_dark { "#FF8800" } else { "#FF610A" })?;
                let p = QtColor::from_str(if is_dark { "#e67a30" } else { "#e65609" })?;
                (a, p)
            }
            "system" => {
                let a = palette.color(PaletteColorGroup::Normal, PaletteColorRole::Accent);
                (a, a.lighter(150))
            }
            custom => {
                let a = QtColor::from_str(custom)?;
                (a, a.lighter(150))
            }
        };

        let text_on_accent = QtColor::WHITE;
        let visual_focus = if is_dark { QtColor::WHITE } else { QtColor::BLACK };
        let mut shadow = palette.color(PaletteColorGroup::Normal, PaletteColorRole::Shadow);
        shadow.set_alpha_f(0.22);
        let separator = palette.color(PaletteColorGroup::Normal, PaletteColorRole::Mid);

        let highlight = palette.color(PaletteColorGroup::Normal, PaletteColorRole::Highlight);
        let text_on_highlight = palette.color(PaletteColorGroup::Normal, PaletteColorRole::HighlightedText);

        let mut button_bg_normal = palette.color(PaletteColorGroup::Normal, PaletteColorRole::Button);
        button_bg_normal.set_alpha(0);

        let negative = if is_dark {
            QtColor::DARK_RED
        } else {
            QtColor::from_str("#fde7e9")?
        };
        let negative_hover = negative.lighter(110);
        let negative_pressed = negative.lighter(150);
        let text_on_negative = QtColor::RED;

        let neutral = if is_dark {
            QtColor::DARK_YELLOW
        } else {
            QtColor::from_str("#e4dab8")?
        };
        let neutral_hover = neutral.lighter(110);
        let neutral_pressed = neutral.lighter(150);
        let text_on_neutral = QtColor::from_str(if is_dark { "#FF8800" } else { "#FF610A" })?;

        let positive = if is_dark {
            QtColor::DARK_GREEN
        } else {
            QtColor::from_str("#dff6dd")?
        };
        let positive_hover = positive.lighter(110);
        let positive_pressed = positive.lighter(150);
        let text_on_positive = QtColor::GREEN;

        let input_border_normal = blend_colors(
            palette.color(PaletteColorGroup::Normal, PaletteColorRole::Base),
            palette.color(PaletteColorGroup::Normal, PaletteColorRole::Text),
            0.5,
        );
        let input_border_focused = accent;

        let secondary_text_base = blend_colors(
            palette.color(PaletteColorGroup::Normal, PaletteColorRole::Base),
            palette.color(PaletteColorGroup::Normal, PaletteColorRole::Text),
            0.2,
        );
        let secondary_text_button = blend_colors(
            palette.color(PaletteColorGroup::Normal, PaletteColorRole::Button),
            palette.color(PaletteColorGroup::Normal, PaletteColorRole::ButtonText),
            0.2,
        );

        let window_border = palette.color(
            PaletteColorGroup::Normal,
            if is_dark {
                PaletteColorRole::Light
            } else {
                PaletteColorRole::Dark
            },
        );
        let disabled_button = palette.color(PaletteColorGroup::Disabled, PaletteColorRole::Button);
        let disabled_button_text = palette.color(PaletteColorGroup::Disabled, PaletteColorRole::ButtonText);
        let alt_base = palette.color(PaletteColorGroup::Normal, PaletteColorRole::AlternateBase);

        // View
        {
            let cs = VlcQtThemeColorSet::View;
            self.set_qt_color_set_bg(cs, VlcQtThemeColorName::Primary, PaletteColorRole::Base);
            self.set_qt_color_set_fg(cs, VlcQtThemeColorName::Primary, PaletteColorRole::Text);

            self.set_qt_color_set_bg(
                cs,
                VlcQtThemeColorName::Secondary,
                PaletteColorRole::AlternateBase,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Secondary,
                VlcQtThemeColorState::Normal,
                secondary_text_base,
            );

            self.set_qt_color_set_border(
                cs,
                PaletteColorRole::Base,
                PaletteColorRole::Text,
                0.5,
            );

            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Accent,
                VlcQtThemeColorState::Normal,
                accent,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::VisualFocus,
                VlcQtThemeColorState::Normal,
                visual_focus,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Separator,
                VlcQtThemeColorState::Normal,
                separator,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Shadow,
                VlcQtThemeColorState::Normal,
                shadow,
            );
        }

        // Window
        {
            let cs = VlcQtThemeColorSet::Window;
            self.set_qt_color_set_bg(cs, VlcQtThemeColorName::Primary, PaletteColorRole::Window);
            self.set_qt_color_set_bg(cs, VlcQtThemeColorName::Secondary, PaletteColorRole::Window);

            self.set_qt_color_set_fg(
                cs,
                VlcQtThemeColorName::Primary,
                PaletteColorRole::WindowText,
            );

            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Border,
                VlcQtThemeColorState::Normal,
                window_border,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Separator,
                VlcQtThemeColorState::Normal,
                separator,
            );

            // Window (notifications)
            self.set_status_pair(cs, VlcQtThemeColorName::Negative, negative, text_on_negative);
            self.set_status_pair(cs, VlcQtThemeColorName::Neutral, neutral, text_on_neutral);
            self.set_status_pair(cs, VlcQtThemeColorName::Positive, positive, text_on_positive);
        }

        // Menubar
        {
            let cs = VlcQtThemeColorSet::Menubar;
            self.set_qt_color_set_bg(cs, VlcQtThemeColorName::Primary, PaletteColorRole::Window);
            self.set_qt_color_set_fg(
                cs,
                VlcQtThemeColorName::Primary,
                PaletteColorRole::WindowText,
            );

            let highlight_pressed = if is_dark {
                highlight.lighter(120)
            } else {
                highlight.darker(110)
            };
            let mut transparent_highlight = highlight;
            transparent_highlight.set_alpha(0);

            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                transparent_highlight,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Hovered,
                highlight,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Focused,
                highlight,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Pressed,
                highlight_pressed,
            );

            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Hovered,
                text_on_highlight,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Focused,
                text_on_highlight,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Pressed,
                text_on_highlight,
            );
        }

        // Tool button
        {
            let cs = VlcQtThemeColorSet::ToolButton;
            self.set_qt_color_set_bg(cs, VlcQtThemeColorName::Primary, PaletteColorRole::Button);
            self.set_qt_color_set_fg(
                cs,
                VlcQtThemeColorName::Primary,
                PaletteColorRole::ButtonText,
            );

            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Secondary,
                VlcQtThemeColorState::Normal,
                secondary_text_button,
            );

            let mut tool_button_hover = if is_dark { QtColor::WHITE } else { QtColor::BLACK };
            tool_button_hover.set_alpha_f(0.08);
            let mut tool_button_normal = tool_button_hover;
            tool_button_normal.set_alpha_f(0.05);
            let mut tool_button_pressed = QtColor::BLACK;
            tool_button_pressed.set_alpha_f(0.15);

            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                tool_button_normal,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Hovered,
                tool_button_hover,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Pressed,
                tool_button_pressed,
            );

            self.set_qt_color_set_border(
                cs,
                PaletteColorRole::Button,
                PaletteColorRole::ButtonText,
                0.8,
            );

            self.set_status_button_states(
                cs,
                VlcQtThemeColorName::Negative,
                negative,
                negative_hover,
                negative_pressed,
                text_on_negative,
            );
            self.set_status_button_states(
                cs,
                VlcQtThemeColorName::Neutral,
                neutral,
                neutral_hover,
                neutral_pressed,
                text_on_neutral,
            );
            self.set_status_button_states(
                cs,
                VlcQtThemeColorName::Positive,
                positive,
                positive_hover,
                positive_pressed,
                text_on_positive,
            );
        }

        // Tab button
        {
            let cs = VlcQtThemeColorSet::TabButton;
            self.set_qt_color_set_bg(cs, VlcQtThemeColorName::Primary, PaletteColorRole::Button);
            self.set_qt_color_set_fg(
                cs,
                VlcQtThemeColorName::Primary,
                PaletteColorRole::ButtonText,
            );
            self.set_qt_color_set_border(
                cs,
                PaletteColorRole::Button,
                PaletteColorRole::ButtonText,
                0.5,
            );
            // Keep the background transparent in the tabbar in normal state.
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                button_bg_normal,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Secondary,
                VlcQtThemeColorState::Normal,
                secondary_text_button,
            );
        }

        // Primary action
        {
            let cs = VlcQtThemeColorSet::ButtonAccent;
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                accent,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Pressed,
                accent_pressed,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Disabled,
                disabled_button,
            );

            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                text_on_accent,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Disabled,
                disabled_button_text,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Secondary,
                VlcQtThemeColorState::Normal,
                secondary_text_button,
            );

            // Always no border.
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Border,
                VlcQtThemeColorState::Normal,
                QtColor::TRANSPARENT,
            );
        }

        // Secondary action
        {
            let cs = VlcQtThemeColorSet::ButtonStandard;
            self.set_qt_color_set_bg(cs, VlcQtThemeColorName::Primary, PaletteColorRole::Button);
            self.set_qt_color_set_fg(
                cs,
                VlcQtThemeColorName::Primary,
                PaletteColorRole::ButtonText,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                button_bg_normal,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Secondary,
                VlcQtThemeColorState::Normal,
                secondary_text_button,
            );
            // Always no border.
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Border,
                VlcQtThemeColorState::Normal,
                QtColor::TRANSPARENT,
            );

            self.set_status_pair(cs, VlcQtThemeColorName::Positive, positive, text_on_positive);
            self.set_status_pair(cs, VlcQtThemeColorName::Negative, negative, text_on_negative);
            self.set_status_pair(cs, VlcQtThemeColorName::Neutral, neutral, text_on_neutral);
        }

        // Tooltip
        {
            let cs = VlcQtThemeColorSet::Tooltip;
            self.set_qt_color_set_bg(
                cs,
                VlcQtThemeColorName::Primary,
                PaletteColorRole::ToolTipBase,
            );
            self.set_qt_color_set_fg(
                cs,
                VlcQtThemeColorName::Primary,
                PaletteColorRole::ToolTipText,
            );
            self.set_qt_color_set_border(
                cs,
                PaletteColorRole::ToolTipBase,
                PaletteColorRole::ToolTipText,
                0.5,
            );
        }

        // Item
        {
            let cs = VlcQtThemeColorSet::Item;
            self.set_qt_color_set_bg(
                cs,
                VlcQtThemeColorName::Primary,
                PaletteColorRole::AlternateBase,
            );
            self.set_qt_color_set_fg(cs, VlcQtThemeColorName::Primary, PaletteColorRole::Text);
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Secondary,
                VlcQtThemeColorState::Normal,
                secondary_text_base,
            );

            let mut item_bg_hover = highlight;
            item_bg_hover.set_alpha_f(0.1);
            let mut transparent_bg_hover = item_bg_hover;
            transparent_bg_hover.set_alpha(0);

            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                transparent_bg_hover,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Focused,
                item_bg_hover,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Hovered,
                item_bg_hover,
            );

            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Highlight,
                VlcQtThemeColorState::Normal,
                highlight,
            );
            let highlight_hover = if is_dark {
                highlight.lighter(110)
            } else {
                highlight.darker(110)
            };
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Highlight,
                VlcQtThemeColorState::Focused,
                highlight_hover,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Highlight,
                VlcQtThemeColorState::Hovered,
                highlight_hover,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Highlight,
                VlcQtThemeColorState::Normal,
                text_on_highlight,
            );

            let indicator = if is_dark {
                alt_base.lighter(150)
            } else {
                alt_base.darker(200)
            };
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Indicator,
                VlcQtThemeColorState::Normal,
                indicator,
            );
        }

        // Badge
        {
            let cs = VlcQtThemeColorSet::Badge;
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                QtColor::BLACK,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                QtColor::WHITE,
            );
        }

        // TextField
        {
            let cs = VlcQtThemeColorSet::Textfield;
            self.set_input_base(cs, input_border_normal, input_border_focused);
            self.set_status_pair(cs, VlcQtThemeColorName::Highlight, highlight, text_on_highlight);
            self.set_status_pair(cs, VlcQtThemeColorName::Negative, negative, text_on_negative);
            self.set_status_pair(cs, VlcQtThemeColorName::Neutral, neutral, text_on_neutral);
            self.set_status_pair(cs, VlcQtThemeColorName::Positive, positive, text_on_positive);
        }

        // Combobox & Spinbox
        for cs in [VlcQtThemeColorSet::Combobox, VlcQtThemeColorSet::Spinbox] {
            self.set_input_base(cs, input_border_normal, input_border_focused);
        }

        // Slider
        {
            let cs = VlcQtThemeColorSet::Slider;
            self.set_qt_color_set_bg(cs, VlcQtThemeColorName::Primary, PaletteColorRole::Button);

            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                accent,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Neutral,
                VlcQtThemeColorState::Normal,
                neutral,
            );
            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Negative,
                VlcQtThemeColorState::Normal,
                negative,
            );
        }

        // Switch
        {
            let cs = VlcQtThemeColorSet::Switch;
            self.set_qt_color_set_bg(
                cs,
                VlcQtThemeColorName::Primary,
                PaletteColorRole::AlternateBase,
            );
            self.set_qt_color_set_fg(cs, VlcQtThemeColorName::Primary, PaletteColorRole::Text);
            self.set_qt_color_set_border(
                cs,
                PaletteColorRole::AlternateBase,
                PaletteColorRole::Text,
                0.5,
            );

            self.set_qt_color(
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Secondary,
                VlcQtThemeColorState::Normal,
                accent,
            );
            self.set_qt_color_set_fg(cs, VlcQtThemeColorName::Secondary, PaletteColorRole::Button);
        }

        Ok(())
    }

    /// Port of `Close(vlc_qt_theme_provider_t* obj)`.
    pub fn close(&mut self) {
        self.closed = true;
        self.on_set_color_int = None;
        self.on_palette_updated = None;
    }
}

/// Top-level module open entry point mirroring `SystemPaletteThemeProviderOpen`.
pub fn system_palette_theme_provider_open(
    app_palette: SystemPalette,
    qt_accent_color: impl Into<String>,
) -> VlcResult<SystemPaletteThemeProvider> {
    SystemPaletteThemeProvider::open(app_palette, qt_accent_color)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    #[test]
    fn dark_detection_and_palette_change_event() {
        let mut provider =
            system_palette_theme_provider_open(SystemPalette::default_light(), "default")
                .expect("provider open");
        assert!(!provider.is_theme_dark());

        let updated_count = Rc::new(Cell::new(0usize));
        let updated_clone = Rc::clone(&updated_count);
        provider.set_palette_updated_callback(Box::new(move || {
            updated_clone.set(updated_clone.get() + 1);
        }));

        assert!(!provider.dispatch_event(QtPaletteEvent::Other, None));
        assert_eq!(updated_count.get(), 0);

        assert!(provider.dispatch_event(
            QtPaletteEvent::ApplicationPaletteChange,
            Some(SystemPalette::default_dark()),
        ));
        assert!(provider.is_theme_dark());
        assert_eq!(updated_count.get(), 1);
    }

    #[test]
    fn update_palette_default_accent_light_and_dark() {
        let mut light =
            system_palette_theme_provider_open(SystemPalette::default_light(), "default")
                .expect("light open");
        light.update_palette().expect("light update");
        assert_eq!(
            light.get_color(
                VlcQtThemeColorSet::View,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Accent,
                VlcQtThemeColorState::Normal,
            ),
            Some([0xFF, 0x61, 0x0A, 0xFF])
        );
        assert_eq!(
            light.get_color(
                VlcQtThemeColorSet::ButtonAccent,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Pressed,
            ),
            Some([0xE6, 0x56, 0x09, 0xFF])
        );
        assert_eq!(
            light.get_color(
                VlcQtThemeColorSet::Badge,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
            ),
            Some([255, 255, 255, 255])
        );

        let mut dark =
            system_palette_theme_provider_open(SystemPalette::default_dark(), "default")
                .expect("dark open");
        dark.update_palette().expect("dark update");
        assert_eq!(
            dark.get_color(
                VlcQtThemeColorSet::View,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Accent,
                VlcQtThemeColorState::Normal,
            ),
            Some([0xFF, 0x88, 0x00, 0xFF])
        );
        assert_eq!(
            dark.get_color(
                VlcQtThemeColorSet::View,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::VisualFocus,
                VlcQtThemeColorState::Normal,
            ),
            Some([255, 255, 255, 255])
        );
    }

    #[test]
    fn system_and_custom_accent_and_blend_math() {
        let blended = blend_colors(QtColor::WHITE, QtColor::BLACK, 0.2);
        assert_eq!(blended.to_rgba8(), [51, 51, 51, 255]);

        let mut sys =
            system_palette_theme_provider_open(SystemPalette::default_light(), "system")
                .expect("system accent open");
        sys.update_palette().expect("system update");
        assert_eq!(
            sys.get_color(
                VlcQtThemeColorSet::Slider,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
            ),
            Some([0, 120, 215, 255])
        );

        let mut custom =
            system_palette_theme_provider_open(SystemPalette::default_dark(), "#123456")
                .expect("custom accent open");
        custom.update_palette().expect("custom update");
        assert_eq!(
            custom.get_color(
                VlcQtThemeColorSet::Textfield,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Border,
                VlcQtThemeColorState::Focused,
            ),
            Some([0x12, 0x34, 0x56, 0xFF])
        );

        let mut invalid =
            system_palette_theme_provider_open(SystemPalette::default_light(), "not-a-color")
                .expect("open");
        assert!(invalid.update_palette().is_err());
    }

    #[test]
    fn alpha_and_callback_emission() {
        let mut provider =
            system_palette_theme_provider_open(SystemPalette::default_light(), "default")
                .expect("open");
        let calls = Rc::new(Cell::new(0usize));
        let calls_clone = Rc::clone(&calls);
        provider.set_color_callback(Box::new(move |_, _, _, _, _, _, _, _| {
            calls_clone.set(calls_clone.get() + 1);
        }));

        provider.update_palette().expect("update");
        assert!(calls.get() > 100);

        // TabButton normal background has alpha cleared to 0.
        let tab_bg = provider
            .get_color(
                VlcQtThemeColorSet::TabButton,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
            )
            .expect("tab bg");
        assert_eq!(tab_bg[3], 0);

        // Item normal background has alpha 0, hovered has ~10% alpha (26).
        let item_normal = provider
            .get_color(
                VlcQtThemeColorSet::Item,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
            )
            .expect("item normal");
        let item_hover = provider
            .get_color(
                VlcQtThemeColorSet::Item,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Hovered,
            )
            .expect("item hover");
        assert_eq!(item_normal[3], 0);
        assert_eq!(item_hover[3], 26);

        provider.close();
        assert!(provider.closed);
    }
}
