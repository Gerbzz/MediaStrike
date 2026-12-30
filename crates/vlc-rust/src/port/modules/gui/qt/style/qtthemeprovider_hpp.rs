//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/style/qtthemeprovider.hpp`.
//!
//! Upstream provenance:
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Licensed under the GNU General Public License as published by the Free
//!   Software Foundation; either version 2 of the License, or (at your option)
//!   any later version (`GPL-2.0-or-later`).
//!
//! Defines the Qt theme provider ABI types, color palette keys, CSD button
//! image settings, theme metrics, observer callbacks, and provider trait
//! mirroring `vlc_qt_theme_provider_t`.

use std::collections::HashMap;

use crate::prelude::*;

/// Total number of entries in [`VlcQtThemeColorState`] (`VQTC_STATE_COUNT`).
pub const VQTC_STATE_COUNT: usize = 5;

/// Total number of entries in [`VlcQtThemeColorSection`] (`VQTC_SECTION_COUNT`).
pub const VQTC_SECTION_COUNT: usize = 3;

/// Total number of entries in [`VlcQtThemeColorSet`] (`VQTC_SET_COUNT`).
pub const VQTC_SET_COUNT: usize = 15;

/// Total number of entries in [`VlcQtThemeColorName`] (`VQTC_NAME_COUNT`).
pub const VQTC_NAME_COUNT: usize = 13;

/// Total number of entries in [`VlcQtThemeCsdButtonType`] (`VLC_QT_THEME_BUTTON_TYPE_COUNT`).
pub const VLC_QT_THEME_BUTTON_TYPE_COUNT: usize = 4;

/// Total number of entries in [`VlcQtThemeCsdButtonState`] (`VLC_QT_THEME_BUTTON_STATE_COUNT`).
pub const VLC_QT_THEME_BUTTON_STATE_COUNT: usize = 4;

/// Widget interaction state for theme color lookup (`enum vlc_qt_theme_color_state`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VlcQtThemeColorState {
    #[default]
    Normal = 0,
    Disabled = 1,
    Pressed = 2,
    Hovered = 3,
    Focused = 4,
}

impl VlcQtThemeColorState {
    pub const COUNT: usize = VQTC_STATE_COUNT;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Normal,
        Self::Disabled,
        Self::Pressed,
        Self::Hovered,
        Self::Focused,
    ];

    pub const fn as_index(self) -> usize {
        self as usize
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Normal),
            1 => Some(Self::Disabled),
            2 => Some(Self::Pressed),
            3 => Some(Self::Hovered),
            4 => Some(Self::Focused),
            _ => None,
        }
    }
}

impl TryFrom<usize> for VlcQtThemeColorState {
    type Error = VlcError;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        Self::from_index(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid color state index: {value}")))
    }
}

/// Color role section (`enum vlc_qt_theme_color_section`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VlcQtThemeColorSection {
    #[default]
    Fg = 0,
    Bg = 1,
    Decoration = 2,
}

impl VlcQtThemeColorSection {
    pub const COUNT: usize = VQTC_SECTION_COUNT;
    pub const ALL: [Self; Self::COUNT] = [Self::Fg, Self::Bg, Self::Decoration];

    pub const fn as_index(self) -> usize {
        self as usize
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Fg),
            1 => Some(Self::Bg),
            2 => Some(Self::Decoration),
            _ => None,
        }
    }
}

impl TryFrom<usize> for VlcQtThemeColorSection {
    type Error = VlcError;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        Self::from_index(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid color section index: {value}")))
    }
}

/// UI control group for theme colors (`enum vlc_qt_theme_color_set`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VlcQtThemeColorSet {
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
    Menubar = 9,
    Tooltip = 10,
    Slider = 11,
    Combobox = 12,
    Spinbox = 13,
    Textfield = 14,
}

impl VlcQtThemeColorSet {
    pub const COUNT: usize = VQTC_SET_COUNT;
    pub const ALL: [Self; Self::COUNT] = [
        Self::View,
        Self::Window,
        Self::Item,
        Self::Badge,
        Self::ButtonStandard,
        Self::ButtonAccent,
        Self::TabButton,
        Self::ToolButton,
        Self::Switch,
        Self::Menubar,
        Self::Tooltip,
        Self::Slider,
        Self::Combobox,
        Self::Spinbox,
        Self::Textfield,
    ];

    pub const fn as_index(self) -> usize {
        self as usize
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::View),
            1 => Some(Self::Window),
            2 => Some(Self::Item),
            3 => Some(Self::Badge),
            4 => Some(Self::ButtonStandard),
            5 => Some(Self::ButtonAccent),
            6 => Some(Self::TabButton),
            7 => Some(Self::ToolButton),
            8 => Some(Self::Switch),
            9 => Some(Self::Menubar),
            10 => Some(Self::Tooltip),
            11 => Some(Self::Slider),
            12 => Some(Self::Combobox),
            13 => Some(Self::Spinbox),
            14 => Some(Self::Textfield),
            _ => None,
        }
    }
}

impl TryFrom<usize> for VlcQtThemeColorSet {
    type Error = VlcError;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        Self::from_index(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid color set index: {value}")))
    }
}

/// Semantic color slot name (`enum vlc_qt_theme_color_name`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VlcQtThemeColorName {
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

impl VlcQtThemeColorName {
    pub const COUNT: usize = VQTC_NAME_COUNT;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Primary,
        Self::Secondary,
        Self::Highlight,
        Self::Link,
        Self::Positive,
        Self::Neutral,
        Self::Negative,
        Self::VisualFocus,
        Self::Border,
        Self::Accent,
        Self::Shadow,
        Self::Separator,
        Self::Indicator,
    ];

    pub const fn as_index(self) -> usize {
        self as usize
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Primary),
            1 => Some(Self::Secondary),
            2 => Some(Self::Highlight),
            3 => Some(Self::Link),
            4 => Some(Self::Positive),
            5 => Some(Self::Neutral),
            6 => Some(Self::Negative),
            7 => Some(Self::VisualFocus),
            8 => Some(Self::Border),
            9 => Some(Self::Accent),
            10 => Some(Self::Shadow),
            11 => Some(Self::Separator),
            12 => Some(Self::Indicator),
            _ => None,
        }
    }
}

impl TryFrom<usize> for VlcQtThemeColorName {
    type Error = VlcError;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        Self::from_index(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid color name index: {value}")))
    }
}

/// Theme-provided image category (`enum vlc_qt_theme_image_type`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VlcQtThemeImageType {
    #[default]
    CsdButton = 0,
}

/// Client-side decoration button kind (`enum vlc_qt_theme_csd_button_type`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VlcQtThemeCsdButtonType {
    #[default]
    Maximize = 0,
    Minimize = 1,
    Restore = 2,
    Close = 3,
}

impl VlcQtThemeCsdButtonType {
    pub const COUNT: usize = VLC_QT_THEME_BUTTON_TYPE_COUNT;
    pub const ALL: [Self; Self::COUNT] =
        [Self::Maximize, Self::Minimize, Self::Restore, Self::Close];

    pub const fn as_index(self) -> usize {
        self as usize
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Maximize),
            1 => Some(Self::Minimize),
            2 => Some(Self::Restore),
            3 => Some(Self::Close),
            _ => None,
        }
    }
}

impl TryFrom<usize> for VlcQtThemeCsdButtonType {
    type Error = VlcError;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        Self::from_index(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid CSD button type index: {value}")))
    }
}

/// Client-side decoration button interaction state (`enum vlc_qt_theme_csd_button_state`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VlcQtThemeCsdButtonState {
    Disabled = 0,
    Hovered = 1,
    #[default]
    Normal = 2,
    Pressed = 3,
}

impl VlcQtThemeCsdButtonState {
    pub const COUNT: usize = VLC_QT_THEME_BUTTON_STATE_COUNT;
    pub const ALL: [Self; Self::COUNT] =
        [Self::Disabled, Self::Hovered, Self::Normal, Self::Pressed];

    pub const fn as_index(self) -> usize {
        self as usize
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Disabled),
            1 => Some(Self::Hovered),
            2 => Some(Self::Normal),
            3 => Some(Self::Pressed),
            _ => None,
        }
    }
}

impl TryFrom<usize> for VlcQtThemeCsdButtonState {
    type Error = VlcError;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        Self::from_index(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid CSD button state index: {value}"))
        })
    }
}

/// CSD button rendering parameters (`vlc_qt_theme_image_setting::u::csdButton`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcQtThemeCsdButtonSetting {
    pub button_type: VlcQtThemeCsdButtonType,
    pub state: VlcQtThemeCsdButtonState,
    pub maximized: bool,
    pub active: bool,
    pub banner_height: i32,
}

/// Tagged payload mirroring `vlc_qt_theme_image_setting::u`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcQtThemeImageSettingKind {
    CsdButton(VlcQtThemeCsdButtonSetting),
}

impl VlcQtThemeImageSettingKind {
    pub const fn image_type(&self) -> VlcQtThemeImageType {
        match self {
            Self::CsdButton(_) => VlcQtThemeImageType::CsdButton,
        }
    }
}

/// Parameters for rendering a themed image (`struct vlc_qt_theme_image_setting`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcQtThemeImageSetting {
    pub window_scale_factor: f32,
    /// Mirrors upstream `userScaleFacor` (preserving exact semantic role).
    pub user_scale_factor: f32,
    pub detail: VlcQtThemeImageSettingKind,
}

impl VlcQtThemeImageSetting {
    pub const fn new_csd_button(
        window_scale_factor: f32,
        user_scale_factor: f32,
        csd_button: VlcQtThemeCsdButtonSetting,
    ) -> Self {
        Self {
            window_scale_factor,
            user_scale_factor,
            detail: VlcQtThemeImageSettingKind::CsdButton(csd_button),
        }
    }

    pub const fn image_type(&self) -> VlcQtThemeImageType {
        self.detail.image_type()
    }

    /// Combined scale factor (`window_scale_factor * user_scale_factor`), clamped to non-negative finite values.
    pub fn effective_scale_factor(&self) -> f32 {
        let w = if self.window_scale_factor.is_finite() && self.window_scale_factor > 0.0 {
            self.window_scale_factor
        } else {
            1.0
        };
        let u = if self.user_scale_factor.is_finite() && self.user_scale_factor > 0.0 {
            self.user_scale_factor
        } else {
            1.0
        };
        w * u
    }
}

/// Client-side decoration spacing and frame margin metrics (`vlc_qt_theme_metrics::u::csd`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcQtThemeCsdMetrics {
    pub inter_nav_button_spacing: i32,
    pub csd_frame_margin_left: i32,
    pub csd_frame_margin_right: i32,
    pub csd_frame_margin_top: i32,
    pub csd_frame_margin_bottom: i32,
}

/// Theme metrics union (`struct vlc_qt_theme_metrics`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcQtThemeMetrics {
    Csd(VlcQtThemeCsdMetrics),
}

impl VlcQtThemeMetrics {
    pub const fn image_type(&self) -> VlcQtThemeImageType {
        match self {
            Self::Csd(_) => VlcQtThemeImageType::CsdButton,
        }
    }
}

/// Composite key identifying a single theme color slot.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VlcQtThemeColorKey {
    pub set: VlcQtThemeColorSet,
    pub section: VlcQtThemeColorSection,
    pub name: VlcQtThemeColorName,
    pub state: VlcQtThemeColorState,
}

impl VlcQtThemeColorKey {
    pub const fn new(
        set: VlcQtThemeColorSet,
        section: VlcQtThemeColorSection,
        name: VlcQtThemeColorName,
        state: VlcQtThemeColorState,
    ) -> Self {
        Self {
            set,
            section,
            name,
            state,
        }
    }
}

/// Normalized RGBA color value populated by `setColorInt` / `setColorF`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcQtThemeColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl VlcQtThemeColor {
    fn clamp_unit(v: f64) -> f64 {
        if v.is_nan() {
            0.0
        } else {
            v.clamp(0.0, 1.0)
        }
    }

    /// Creates a color from integer `[0, 255]` RGBA channels (`setColorInt`).
    pub fn from_rgba_int(r: i32, g: i32, b: i32, a: i32) -> Self {
        Self {
            r: f64::from(r.clamp(0, 255)) / 255.0,
            g: f64::from(g.clamp(0, 255)) / 255.0,
            b: f64::from(b.clamp(0, 255)) / 255.0,
            a: f64::from(a.clamp(0, 255)) / 255.0,
        }
    }

    /// Creates a color from normalized `[0.0, 1.0]` RGBA channels (`setColorF`).
    pub fn from_rgba_f64(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self {
            r: Self::clamp_unit(r),
            g: Self::clamp_unit(g),
            b: Self::clamp_unit(b),
            a: Self::clamp_unit(a),
        }
    }

    pub fn to_rgba_u8(self) -> [u8; 4] {
        [
            (Self::clamp_unit(self.r) * 255.0).round() as u8,
            (Self::clamp_unit(self.g) * 255.0).round() as u8,
            (Self::clamp_unit(self.b) * 255.0).round() as u8,
            (Self::clamp_unit(self.a) * 255.0).round() as u8,
        ]
    }

    pub const fn to_rgba_f64(self) -> [f64; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

/// Safe pure-Rust representation of a rendered theme `picture_t` returned by `getThemeImage`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcQtThemeImagePicture {
    pub width: u32,
    pub height: u32,
    pub chroma: VlcFourcc,
    pub pixels: Vec<u8>,
}

impl VlcQtThemeImagePicture {
    /// Creates an RGBA32 image buffer after checking `width * height * 4 == pixels.len()`.
    pub fn new_rgba(width: u32, height: u32, pixels: Vec<u8>) -> VlcResult<Self> {
        let expected_len = usize::try_from(width)
            .ok()
            .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| VlcError::InvalidArg("theme image dimensions overflow".to_string()))?;

        if pixels.len() != expected_len {
            return Err(VlcError::InvalidArg(format!(
                "theme image buffer size mismatch: got {} bytes, expected {expected_len}",
                pixels.len()
            )));
        }

        Ok(Self {
            width,
            height,
            chroma: VlcFourcc::from_bytes(*b"RGBA"),
            pixels,
        })
    }
}

/// User-supplied callbacks mirroring the upper half of `struct vlc_qt_theme_provider_t`.
pub trait VlcQtThemeObserver {
    fn palette_updated(&mut self);
    fn metrics_updated(&mut self, image_type: VlcQtThemeImageType);
    fn set_color_int(&mut self, key: VlcQtThemeColorKey, r: i32, g: i32, b: i32, a: i32);
    fn set_color_f(&mut self, key: VlcQtThemeColorKey, r: f64, g: f64, b: f64, a: f64);
}

/// In-memory observer implementation recording palette colors and update notifications.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcQtThemePaletteStore {
    pub colors: HashMap<VlcQtThemeColorKey, VlcQtThemeColor>,
    pub palette_update_count: u64,
    pub metrics_updates: Vec<VlcQtThemeImageType>,
}

impl VlcQtThemePaletteStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_color(&self, key: VlcQtThemeColorKey) -> Option<VlcQtThemeColor> {
        self.colors.get(&key).copied()
    }

    pub fn clear(&mut self) {
        self.colors.clear();
        self.palette_update_count = 0;
        self.metrics_updates.clear();
    }
}

impl VlcQtThemeObserver for VlcQtThemePaletteStore {
    fn palette_updated(&mut self) {
        self.palette_update_count = self.palette_update_count.saturating_add(1);
    }

    fn metrics_updated(&mut self, image_type: VlcQtThemeImageType) {
        self.metrics_updates.push(image_type);
    }

    fn set_color_int(&mut self, key: VlcQtThemeColorKey, r: i32, g: i32, b: i32, a: i32) {
        self.colors
            .insert(key, VlcQtThemeColor::from_rgba_int(r, g, b, a));
    }

    fn set_color_f(&mut self, key: VlcQtThemeColorKey, r: f64, g: f64, b: f64, a: f64) {
        self.colors
            .insert(key, VlcQtThemeColor::from_rgba_f64(r, g, b, a));
    }
}

/// Module-implemented operations mirroring the lower half of `struct vlc_qt_theme_provider_t`.
pub trait VlcQtThemeProvider {
    fn is_theme_dark(&self) -> bool;

    /// Populates updated colors via `observer`.
    ///
    /// Upstream contract: returns `Ok(())` (`VLC_SUCCESS`) if the palette was
    /// updated, or `Err(VlcError::Generic(_))` (`VLC_EGENERIC`) otherwise.
    fn update_palette(&mut self, observer: &mut dyn VlcQtThemeObserver) -> VlcResult<()>;

    fn get_theme_image(
        &self,
        image_type: VlcQtThemeImageType,
        setting: &VlcQtThemeImageSetting,
    ) -> Option<VlcQtThemeImagePicture>;

    fn get_theme_metrics(&self, image_type: VlcQtThemeImageType) -> Option<VlcQtThemeMetrics>;

    fn support_theme_image(&self, image_type: VlcQtThemeImageType) -> bool;

    fn close(&mut self) {}
}

/// Safe owning host wrapper binding a [`VlcQtThemeProvider`] with a [`VlcQtThemeObserver`].
#[derive(Debug)]
pub struct VlcQtThemeProviderSession<P, O> {
    pub object_name: String,
    pub provider: P,
    pub observer: O,
    closed: bool,
}

impl<P: VlcQtThemeProvider, O: VlcQtThemeObserver> VlcQtThemeProviderSession<P, O> {
    pub fn open(object_name: impl Into<String>, provider: P, observer: O) -> Self {
        Self {
            object_name: object_name.into(),
            provider,
            observer,
            closed: false,
        }
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn is_theme_dark(&self) -> bool {
        if self.closed {
            return false;
        }
        self.provider.is_theme_dark()
    }

    pub fn update_palette(&mut self) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::NoObj);
        }
        let result = self.provider.update_palette(&mut self.observer);
        if result.is_ok() {
            self.observer.palette_updated();
        }
        result
    }

    pub fn notify_metrics_updated(&mut self, image_type: VlcQtThemeImageType) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::NoObj);
        }
        self.observer.metrics_updated(image_type);
        Ok(())
    }

    pub fn support_theme_image(&self, image_type: VlcQtThemeImageType) -> bool {
        if self.closed {
            return false;
        }
        self.provider.support_theme_image(image_type)
    }

    pub fn get_theme_image(
        &self,
        image_type: VlcQtThemeImageType,
        setting: &VlcQtThemeImageSetting,
    ) -> Option<VlcQtThemeImagePicture> {
        if self.closed {
            return None;
        }
        self.provider.get_theme_image(image_type, setting)
    }

    pub fn get_theme_metrics(&self, image_type: VlcQtThemeImageType) -> Option<VlcQtThemeMetrics> {
        if self.closed {
            return None;
        }
        self.provider.get_theme_metrics(image_type)
    }

    pub fn close(&mut self) {
        if !self.closed {
            self.provider.close();
            self.closed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockThemeProvider {
        dark: bool,
        dirty: bool,
        close_calls: u32,
    }

    impl VlcQtThemeProvider for MockThemeProvider {
        fn is_theme_dark(&self) -> bool {
            self.dark
        }

        fn update_palette(&mut self, observer: &mut dyn VlcQtThemeObserver) -> VlcResult<()> {
            if !self.dirty {
                return Err(VlcError::Generic("palette unchanged".to_string()));
            }
            observer.set_color_int(
                VlcQtThemeColorKey::new(
                    VlcQtThemeColorSet::Window,
                    VlcQtThemeColorSection::Bg,
                    VlcQtThemeColorName::Primary,
                    VlcQtThemeColorState::Normal,
                ),
                24,
                26,
                28,
                255,
            );
            observer.set_color_f(
                VlcQtThemeColorKey::new(
                    VlcQtThemeColorSet::ButtonAccent,
                    VlcQtThemeColorSection::Fg,
                    VlcQtThemeColorName::Accent,
                    VlcQtThemeColorState::Hovered,
                ),
                1.0,
                0.5,
                0.0,
                1.0,
            );
            self.dirty = false;
            Ok(())
        }

        fn get_theme_image(
            &self,
            image_type: VlcQtThemeImageType,
            setting: &VlcQtThemeImageSetting,
        ) -> Option<VlcQtThemeImagePicture> {
            if image_type != VlcQtThemeImageType::CsdButton {
                return None;
            }
            let size = (16.0 * setting.effective_scale_factor()).round() as u32;
            let pixels = vec![255u8; (size as usize) * (size as usize) * 4];
            VlcQtThemeImagePicture::new_rgba(size, size, pixels).ok()
        }

        fn get_theme_metrics(
            &self,
            image_type: VlcQtThemeImageType,
        ) -> Option<VlcQtThemeMetrics> {
            match image_type {
                VlcQtThemeImageType::CsdButton => Some(VlcQtThemeMetrics::Csd(VlcQtThemeCsdMetrics {
                    inter_nav_button_spacing: 6,
                    csd_frame_margin_left: 4,
                    csd_frame_margin_right: 4,
                    csd_frame_margin_top: 2,
                    csd_frame_margin_bottom: 4,
                })),
            }
        }

        fn support_theme_image(&self, image_type: VlcQtThemeImageType) -> bool {
            matches!(image_type, VlcQtThemeImageType::CsdButton)
        }

        fn close(&mut self) {
            self.close_calls += 1;
        }
    }

    #[test]
    fn enum_counts_and_index_roundtrips() {
        assert_eq!(VlcQtThemeColorState::ALL.len(), VQTC_STATE_COUNT);
        assert_eq!(VlcQtThemeColorSection::ALL.len(), VQTC_SECTION_COUNT);
        assert_eq!(VlcQtThemeColorSet::ALL.len(), VQTC_SET_COUNT);
        assert_eq!(VlcQtThemeColorName::ALL.len(), VQTC_NAME_COUNT);
        assert_eq!(
            VlcQtThemeCsdButtonType::ALL.len(),
            VLC_QT_THEME_BUTTON_TYPE_COUNT
        );
        assert_eq!(
            VlcQtThemeCsdButtonState::ALL.len(),
            VLC_QT_THEME_BUTTON_STATE_COUNT
        );

        for (i, state) in VlcQtThemeColorState::ALL.iter().enumerate() {
            assert_eq!(state.as_index(), i);
            assert_eq!(VlcQtThemeColorState::try_from(i), Ok(*state));
        }
        assert!(VlcQtThemeColorSet::try_from(VQTC_SET_COUNT).is_err());
        assert!(VlcQtThemeCsdButtonState::try_from(99).is_err());
    }

    #[test]
    fn color_int_and_float_conversions_clamp_safely() {
        let int_c = VlcQtThemeColor::from_rgba_int(-10, 128, 300, 255);
        assert_eq!(int_c.to_rgba_u8(), [0, 128, 255, 255]);

        let float_c = VlcQtThemeColor::from_rgba_f64(f64::NAN, 0.5, 1.5, -0.2);
        assert_eq!(float_c.to_rgba_f64(), [0.0, 0.5, 1.0, 0.0]);
        assert_eq!(float_c.to_rgba_u8(), [0, 128, 255, 0]);
    }

    #[test]
    fn provider_session_palette_metrics_and_lifecycle() {
        let provider = MockThemeProvider {
            dark: true,
            dirty: true,
            close_calls: 0,
        };
        let observer = VlcQtThemePaletteStore::new();
        let mut session = VlcQtThemeProviderSession::open("qt-theme", provider, observer);

        assert!(session.is_theme_dark());
        assert!(session.support_theme_image(VlcQtThemeImageType::CsdButton));
        assert!(session.update_palette().is_ok());
        assert_eq!(session.observer.palette_update_count, 1);

        let bg_key = VlcQtThemeColorKey::new(
            VlcQtThemeColorSet::Window,
            VlcQtThemeColorSection::Bg,
            VlcQtThemeColorName::Primary,
            VlcQtThemeColorState::Normal,
        );
        assert_eq!(
            session.observer.get_color(bg_key).map(|c| c.to_rgba_u8()),
            Some([24, 26, 28, 255])
        );

        // Second update without changes returns VLC_EGENERIC equivalent and does not bump count.
        assert!(matches!(session.update_palette(), Err(VlcError::Generic(_))));
        assert_eq!(session.observer.palette_update_count, 1);

        let setting = VlcQtThemeImageSetting::new_csd_button(
            2.0,
            1.25,
            VlcQtThemeCsdButtonSetting {
                button_type: VlcQtThemeCsdButtonType::Close,
                state: VlcQtThemeCsdButtonState::Hovered,
                maximized: false,
                active: true,
                banner_height: 32,
            },
        );
        let img = session
            .get_theme_image(VlcQtThemeImageType::CsdButton, &setting)
            .expect("CSD image should render");
        assert_eq!((img.width, img.height), (40, 40));
        assert_eq!(img.chroma, VlcFourcc::from_bytes(*b"RGBA"));

        assert!(session
            .notify_metrics_updated(VlcQtThemeImageType::CsdButton)
            .is_ok());
        assert_eq!(
            session.observer.metrics_updates,
            vec![VlcQtThemeImageType::CsdButton]
        );
        assert!(session
            .get_theme_metrics(VlcQtThemeImageType::CsdButton)
            .is_some());

        session.close();
        session.close();
        assert!(session.is_closed());
        assert_eq!(session.provider.close_calls, 1);
        assert!(!session.is_theme_dark());
        assert!(matches!(session.update_palette(), Err(VlcError::NoObj)));
        assert!(session
            .get_theme_image(VlcQtThemeImageType::CsdButton, &setting)
            .is_none());
    }
}
