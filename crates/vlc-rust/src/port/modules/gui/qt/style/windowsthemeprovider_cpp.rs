//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/style/windowsthemeprovider.cpp`
//! (and accompanying theme provider contracts from `modules/gui/qt/style/qtthemeprovider.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2022 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//! / compatible `LGPL-2.1-or-later` crate distribution.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Windows registry path controlling light/dark app theme preference.
pub const WIN_THEME_SETTING_PATH: &str =
    r"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Registry value name under [`WIN_THEME_SETTING_PATH`] indicating light theme (`1`) vs dark (`0`).
pub const WIN_THEME_SETTING_LIGHT_THEME_KEY: &str = "AppsUseLightTheme";

/// Win32 message sent when system-wide settings (including `"ImmersiveColorSet"`) change.
pub const WM_SETTINGCHANGE: u32 = 0x001A;

/// Win32 message sent when a system color setting changes.
pub const WM_SYSCOLORCHANGE: u32 = 0x0015;

/// `lParam` string payload sent with `WM_SETTINGCHANGE` when Windows theme colors change.
pub const IMMERSIVE_COLOR_SET: &str = "ImmersiveColorSet";

/// `SystemParametersInfoA` action code to query high-contrast state (`SPI_GETHIGHCONTRAST`).
pub const SPI_GETHIGHCONTRAST: u32 = 0x0042;

/// Flag in `HIGHCONTRAST::dwFlags` indicating high-contrast mode is enabled (`HCF_HIGHCONTRASTON`).
pub const HCF_HIGHCONTRASTON: u32 = 0x0000_0001;

/// Win32 `GetSysColor` index constants used by `windowsthemeprovider.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum WinSysColor {
    /// `COLOR_WINDOW` (5)
    Window = 5,
    /// `COLOR_WINDOWTEXT` (8)
    WindowText = 8,
    /// `COLOR_HIGHLIGHT` (13)
    Highlight = 13,
    /// `COLOR_HIGHLIGHTTEXT` (14)
    HighlightText = 14,
    /// `COLOR_3DFACE` / `COLOR_BTNFACE` (15)
    Face3d = 15,
    /// `COLOR_GRAYTEXT` (17)
    GrayText = 17,
    /// `COLOR_BTNTEXT` (18)
    BtnText = 18,
    /// `COLOR_HOTLIGHT` (26)
    HotLight = 26,
}

/// Color state slot (`enum vlc_qt_theme_color_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum VlcQtThemeColorState {
    Normal = 0,
    Disabled = 1,
    Pressed = 2,
    Hovered = 3,
    Focused = 4,
}

/// Color section slot (`enum vlc_qt_theme_color_section`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum VlcQtThemeColorSection {
    Fg = 0,
    Bg = 1,
    Decoration = 2,
}

/// Logical widget color set (`enum vlc_qt_theme_color_set`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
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

/// Semantic color role name (`enum vlc_qt_theme_color_name`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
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

/// RGBA color tuple (`0..=255` per channel).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ThemeRgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl ThemeRgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Unpacks a Win32 `COLORREF` (`0x00BBGGRR`) with opaque alpha (`255`),
    /// matching `GetRValue(c)`, `GetGValue(c)`, `GetBValue(c), 255`.
    pub const fn from_win32_colorref(colorref: u32) -> Self {
        Self {
            r: get_r_value(colorref),
            g: get_g_value(colorref),
            b: get_b_value(colorref),
            a: 255,
        }
    }
}

/// Win32 `GetRValue` macro equivalent for `COLORREF` (`0x00BBGGRR`).
pub const fn get_r_value(colorref: u32) -> u8 {
    (colorref & 0xFF) as u8
}

/// Win32 `GetGValue` macro equivalent for `COLORREF` (`0x00BBGGRR`).
pub const fn get_g_value(colorref: u32) -> u8 {
    ((colorref >> 8) & 0xFF) as u8
}

/// Win32 `GetBValue` macro equivalent for `COLORREF` (`0x00BBGGRR`).
pub const fn get_b_value(colorref: u32) -> u8 {
    ((colorref >> 16) & 0xFF) as u8
}

/// Packs `(r, g, b)` into a Win32 `COLORREF` (`0x00BBGGRR`).
pub const fn make_colorref(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

/// Key identifying a slot in the Qt theme palette (`set`, `section`, `name`, `state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ThemeColorKey {
    pub set: VlcQtThemeColorSet,
    pub section: VlcQtThemeColorSection,
    pub name: VlcQtThemeColorName,
    pub state: VlcQtThemeColorState,
}

impl ThemeColorKey {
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

/// Win32 `HIGHCONTRAST` structure returned by `SystemParametersInfoA(SPI_GETHIGHCONTRAST, ...)`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct HighContrastInfo {
    pub dw_flags: u32,
    pub default_scheme: String,
}

impl HighContrastInfo {
    pub fn is_high_contrast_on(&self) -> bool {
        (self.dw_flags & HCF_HIGHCONTRASTON) == HCF_HIGHCONTRASTON
    }
}

/// Win32 `MSG` event passed to `WinColorSchemeObserver::nativeEventFilter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WinNativeMessage {
    pub message: u32,
    /// String value pointed to by `lParam` for `WM_SETTINGCHANGE`, if valid.
    pub lparam_text: Option<String>,
}

impl WinNativeMessage {
    pub fn setting_change(section: impl Into<String>) -> Self {
        Self {
            message: WM_SETTINGCHANGE,
            lparam_text: Some(section.into()),
        }
    }

    pub const fn sys_color_change() -> Self {
        Self {
            message: WM_SYSCOLORCHANGE,
            lparam_text: None,
        }
    }
}

/// Abstraction over Win32 registry, `SystemParametersInfoA`, and `GetSysColor`.
pub trait WindowsThemeSystem {
    /// Mirrors `QSettings::contains(WIN_THEME_SETTING_LIGHT_THEME_KEY)`.
    fn contains_light_theme_key(&self) -> bool;

    /// Mirrors `QSettings::value(WIN_THEME_SETTING_LIGHT_THEME_KEY).toBool()`.
    fn apps_use_light_theme(&self) -> Option<bool>;

    /// Mirrors `SystemParametersInfoA(SPI_GETHIGHCONTRAST, sizeof(HIGHCONTRAST), &info, 0)`.
    fn get_high_contrast(&self) -> Option<HighContrastInfo>;

    /// Mirrors `GetSysColor(color)` returning a Win32 `COLORREF` (`0x00BBGGRR`).
    fn get_sys_color(&self, color: WinSysColor) -> u32;
}

/// Pure-Rust configurable Windows theme environment implementing [`WindowsThemeSystem`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WinThemeEnvironment {
    pub apps_use_light_theme: Option<bool>,
    pub high_contrast: Option<HighContrastInfo>,
    pub sys_colors: BTreeMap<WinSysColor, u32>,
}

impl Default for WinThemeEnvironment {
    fn default() -> Self {
        Self::light_default()
    }
}

impl WinThemeEnvironment {
    /// Standard Windows light mode with high contrast disabled.
    pub fn light_default() -> Self {
        let mut sys_colors = BTreeMap::new();
        sys_colors.insert(WinSysColor::Window, make_colorref(255, 255, 255));
        sys_colors.insert(WinSysColor::WindowText, make_colorref(0, 0, 0));
        sys_colors.insert(WinSysColor::Highlight, make_colorref(0, 120, 215));
        sys_colors.insert(WinSysColor::HighlightText, make_colorref(255, 255, 255));
        sys_colors.insert(WinSysColor::Face3d, make_colorref(240, 240, 240));
        sys_colors.insert(WinSysColor::GrayText, make_colorref(109, 109, 109));
        sys_colors.insert(WinSysColor::BtnText, make_colorref(0, 0, 0));
        sys_colors.insert(WinSysColor::HotLight, make_colorref(0, 102, 204));

        Self {
            apps_use_light_theme: Some(true),
            high_contrast: Some(HighContrastInfo {
                dw_flags: 0,
                default_scheme: String::new(),
            }),
            sys_colors,
        }
    }

    /// Windows dark mode (`AppsUseLightTheme = 0`) with high contrast disabled.
    pub fn dark_default() -> Self {
        let mut env = Self::light_default();
        env.apps_use_light_theme = Some(false);
        env
    }

    /// Windows High Contrast Black preset (`HCF_HIGHCONTRASTON` enabled).
    pub fn high_contrast_black() -> Self {
        let mut sys_colors = BTreeMap::new();
        sys_colors.insert(WinSysColor::Window, make_colorref(0, 0, 0));
        sys_colors.insert(WinSysColor::WindowText, make_colorref(255, 255, 255));
        sys_colors.insert(WinSysColor::Highlight, make_colorref(26, 235, 255));
        sys_colors.insert(WinSysColor::HighlightText, make_colorref(0, 0, 0));
        sys_colors.insert(WinSysColor::Face3d, make_colorref(0, 0, 0));
        sys_colors.insert(WinSysColor::GrayText, make_colorref(63, 242, 63));
        sys_colors.insert(WinSysColor::BtnText, make_colorref(255, 255, 255));
        sys_colors.insert(WinSysColor::HotLight, make_colorref(255, 255, 0));

        Self {
            apps_use_light_theme: Some(false),
            high_contrast: Some(HighContrastInfo {
                dw_flags: HCF_HIGHCONTRASTON,
                default_scheme: "High Contrast Black".to_string(),
            }),
            sys_colors,
        }
    }
}

impl WindowsThemeSystem for WinThemeEnvironment {
    fn contains_light_theme_key(&self) -> bool {
        self.apps_use_light_theme.is_some()
    }

    fn apps_use_light_theme(&self) -> Option<bool> {
        self.apps_use_light_theme
    }

    fn get_high_contrast(&self) -> Option<HighContrastInfo> {
        self.high_contrast.clone()
    }

    fn get_sys_color(&self, color: WinSysColor) -> u32 {
        self.sys_colors.get(&color).copied().unwrap_or(0)
    }
}

/// Sink receiving `setColorInt` and `paletteUpdated` notifications from the theme provider.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct QtThemePaletteState {
    pub colors: BTreeMap<ThemeColorKey, ThemeRgba>,
    pub palette_updated_count: u64,
}

impl QtThemePaletteState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `vlc_qt_theme_provider_t::setColorInt`.
    pub fn set_color_int(
        &mut self,
        set: VlcQtThemeColorSet,
        section: VlcQtThemeColorSection,
        name: VlcQtThemeColorName,
        state: VlcQtThemeColorState,
        r: u8,
        g: u8,
        b: u8,
        a: u8,
    ) {
        self.colors.insert(
            ThemeColorKey::new(set, section, name, state),
            ThemeRgba::new(r, g, b, a),
        );
    }

    /// Mirrors `vlc_qt_theme_provider_t::paletteUpdated`.
    pub fn notify_palette_updated(&mut self) {
        self.palette_updated_count = self.palette_updated_count.saturating_add(1);
    }

    pub fn get_color(
        &self,
        set: VlcQtThemeColorSet,
        section: VlcQtThemeColorSection,
        name: VlcQtThemeColorName,
        state: VlcQtThemeColorState,
    ) -> Option<ThemeRgba> {
        self.colors
            .get(&ThemeColorKey::new(set, section, name, state))
            .copied()
    }
}

/// Pure-Rust equivalent of `WinColorSchemeObserver` (`QAbstractNativeEventFilter`).
#[derive(Debug, Clone)]
pub struct WinColorSchemeObserver<B: WindowsThemeSystem> {
    settings_path: &'static str,
    light_theme_key: &'static str,
    filter_installed: bool,
    backend: B,
}

impl<B: WindowsThemeSystem> WinColorSchemeObserver<B> {
    pub fn new(backend: B) -> Self {
        Self {
            settings_path: WIN_THEME_SETTING_PATH,
            light_theme_key: WIN_THEME_SETTING_LIGHT_THEME_KEY,
            filter_installed: true,
            backend,
        }
    }

    pub fn settings_path(&self) -> &'static str {
        self.settings_path
    }

    pub fn light_theme_key(&self) -> &'static str {
        self.light_theme_key
    }

    pub fn is_filter_installed(&self) -> bool {
        self.filter_installed
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Mirrors `WinColorSchemeObserver::isThemeDark()`.
    ///
    /// Returns `!m_settings.value(WIN_THEME_SETTING_LIGHT_THEME_KEY).toBool()`.
    pub fn is_theme_dark(&self) -> bool {
        !self.backend.apps_use_light_theme().unwrap_or(false)
    }

    /// Mirrors `WinColorSchemeObserver::nativeEventFilter(...)`.
    ///
    /// Notifies `palette` on `WM_SETTINGCHANGE` with `"ImmersiveColorSet"` or
    /// `WM_SYSCOLORCHANGE`, and always returns `false` so Qt continues processing.
    pub fn native_event_filter(
        &self,
        msg: &WinNativeMessage,
        palette: &mut QtThemePaletteState,
    ) -> bool {
        if !self.filter_installed {
            return false;
        }
        if msg.message == WM_SETTINGCHANGE
            && msg.lparam_text.as_deref() == Some(IMMERSIVE_COLOR_SET)
        {
            palette.notify_palette_updated();
        } else if msg.message == WM_SYSCOLORCHANGE {
            palette.notify_palette_updated();
        }
        false
    }

    /// Uninstalls the native event filter, mirroring `~WinColorSchemeObserver()`.
    pub fn close(&mut self) {
        self.filter_installed = false;
    }
}

impl<B: WindowsThemeSystem> Drop for WinColorSchemeObserver<B> {
    fn drop(&mut self) {
        self.filter_installed = false;
    }
}

fn set_qt_color<B: WindowsThemeSystem>(
    backend: &B,
    palette: &mut QtThemePaletteState,
    set: VlcQtThemeColorSet,
    section: VlcQtThemeColorSection,
    name: VlcQtThemeColorName,
    state: VlcQtThemeColorState,
    color: WinSysColor,
) {
    let rgba = ThemeRgba::from_win32_colorref(backend.get_sys_color(color));
    palette.set_color_int(set, section, name, state, rgba.r, rgba.g, rgba.b, rgba.a);
}

fn set_qt_color_fg<B: WindowsThemeSystem>(
    backend: &B,
    palette: &mut QtThemePaletteState,
    set: VlcQtThemeColorSet,
    name: VlcQtThemeColorName,
    state: VlcQtThemeColorState,
    role: WinSysColor,
) {
    set_qt_color(
        backend,
        palette,
        set,
        VlcQtThemeColorSection::Fg,
        name,
        state,
        role,
    );
}

fn set_qt_color_bg<B: WindowsThemeSystem>(
    backend: &B,
    palette: &mut QtThemePaletteState,
    set: VlcQtThemeColorSet,
    name: VlcQtThemeColorName,
    state: VlcQtThemeColorState,
    role: WinSysColor,
) {
    set_qt_color(
        backend,
        palette,
        set,
        VlcQtThemeColorSection::Bg,
        name,
        state,
        role,
    );
}

fn set_qt_color_button<B: WindowsThemeSystem>(
    backend: &B,
    palette: &mut QtThemePaletteState,
    cs: VlcQtThemeColorSet,
) {
    set_qt_color_bg(
        backend,
        palette,
        cs,
        VlcQtThemeColorName::Primary,
        VlcQtThemeColorState::Normal,
        WinSysColor::Face3d,
    );
    set_qt_color_fg(
        backend,
        palette,
        cs,
        VlcQtThemeColorName::Primary,
        VlcQtThemeColorState::Normal,
        WinSysColor::BtnText,
    );
    set_qt_color(
        backend,
        palette,
        cs,
        VlcQtThemeColorSection::Decoration,
        VlcQtThemeColorName::Border,
        VlcQtThemeColorState::Normal,
        WinSysColor::BtnText,
    );

    set_qt_color_bg(
        backend,
        palette,
        cs,
        VlcQtThemeColorName::Primary,
        VlcQtThemeColorState::Hovered,
        WinSysColor::Highlight,
    );
    set_qt_color_fg(
        backend,
        palette,
        cs,
        VlcQtThemeColorName::Primary,
        VlcQtThemeColorState::Hovered,
        WinSysColor::HighlightText,
    );
    set_qt_color(
        backend,
        palette,
        cs,
        VlcQtThemeColorSection::Decoration,
        VlcQtThemeColorName::Border,
        VlcQtThemeColorState::Hovered,
        WinSysColor::HighlightText,
    );

    set_qt_color_bg(
        backend,
        palette,
        cs,
        VlcQtThemeColorName::Primary,
        VlcQtThemeColorState::Focused,
        WinSysColor::Highlight,
    );
    set_qt_color_fg(
        backend,
        palette,
        cs,
        VlcQtThemeColorName::Primary,
        VlcQtThemeColorState::Focused,
        WinSysColor::HighlightText,
    );
    set_qt_color(
        backend,
        palette,
        cs,
        VlcQtThemeColorSection::Decoration,
        VlcQtThemeColorName::Border,
        VlcQtThemeColorState::Focused,
        WinSysColor::HighlightText,
    );
}

/// Active Windows Qt theme provider instance created by [`windows_theme_provider_open`].
#[derive(Debug, Clone)]
pub struct WindowsThemeProvider<B: WindowsThemeSystem> {
    observer: WinColorSchemeObserver<B>,
    pub palette: QtThemePaletteState,
}

impl<B: WindowsThemeSystem> WindowsThemeProvider<B> {
    pub fn observer(&self) -> &WinColorSchemeObserver<B> {
        &self.observer
    }

    pub fn observer_mut(&mut self) -> &mut WinColorSchemeObserver<B> {
        &mut self.observer
    }

    /// Mirrors `isThemeDark(vlc_qt_theme_provider_t* obj)`.
    pub fn is_theme_dark(&self) -> bool {
        self.observer.is_theme_dark()
    }

    /// Dispatches a native Windows message through the installed event filter.
    pub fn handle_native_message(&mut self, msg: &WinNativeMessage) -> bool {
        self.observer.native_event_filter(msg, &mut self.palette)
    }

    /// Mirrors `updatePalette(vlc_qt_theme_provider_t* obj)`.
    ///
    /// Populates the high-contrast palette from Windows system colors when
    /// `HCF_HIGHCONTRASTON` is active and returns `Ok(())` (`VLC_SUCCESS`).
    /// Otherwise returns `Err(VlcError::Generic(...))` (`VLC_EGENERIC`) so Qt
    /// falls back to the built-in dark/light VLC palette.
    pub fn update_palette(&mut self) -> VlcResult<()> {
        let Some(contrast_info) = self.observer.backend().get_high_contrast() else {
            return Err(VlcError::Generic(
                "SystemParametersInfoA(SPI_GETHIGHCONTRAST) failed; using VLC palette".to_string(),
            ));
        };

        if !contrast_info.is_high_contrast_on() {
            return Err(VlcError::Generic(
                "Windows high contrast mode disabled; using VLC palette".to_string(),
            ));
        }

        let backend = self.observer.backend();
        let palette = &mut self.palette;

        // View
        {
            let cs = VlcQtThemeColorSet::View;
            set_qt_color_bg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                WinSysColor::Window,
            );
            set_qt_color_fg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                WinSysColor::WindowText,
            );
            set_qt_color_fg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Disabled,
                WinSysColor::GrayText,
            );

            set_qt_color_bg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Secondary,
                VlcQtThemeColorState::Normal,
                WinSysColor::Window,
            );
            set_qt_color_fg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Secondary,
                VlcQtThemeColorState::Normal,
                WinSysColor::WindowText,
            );
            set_qt_color_fg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Secondary,
                VlcQtThemeColorState::Disabled,
                WinSysColor::GrayText,
            );

            set_qt_color_fg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Link,
                VlcQtThemeColorState::Normal,
                WinSysColor::HotLight,
            );

            set_qt_color_bg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Highlight,
                VlcQtThemeColorState::Normal,
                WinSysColor::Highlight,
            );
            set_qt_color_fg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Highlight,
                VlcQtThemeColorState::Normal,
                WinSysColor::HighlightText,
            );

            // We can't really have semantic colors in high contrast mode.
            set_qt_color_bg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Negative,
                VlcQtThemeColorState::Normal,
                WinSysColor::Highlight,
            );
            set_qt_color_bg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Neutral,
                VlcQtThemeColorState::Normal,
                WinSysColor::Highlight,
            );
            set_qt_color_bg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Positive,
                VlcQtThemeColorState::Normal,
                WinSysColor::Highlight,
            );

            set_qt_color_fg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Negative,
                VlcQtThemeColorState::Normal,
                WinSysColor::HighlightText,
            );
            set_qt_color_fg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Neutral,
                VlcQtThemeColorState::Normal,
                WinSysColor::HighlightText,
            );
            set_qt_color_fg(
                backend,
                palette,
                cs,
                VlcQtThemeColorName::Positive,
                VlcQtThemeColorState::Normal,
                WinSysColor::HighlightText,
            );

            set_qt_color(
                backend,
                palette,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Accent,
                VlcQtThemeColorState::Normal,
                WinSysColor::Highlight,
            );

            set_qt_color(
                backend,
                palette,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::VisualFocus,
                VlcQtThemeColorState::Normal,
                WinSysColor::WindowText,
            );
            set_qt_color(
                backend,
                palette,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Separator,
                VlcQtThemeColorState::Normal,
                WinSysColor::BtnText,
            );
            set_qt_color(
                backend,
                palette,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Shadow,
                VlcQtThemeColorState::Normal,
                WinSysColor::BtnText,
            );

            set_qt_color(
                backend,
                palette,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Border,
                VlcQtThemeColorState::Normal,
                WinSysColor::BtnText,
            );
            set_qt_color(
                backend,
                palette,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Border,
                VlcQtThemeColorState::Focused,
                WinSysColor::Highlight,
            );
            set_qt_color(
                backend,
                palette,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Border,
                VlcQtThemeColorState::Hovered,
                WinSysColor::Highlight,
            );

            set_qt_color(
                backend,
                palette,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Indicator,
                VlcQtThemeColorState::Normal,
                WinSysColor::Highlight,
            );
        }

        // Set colors on all buttons
        set_qt_color_button(backend, palette, VlcQtThemeColorSet::ToolButton);
        set_qt_color_button(backend, palette, VlcQtThemeColorSet::TabButton);
        set_qt_color_button(backend, palette, VlcQtThemeColorSet::ButtonAccent);
        set_qt_color_button(backend, palette, VlcQtThemeColorSet::ButtonStandard);
        set_qt_color_button(backend, palette, VlcQtThemeColorSet::Switch);

        Ok(())
    }

    /// Mirrors `Close(vlc_qt_theme_provider_t* obj)`.
    pub fn close(mut self) {
        self.observer.close();
    }
}

/// Mirrors `WindowsThemeProviderOpen(vlc_object_t* p_this)`.
///
/// Fails with `VlcError::Generic` (`VLC_EGENERIC`) when `AppsUseLightTheme`
/// is missing from the Windows Personalize registry path, since theme changes
/// cannot be detected.
pub fn windows_theme_provider_open<B: WindowsThemeSystem>(
    backend: B,
) -> VlcResult<WindowsThemeProvider<B>> {
    if !backend.contains_light_theme_key() {
        return Err(VlcError::Generic(format!(
            "missing Windows registry key {}\\{}",
            WIN_THEME_SETTING_PATH, WIN_THEME_SETTING_LIGHT_THEME_KEY
        )));
    }

    Ok(WindowsThemeProvider {
        observer: WinColorSchemeObserver::new(backend),
        palette: QtThemePaletteState::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_fails_when_light_theme_key_missing_and_tracks_dark_mode() {
        let missing = WinThemeEnvironment {
            apps_use_light_theme: None,
            ..WinThemeEnvironment::light_default()
        };
        assert!(matches!(
            windows_theme_provider_open(missing),
            Err(VlcError::Generic(_))
        ));

        let light = windows_theme_provider_open(WinThemeEnvironment::light_default()).unwrap();
        assert!(!light.is_theme_dark());
        assert!(light.observer().is_filter_installed());

        let dark = windows_theme_provider_open(WinThemeEnvironment::dark_default()).unwrap();
        assert!(dark.is_theme_dark());
    }

    #[test]
    fn native_event_filter_triggers_only_on_theme_messages() {
        let mut provider =
            windows_theme_provider_open(WinThemeEnvironment::dark_default()).unwrap();

        // Unrelated WM_SETTINGCHANGE section must not trigger paletteUpdated.
        let consumed = provider.handle_native_message(&WinNativeMessage::setting_change("Environment"));
        assert!(!consumed);
        assert_eq!(provider.palette.palette_updated_count, 0);

        // ImmersiveColorSet triggers paletteUpdated and still returns false.
        let consumed =
            provider.handle_native_message(&WinNativeMessage::setting_change(IMMERSIVE_COLOR_SET));
        assert!(!consumed);
        assert_eq!(provider.palette.palette_updated_count, 1);

        // WM_SYSCOLORCHANGE also triggers paletteUpdated.
        let consumed = provider.handle_native_message(&WinNativeMessage::sys_color_change());
        assert!(!consumed);
        assert_eq!(provider.palette.palette_updated_count, 2);
    }

    #[test]
    fn update_palette_returns_error_when_high_contrast_is_off() {
        let mut provider =
            windows_theme_provider_open(WinThemeEnvironment::light_default()).unwrap();
        assert!(matches!(
            provider.update_palette(),
            Err(VlcError::Generic(_))
        ));
        assert!(provider.palette.colors.is_empty());
    }

    #[test]
    fn update_palette_populates_view_and_all_button_sets_in_high_contrast() {
        let mut provider =
            windows_theme_provider_open(WinThemeEnvironment::high_contrast_black()).unwrap();
        provider.update_palette().unwrap();

        // 23 entries in View + 5 button sets * 9 entries each = 68 total color slots.
        assert_eq!(provider.palette.colors.len(), 68);

        // Check View primary & link & border colors unpacked from COLORREF (0x00BBGGRR).
        assert_eq!(
            provider.palette.get_color(
                VlcQtThemeColorSet::View,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
            ),
            Some(ThemeRgba::new(0, 0, 0, 255))
        );
        assert_eq!(
            provider.palette.get_color(
                VlcQtThemeColorSet::View,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Link,
                VlcQtThemeColorState::Normal,
            ),
            Some(ThemeRgba::new(255, 255, 0, 255))
        );
        assert_eq!(
            provider.palette.get_color(
                VlcQtThemeColorSet::View,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Highlight,
                VlcQtThemeColorState::Normal,
            ),
            Some(ThemeRgba::new(26, 235, 255, 255))
        );

        // Verify button sets (normal, hovered, focused) were populated uniformly.
        for button_set in [
            VlcQtThemeColorSet::ToolButton,
            VlcQtThemeColorSet::TabButton,
            VlcQtThemeColorSet::ButtonAccent,
            VlcQtThemeColorSet::ButtonStandard,
            VlcQtThemeColorSet::Switch,
        ] {
            assert_eq!(
                provider.palette.get_color(
                    button_set,
                    VlcQtThemeColorSection::Fg,
                    VlcQtThemeColorName::Primary,
                    VlcQtThemeColorState::Hovered,
                ),
                Some(ThemeRgba::new(0, 0, 0, 255))
            );
            assert_eq!(
                provider.palette.get_color(
                    button_set,
                    VlcQtThemeColorSection::Decoration,
                    VlcQtThemeColorName::Border,
                    VlcQtThemeColorState::Focused,
                ),
                Some(ThemeRgba::new(0, 0, 0, 255))
            );
        }
    }
}
