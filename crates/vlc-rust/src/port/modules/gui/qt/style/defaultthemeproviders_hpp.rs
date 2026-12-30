//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/style/defaultthemeproviders.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/style/defaultthemeproviders.hpp` (~30 LOC)
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (preserving upstream VLC licensing)
//!
//! Declares the built-in Qt theme provider module entry points
//! (`WindowsThemeProviderOpen(vlc_object_t* p_this)` and
//! `SystemPaletteThemeProviderOpen(vlc_object_t* p_this)`), along with pure-Rust
//! representations of the theme provider host object and callback table.

use crate::prelude::*;

/// Upstream C/C++ header guard identifier (`WINDOWSTHEMEPROVIDER_HPP`).
pub const DEFAULT_THEME_PROVIDERS_HEADER_GUARD: &str = "WINDOWSTHEMEPROVIDER_HPP";

/// Standard VLC success status code (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Standard VLC generic error status code (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// VLC module capability string for Qt theme providers (`"qt theme provider"`).
pub const QT_THEME_PROVIDER_CAPABILITY: &str = "qt theme provider";

/// Module shortcut and priority for the Windows theme provider.
pub const WINDOWS_THEME_PROVIDER_SHORTCUT: &str = "qt-themeprovider-windows";
pub const WINDOWS_THEME_PROVIDER_PRIORITY: i32 = 10;

/// Module shortcut and priority for the Qt system palette theme provider.
pub const SYSTEM_PALETTE_THEME_PROVIDER_SHORTCUT: &str = "qt-themeprovider-systempalette";
pub const SYSTEM_PALETTE_THEME_PROVIDER_PRIORITY: i32 = 1;

/// Windows registry path inspected by `WindowsThemeProviderOpen`.
pub const WIN_THEME_SETTING_PATH: &str =
    r"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Windows registry key inspected by `WindowsThemeProviderOpen`.
pub const WIN_THEME_SETTING_LIGHT_THEME_KEY: &str = "AppsUseLightTheme";

/// Theme color widget interaction state (`vlc_qt_theme_color_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum ThemeColorState {
    #[default]
    Normal = 0,
    Disabled = 1,
    Pressed = 2,
    Hovered = 3,
    Focused = 4,
}

/// Theme color section (`vlc_qt_theme_color_section`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum ThemeColorSection {
    #[default]
    Fg = 0,
    Bg = 1,
    Decoration = 2,
}

/// Theme color set target (`vlc_qt_theme_color_set`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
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
    Menubar = 9,
    Tooltip = 10,
    Slider = 11,
    Combobox = 12,
    Spinbox = 13,
    Textfield = 14,
}

/// Semantic color role name (`vlc_qt_theme_color_name`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

/// 8-bit RGBA color tuple written by `setColorInt`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ThemeRgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl ThemeRgba {
    /// Creates an RGBA color with explicit channel components.
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Creates an opaque RGB color (`a = 255`).
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
}

/// Single palette slot update recorded by a theme provider.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ThemeColorEntry {
    pub set: ThemeColorSet,
    pub section: ThemeColorSection,
    pub name: ThemeColorName,
    pub state: ThemeColorState,
    pub color: ThemeRgba,
}

/// Built-in default theme provider implementation kind.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ThemeProviderKind {
    /// Native Windows personalization / high-contrast provider.
    Windows,
    /// Cross-platform Qt `QGuiApplication::palette()` provider.
    SystemPalette,
}

/// Callback table bound onto `vlc_qt_theme_provider_t` on open.
#[derive(Debug, Copy, Clone)]
pub struct ThemeProviderCallbacks {
    pub is_theme_dark: fn(&ThemeProviderObject) -> bool,
    pub update_palette: fn(&mut ThemeProviderObject) -> i32,
    pub close: fn(&mut ThemeProviderObject),
}

/// Pure-Rust counterpart of `vlc_object_t` / `vlc_qt_theme_provider_t`
/// passed to `WindowsThemeProviderOpen` and `SystemPaletteThemeProviderOpen`.
#[derive(Debug, Clone)]
pub struct ThemeProviderObject {
    pub id: u64,
    pub type_name: String,
    pub meta: VlcMeta,
    /// Simulated `AppsUseLightTheme` value (`None` when the registry key is absent).
    pub apps_use_light_theme: Option<bool>,
    /// Whether OS high-contrast mode is active (`SPI_GETHIGHCONTRAST`).
    pub high_contrast: bool,
    /// Fallback system dark-mode indicator used by the system palette provider.
    pub system_is_dark: bool,
    /// Color entries emitted during `update_palette`.
    pub colors: Vec<ThemeColorEntry>,
    /// Bound callback table populated on successful open.
    pub callbacks: Option<ThemeProviderCallbacks>,
    /// Provider kind currently active on this object.
    pub opened_provider: Option<ThemeProviderKind>,
    /// Whether `close` has been invoked.
    pub closed: bool,
}

impl Default for ThemeProviderObject {
    fn default() -> Self {
        Self {
            id: 1,
            type_name: String::from(QT_THEME_PROVIDER_CAPABILITY),
            meta: VlcMeta::new(),
            apps_use_light_theme: None,
            high_contrast: false,
            system_is_dark: false,
            colors: Vec::new(),
            callbacks: None,
            opened_provider: None,
            closed: false,
        }
    }
}

impl ThemeProviderObject {
    /// Constructs a new theme provider object with the given identifier.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }

    /// Inserts or updates a color entry in `colors`.
    pub fn set_color(
        &mut self,
        set: ThemeColorSet,
        section: ThemeColorSection,
        name: ThemeColorName,
        state: ThemeColorState,
        color: ThemeRgba,
    ) {
        if let Some(existing) = self.colors.iter_mut().find(|entry| {
            entry.set == set
                && entry.section == section
                && entry.name == name
                && entry.state == state
        }) {
            existing.color = color;
            return;
        }
        self.colors.push(ThemeColorEntry {
            set,
            section,
            name,
            state,
            color,
        });
    }

    /// Looks up a previously set color entry.
    pub fn get_color(
        &self,
        set: ThemeColorSet,
        section: ThemeColorSection,
        name: ThemeColorName,
        state: ThemeColorState,
    ) -> Option<ThemeRgba> {
        self.colors
            .iter()
            .find(|entry| {
                entry.set == set
                    && entry.section == section
                    && entry.name == name
                    && entry.state == state
            })
            .map(|entry| entry.color)
    }
}

/// C-compatible alias for `vlc_object_t` used by the upstream header signatures.
#[allow(non_camel_case_types)]
pub type vlc_object_t = ThemeProviderObject;

/// Windows `isThemeDark` callback (`!appsUseLightTheme`).
pub fn windows_is_theme_dark(obj: &ThemeProviderObject) -> bool {
    !obj.apps_use_light_theme.unwrap_or(true)
}

/// Windows `updatePalette` callback: applies high-contrast palette when active,
/// or returns `VLC_EGENERIC` to defer to VLC's built-in light/dark palettes.
pub fn windows_update_palette(obj: &mut ThemeProviderObject) -> i32 {
    if !obj.high_contrast {
        return VLC_EGENERIC;
    }

    let bg = if windows_is_theme_dark(obj) {
        ThemeRgba::rgb(0x00, 0x00, 0x00)
    } else {
        ThemeRgba::rgb(0xFF, 0xFF, 0xFF)
    };
    let fg = if windows_is_theme_dark(obj) {
        ThemeRgba::rgb(0xFF, 0xFF, 0xFF)
    } else {
        ThemeRgba::rgb(0x00, 0x00, 0x00)
    };
    let highlight = ThemeRgba::rgb(0x1A, 0xEB, 0xFF);

    obj.set_color(
        ThemeColorSet::View,
        ThemeColorSection::Bg,
        ThemeColorName::Primary,
        ThemeColorState::Normal,
        bg,
    );
    obj.set_color(
        ThemeColorSet::View,
        ThemeColorSection::Fg,
        ThemeColorName::Primary,
        ThemeColorState::Normal,
        fg,
    );
    obj.set_color(
        ThemeColorSet::View,
        ThemeColorSection::Bg,
        ThemeColorName::Highlight,
        ThemeColorState::Normal,
        highlight,
    );

    VLC_SUCCESS
}

/// System palette `isThemeDark` callback (`window.luminance < base.luminance`).
pub fn system_palette_is_theme_dark(obj: &ThemeProviderObject) -> bool {
    obj.system_is_dark
}

/// System palette `updatePalette` callback.
pub fn system_palette_update_palette(obj: &mut ThemeProviderObject) -> i32 {
    let (bg, fg) = if obj.system_is_dark {
        (
            ThemeRgba::rgb(0x23, 0x26, 0x29),
            ThemeRgba::rgb(0xEF, 0xF0, 0xF1),
        )
    } else {
        (
            ThemeRgba::rgb(0xEF, 0xF0, 0xF1),
            ThemeRgba::rgb(0x23, 0x26, 0x29),
        )
    };

    obj.set_color(
        ThemeColorSet::View,
        ThemeColorSection::Bg,
        ThemeColorName::Primary,
        ThemeColorState::Normal,
        bg,
    );
    obj.set_color(
        ThemeColorSet::View,
        ThemeColorSection::Fg,
        ThemeColorName::Primary,
        ThemeColorState::Normal,
        fg,
    );

    VLC_SUCCESS
}

/// Shared `close` callback releasing provider state on teardown.
pub fn theme_provider_close(obj: &mut ThemeProviderObject) {
    obj.callbacks = None;
    obj.opened_provider = None;
    obj.closed = true;
}

/// Pure-Rust entry point for `int WindowsThemeProviderOpen(vlc_object_t* p_this);`.
///
/// Requires a valid `p_this` object (`id != 0`) and an available Windows
/// `AppsUseLightTheme` personalization setting (`Some(_)`).
pub fn windows_theme_provider_open(p_this: Option<&mut ThemeProviderObject>) -> VlcResult<()> {
    let obj = p_this.ok_or(VlcError::NoObj)?;
    if obj.id == 0 {
        return Err(VlcError::NoObj);
    }

    if obj.apps_use_light_theme.is_none() {
        return Err(VlcError::Unsupported(format!(
            "missing Windows theme key '{WIN_THEME_SETTING_LIGHT_THEME_KEY}' under '{WIN_THEME_SETTING_PATH}'"
        )));
    }

    obj.closed = false;
    obj.opened_provider = Some(ThemeProviderKind::Windows);
    obj.callbacks = Some(ThemeProviderCallbacks {
        is_theme_dark: windows_is_theme_dark,
        update_palette: windows_update_palette,
        close: theme_provider_close,
    });

    Ok(())
}

/// C-compatible status-code wrapper for `windows_theme_provider_open`.
pub fn windows_theme_provider_open_code(p_this: Option<&mut ThemeProviderObject>) -> i32 {
    match windows_theme_provider_open(p_this) {
        Ok(()) => VLC_SUCCESS,
        Err(_) => VLC_EGENERIC,
    }
}

/// Upstream-named entry point mirroring `int WindowsThemeProviderOpen(vlc_object_t* p_this);`.
#[allow(non_snake_case)]
pub fn WindowsThemeProviderOpen(p_this: Option<&mut vlc_object_t>) -> i32 {
    windows_theme_provider_open_code(p_this)
}

/// Pure-Rust entry point for `int SystemPaletteThemeProviderOpen(vlc_object_t* p_this);`.
pub fn system_palette_theme_provider_open(
    p_this: Option<&mut ThemeProviderObject>,
) -> VlcResult<()> {
    let obj = p_this.ok_or(VlcError::NoObj)?;
    if obj.id == 0 {
        return Err(VlcError::NoObj);
    }

    obj.closed = false;
    obj.opened_provider = Some(ThemeProviderKind::SystemPalette);
    obj.callbacks = Some(ThemeProviderCallbacks {
        is_theme_dark: system_palette_is_theme_dark,
        update_palette: system_palette_update_palette,
        close: theme_provider_close,
    });

    Ok(())
}

/// C-compatible status-code wrapper for `system_palette_theme_provider_open`.
pub fn system_palette_theme_provider_open_code(p_this: Option<&mut ThemeProviderObject>) -> i32 {
    match system_palette_theme_provider_open(p_this) {
        Ok(()) => VLC_SUCCESS,
        Err(_) => VLC_EGENERIC,
    }
}

/// Upstream-named entry point mirroring `int SystemPaletteThemeProviderOpen(vlc_object_t* p_this);`.
#[allow(non_snake_case)]
pub fn SystemPaletteThemeProviderOpen(p_this: Option<&mut vlc_object_t>) -> i32 {
    system_palette_theme_provider_open_code(p_this)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_constants_match_upstream() {
        assert_eq!(
            DEFAULT_THEME_PROVIDERS_HEADER_GUARD,
            "WINDOWSTHEMEPROVIDER_HPP"
        );
        assert_eq!(QT_THEME_PROVIDER_CAPABILITY, "qt theme provider");
        assert_eq!(WINDOWS_THEME_PROVIDER_PRIORITY, 10);
        assert_eq!(SYSTEM_PALETTE_THEME_PROVIDER_PRIORITY, 1);
        assert!(WINDOWS_THEME_PROVIDER_PRIORITY > SYSTEM_PALETTE_THEME_PROVIDER_PRIORITY);
    }

    #[test]
    fn windows_theme_provider_requires_valid_object_and_setting() {
        assert_eq!(
            windows_theme_provider_open(None).unwrap_err(),
            VlcError::NoObj
        );
        assert_eq!(WindowsThemeProviderOpen(None), VLC_EGENERIC);

        let mut zero_id = ThemeProviderObject::new(0);
        zero_id.apps_use_light_theme = Some(true);
        assert_eq!(
            windows_theme_provider_open(Some(&mut zero_id)).unwrap_err(),
            VlcError::NoObj
        );

        let mut missing_key = ThemeProviderObject::new(1);
        assert!(matches!(
            windows_theme_provider_open(Some(&mut missing_key)),
            Err(VlcError::Unsupported(_))
        ));
        assert_eq!(WindowsThemeProviderOpen(Some(&mut missing_key)), VLC_EGENERIC);
        assert!(missing_key.callbacks.is_none());
    }

    #[test]
    fn windows_theme_provider_detects_dark_and_high_contrast() {
        let mut obj = ThemeProviderObject::new(7);
        obj.apps_use_light_theme = Some(false);
        assert_eq!(WindowsThemeProviderOpen(Some(&mut obj)), VLC_SUCCESS);
        assert_eq!(obj.opened_provider, Some(ThemeProviderKind::Windows));

        let cb = obj.callbacks.expect("callbacks bound on open");
        assert!((cb.is_theme_dark)(&obj));
        assert_eq!((cb.update_palette)(&mut obj), VLC_EGENERIC);

        obj.high_contrast = true;
        assert_eq!((cb.update_palette)(&mut obj), VLC_SUCCESS);
        assert_eq!(
            obj.get_color(
                ThemeColorSet::View,
                ThemeColorSection::Bg,
                ThemeColorName::Primary,
                ThemeColorState::Normal,
            ),
            Some(ThemeRgba::rgb(0x00, 0x00, 0x00))
        );

        (cb.close)(&mut obj);
        assert!(obj.closed);
        assert!(obj.callbacks.is_none());
        assert!(obj.opened_provider.is_none());
    }

    #[test]
    fn system_palette_theme_provider_opens_updates_and_closes() {
        let mut obj = ThemeProviderObject::new(11);
        obj.system_is_dark = true;
        assert_eq!(SystemPaletteThemeProviderOpen(Some(&mut obj)), VLC_SUCCESS);
        assert_eq!(obj.opened_provider, Some(ThemeProviderKind::SystemPalette));

        let cb = obj.callbacks.expect("callbacks bound on open");
        assert!((cb.is_theme_dark)(&obj));
        assert_eq!((cb.update_palette)(&mut obj), VLC_SUCCESS);
        assert_eq!(
            obj.get_color(
                ThemeColorSet::View,
                ThemeColorSection::Fg,
                ThemeColorName::Primary,
                ThemeColorState::Normal,
            ),
            Some(ThemeRgba::rgb(0xEF, 0xF0, 0xF1))
        );

        (cb.close)(&mut obj);
        assert!(obj.closed);
        assert!(obj.callbacks.is_none());
    }
}
