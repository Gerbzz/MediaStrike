//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/style/gtkthemeprovider/gtkthemeprovider.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/style/gtkthemeprovider/gtkthemeprovider.cpp`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)
//!
//! Implements the Qt GTK system theme provider (`qt-themeprovider-gtk`), mapping GTK CSS
//! widget selectors across widget states (`normal`, `disabled`, `hovered`, `pressed`, `focused`)
//! to VLC Qt theme palette entries, detecting dark themes by luminance comparison, and
//! managing Client-Side Decoration (CSD) navigation button images and frame metrics.

use crate::prelude::*;
use std::collections::HashMap;
use std::sync::Once;

/// Module shortcut registered in `vlc_module_begin()`.
pub const MODULE_SHORTCUT: &str = "qt-themeprovider-gtk";
/// Module human-readable description.
pub const MODULE_DESCRIPTION: &str = "Qt GTK system theme";
/// Module capability string.
pub const MODULE_CAPABILITY: &str = "qt theme provider";
/// Module capability priority score.
pub const MODULE_SCORE: i32 = 0;
/// VLC variable name controlling the Qt accent color.
pub const VAR_QT_ACCENT_COLOR: &str = "qt-accent-color";

/// Default VLC orange accent color used in dark mode.
pub const DEFAULT_ACCENT_DARK_HEX: &str = "#FF8800";
/// Default VLC orange accent color used in light mode.
pub const DEFAULT_ACCENT_LIGHT_HEX: &str = "#FF610A";

/// GTK CSS selector constants used by `update_palette`.
pub const VIEW_SELECTOR: &str = "GtkListBox#list";
pub const POPUP_SELECTOR: &str = "GtkInfoBar#infobar";
pub const TITLEBAR_SELECTOR: &str =
    "#window.background.csd  GtkHeaderBar#headerbar.header-bar.titlebar";
pub const MENUBAR_SELECTOR: &str =
    "#window.background.csd  GtkHeaderBar#headerbar.header-bar.titlebar GtkMenuBar#menubar";
pub const TOOLBUTTON_SELECTOR: &str =
    "#window.background.csd  GtkHeaderBar#headerbar.header-bar.titlebar GtkButton#button.toggle";
pub const TABBUTTON_SELECTOR: &str = "#window.background.csd  GtkHeaderBar#headerbar.header-bar.titlebar GtkBox#box.linked.stack-switcher.horizontal GtkButton#button.text-button";
pub const BUTTON_STANDARD_SELECTOR: &str = "GtkListBox#list GtkButton#button";
pub const BUTTON_ACCENT_SELECTOR: &str = "GtkListBox#list GtkButton#button.suggested-action";
pub const TEXTFIELD_SELECTOR: &str =
    "#window.background.csd  GtkHeaderBar#headerbar.header-bar.titlebar GtkEntry#entry";
pub const SLIDER_SELECTOR: &str = "GtkProgressBar#progressbar.osd";
pub const SLIDER_PROGRESS_SELECTOR: &str = "GtkProgressBar#progressbar.osd #trough #progress";
pub const BADGE_SELECTOR: &str = "GtkListBox#list GtkFrame#frame.osd";
pub const ITEM_SELECTOR: &str = "GtkListBox#list GtkListBoxRow#row.activatable";
pub const COMBOBOX_SELECTOR: &str =
    "GtkListBox#list GtkComboBoxText#combobox #box.linked #entry.combo";
pub const SPINBOX_SELECTOR: &str = "GtkListBox#list GtkSpinButton#spinbutton.vertical";
pub const SWITCH_SELECTOR: &str = "GtkListBox#list GtkSwitch#switch";
pub const TOOLTIP_SELECTOR_GE_3_20: &str = "#tooltip.background";
pub const TOOLTIP_SELECTOR_LT_3_20: &str = "GtkWindow#window.background.tooltip";

/// GObject widget type getters registered once in `Open()`.
pub const GTK_REGISTERED_TYPES: &[&str] = &[
    "gtk_button_get_type",
    "gtk_entry_get_type",
    "gtk_frame_get_type",
    "gtk_header_bar_get_type",
    "gtk_image_get_type",
    "gtk_info_bar_get_type",
    "gtk_label_get_type",
    "gtk_menu_get_type",
    "gtk_menu_bar_get_type",
    "gtk_menu_item_get_type",
    "gtk_range_get_type",
    "gtk_scrollbar_get_type",
    "gtk_scrolled_window_get_type",
    "gtk_separator_get_type",
    "gtk_spinner_get_type",
    "gtk_text_view_get_type",
    "gtk_toggle_button_get_type",
    "gtk_tree_view_get_type",
    "gtk_window_get_type",
    "gtk_combo_box_text_get_type",
    "gtk_cell_view_get_type",
    "gtk_scale_get_type",
    "gtk_progress_bar_get_type",
    "gtk_overlay_get_type",
    "gtk_list_box_get_type",
    "gtk_list_box_row_get_type",
    "gtk_spin_button_get_type",
    "gtk_switch_get_type",
];

static GTK_INIT_ONCE: Once = Once::new();

/// Runs one-time GTK type initialization (mirrors `std::call_once` in `Open()`).
pub fn ensure_gtk_types_initialized() {
    GTK_INIT_ONCE.call_once(|| {
        let _registered_count = GTK_REGISTERED_TYPES.len();
    });
}

/// Interactive widget state (`vlc_qt_theme_color_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum VlcQtThemeColorState {
    Normal = 0,
    Disabled = 1,
    Pressed = 2,
    Hovered = 3,
    Focused = 4,
}

/// Palette color section (`vlc_qt_theme_color_section`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum VlcQtThemeColorSection {
    Fg = 0,
    Bg = 1,
    Decoration = 2,
}

/// Palette color set (`vlc_qt_theme_color_set`).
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

/// Semantic color role within a section and set (`vlc_qt_theme_color_name`).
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

/// Theme image category (`vlc_qt_theme_image_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum VlcQtThemeImageType {
    CsdButton = 0,
}

/// Client-side decoration button kind (`vlc_qt_theme_csd_button_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum VlcQtThemeCsdButtonType {
    Maximize = 0,
    Minimize = 1,
    Restore = 2,
    Close = 3,
}

/// Client-side decoration button state (`vlc_qt_theme_csd_button_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum VlcQtThemeCsdButtonState {
    Disabled = 0,
    Hovered = 1,
    Normal = 2,
    Pressed = 3,
}

/// Floating-point RGBA color (`GdkRGBA`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct GdkRgba {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl Default for GdkRgba {
    fn default() -> Self {
        Self {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            alpha: 1.0,
        }
    }
}

impl GdkRgba {
    /// Constructs a `GdkRgba` color from normalized `[0.0, 1.0]` channel values.
    pub const fn new(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    /// Computes relative luminance using Rec. 709 coefficients (`GdkRBGALightness`).
    pub fn lightness(&self) -> f64 {
        0.2126 * self.red + 0.7152 * self.green + 0.0722 * self.blue
    }

    /// Linearly blends `self` towards `other` by `blend` (`GdkRBGABlend`).
    pub fn blend(&self, other: &Self, blend: f64) -> Self {
        Self {
            red: other.red + (self.red - other.red) * blend,
            green: other.green + (self.green - other.green) * blend,
            blue: other.blue + (self.blue - other.blue) * blend,
            alpha: other.alpha + (self.alpha - other.alpha) * blend,
        }
    }

    /// Parses `#RGB`, `#RGBA`, `#RRGGBB`, or `#RRGGBBAA` strings (mirrors `QColor` + `gdk_rgba_parse`).
    pub fn from_hex(input: &str) -> VlcResult<Self> {
        let s = input.trim();
        let hex = s.strip_prefix('#').ok_or_else(|| {
            VlcError::InvalidArg(format!("expected hex color starting with '#': {input}"))
        })?;
        if !hex.is_ascii() {
            return Err(VlcError::InvalidArg(format!(
                "non-ASCII hex color: {input}"
            )));
        }
        match hex.len() {
            3 | 4 => {
                let r = parse_hex_nibble(hex.as_bytes()[0])? as f64 / 15.0;
                let g = parse_hex_nibble(hex.as_bytes()[1])? as f64 / 15.0;
                let b = parse_hex_nibble(hex.as_bytes()[2])? as f64 / 15.0;
                let a = if hex.len() == 4 {
                    parse_hex_nibble(hex.as_bytes()[3])? as f64 / 15.0
                } else {
                    1.0
                };
                Ok(Self::new(r, g, b, a))
            }
            6 | 8 => {
                let r = parse_hex_byte(&hex[0..2])? as f64 / 255.0;
                let g = parse_hex_byte(&hex[2..4])? as f64 / 255.0;
                let b = parse_hex_byte(&hex[4..6])? as f64 / 255.0;
                let a = if hex.len() == 8 {
                    parse_hex_byte(&hex[6..8])? as f64 / 255.0
                } else {
                    1.0
                };
                Ok(Self::new(r, g, b, a))
            }
            _ => Err(VlcError::InvalidArg(format!(
                "unsupported hex color length: {input}"
            ))),
        }
    }

    /// Formats the RGB channels as `#rrggbb` (matching `QColor::name(QColor::HexRgb)`).
    pub fn to_hex_rgb(&self) -> String {
        let clamp_u8 = |v: f64| -> u8 { (v.clamp(0.0, 1.0) * 255.0).round() as u8 };
        format!(
            "#{:02x}{:02x}{:02x}",
            clamp_u8(self.red),
            clamp_u8(self.green),
            clamp_u8(self.blue)
        )
    }
}

fn parse_hex_nibble(b: u8) -> VlcResult<u8> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(VlcError::InvalidArg(format!(
            "invalid hex digit '{}'",
            b as char
        ))),
    }
}

fn parse_hex_byte(pair: &str) -> VlcResult<u8> {
    u8::from_str_radix(pair, 16)
        .map_err(|_| VlcError::InvalidArg(format!("invalid hex byte '{pair}'")))
}

/// Pure-Rust inset spacing (`gtk::MyInset`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MyInset {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

impl MyInset {
    pub const fn new(left: i32, right: i32, top: i32, bottom: i32) -> Self {
        Self {
            left,
            right,
            top,
            bottom,
        }
    }

    pub const fn width(&self) -> i32 {
        self.left + self.right
    }

    pub const fn height(&self) -> i32 {
        self.top + self.bottom
    }
}

/// Pure-Rust rendered theme image buffer (`picture_t` / `VLCPicturePtr`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemePicture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl ThemePicture {
    /// Creates an RGBA image buffer with zero-initialized pixels.
    pub fn new_rgba(width: u32, height: u32) -> Self {
        let len = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        Self {
            chroma: VlcFourcc::from_bytes(*b"RGBA"),
            width,
            height,
            pixels: vec![0; len],
        }
    }
}

/// CSD button parameters inside `vlc_qt_theme_image_setting`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CsdButtonImageSetting {
    pub button_type: VlcQtThemeCsdButtonType,
    pub state: VlcQtThemeCsdButtonState,
    pub maximized: bool,
    pub active: bool,
    pub banner_height: i32,
}

/// Parameters for `get_theme_image` (`vlc_qt_theme_image_setting`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcQtThemeImageSetting {
    pub window_scale_factor: f32,
    pub user_scale_factor: f32,
    pub csd_button: CsdButtonImageSetting,
}

/// CSD metrics returned by `get_theme_metrics` (`vlc_qt_theme_metrics`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcQtThemeMetrics {
    pub inter_nav_button_spacing: i32,
    pub csd_frame_margin_left: i32,
    pub csd_frame_margin_right: i32,
    pub csd_frame_margin_top: i32,
    pub csd_frame_margin_bottom: i32,
}

/// Key identifying a single color slot in the Qt theme palette.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ThemeColorKey {
    pub set: VlcQtThemeColorSet,
    pub section: VlcQtThemeColorSection,
    pub name: VlcQtThemeColorName,
    pub state: VlcQtThemeColorState,
}

/// Palette receiver storing resolved theme colors (`setColorF`).
pub trait PaletteSink {
    fn set_color_f(
        &mut self,
        set: VlcQtThemeColorSet,
        section: VlcQtThemeColorSection,
        name: VlcQtThemeColorName,
        state: VlcQtThemeColorState,
        r: f64,
        g: f64,
        b: f64,
        a: f64,
    );

    fn on_metrics_updated(&mut self, _image_type: VlcQtThemeImageType) {}
}

/// In-memory palette storage implementing `PaletteSink`.
#[derive(Debug, Default, Clone)]
pub struct MemoryPaletteSink {
    pub colors: HashMap<ThemeColorKey, GdkRgba>,
    pub metrics_notifications: Vec<VlcQtThemeImageType>,
}

impl MemoryPaletteSink {
    pub fn get(
        &self,
        set: VlcQtThemeColorSet,
        section: VlcQtThemeColorSection,
        name: VlcQtThemeColorName,
        state: VlcQtThemeColorState,
    ) -> Option<GdkRgba> {
        self.colors
            .get(&ThemeColorKey {
                set,
                section,
                name,
                state,
            })
            .copied()
    }
}

impl PaletteSink for MemoryPaletteSink {
    fn set_color_f(
        &mut self,
        set: VlcQtThemeColorSet,
        section: VlcQtThemeColorSection,
        name: VlcQtThemeColorName,
        state: VlcQtThemeColorState,
        r: f64,
        g: f64,
        b: f64,
        a: f64,
    ) {
        self.colors.insert(
            ThemeColorKey {
                set,
                section,
                name,
                state,
            },
            GdkRgba::new(r, g, b, a),
        );
    }

    fn on_metrics_updated(&mut self, image_type: VlcQtThemeImageType) {
        self.metrics_notifications.push(image_type);
    }
}

/// Color query category used when evaluating GTK CSS selectors.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GtkColorQuery {
    Bg,
    Fg,
    Border,
    Focus,
    SelectionBg,
    Separator,
}

/// Backend interface providing GTK CSS color lookups and CSD nav-button rendering.
pub trait GtkStyleBackend {
    fn get_bg_color(&self, selector: &str) -> GdkRgba;
    fn get_fg_color(&self, selector: &str) -> GdkRgba;
    fn get_border_color(&self, selector: &str) -> GdkRgba;
    fn get_focus_color(&self, selector: &str) -> GdkRgba;
    fn get_selection_bg_color(&self, selector: &str) -> GdkRgba;
    fn get_separator_color(&self, selector: &str) -> GdkRgba;
    fn gtk_check_version(&self, major: u32, minor: u32, micro: u32) -> bool;
    fn set_device_scale_factor(&mut self, scale_factor: f32);
    fn redraw_nav_buttons(&mut self, banner_height: i32, maximized: bool, active: bool);
    fn get_nav_button_image(
        &self,
        button_type: VlcQtThemeCsdButtonType,
        state: VlcQtThemeCsdButtonState,
    ) -> Option<ThemePicture>;
    fn get_inter_nav_button_spacing(&self) -> i32;
    fn get_top_area_spacing(&self) -> MyInset;
    fn inherit_accent_color_var(&self) -> Option<&str>;
    fn system_accent_color(&self) -> Option<GdkRgba>;
}

/// Pure-Rust selector-table GTK backend for deterministic theme resolution and CSD rendering.
#[derive(Debug, Clone)]
pub struct CssTableGtkBackend {
    pub gtk_version: (u32, u32, u32),
    pub accent_color_var: String,
    pub system_accent: Option<GdkRgba>,
    pub default_bg: GdkRgba,
    pub default_fg: GdkRgba,
    pub default_border: GdkRgba,
    pub default_focus: GdkRgba,
    pub default_selection_bg: GdkRgba,
    pub default_separator: GdkRgba,
    pub overrides: HashMap<(GtkColorQuery, String), GdkRgba>,
    pub device_scale_factor: f32,
    pub inter_nav_button_spacing: i32,
    pub top_area_spacing: MyInset,
    pub nav_images: HashMap<(VlcQtThemeCsdButtonType, VlcQtThemeCsdButtonState), ThemePicture>,
    pub redraw_count: usize,
}

impl Default for CssTableGtkBackend {
    fn default() -> Self {
        Self::light_defaults()
    }
}

impl CssTableGtkBackend {
    /// Creates a light GTK theme baseline.
    pub fn light_defaults() -> Self {
        Self {
            gtk_version: (3, 24, 0),
            accent_color_var: "default".to_string(),
            system_accent: Some(GdkRgba::new(0.20, 0.52, 0.89, 1.0)),
            default_bg: GdkRgba::new(0.96, 0.96, 0.96, 1.0),
            default_fg: GdkRgba::new(0.14, 0.14, 0.14, 1.0),
            default_border: GdkRgba::new(0.75, 0.75, 0.75, 1.0),
            default_focus: GdkRgba::new(0.20, 0.52, 0.89, 1.0),
            default_selection_bg: GdkRgba::new(0.20, 0.52, 0.89, 1.0),
            default_separator: GdkRgba::new(0.82, 0.82, 0.82, 1.0),
            overrides: HashMap::new(),
            device_scale_factor: 1.0,
            inter_nav_button_spacing: 6,
            top_area_spacing: MyInset::new(4, 4, 2, 2),
            nav_images: HashMap::new(),
            redraw_count: 0,
        }
    }

    /// Creates a dark GTK theme baseline.
    pub fn dark_defaults() -> Self {
        Self {
            default_bg: GdkRgba::new(0.14, 0.14, 0.14, 1.0),
            default_fg: GdkRgba::new(0.93, 0.93, 0.93, 1.0),
            default_border: GdkRgba::new(0.25, 0.25, 0.25, 1.0),
            default_separator: GdkRgba::new(0.22, 0.22, 0.22, 1.0),
            ..Self::light_defaults()
        }
    }

    pub fn set_override(&mut self, query: GtkColorQuery, selector: impl Into<String>, color: GdkRgba) {
        self.overrides.insert((query, selector.into()), color);
    }

    fn lookup(&self, query: GtkColorQuery, selector: &str, fallback: GdkRgba) -> GdkRgba {
        self.overrides
            .get(&(query, selector.to_string()))
            .copied()
            .unwrap_or(fallback)
    }
}

impl GtkStyleBackend for CssTableGtkBackend {
    fn get_bg_color(&self, selector: &str) -> GdkRgba {
        self.lookup(GtkColorQuery::Bg, selector, self.default_bg)
    }

    fn get_fg_color(&self, selector: &str) -> GdkRgba {
        self.lookup(GtkColorQuery::Fg, selector, self.default_fg)
    }

    fn get_border_color(&self, selector: &str) -> GdkRgba {
        self.lookup(GtkColorQuery::Border, selector, self.default_border)
    }

    fn get_focus_color(&self, selector: &str) -> GdkRgba {
        self.lookup(GtkColorQuery::Focus, selector, self.default_focus)
    }

    fn get_selection_bg_color(&self, selector: &str) -> GdkRgba {
        self.lookup(GtkColorQuery::SelectionBg, selector, self.default_selection_bg)
    }

    fn get_separator_color(&self, selector: &str) -> GdkRgba {
        self.lookup(GtkColorQuery::Separator, selector, self.default_separator)
    }

    fn gtk_check_version(&self, major: u32, minor: u32, micro: u32) -> bool {
        self.gtk_version >= (major, minor, micro)
    }

    fn set_device_scale_factor(&mut self, scale_factor: f32) {
        self.device_scale_factor = scale_factor;
    }

    fn redraw_nav_buttons(&mut self, banner_height: i32, maximized: bool, active: bool) {
        self.redraw_count += 1;
        let size = banner_height.max(16) as u32;
        let alpha_byte: u8 = if active { 255 } else { 140 };
        let base_value: u8 = if maximized { 210 } else { 180 };
        for button_type in [
            VlcQtThemeCsdButtonType::Maximize,
            VlcQtThemeCsdButtonType::Minimize,
            VlcQtThemeCsdButtonType::Restore,
            VlcQtThemeCsdButtonType::Close,
        ] {
            for state in [
                VlcQtThemeCsdButtonState::Disabled,
                VlcQtThemeCsdButtonState::Hovered,
                VlcQtThemeCsdButtonState::Normal,
                VlcQtThemeCsdButtonState::Pressed,
            ] {
                let mut pic = ThemePicture::new_rgba(size, size);
                for chunk in pic.pixels.chunks_exact_mut(4) {
                    chunk[0] = base_value;
                    chunk[1] = button_type as u8 * 40;
                    chunk[2] = state as u8 * 50;
                    chunk[3] = alpha_byte;
                }
                self.nav_images.insert((button_type, state), pic);
            }
        }
    }

    fn get_nav_button_image(
        &self,
        button_type: VlcQtThemeCsdButtonType,
        state: VlcQtThemeCsdButtonState,
    ) -> Option<ThemePicture> {
        self.nav_images.get(&(button_type, state)).cloned()
    }

    fn get_inter_nav_button_spacing(&self) -> i32 {
        self.inter_nav_button_spacing
    }

    fn get_top_area_spacing(&self) -> MyInset {
        self.top_area_spacing
    }

    fn inherit_accent_color_var(&self) -> Option<&str> {
        Some(self.accent_color_var.as_str())
    }

    fn system_accent_color(&self) -> Option<GdkRgba> {
        self.system_accent
    }
}

/// Private state for `GtkThemeProvider` (`GtkPrivateThemeProvider`).
#[derive(Debug, Clone)]
pub struct GtkPrivateThemeProvider {
    pub window_maximized: bool,
    pub window_active: bool,
    pub banner_height: i32,
    pub inter_nav_button_spacing: i32,
    pub csd_frame_margin_left: i32,
    pub csd_frame_margin_right: i32,
    pub csd_frame_margin_top: i32,
    pub csd_frame_margin_bottom: i32,
}

impl Default for GtkPrivateThemeProvider {
    fn default() -> Self {
        Self {
            window_maximized: false,
            window_active: false,
            banner_height: -1,
            inter_nav_button_spacing: 0,
            csd_frame_margin_left: 0,
            csd_frame_margin_right: 0,
            csd_frame_margin_top: 0,
            csd_frame_margin_bottom: 0,
        }
    }
}

/// GTK Qt theme provider instance (mirrors `vlc_qt_theme_provider_t` + `GtkPrivateThemeProvider`).
#[derive(Debug)]
pub struct GtkThemeProvider<B: GtkStyleBackend> {
    pub sys: GtkPrivateThemeProvider,
    pub backend: B,
}

impl<B: GtkStyleBackend> GtkThemeProvider<B> {
    /// Opens and initializes a `GtkThemeProvider` (mirrors `Open()`).
    pub fn open(backend: B) -> Self {
        ensure_gtk_types_initialized();
        Self {
            sys: GtkPrivateThemeProvider::default(),
            backend,
        }
    }

    /// Consumes and closes the provider (mirrors `Close()`).
    pub fn close(self) {
        drop(self);
    }

    /// Returns `true` when the GTK background lightness is lower than label foreground lightness.
    pub fn is_theme_dark(&self) -> bool {
        let col_bg = self.backend.get_bg_color("");
        let col_text = self.backend.get_fg_color("GtkLabel#label");
        col_bg.lightness() < col_text.lightness()
    }

    /// Returns `true` if `image_type` is supported (`supportThemeImage`).
    pub const fn support_theme_image(&self, image_type: VlcQtThemeImageType) -> bool {
        matches!(image_type, VlcQtThemeImageType::CsdButton)
    }

    /// Returns cached CSD metrics for `image_type` (`getThemeMetrics`).
    pub fn get_theme_metrics(&self, image_type: VlcQtThemeImageType) -> Option<VlcQtThemeMetrics> {
        if image_type != VlcQtThemeImageType::CsdButton {
            return None;
        }
        Some(VlcQtThemeMetrics {
            inter_nav_button_spacing: self.sys.inter_nav_button_spacing,
            csd_frame_margin_left: self.sys.csd_frame_margin_left,
            csd_frame_margin_right: self.sys.csd_frame_margin_right,
            csd_frame_margin_top: self.sys.csd_frame_margin_top,
            csd_frame_margin_bottom: self.sys.csd_frame_margin_bottom,
        })
    }

    /// Renders/fetches a CSD button image and updates cached frame metrics on state changes (`getThemeImage`).
    pub fn get_theme_image<S: PaletteSink>(
        &mut self,
        sink: &mut S,
        image_type: VlcQtThemeImageType,
        settings: &VlcQtThemeImageSetting,
    ) -> Option<ThemePicture> {
        if image_type != VlcQtThemeImageType::CsdButton {
            return None;
        }
        self.backend
            .set_device_scale_factor(settings.window_scale_factor);

        let window_maximized = settings.csd_button.maximized;
        let window_active = settings.csd_button.active;
        let banner_height = settings.csd_button.banner_height;
        let state = settings.csd_button.state;
        let mut button_type = settings.csd_button.button_type;

        if button_type == VlcQtThemeCsdButtonType::Maximize && window_maximized {
            button_type = VlcQtThemeCsdButtonType::Restore;
        } else if button_type == VlcQtThemeCsdButtonType::Restore && !window_maximized {
            button_type = VlcQtThemeCsdButtonType::Maximize;
        }

        if window_active != self.sys.window_active
            || window_maximized != self.sys.window_maximized
            || banner_height != self.sys.banner_height
        {
            self.backend
                .redraw_nav_buttons(banner_height, window_maximized, window_active);
            self.sys.banner_height = banner_height;
            self.sys.window_maximized = window_maximized;
            self.sys.window_active = window_active;

            self.sys.inter_nav_button_spacing = self.backend.get_inter_nav_button_spacing();

            let frame_margin = self.backend.get_top_area_spacing();
            self.sys.csd_frame_margin_left = frame_margin.left;
            self.sys.csd_frame_margin_right = frame_margin.right;
            self.sys.csd_frame_margin_top = frame_margin.top;
            self.sys.csd_frame_margin_bottom = frame_margin.bottom;

            sink.on_metrics_updated(VlcQtThemeImageType::CsdButton);
        }

        self.backend.get_nav_button_image(button_type, state)
    }

    /// Populates `sink` with the full GTK-derived Qt theme palette (`updatePalette`).
    pub fn update_palette<S: PaletteSink>(&self, sink: &mut S) -> VlcResult<()> {
        let is_dark = self.is_theme_dark();
        let accent = resolve_accent_color(
            self.backend.inherit_accent_color_var(),
            is_dark,
            self.backend.system_accent_color(),
        )?;

        // IDK how to retrieve the shadow color from GTK, using a black like in our theme is good enough
        let shadow = GdkRgba::new(0.0, 0.0, 0.0, 0.22);

        // VIEW_SELECTOR
        {
            let cs = VlcQtThemeColorSet::View;
            set_gtk_color_set_bg(&self.backend, sink, cs, VlcQtThemeColorName::Primary, VIEW_SELECTOR);
            set_gtk_color_set_fg(&self.backend, sink, cs, VlcQtThemeColorName::Primary, VIEW_SELECTOR);

            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Secondary,
                VIEW_SELECTOR,
            );
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Secondary,
                concat!("GtkListBox#list", "GtkLabel#label.dim-label"),
            );

            set_gtk_color_set_border(&self.backend, sink, cs, VIEW_SELECTOR);

            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Accent,
                VlcQtThemeColorState::Normal,
                accent,
            );
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::VisualFocus,
                VlcQtThemeColorState::Normal,
                self.backend
                    .get_focus_color("GtkListBox#list GtkLabel#label"),
            );
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Separator,
                VlcQtThemeColorState::Normal,
                self.backend
                    .get_separator_color("GtkListBox#list GtkSeparator#separator.horizontal"),
            );
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Shadow,
                VlcQtThemeColorState::Normal,
                shadow,
            );
        }

        // POPUP_SELECTOR + TITLEBAR_SELECTOR (VQTC_SET_WINDOW)
        {
            let cs = VlcQtThemeColorSet::Window;
            let err_sel = "GtkInfoBar#infobar.error #revealer #box";
            set_gtk_color_set_bg(&self.backend, sink, cs, VlcQtThemeColorName::Negative, err_sel);
            set_gtk_color_set_fg(&self.backend, sink, cs, VlcQtThemeColorName::Negative, err_sel);

            let warn_sel = "GtkInfoBar#infobar.warning #revealer #box";
            set_gtk_color_set_bg(&self.backend, sink, cs, VlcQtThemeColorName::Neutral, warn_sel);
            set_gtk_color_set_fg(&self.backend, sink, cs, VlcQtThemeColorName::Neutral, warn_sel);

            let ok_sel = "GtkInfoBar#infobar.success #revealer #box";
            set_gtk_color_set_bg(&self.backend, sink, cs, VlcQtThemeColorName::Positive, ok_sel);
            set_gtk_color_set_fg(&self.backend, sink, cs, VlcQtThemeColorName::Positive, ok_sel);

            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                TITLEBAR_SELECTOR,
            );
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Secondary,
                TITLEBAR_SELECTOR,
            );

            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                TITLEBAR_SELECTOR,
            );
            set_gtk_color_set_border(&self.backend, sink, cs, TITLEBAR_SELECTOR);
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Separator,
                VlcQtThemeColorState::Normal,
                self.backend
                    .get_separator_color("GtkListBox#list GtkSeparator#separator.horizontal"),
            );
        }

        // MENUBAR_SELECTOR
        {
            let cs = VlcQtThemeColorSet::Menubar;
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                MENUBAR_SELECTOR,
            );
            let menuitem_sel = format!("{MENUBAR_SELECTOR} GtkLabel#menuitem");
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                &menuitem_sel,
            );

            let mut menubar_bg = self.backend.get_bg_color(MENUBAR_SELECTOR);
            menubar_bg.alpha = 0.0;
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                menubar_bg,
            );
        }

        // TOOLBUTTON_SELECTOR
        {
            let cs = VlcQtThemeColorSet::ToolButton;
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                TOOLBUTTON_SELECTOR,
            );
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                TOOLBUTTON_SELECTOR,
            );

            let tool_button_hover = if is_dark {
                GdkRgba::new(1.0, 1.0, 1.0, 0.08)
            } else {
                GdkRgba::new(0.0, 0.0, 0.0, 0.08)
            };
            let tool_button_pressed = GdkRgba::new(0.0, 0.0, 0.0, 0.15);
            let mut tool_button_normal = tool_button_hover;
            tool_button_normal.alpha = 0.05;
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                tool_button_normal,
            );
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Hovered,
                tool_button_hover,
            );
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Pressed,
                tool_button_pressed,
            );

            let mut toolbutton_border = self.backend.get_border_color(TOOLBUTTON_SELECTOR);
            toolbutton_border.alpha = 0.0;
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Border,
                VlcQtThemeColorState::Normal,
                toolbutton_border,
            );

            let destructive_sel = format!("{TOOLBUTTON_SELECTOR}.error.destructive-action");
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Negative,
                &destructive_sel,
            );
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Negative,
                &destructive_sel,
            );

            let warn_sel = format!("{TOOLBUTTON_SELECTOR}.warning");
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Neutral,
                &warn_sel,
            );
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Neutral,
                &warn_sel,
            );

            let ok_sel = format!("{TOOLBUTTON_SELECTOR}.success");
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Positive,
                &ok_sel,
            );
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Positive,
                &ok_sel,
            );
        }

        // TABBUTTON_SELECTOR
        {
            let cs = VlcQtThemeColorSet::TabButton;
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                TABBUTTON_SELECTOR,
            );
            let checked_sel = format!("{TABBUTTON_SELECTOR}:checked");
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Secondary,
                &checked_sel,
            );
            set_gtk_color_set_border(&self.backend, sink, cs, TABBUTTON_SELECTOR);
            // keep the background transparent in the tabbar in normal state, they look weird otherwise
            let mut tab_button_normal_bg = self.backend.get_bg_color(TITLEBAR_SELECTOR);
            tab_button_normal_bg.alpha = 1.0;
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                tab_button_normal_bg,
            );
        }

        // BUTTON_STANDARD_SELECTOR
        {
            let cs = VlcQtThemeColorSet::ButtonStandard;
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                BUTTON_STANDARD_SELECTOR,
            );
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                BUTTON_STANDARD_SELECTOR,
            );
            set_gtk_color_set_border(&self.backend, sink, cs, BUTTON_STANDARD_SELECTOR);

            let neg_sel = format!("{BUTTON_STANDARD_SELECTOR}.destructive-action");
            set_gtk_color_set_bg(&self.backend, sink, cs, VlcQtThemeColorName::Negative, &neg_sel);
            set_gtk_color_set_fg(&self.backend, sink, cs, VlcQtThemeColorName::Negative, &neg_sel);

            let warn_sel = format!("{BUTTON_STANDARD_SELECTOR}.warning");
            set_gtk_color_set_bg(&self.backend, sink, cs, VlcQtThemeColorName::Neutral, &warn_sel);
            set_gtk_color_set_fg(&self.backend, sink, cs, VlcQtThemeColorName::Neutral, &warn_sel);

            let pos_sel = format!("{BUTTON_STANDARD_SELECTOR}.suggested-action");
            set_gtk_color_set_bg(&self.backend, sink, cs, VlcQtThemeColorName::Positive, &pos_sel);
            set_gtk_color_set_fg(&self.backend, sink, cs, VlcQtThemeColorName::Positive, &pos_sel);
        }

        // BUTTON_ACCENT_SELECTOR
        {
            let cs = VlcQtThemeColorSet::ButtonAccent;
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                BUTTON_ACCENT_SELECTOR,
            );
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                BUTTON_ACCENT_SELECTOR,
            );
            set_gtk_color_set_border(&self.backend, sink, cs, BUTTON_ACCENT_SELECTOR);
        }

        // TEXTFIELD_SELECTOR
        {
            let cs = VlcQtThemeColorSet::Textfield;
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                TEXTFIELD_SELECTOR,
            );
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                TEXTFIELD_SELECTOR,
            );
            set_gtk_color_set_border(&self.backend, sink, cs, TEXTFIELD_SELECTOR);

            let highlight_suffix = if self.backend.gtk_check_version(3, 20, 0) {
                " GtkLabel#label #selection"
            } else {
                " GtkLabel#label:selected"
            };
            let textfield_highlight_selector = format!("{TEXTFIELD_SELECTOR}{highlight_suffix}");
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Highlight,
                VlcQtThemeColorState::Normal,
                self.backend
                    .get_selection_bg_color(&textfield_highlight_selector),
            );
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Highlight,
                VlcQtThemeColorState::Normal,
                self.backend.get_fg_color(&textfield_highlight_selector),
            );

            let err_sel = format!("{TEXTFIELD_SELECTOR}.error");
            set_gtk_color_set_bg(&self.backend, sink, cs, VlcQtThemeColorName::Negative, &err_sel);
            set_gtk_color_set_fg(&self.backend, sink, cs, VlcQtThemeColorName::Negative, &err_sel);

            let warn_sel = format!("{TEXTFIELD_SELECTOR}.warning");
            set_gtk_color_set_bg(&self.backend, sink, cs, VlcQtThemeColorName::Neutral, &warn_sel);
            set_gtk_color_set_fg(&self.backend, sink, cs, VlcQtThemeColorName::Neutral, &warn_sel);

            let ok_sel = format!("{TEXTFIELD_SELECTOR}.success");
            set_gtk_color_set_bg(&self.backend, sink, cs, VlcQtThemeColorName::Positive, &ok_sel);
            set_gtk_color_set_fg(&self.backend, sink, cs, VlcQtThemeColorName::Positive, &ok_sel);
        }

        // SLIDER_SELECTOR (use .osd to avoid transparency on the slider)
        {
            let cs = VlcQtThemeColorSet::Slider;
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                SLIDER_SELECTOR,
            );
            set_gtk_color_set_fg_from_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                SLIDER_PROGRESS_SELECTOR,
            );

            set_gtk_color_set_border(&self.backend, sink, cs, SLIDER_SELECTOR);
            let pulse_sel = format!("{SLIDER_PROGRESS_SELECTOR}.pulse ");
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Neutral,
                &pulse_sel,
            );

            // use the destructive action button background color which should always be red
            let destructive_sel = format!("{TOOLBUTTON_SELECTOR}.error.destructive-action");
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Negative,
                VlcQtThemeColorState::Normal,
                self.backend.get_bg_color(&destructive_sel),
            );
        }

        // BADGE_SELECTOR
        {
            let cs = VlcQtThemeColorSet::Badge;
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                BADGE_SELECTOR,
            );
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                BADGE_SELECTOR,
            );
            set_gtk_color_set_border(&self.backend, sink, cs, BADGE_SELECTOR);
        }

        // TOOLTIP
        {
            let cs = VlcQtThemeColorSet::Tooltip;
            let mut tooltip_selector = if self.backend.gtk_check_version(3, 20, 0) {
                TOOLTIP_SELECTOR_GE_3_20.to_string()
            } else {
                TOOLTIP_SELECTOR_LT_3_20.to_string()
            };

            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                self.backend.get_bg_color(&tooltip_selector),
            );
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Border,
                VlcQtThemeColorState::Normal,
                self.backend.get_border_color(&tooltip_selector),
            );
            tooltip_selector.push_str(" GtkLabel#label");
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Fg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
                self.backend.get_fg_color(&tooltip_selector),
            );
        }

        // ITEM_SELECTOR
        {
            let cs = VlcQtThemeColorSet::Item;
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                ITEM_SELECTOR,
            );
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                ITEM_SELECTOR,
            );
            set_gtk_color_set_border(&self.backend, sink, cs, ITEM_SELECTOR);
            set_gtk_color_set_highlight(&self.backend, sink, cs, ITEM_SELECTOR);

            let separator = self
                .backend
                .get_separator_color(" GtkListBoxRow#separator.horizontal");
            set_gtk_color(
                sink,
                cs,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Indicator,
                VlcQtThemeColorState::Normal,
                separator,
            );
        }

        // COMBOBOX_SELECTOR
        {
            let cs = VlcQtThemeColorSet::Combobox;
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                COMBOBOX_SELECTOR,
            );
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                COMBOBOX_SELECTOR,
            );
            set_gtk_color_set_border(&self.backend, sink, cs, COMBOBOX_SELECTOR);
        }

        // SPINBOX_SELECTOR (upstream `gtkthemeprovider.cpp:427` targets `VQTC_SET_COMBOBOX`)
        {
            let cs = VlcQtThemeColorSet::Combobox;
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                SPINBOX_SELECTOR,
            );
            set_gtk_color_set_fg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                SPINBOX_SELECTOR,
            );
            set_gtk_color_set_border(&self.backend, sink, cs, SPINBOX_SELECTOR);
        }

        // SWITCH_SELECTOR
        {
            let cs = VlcQtThemeColorSet::Switch;
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                SWITCH_SELECTOR,
            );
            let slider_sel = format!("{SWITCH_SELECTOR} #slider");
            set_gtk_color_set_fg_from_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Primary,
                &slider_sel,
            );

            let checked_sel = format!("{SWITCH_SELECTOR}:checked");
            set_gtk_color_set_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Secondary,
                &checked_sel,
            );
            let checked_slider_sel = format!("{SWITCH_SELECTOR}:checked #slider");
            set_gtk_color_set_fg_from_bg(
                &self.backend,
                sink,
                cs,
                VlcQtThemeColorName::Secondary,
                &checked_slider_sel,
            );
            set_gtk_color_set_border(&self.backend, sink, cs, SWITCH_SELECTOR);
        }

        Ok(())
    }
}

/// Resolves the Qt accent color from `"qt-accent-color"`, theme darkness, and system palette.
pub fn resolve_accent_color(
    accent_var: Option<&str>,
    is_dark: bool,
    system_accent: Option<GdkRgba>,
) -> VlcResult<GdkRgba> {
    let raw = accent_var.ok_or(VlcError::NoVar)?;
    match raw {
        "default" => GdkRgba::from_hex(if is_dark {
            DEFAULT_ACCENT_DARK_HEX
        } else {
            DEFAULT_ACCENT_LIGHT_HEX
        }),
        "system" => system_accent.ok_or_else(|| {
            VlcError::Generic("system QPalette::Accent unavailable".to_string())
        }),
        custom => GdkRgba::from_hex(custom),
    }
}

fn set_gtk_color<S: PaletteSink>(
    sink: &mut S,
    set: VlcQtThemeColorSet,
    section: VlcQtThemeColorSection,
    name: VlcQtThemeColorName,
    state: VlcQtThemeColorState,
    color: GdkRgba,
) {
    sink.set_color_f(
        set,
        section,
        name,
        state,
        color.red,
        color.green,
        color.blue,
        color.alpha,
    );
}

fn set_gtk_color_set<S: PaletteSink, F>(
    sink: &mut S,
    set: VlcQtThemeColorSet,
    section: VlcQtThemeColorSection,
    name: VlcQtThemeColorName,
    getter: F,
    selector: &str,
) where
    F: Fn(&str) -> GdkRgba,
{
    set_gtk_color(sink, set, section, name, VlcQtThemeColorState::Normal, getter(selector));
    set_gtk_color(
        sink,
        set,
        section,
        name,
        VlcQtThemeColorState::Disabled,
        getter(&format!("{selector}:disabled")),
    );
    set_gtk_color(
        sink,
        set,
        section,
        name,
        VlcQtThemeColorState::Hovered,
        getter(&format!("{selector}:hover")),
    );
    set_gtk_color(
        sink,
        set,
        section,
        name,
        VlcQtThemeColorState::Pressed,
        getter(&format!("{selector}:hover:active")),
    );
    set_gtk_color(
        sink,
        set,
        section,
        name,
        VlcQtThemeColorState::Focused,
        getter(&format!("{selector}:focus")),
    );
}

fn set_gtk_color_set_bg<B: GtkStyleBackend, S: PaletteSink>(
    backend: &B,
    sink: &mut S,
    set: VlcQtThemeColorSet,
    name: VlcQtThemeColorName,
    selector: &str,
) {
    set_gtk_color_set(
        sink,
        set,
        VlcQtThemeColorSection::Bg,
        name,
        |s| backend.get_bg_color(s),
        selector,
    );
}

fn set_gtk_color_set_fg<B: GtkStyleBackend, S: PaletteSink>(
    backend: &B,
    sink: &mut S,
    set: VlcQtThemeColorSet,
    name: VlcQtThemeColorName,
    selector: &str,
) {
    set_gtk_color_set(
        sink,
        set,
        VlcQtThemeColorSection::Fg,
        name,
        |s| backend.get_fg_color(s),
        selector,
    );
}

fn set_gtk_color_set_fg_from_bg<B: GtkStyleBackend, S: PaletteSink>(
    backend: &B,
    sink: &mut S,
    set: VlcQtThemeColorSet,
    name: VlcQtThemeColorName,
    selector: &str,
) {
    set_gtk_color_set(
        sink,
        set,
        VlcQtThemeColorSection::Fg,
        name,
        |s| backend.get_bg_color(s),
        selector,
    );
}

fn set_gtk_color_set_border<B: GtkStyleBackend, S: PaletteSink>(
    backend: &B,
    sink: &mut S,
    set: VlcQtThemeColorSet,
    selector: &str,
) {
    set_gtk_color_set(
        sink,
        set,
        VlcQtThemeColorSection::Decoration,
        VlcQtThemeColorName::Border,
        |s| backend.get_border_color(s),
        selector,
    );
}

fn set_gtk_color_set_highlight<B: GtkStyleBackend, S: PaletteSink>(
    backend: &B,
    sink: &mut S,
    set: VlcQtThemeColorSet,
    selector: &str,
) {
    let states = [
        (VlcQtThemeColorState::Normal, ":selected"),
        (VlcQtThemeColorState::Disabled, ":selected:disabled"),
        (VlcQtThemeColorState::Hovered, ":selected:hover"),
        (VlcQtThemeColorState::Pressed, ":selected:hover:active"),
        (VlcQtThemeColorState::Focused, ":selected:focus"),
    ];
    for (state, suffix) in states {
        let bg_sel = format!("{selector}{suffix}");
        let fg_sel = format!("{selector}{suffix} GtkLabel#label");
        set_gtk_color(
            sink,
            set,
            VlcQtThemeColorSection::Bg,
            VlcQtThemeColorName::Highlight,
            state,
            backend.get_bg_color(&bg_sel),
        );
        set_gtk_color(
            sink,
            set,
            VlcQtThemeColorSection::Fg,
            VlcQtThemeColorName::Highlight,
            state,
            backend.get_fg_color(&fg_sel),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_theme_detection_and_accent_resolution() {
        let light = GtkThemeProvider::open(CssTableGtkBackend::light_defaults());
        assert!(!light.is_theme_dark());
        let light_accent = resolve_accent_color(Some("default"), false, None).unwrap();
        assert_eq!(light_accent.to_hex_rgb(), "#ff610a");

        let dark = GtkThemeProvider::open(CssTableGtkBackend::dark_defaults());
        assert!(dark.is_theme_dark());
        let dark_accent = resolve_accent_color(Some("default"), true, None).unwrap();
        assert_eq!(dark_accent.to_hex_rgb(), "#ff8800");

        let sys_accent = resolve_accent_color(
            Some("system"),
            false,
            Some(GdkRgba::new(0.1, 0.2, 0.3, 1.0)),
        )
        .unwrap();
        assert!((sys_accent.green - 0.2).abs() < 1e-9);
    }

    #[test]
    fn update_palette_populates_expected_sets_and_special_alphas() {
        let mut backend = CssTableGtkBackend::dark_defaults();
        backend.set_override(
            GtkColorQuery::SelectionBg,
            format!("{TEXTFIELD_SELECTOR} GtkLabel#label #selection"),
            GdkRgba::new(0.25, 0.50, 0.75, 1.0),
        );
        let provider = GtkThemeProvider::open(backend);
        let mut sink = MemoryPaletteSink::default();

        provider.update_palette(&mut sink).unwrap();

        let accent = sink
            .get(
                VlcQtThemeColorSet::View,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Accent,
                VlcQtThemeColorState::Normal,
            )
            .unwrap();
        assert_eq!(accent.to_hex_rgb(), "#ff8800");

        let shadow = sink
            .get(
                VlcQtThemeColorSet::View,
                VlcQtThemeColorSection::Decoration,
                VlcQtThemeColorName::Shadow,
                VlcQtThemeColorState::Normal,
            )
            .unwrap();
        assert!((shadow.alpha - 0.22).abs() < 1e-9);

        let menubar_bg = sink
            .get(
                VlcQtThemeColorSet::Menubar,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
            )
            .unwrap();
        assert_eq!(menubar_bg.alpha, 0.0);

        let tool_normal = sink
            .get(
                VlcQtThemeColorSet::ToolButton,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Primary,
                VlcQtThemeColorState::Normal,
            )
            .unwrap();
        assert!((tool_normal.alpha - 0.05).abs() < 1e-9);
        assert!((tool_normal.red - 1.0).abs() < 1e-9);

        let tf_highlight = sink
            .get(
                VlcQtThemeColorSet::Textfield,
                VlcQtThemeColorSection::Bg,
                VlcQtThemeColorName::Highlight,
                VlcQtThemeColorState::Normal,
            )
            .unwrap();
        assert!((tf_highlight.blue - 0.75).abs() < 1e-9);
    }

    #[test]
    fn csd_image_swaps_maximize_restore_and_emits_metrics_only_on_change() {
        let mut provider = GtkThemeProvider::open(CssTableGtkBackend::light_defaults());
        let mut sink = MemoryPaletteSink::default();

        assert!(provider.support_theme_image(VlcQtThemeImageType::CsdButton));
        let setting_max = VlcQtThemeImageSetting {
            window_scale_factor: 1.5,
            user_scale_factor: 1.0,
            csd_button: CsdButtonImageSetting {
                button_type: VlcQtThemeCsdButtonType::Maximize,
                state: VlcQtThemeCsdButtonState::Normal,
                maximized: true,
                active: true,
                banner_height: 32,
            },
        };

        let img1 = provider
            .get_theme_image(&mut sink, VlcQtThemeImageType::CsdButton, &setting_max)
            .expect("CSD image should be generated");
        assert_eq!(img1.width, 32);
        // Swapped from Maximize (0) to Restore (2) -> green channel = 2 * 40 = 80
        assert_eq!(img1.pixels[1], 80);
        assert_eq!(sink.metrics_notifications.len(), 1);
        assert_eq!(provider.backend.redraw_count, 1);

        // Same state -> no redundant redraw or metricsUpdated notification
        let _img2 = provider
            .get_theme_image(&mut sink, VlcQtThemeImageType::CsdButton, &setting_max)
            .unwrap();
        assert_eq!(sink.metrics_notifications.len(), 1);
        assert_eq!(provider.backend.redraw_count, 1);

        let metrics = provider
            .get_theme_metrics(VlcQtThemeImageType::CsdButton)
            .unwrap();
        assert_eq!(metrics.inter_nav_button_spacing, 6);
        assert_eq!(metrics.csd_frame_margin_left, 4);
        assert_eq!(metrics.csd_frame_margin_top, 2);
    }

    #[test]
    fn gtk_types_init_once_and_version_check() {
        ensure_gtk_types_initialized();
        ensure_gtk_types_initialized();
        assert_eq!(GTK_REGISTERED_TYPES.len(), 28);

        let backend = CssTableGtkBackend {
            gtk_version: (3, 18, 9),
            ..CssTableGtkBackend::default()
        };
        assert!(!backend.gtk_check_version(3, 20, 0));
        assert!(backend.gtk_check_version(3, 18, 9));
    }
}
