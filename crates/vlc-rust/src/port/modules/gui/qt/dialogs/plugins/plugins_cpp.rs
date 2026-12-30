//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/plugins/plugins.cpp`
//! (with companion class declarations from `modules/gui/qt/dialogs/plugins/plugins.hpp`).
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/dialogs/plugins/plugins.cpp`
//! - Copyright (C) 2008-2010 the VideoLAN team
//! - Authors: Jean-Baptiste Kempf <jb@videolan.org>,
//!            Jean-Philippe André <jpeg@videolan.org>
//! - License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Scale factor relating score icon width to font line height (`SCORE_ICON_WIDTH_SCALE`).
pub const SCORE_ICON_WIDTH_SCALE: i32 = 4;

/// Width and height in pixels of the addons loading spinner (`SPINNER_SIZE`).
pub const SPINNER_SIZE: i32 = 32;

/// Window title for `PluginDialog`.
pub const PLUGIN_DIALOG_TITLE: &str = "Plugins and extensions";

/// Window role for `PluginDialog`.
pub const PLUGIN_DIALOG_ROLE: &str = "vlc-plugins";

/// Settings key for `PluginDialog` window geometry.
pub const PLUGIN_DIALOG_CONFIG_KEY: &str = "PluginsDialog";

/// Default size for `PluginDialog` (`QSize(435, 280)`).
pub const PLUGIN_DIALOG_DEFAULT_SIZE: Size = Size {
    width: 435,
    height: 280,
};

/// Settings key for `PluginTab` window geometry.
pub const PLUGINS_TAB_CONFIG_KEY: &str = "Plugins";

/// Settings key for `PluginTab` header state.
pub const PLUGINS_HEADER_STATE_KEY: &str = "Plugins/Header-State";

/// Minimum size for `PluginTab` (`setMinimumSize(500, 300)`).
pub const PLUGINS_TAB_MIN_SIZE: Size = Size {
    width: 500,
    height: 300,
};

/// Default size for `PluginTab` (`QSize(540, 400)`).
pub const PLUGINS_TAB_DEFAULT_SIZE: Size = Size {
    width: 540,
    height: 400,
};

/// Initial width of the plugin name column (`treePlugins->setColumnWidth(0, 200)`).
pub const PLUGINS_NAME_COL_WIDTH: i32 = 200;

/// Default margins used by `ExtensionItemDelegate` and `AddonItemDelegate` (`QMargins(4, 4, 4, 4)`).
pub const DEFAULT_ITEM_MARGINS: Margins = Margins {
    left: 4,
    top: 4,
    right: 4,
    bottom: 4,
};

/// Padding margins inside the "Installed" badge in `AddonItemDelegate::paint`.
pub const INSTALLED_BADGE_MARGINS: Margins = Margins {
    left: 5,
    top: 2,
    right: 5,
    bottom: 2,
};

/// Fixed icon size in `ExtensionInfoDialog`.
pub const EXTENSION_INFO_ICON_SIZE: Size = Size {
    width: 48,
    height: 48,
};

/// Minimum size for `ExtensionInfoDialog`.
pub const EXTENSION_INFO_MIN_SIZE: Size = Size {
    width: 450,
    height: 350,
};

/// Fixed icon size in `AddonInfoDialog`.
pub const ADDON_INFO_ICON_SIZE: Size = Size {
    width: 100,
    height: 100,
};

/// Minimum size for `AddonInfoDialog`.
pub const ADDON_INFO_MIN_SIZE: Size = Size {
    width: 640,
    height: 480,
};

/// Fallback icon resource path for extensions without embedded icon data.
pub const DEFAULT_EXTENSION_ICON: &str = ":/logo/vlc48.png";

/// Resource path for the addon score SVG icon.
pub const SCORE_ICON_PATH: &str = ":/addons/addon_score.svg";

/// Spinner animation SVG frame resources (`AddonsTab`).
pub const SPINNER_FRAMES: [&str; 4] = [
    ":/misc/wait1.svg",
    ":/misc/wait2.svg",
    ":/misc/wait3.svg",
    ":/misc/wait4.svg",
];

/// 2D integer size (`QSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// 2D integer point (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Margins around a rectangle (`QMargins`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Margins {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Margins {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

/// Axis-aligned integer rectangle (`QRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn left(self) -> i32 {
        self.x
    }

    pub const fn top(self) -> i32 {
        self.y
    }

    pub const fn right(self) -> i32 {
        self.x + self.width - 1
    }

    pub const fn bottom(self) -> i32 {
        self.y + self.height - 1
    }

    pub const fn top_left(self) -> Point {
        Point::new(self.x, self.y)
    }

    pub const fn bottom_right(self) -> Point {
        Point::new(self.right(), self.bottom())
    }

    pub const fn center(self) -> Point {
        Point::new(self.x + self.width / 2, self.y + self.height / 2)
    }

    pub const fn size(self) -> Size {
        Size::new(self.width, self.height)
    }

    /// Mirrors `QRect::adjusted(dx1, dy1, dx2, dy2)`.
    pub const fn adjusted(self, dx1: i32, dy1: i32, dx2: i32, dy2: i32) -> Self {
        Self {
            x: self.x + dx1,
            y: self.y + dy1,
            width: self.width - dx1 + dx2,
            height: self.height - dy1 + dy2,
        }
    }

    /// Mirrors `QRect::translated(dx, dy)`.
    pub const fn translated(self, dx: i32, dy: i32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            width: self.width,
            height: self.height,
        }
    }
}

/// RGBA color value (`QColor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
    pub valid: bool,
}

impl Color {
    pub const INVALID: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
        valid: false,
    };
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const GREEN: Self = Self::rgb(0, 255, 0);
    pub const DARK_SHADOW: Self = Self::rgb(80, 80, 80);
    pub const HIGHLIGHT: Self = Self::rgb(48, 140, 198);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            r,
            g,
            b,
            a: 255,
            valid: true,
        }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r,
            g,
            b,
            a,
            valid: true,
        }
    }

    pub const fn is_valid(self) -> bool {
        self.valid
    }

    /// Approximates `QColor::darker(factor)` by scaling RGB channels by `100 / factor`.
    pub fn darker(self, factor: i32) -> Self {
        if !self.valid || factor <= 0 {
            return self;
        }
        let scale = |c: u8| -> u8 { ((i32::from(c) * 100) / factor).clamp(0, 255) as u8 };
        Self {
            r: scale(self.r),
            g: scale(self.g),
            b: scale(self.b),
            a: self.a,
            valid: true,
        }
    }
}

/// Decoded or resource-backed pixmap (`QPixmap`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Pixmap {
    pub width: i32,
    pub height: i32,
    pub data: Vec<u8>,
    pub resource: String,
}

impl Pixmap {
    pub fn from_resource(resource: impl Into<String>, width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            data: Vec::new(),
            resource: resource.into(),
        }
    }

    pub const fn is_null(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    pub fn scaled(&self, target: Size, keep_aspect_ratio: bool) -> Self {
        if self.is_null() || target.width <= 0 || target.height <= 0 {
            return Self::default();
        }
        let (new_w, new_h) = if keep_aspect_ratio {
            let scale_w = target.width as f64 / self.width as f64;
            let scale_h = target.height as f64 / self.height as f64;
            let scale = scale_w.min(scale_h);
            (
                ((self.width as f64 * scale).round() as i32).max(1),
                ((self.height as f64 * scale).round() as i32).max(1),
            )
        } else {
            (target.width, target.height)
        };
        Self {
            width: new_w,
            height: new_h,
            data: self.data.clone(),
            resource: self.resource.clone(),
        }
    }
}

/// Loads a `Pixmap` from encoded image bytes (`loadPixmapFromData`).
///
/// Supports PNG, GIF87a/GIF89a, BMP, and SVG XML payloads, returning `None`
/// when `data` is missing, empty, or does not match a known image signature.
pub fn load_pixmap_from_data(data: Option<&[u8]>) -> Option<Pixmap> {
    let bytes = data?;
    if bytes.is_empty() {
        return None;
    }

    // PNG signature + IHDR chunk (8 + 4 + 4 + 8 = 24 bytes minimum)
    if bytes.len() >= 24 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") && &bytes[12..16] == b"IHDR" {
        let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]) as i32;
        let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]) as i32;
        if width > 0 && height > 0 {
            return Some(Pixmap {
                width,
                height,
                data: bytes.to_vec(),
                resource: String::new(),
            });
        }
        return None;
    }

    // GIF87a / GIF89a
    if bytes.len() >= 10 && (bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) {
        let width = u16::from_le_bytes([bytes[6], bytes[7]]) as i32;
        let height = u16::from_le_bytes([bytes[8], bytes[9]]) as i32;
        if width > 0 && height > 0 {
            return Some(Pixmap {
                width,
                height,
                data: bytes.to_vec(),
                resource: String::new(),
            });
        }
        return None;
    }

    // BMP (BITMAPINFOHEADER >= 26 bytes)
    if bytes.len() >= 26 && bytes.starts_with(b"BM") {
        let width = i32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
        let height = i32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]).abs();
        if width > 0 && height > 0 {
            return Some(Pixmap {
                width,
                height,
                data: bytes.to_vec(),
                resource: String::new(),
            });
        }
        return None;
    }

    // JPEG SOI
    if bytes.len() >= 4 && bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some(Pixmap {
            width: 48,
            height: 48,
            data: bytes.to_vec(),
            resource: String::new(),
        });
    }

    // SVG / XML
    let trimmed = std::str::from_utf8(bytes).ok()?.trim_start();
    if trimmed.starts_with("<svg") || (trimmed.starts_with("<?xml") && trimmed.contains("<svg")) {
        return Some(Pixmap {
            width: 48,
            height: 48,
            data: bytes.to_vec(),
            resource: String::new(),
        });
    }

    None
}

/// Persisted widget geometry for `restoreWidgetPosition` / `saveWidgetPosition`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WidgetGeometry {
    pub size: Size,
    pub pos: Point,
}

/// Sort direction (`Qt::SortOrder`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortOrder {
    #[default]
    AscendingOrder,
    DescendingOrder,
}

/// Key codes handled in dialog tab `keyPressEvent` overrides.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KeyCode {
    Return,
    Enter,
    Escape,
    Other(u32),
}

/// Key event wrapper tracking Qt `accept()` / `ignore()` propagation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct KeyEvent {
    pub key: KeyCode,
    pub accepted: bool,
}

impl KeyEvent {
    pub const fn new(key: KeyCode) -> Self {
        Self {
            key,
            accepted: false,
        }
    }

    pub fn accept(&mut self) {
        self.accepted = true;
    }

    pub fn ignore(&mut self) {
        self.accepted = false;
    }
}

/// Shared key-press filter preventing Return/Enter from closing plugin dialog tabs.
fn handle_tab_key_press(event: &mut KeyEvent) {
    match event.key {
        KeyCode::Return | KeyCode::Enter => event.accept(),
        _ => event.ignore(),
    }
}

/// Text alignment (`Qt::AlignmentFlag`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Alignment {
    #[default]
    Left,
    Center,
    Right,
}

/// Font specification (`QFont`).
#[derive(Debug, Clone, PartialEq)]
pub struct Font {
    pub bold: bool,
    pub point_size: f32,
}

impl Default for Font {
    fn default() -> Self {
        Self {
            bold: false,
            point_size: 10.0,
        }
    }
}

/// Font metrics interface (`QFontMetrics`).
pub trait FontMetrics {
    fn line_height(&self) -> i32;
    fn text_size(&self, text: &str) -> Size;
}

/// Deterministic fixed-width font metrics implementation.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FixedFontMetrics {
    pub char_width: i32,
    pub height: i32,
}

impl Default for FixedFontMetrics {
    fn default() -> Self {
        Self {
            char_width: 8,
            height: 16,
        }
    }
}

impl FontMetrics for FixedFontMetrics {
    fn line_height(&self) -> i32 {
        self.height.max(1)
    }

    fn text_size(&self, text: &str) -> Size {
        let count = i32::try_from(text.chars().count()).unwrap_or(i32::MAX);
        Size::new(
            count.saturating_mul(self.char_width.max(0)),
            self.line_height(),
        )
    }
}

/// Painter composition mode (`QPainter::CompositionMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CompositionMode {
    #[default]
    SourceOver,
    SourceIn,
}

/// Painter render hints (`QPainter::RenderHint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RenderHint {
    Antialiasing,
    TextAntialiasing,
}

/// Recorded draw commands emitted by `commonPaint`, `ExtensionItemDelegate`,
/// `AddonItemDelegate`, and `AddonsTab::eventFilter`.
#[derive(Debug, Clone, PartialEq)]
pub enum PaintCommand {
    Save,
    Restore,
    SetRenderHint(RenderHint),
    SetCompositionMode(CompositionMode),
    SetPen(Color),
    SetFont(Font),
    FillRect {
        rect: Rect,
        color: Color,
    },
    FillRectGradient {
        rect: Rect,
        start: Point,
        end: Point,
        start_color: Color,
        end_color: Color,
    },
    FillRoundedRect {
        rect: Rect,
        x_radius: f32,
        y_radius: f32,
        color: Color,
    },
    DrawPixmap {
        pos: Point,
        pixmap: Pixmap,
    },
    DrawText {
        rect: Rect,
        alignment: Alignment,
        text: String,
    },
    DrawTextAt {
        pos: Point,
        text: String,
    },
}

/// Style option passed to item delegates (`QStyleOptionViewItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct StyleOptionViewItem {
    pub rect: Rect,
    pub selected: bool,
    pub decoration_size: Size,
    pub font: Font,
    pub font_height: i32,
    pub highlight_color: Color,
    pub highlighted_text_color: Color,
    pub dark_color: Color,
}

impl Default for StyleOptionViewItem {
    fn default() -> Self {
        Self {
            rect: Rect::new(0, 0, 320, 64),
            selected: false,
            decoration_size: Size::new(56, 56),
            font: Font::default(),
            font_height: 16,
            highlight_color: Color::HIGHLIGHT,
            highlighted_text_color: Color::WHITE,
            dark_color: Color::DARK_SHADOW,
        }
    }
}

/// Column indices in `PluginTab` (`PluginTab::NAME`, `CAPABILITY`, `SCORE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum PluginColumn {
    #[default]
    Name = 0,
    Capability = 1,
    Score = 2,
}

/// Descriptor for a VLC module (`module_t`) displayed in `PluginTab`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ModuleDescriptor {
    pub long_name: String,
    pub capability: String,
    pub score: i32,
}

impl ModuleDescriptor {
    pub fn new(
        long_name: impl Into<String>,
        capability: impl Into<String>,
        score: i32,
    ) -> Self {
        Self {
            long_name: long_name.into(),
            capability: capability.into(),
            score,
        }
    }
}

/// Tree item inside `PluginTab` (`PluginTreeItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PluginTreeItem {
    pub columns: [String; 3],
    pub hidden: bool,
}

impl PluginTreeItem {
    /// Constructs a new `PluginTreeItem` from `[Name, Capability, Score]`.
    pub fn new(columns: [String; 3]) -> Self {
        Self {
            columns,
            hidden: false,
        }
    }

    pub fn text(&self, col: PluginColumn) -> &str {
        &self.columns[col as usize]
    }

    /// Strict ordering matching `PluginTreeItem::operator<`.
    pub fn cmp_by_column(&self, other: &Self, col: PluginColumn) -> Ordering {
        match col {
            PluginColumn::Score => {
                let a = self.text(PluginColumn::Score).trim().parse::<i32>().unwrap_or(0);
                let b = other.text(PluginColumn::Score).trim().parse::<i32>().unwrap_or(0);
                a.cmp(&b)
            }
            PluginColumn::Capability => {
                let a_cap = self.text(PluginColumn::Capability);
                let b_cap = other.text(PluginColumn::Capability);
                if a_cap == b_cap {
                    self.text(PluginColumn::Name)
                        .cmp(other.text(PluginColumn::Name))
                } else {
                    a_cap.cmp(b_cap)
                }
            }
            PluginColumn::Name => self
                .text(PluginColumn::Name)
                .cmp(other.text(PluginColumn::Name)),
        }
    }

    /// Matches `Qt::MatchContains` across `Name` (col 0) and `Capability` (col 1).
    pub fn matches_query(&self, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        let needle = query.to_lowercase();
        self.text(PluginColumn::Name)
            .to_lowercase()
            .contains(&needle)
            || self
                .text(PluginColumn::Capability)
                .to_lowercase()
                .contains(&needle)
    }
}

/// Tab listing loaded VLC modules (`PluginTab`).
#[derive(Debug, Clone, PartialEq)]
pub struct PluginTab {
    pub header_labels: [&'static str; 3],
    pub tree_plugins: Vec<PluginTreeItem>,
    pub sort_column: PluginColumn,
    pub sort_order: SortOrder,
    pub search_query: String,
    pub min_size: Size,
    pub geometry: WidgetGeometry,
    pub header_state: Vec<u8>,
    pub name_column_width: i32,
    pub alternating_row_colors: bool,
}

impl Default for PluginTab {
    fn default() -> Self {
        Self::new(&[], false)
    }
}

impl PluginTab {
    /// Constructs a `PluginTab` and populates its tree from `modules`.
    pub fn new(modules: &[ModuleDescriptor], include_empty_capability: bool) -> Self {
        let mut tab = Self {
            header_labels: ["Name", "Capability", "Score"],
            tree_plugins: Vec::new(),
            sort_column: PluginColumn::Capability,
            sort_order: SortOrder::AscendingOrder,
            search_query: String::new(),
            min_size: PLUGINS_TAB_MIN_SIZE,
            geometry: WidgetGeometry {
                size: PLUGINS_TAB_DEFAULT_SIZE,
                pos: Point::default(),
            },
            header_state: Vec::new(),
            name_column_width: PLUGINS_NAME_COL_WIDTH,
            alternating_row_colors: true,
        };
        tab.fill_tree(modules, include_empty_capability);
        tab.sort_by_column(PluginColumn::Capability, SortOrder::AscendingOrder);
        tab
    }

    /// Populates `tree_plugins` from a module list (`PluginTab::FillTree`).
    pub fn fill_tree(&mut self, modules: &[ModuleDescriptor], include_empty_capability: bool) {
        self.tree_plugins.clear();
        for module in modules {
            if !include_empty_capability && module.capability.is_empty() {
                continue;
            }
            let item = PluginTreeItem::new([
                module.long_name.clone(),
                module.capability.clone(),
                module.score.to_string(),
            ]);
            self.tree_plugins.push(item);
        }
    }

    /// Filters visible tree rows matching `query` in Name or Capability (`PluginTab::search`).
    pub fn search(&mut self, query: &str) {
        self.search_query = query.to_string();
        for item in &mut self.tree_plugins {
            item.hidden = !item.matches_query(query);
        }
    }

    /// Sorts `tree_plugins` using `PluginTreeItem::cmp_by_column`.
    pub fn sort_by_column(&mut self, col: PluginColumn, order: SortOrder) {
        self.sort_column = col;
        self.sort_order = order;
        self.tree_plugins.sort_by(|a, b| {
            let ord = a.cmp_by_column(b, col);
            match order {
                SortOrder::AscendingOrder => ord,
                SortOrder::DescendingOrder => ord.reverse(),
            }
        });
    }

    /// Returns all currently visible (unhidden) plugin items.
    pub fn visible_items(&self) -> Vec<&PluginTreeItem> {
        self.tree_plugins.iter().filter(|i| !i.hidden).collect()
    }

    /// Saves geometry and header state into a settings map.
    pub fn save_state(&self, settings: &mut HashMap<String, Vec<u8>>) {
        settings.insert(PLUGINS_HEADER_STATE_KEY.to_string(), self.header_state.clone());
    }

    /// Restores header state from a settings map.
    pub fn restore_state(&mut self, settings: &HashMap<String, Vec<u8>>) {
        if let Some(state) = settings.get(PLUGINS_HEADER_STATE_KEY) {
            self.header_state = state.clone();
        }
    }

    /// Handles key press events (`PluginTab::keyPressEvent`).
    pub fn key_press_event(&self, event: &mut KeyEvent) {
        handle_tab_key_press(event);
    }
}

/// Raw extension metadata mirroring C `extension_t` (`vlc_extensions.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ExtensionInfo {
    pub name: String,
    pub title: String,
    pub description: String,
    pub short_description: String,
    pub author: String,
    pub version: String,
    pub url: String,
    pub icon_data: Option<Vec<u8>>,
}

/// Extension list manager mirroring `ExtensionsManager`.
#[derive(Debug, Clone, Default)]
pub struct ExtensionsManager {
    pub extensions: Arc<Mutex<Vec<ExtensionInfo>>>,
    pub loaded: bool,
    pub reload_count: u32,
}

impl ExtensionsManager {
    pub fn new(initial: Vec<ExtensionInfo>) -> Self {
        Self {
            extensions: Arc::new(Mutex::new(initial)),
            loaded: false,
            reload_count: 0,
        }
    }

    pub fn load_extensions(&mut self) {
        self.loaded = true;
    }

    pub fn reload_extensions(&mut self) {
        self.loaded = true;
        self.reload_count = self.reload_count.saturating_add(1);
    }

    pub fn set_extensions(&self, next: Vec<ExtensionInfo>) -> VlcResult<()> {
        let mut guard = self
            .extensions
            .lock()
            .map_err(|_| VlcError::Generic("extensions mutex poisoned".to_string()))?;
        *guard = next;
        Ok(())
    }

    pub fn count(&self) -> usize {
        self.extensions.lock().map(|g| g.len()).unwrap_or(0)
    }
}

/// Data roles exposed by `ExtensionListModel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtensionRole {
    DisplayRole,
    DecorationRole,
    SummaryRole,
    VersionRole,
    AuthorRole,
    LinkRole,
    FilenameRole,
}

/// Variant returned by `ExtensionCopy::data` and `ExtensionListModel::data`.
#[derive(Debug, Clone, PartialEq)]
pub enum ExtensionData {
    Text(String),
    Pixmap(Pixmap),
    None,
}

impl ExtensionData {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_pixmap(&self) -> Option<&Pixmap> {
        match self {
            Self::Pixmap(p) => Some(p),
            _ => None,
        }
    }
}

/// Safe owned copy of an `ExtensionInfo` (`ExtensionListModel::ExtensionCopy`).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtensionCopy {
    pub name: String,
    pub title: String,
    pub description: String,
    pub shortdesc: String,
    pub author: String,
    pub version: String,
    pub url: String,
    pub icon: Option<Pixmap>,
}

impl ExtensionCopy {
    /// Copies and normalizes fields from `extension_t` (`ExtensionCopy::ExtensionCopy`).
    pub fn from_extension(ext: &ExtensionInfo) -> Self {
        let mut description = ext.description.clone();
        let mut shortdesc = ext.short_description.clone();
        if description.is_empty() {
            description = shortdesc.clone();
        }
        if shortdesc.is_empty() && !description.is_empty() {
            shortdesc = description.clone();
        }
        let icon = load_pixmap_from_data(ext.icon_data.as_deref());
        Self {
            name: ext.name.clone(),
            title: ext.title.clone(),
            description,
            shortdesc,
            author: ext.author.clone(),
            version: ext.version.clone(),
            url: ext.url.clone(),
            icon,
        }
    }

    /// Returns the role value (`ExtensionCopy::data`).
    pub fn data(&self, role: ExtensionRole) -> ExtensionData {
        match role {
            ExtensionRole::DisplayRole => ExtensionData::Text(self.title.clone()),
            ExtensionRole::DecorationRole => match &self.icon {
                Some(pix) => ExtensionData::Pixmap(pix.clone()),
                None => ExtensionData::Pixmap(Pixmap::from_resource(DEFAULT_EXTENSION_ICON, 48, 48)),
            },
            ExtensionRole::SummaryRole => ExtensionData::Text(self.shortdesc.clone()),
            ExtensionRole::VersionRole => ExtensionData::Text(self.version.clone()),
            ExtensionRole::AuthorRole => ExtensionData::Text(self.author.clone()),
            ExtensionRole::LinkRole => ExtensionData::Text(self.url.clone()),
            ExtensionRole::FilenameRole => ExtensionData::Text(self.name.clone()),
        }
    }
}

/// List model backing `ExtensionTab` (`ExtensionListModel`).
#[derive(Debug, Clone, Default)]
pub struct ExtensionListModel {
    pub extensions: Vec<ExtensionCopy>,
}

impl ExtensionListModel {
    pub fn new(manager: Option<&mut ExtensionsManager>) -> Self {
        let mut model = Self::default();
        if let Some(mgr) = manager {
            mgr.load_extensions();
            let _ = model.update_list(mgr);
        }
        model
    }

    /// Refreshes cached `ExtensionCopy` rows from `ExtensionsManager` (`updateList`).
    pub fn update_list(&mut self, manager: &ExtensionsManager) -> VlcResult<()> {
        self.extensions.clear();
        let guard = manager
            .extensions
            .lock()
            .map_err(|_| VlcError::Generic("extensions mutex poisoned".to_string()))?;
        for ext in guard.iter() {
            self.extensions.push(ExtensionCopy::from_extension(ext));
        }
        Ok(())
    }

    /// Returns row count (`ExtensionListModel::rowCount`).
    pub fn row_count(&self, manager: Option<&ExtensionsManager>) -> usize {
        if let Some(mgr) = manager {
            mgr.count()
        } else {
            self.extensions.len()
        }
    }

    /// Returns role data for `row` (`ExtensionListModel::data`).
    pub fn data(&self, row: usize, role: ExtensionRole) -> ExtensionData {
        self.extensions
            .get(row)
            .map(|ext| ext.data(role))
            .unwrap_or(ExtensionData::None)
    }
}

/// Shared list item painting routine (`commonPaint` in `plugins.cpp`).
pub fn common_paint(
    option: &StyleOptionViewItem,
    margins: Margins,
    icon: &Pixmap,
    name: &str,
    description: &str,
    commands: &mut Vec<PaintCommand>,
) {
    if option.selected {
        commands.push(PaintCommand::FillRect {
            rect: option.rect,
            color: option.highlight_color,
        });
    }

    if !icon.is_null() {
        let scaled = icon.scaled(option.decoration_size, true);
        commands.push(PaintCommand::DrawPixmap {
            pos: Point::new(
                option.rect.left() + margins.left,
                option.rect.top() + margins.top,
            ),
            pixmap: scaled,
        });
    }

    commands.push(PaintCommand::Save);
    commands.push(PaintCommand::SetRenderHint(RenderHint::TextAntialiasing));

    if option.selected {
        commands.push(PaintCommand::SetPen(option.highlighted_text_color));
    }

    let mut font = option.font.clone();
    font.bold = true;
    commands.push(PaintCommand::SetFont(font.clone()));

    let text_rect = option.rect.adjusted(
        2 * margins.left + margins.right + option.decoration_size.width,
        margins.top,
        -margins.right,
        -margins.bottom - option.font_height,
    );
    commands.push(PaintCommand::DrawText {
        rect: text_rect,
        alignment: Alignment::Left,
        text: name.to_string(),
    });

    font.bold = false;
    commands.push(PaintCommand::SetFont(font));
    commands.push(PaintCommand::DrawText {
        rect: text_rect.translated(0, option.font_height),
        alignment: Alignment::Left,
        text: description.to_string(),
    });

    commands.push(PaintCommand::Restore);
}

/// Delegate for rendering rows in `ExtensionTab` (`ExtensionItemDelegate`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ExtensionItemDelegate {
    pub margins: Margins,
}

impl Default for ExtensionItemDelegate {
    fn default() -> Self {
        Self {
            margins: DEFAULT_ITEM_MARGINS,
        }
    }
}

impl ExtensionItemDelegate {
    pub fn init_style_option(&self, option: &mut StyleOptionViewItem) {
        option.decoration_size = Size::new(
            (option.rect.height - (self.margins.left + self.margins.right)).max(0),
            (option.rect.height - (self.margins.top + self.margins.bottom)).max(0),
        );
    }

    pub fn size_hint(&self, font_height: i32, valid: bool) -> Size {
        if valid {
            Size::new(
                200,
                2 * font_height + self.margins.top + self.margins.bottom,
            )
        } else {
            Size::default()
        }
    }

    pub fn paint(
        &self,
        option: &StyleOptionViewItem,
        model: &ExtensionListModel,
        row: usize,
        commands: &mut Vec<PaintCommand>,
    ) {
        let mut opt = option.clone();
        self.init_style_option(&mut opt);

        let name = model
            .data(row, ExtensionRole::DisplayRole)
            .as_str()
            .unwrap_or("")
            .to_string();
        let icon = model
            .data(row, ExtensionRole::DecorationRole)
            .as_pixmap()
            .cloned()
            .unwrap_or_default();
        let description = model
            .data(row, ExtensionRole::SummaryRole)
            .as_str()
            .unwrap_or("")
            .to_string();

        common_paint(option, self.margins, &icon, &name, &description, commands);
    }
}

/// Built "More information..." dialog model for an extension (`ExtensionInfoDialog`).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtensionInfoDialogModel {
    pub window_title: String,
    pub modal: bool,
    pub icon: Pixmap,
    pub icon_size: Size,
    pub title: String,
    pub title_font: Font,
    pub version: String,
    pub author: String,
    pub summary: String,
    pub website_url: String,
    pub website_html: String,
    pub filename: String,
    pub min_size: Size,
}

impl ExtensionInfoDialogModel {
    pub fn from_model(model: &ExtensionListModel, row: usize) -> Option<Self> {
        if row >= model.extensions.len() {
            return None;
        }
        let title = model
            .data(row, ExtensionRole::DisplayRole)
            .as_str()
            .unwrap_or("")
            .to_string();
        let icon = model
            .data(row, ExtensionRole::DecorationRole)
            .as_pixmap()
            .cloned()
            .unwrap_or_else(|| Pixmap::from_resource(DEFAULT_EXTENSION_ICON, 48, 48));
        let version = model
            .data(row, ExtensionRole::VersionRole)
            .as_str()
            .unwrap_or("")
            .to_string();
        let author = model
            .data(row, ExtensionRole::AuthorRole)
            .as_str()
            .unwrap_or("")
            .to_string();
        let summary = model
            .data(row, ExtensionRole::SummaryRole)
            .as_str()
            .unwrap_or("")
            .to_string();
        let website_url = model
            .data(row, ExtensionRole::LinkRole)
            .as_str()
            .unwrap_or("")
            .to_string();
        let filename = model
            .data(row, ExtensionRole::FilenameRole)
            .as_str()
            .unwrap_or("")
            .to_string();

        let base_font = Font::default();
        let title_font = Font {
            bold: true,
            point_size: base_font.point_size * 1.3,
        };

        Some(Self {
            window_title: format!("About {title}"),
            modal: true,
            icon,
            icon_size: EXTENSION_INFO_ICON_SIZE,
            title,
            title_font,
            version,
            author,
            summary,
            website_html: format!("<a href=\"{website_url}\">{website_url}</a>"),
            website_url,
            filename,
            min_size: EXTENSION_INFO_MIN_SIZE,
        })
    }
}

/// Active Extensions tab (`ExtensionTab`).
#[derive(Debug, Clone, Default)]
pub struct ExtensionTab {
    pub model: ExtensionListModel,
    pub delegate: ExtensionItemDelegate,
    pub selected_row: Option<usize>,
    pub more_info_enabled: bool,
    pub alternating_row_colors: bool,
}

impl ExtensionTab {
    pub fn new(manager: &mut ExtensionsManager) -> Self {
        let model = ExtensionListModel::new(Some(manager));
        Self {
            model,
            delegate: ExtensionItemDelegate::default(),
            selected_row: None,
            more_info_enabled: false,
            alternating_row_colors: true,
        }
    }

    pub fn select_row(&mut self, row: Option<usize>) {
        self.selected_row = row.filter(|&r| r < self.model.extensions.len());
        self.update_buttons();
    }

    pub fn update_buttons(&mut self) {
        self.more_info_enabled = self.selected_row.is_some();
    }

    pub fn reload(&mut self, manager: &mut ExtensionsManager) -> VlcResult<()> {
        self.selected_row = None;
        manager.reload_extensions();
        self.model.update_list(manager)?;
        self.update_buttons();
        Ok(())
    }

    pub fn more_information(&self) -> Option<ExtensionInfoDialogModel> {
        let row = self.selected_row?;
        ExtensionInfoDialogModel::from_model(&self.model, row)
    }

    pub fn key_press_event(&self, event: &mut KeyEvent) {
        handle_tab_key_press(event);
    }
}

/// Addon category matching `AddonsModel::Type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AddonType {
    #[default]
    None = 0,
    Skin2 = 1,
    PlaylistParser = 2,
    ServiceDiscovery = 3,
    Interface = 4,
    Meta = 5,
    Extension = 6,
}

impl AddonType {
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "All",
            Self::Skin2 => "Skins",
            Self::PlaylistParser => "Playlist parsers",
            Self::ServiceDiscovery => "Service Discovery",
            Self::Interface => "Interfaces",
            Self::Meta => "Art and meta fetchers",
            Self::Extension => "Extensions",
        }
    }

    pub const fn tooltip(self) -> &'static str {
        match self {
            Self::None => "Interface Settings",
            Self::Skin2 => "Skins customize player's appearance. You can activate them through preferences.",
            Self::PlaylistParser => "Playlist parsers add new capabilities to read internet streams or extract meta data.",
            Self::ServiceDiscovery => "Service discoveries adds new sources to your play queue such as web radios, video websites, ...",
            Self::Interface => "",
            Self::Meta => "Retrieves extra info and art for play queue items",
            Self::Extension => "Extensions brings various enhancements. Check descriptions for more details",
        }
    }

    pub const fn icon_path(self) -> &'static str {
        match self {
            Self::None => ":/addons/default.svg",
            Self::Skin2 => ":/addons/skins.svg",
            Self::PlaylistParser => ":/addons/playlist.svg",
            Self::ServiceDiscovery => ":/addons/sd.svg",
            Self::Interface => ":/addons/interface.svg",
            Self::Meta => ":/addons/meta.svg",
            Self::Extension => ":/addons/extension.svg",
        }
    }

    pub const fn badge_color(self) -> Color {
        match self {
            Self::None => Color::INVALID,
            Self::Skin2 => Color::rgb(0x8E, 0x44, 0xAD),
            Self::PlaylistParser => Color::rgb(0x29, 0x80, 0xB9),
            Self::ServiceDiscovery => Color::rgb(0x16, 0xA0, 0x85),
            Self::Interface => Color::rgb(0xD3, 0x54, 0x00),
            Self::Meta => Color::rgb(0xC0, 0x39, 0x2B),
            Self::Extension => Color::rgb(0x27, 0xAE, 0x60),
        }
    }
}

/// Addon installation state matching `AddonsModel::State`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AddonState {
    #[default]
    None = 0,
    Installed = 1,
    Installing = 2,
    Uninstalling = 3,
}

/// Single addon entry exposed by `AddonsModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct AddonItem {
    pub name: String,
    pub summary: String,
    pub description: String,
    pub addon_type: AddonType,
    pub state: AddonState,
    pub version: String,
    pub author: String,
    pub score: i32,
    pub download_count: i32,
    pub manageable: bool,
    pub link: String,
    pub filenames: Vec<String>,
    pub icon: Pixmap,
}

impl Default for AddonItem {
    fn default() -> Self {
        Self {
            name: String::new(),
            summary: String::new(),
            description: String::new(),
            addon_type: AddonType::None,
            state: AddonState::None,
            version: String::new(),
            author: String::new(),
            score: 0,
            download_count: 0,
            manageable: true,
            link: String::new(),
            filenames: Vec::new(),
            icon: Pixmap::from_resource(DEFAULT_EXTENSION_ICON, 48, 48),
        }
    }
}

/// Addons list model consumed by `AddonsTab`, `AddonItemDelegate`, and `AddonInfoDialogModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct AddonsModel {
    pub items: Vec<AddonItem>,
    pub type_filter: AddonType,
    pub state_filter: AddonState,
    pub search_pattern: String,
    pub loading: bool,
    pub max_score: i32,
    pub loaded_external_urls: Vec<String>,
    pub default_repo_syncs: u32,
}

impl Default for AddonsModel {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            type_filter: AddonType::None,
            state_filter: AddonState::None,
            search_pattern: String::new(),
            loading: false,
            max_score: 5,
            loaded_external_urls: Vec::new(),
            default_repo_syncs: 0,
        }
    }
}

impl AddonsModel {
    pub fn set_type_filter(&mut self, addon_type: AddonType) {
        self.type_filter = addon_type;
    }

    pub fn set_state_filter(&mut self, state: AddonState) {
        self.state_filter = state;
    }

    pub fn set_search_pattern(&mut self, pattern: impl Into<String>) {
        self.search_pattern = pattern.into();
    }

    pub fn load_from_default_repository(&mut self) {
        self.loading = true;
        self.default_repo_syncs = self.default_repo_syncs.saturating_add(1);
    }

    pub fn finish_loading(&mut self) {
        self.loading = false;
    }

    pub fn load_from_external_repository(&mut self, url: impl Into<String>) {
        self.loaded_external_urls.push(url.into());
    }

    /// Returns filtered indices matching `type_filter`, `state_filter`, and `search_pattern`.
    pub fn filtered_indices(&self) -> Vec<usize> {
        let needle = self.search_pattern.to_lowercase();
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                let type_ok =
                    self.type_filter == AddonType::None || item.addon_type == self.type_filter;
                let state_ok =
                    self.state_filter == AddonState::None || item.state == self.state_filter;
                let search_ok = needle.is_empty()
                    || item.name.to_lowercase().contains(&needle)
                    || item.summary.to_lowercase().contains(&needle)
                    || item.description.to_lowercase().contains(&needle);
                type_ok && state_ok && search_ok
            })
            .map(|(idx, _)| idx)
            .collect()
    }

    pub fn row_count(&self) -> usize {
        self.filtered_indices().len()
    }

    pub fn item_at(&self, filtered_row: usize) -> Option<&AddonItem> {
        let idx = *self.filtered_indices().get(filtered_row)?;
        self.items.get(idx)
    }

    pub fn set_item_state(&mut self, filtered_row: usize, state: AddonState) -> bool {
        let Some(idx) = self.filtered_indices().get(filtered_row).copied() else {
            return false;
        };
        if let Some(item) = self.items.get_mut(idx) {
            item.state = state;
            true
        } else {
            false
        }
    }
}

/// Spinner animation state (`PixmapAnimator`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpinnerAnimator {
    pub frames: [&'static str; 4],
    pub size: Size,
    pub running: bool,
    pub current_frame: usize,
}

impl Default for SpinnerAnimator {
    fn default() -> Self {
        Self {
            frames: SPINNER_FRAMES,
            size: Size::new(SPINNER_SIZE, SPINNER_SIZE),
            running: false,
            current_frame: 0,
        }
    }
}

impl SpinnerAnimator {
    pub fn start(&mut self) {
        self.running = true;
    }

    pub fn stop(&mut self) {
        self.running = false;
    }

    pub fn current_pixmap(&self) -> Pixmap {
        Pixmap::from_resource(
            self.frames[self.current_frame % self.frames.len()],
            self.size.width,
            self.size.height,
        )
    }
}

/// Animation helper tracking the row currently installing/uninstalling (`DelegateAnimationHelper`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DelegateAnimationHelper {
    pub running: bool,
    pub active_row: Option<usize>,
}

/// Inline editor widget state created by `AddonItemDelegate::createEditor`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AddonEditorState {
    pub info_button_text: &'static str,
    pub install_button_text: Option<&'static str>,
    pub state: AddonState,
    pub committed: bool,
    pub closed: bool,
}

impl AddonEditorState {
    /// Creates an editor widget state matching `AddonItemDelegate::createEditor`.
    pub fn for_addon(item: &AddonItem) -> Self {
        let install_button_text = if item.manageable {
            if item.state == AddonState::Installed {
                Some("&Uninstall")
            } else {
                Some("&Install")
            }
        } else {
            None
        };
        Self {
            info_button_text: "More information...",
            install_button_text,
            state: item.state,
            committed: false,
            closed: false,
        }
    }

    /// Toggles state on click (`AddonItemDelegate::editButtonClicked`).
    pub fn edit_button_clicked(&mut self) {
        self.state = if self.state == AddonState::Installed {
            AddonState::Uninstalling
        } else {
            AddonState::Installing
        };
        self.committed = true;
        self.closed = true;
    }
}

/// Delegate for rendering and editing rows in `AddonsTab` (`AddonItemDelegate`).
#[derive(Debug, Clone, PartialEq)]
pub struct AddonItemDelegate {
    pub margins: Margins,
    pub animator: Option<DelegateAnimationHelper>,
    pub progressbar_rect: Option<Rect>,
}

impl Default for AddonItemDelegate {
    fn default() -> Self {
        Self {
            margins: DEFAULT_ITEM_MARGINS,
            animator: None,
            progressbar_rect: None,
        }
    }
}

impl AddonItemDelegate {
    pub fn set_animator(&mut self, animator: DelegateAnimationHelper) {
        self.animator = Some(animator);
    }

    pub fn init_style_option(&self, option: &mut StyleOptionViewItem) {
        option.decoration_size = Size::new(
            (option.rect.height - (self.margins.left + self.margins.right)).max(0),
            (option.rect.height - (self.margins.top + self.margins.bottom)).max(0),
        );
    }

    pub fn size_hint(&self, font_height: i32, valid: bool) -> Size {
        if valid {
            Size::new(
                200,
                4 * font_height + self.margins.top + self.margins.bottom,
            )
        } else {
            Size::default()
        }
    }

    /// Computes editor widget geometry (`AddonItemDelegate::updateEditorGeometry`).
    pub fn update_editor_geometry(option_rect: Rect, editor_size: Size) -> Rect {
        Rect::new(
            option_rect.right() - editor_size.width,
            option_rect.top() + (option_rect.height - editor_size.height),
            editor_size.width,
            editor_size.height,
        )
    }

    /// Emits paint commands matching `AddonItemDelegate::paint`.
    pub fn paint(
        &mut self,
        option: &StyleOptionViewItem,
        model: &AddonsModel,
        filtered_row: usize,
        metrics: &dyn FontMetrics,
        commands: &mut Vec<PaintCommand>,
    ) {
        let Some(item) = model.item_at(filtered_row) else {
            return;
        };

        let bg_color = item.addon_type.badge_color();
        if bg_color.is_valid() {
            commands.push(PaintCommand::Save);
            let corner = (((option.rect.width as f32) * 0.05) as i32).min(30).max(0);
            let br = option.rect.bottom_right();
            commands.push(PaintCommand::FillRectGradient {
                rect: option.rect,
                start: Point::new(option.rect.right() - corner, option.rect.bottom() - corner),
                end: br,
                start_color: Color::TRANSPARENT,
                end_color: bg_color,
            });
            commands.push(PaintCommand::Restore);
        }

        let mut newopt = option.clone();
        self.init_style_option(&mut newopt);

        common_paint(
            &newopt,
            self.margins,
            &item.icon,
            &item.name,
            &item.summary,
            commands,
        );

        commands.push(PaintCommand::Save);
        commands.push(PaintCommand::SetRenderHint(RenderHint::TextAntialiasing));

        if item.state == AddonState::Installed {
            commands.push(PaintCommand::Save);
            commands.push(PaintCommand::SetRenderHint(RenderHint::Antialiasing));
            let badge_size = metrics.text_size("Installed");
            let mut status_rect = Rect::new(0, 0, badge_size.width, badge_size.height);
            status_rect = status_rect.translated(
                newopt.rect.width - status_rect.width,
                newopt.rect.top() + status_rect.height,
            );
            status_rect = status_rect.adjusted(
                -INSTALLED_BADGE_MARGINS.left - INSTALLED_BADGE_MARGINS.right,
                0,
                0,
                INSTALLED_BADGE_MARGINS.top + INSTALLED_BADGE_MARGINS.bottom,
            );
            commands.push(PaintCommand::FillRoundedRect {
                rect: status_rect,
                x_radius: 2.0,
                y_radius: 2.0,
                color: Color::GREEN.darker(125),
            });
            commands.push(PaintCommand::SetPen(Color::WHITE));
            commands.push(PaintCommand::DrawText {
                rect: status_rect.adjusted(
                    INSTALLED_BADGE_MARGINS.left,
                    INSTALLED_BADGE_MARGINS.top,
                    -INSTALLED_BADGE_MARGINS.right,
                    -INSTALLED_BADGE_MARGINS.bottom,
                ),
                alignment: Alignment::Left,
                text: "Installed".to_string(),
            });
            commands.push(PaintCommand::Restore);
        }

        if newopt.selected {
            commands.push(PaintCommand::SetPen(newopt.highlighted_text_color));
        }

        let mut text_rect = newopt.rect.adjusted(
            2 * self.margins.left + self.margins.right + newopt.decoration_size.width,
            self.margins.top,
            -self.margins.right,
            -self.margins.bottom - newopt.font_height,
        );
        text_rect = text_rect.translated(0, newopt.font_height * 2);

        if !item.version.is_empty() {
            commands.push(PaintCommand::DrawText {
                rect: text_rect,
                alignment: Alignment::Left,
                text: format!("Version {}", item.version),
            });
        }

        text_rect = text_rect.translated(0, newopt.font_height);

        let mut score_icon_width = 0;
        if item.score > 0 {
            let icon_h = newopt.font_height.max(1);
            let icon_w = icon_h * SCORE_ICON_WIDTH_SCALE;
            score_icon_width = icon_w;
            let max_score = model.max_score.max(1) as f32;
            let fill_w = (((item.score as f32) / max_score) * (icon_w as f32))
                .clamp(0.0, icon_w as f32) as i32;
            let score_icon = Pixmap::from_resource(SCORE_ICON_PATH, icon_w, icon_h);
            commands.push(PaintCommand::SetCompositionMode(CompositionMode::SourceIn));
            commands.push(PaintCommand::FillRect {
                rect: Rect::new(fill_w, 0, (icon_w - fill_w).max(0), icon_h),
                color: newopt.dark_color,
            });
            commands.push(PaintCommand::SetCompositionMode(CompositionMode::SourceOver));
            commands.push(PaintCommand::DrawPixmap {
                pos: text_rect.top_left(),
                pixmap: score_icon,
            });
        }

        if item.download_count > 0 {
            commands.push(PaintCommand::DrawText {
                rect: text_rect.translated(score_icon_width + self.margins.left, 0),
                alignment: Alignment::Left,
                text: format!("{} downloads", item.download_count),
            });
        }

        commands.push(PaintCommand::Restore);

        if let Some(anim) = &mut self.animator {
            if anim.running
                && anim.active_row == Some(filtered_row)
                && item.state != AddonState::Installing
                && item.state != AddonState::Uninstalling
            {
                anim.running = false;
            }

            if item.state == AddonState::Installing || item.state == AddonState::Uninstalling {
                commands.push(PaintCommand::Save);
                commands.push(PaintCommand::SetCompositionMode(CompositionMode::SourceOver));
                commands.push(PaintCommand::FillRect {
                    rect: newopt.rect,
                    color: Color::rgba(255, 255, 255, 128),
                });
                anim.active_row = Some(filtered_row);
                anim.running = true;
                let adj_w = newopt.rect.width / 4;
                let adj_h = newopt.rect.height / 4;
                self.progressbar_rect = Some(newopt.rect.adjusted(adj_w, adj_h, -adj_w, -adj_h));
                commands.push(PaintCommand::Restore);
            }
        }
    }
}

/// Built "More information..." dialog model for an addon (`AddonInfoDialog`).
#[derive(Debug, Clone, PartialEq)]
pub struct AddonInfoDialogModel {
    pub window_title: String,
    pub modal: bool,
    pub icon: Pixmap,
    pub icon_size: Size,
    pub title: String,
    pub title_font: Font,
    pub html_content: String,
    pub source_url: Option<String>,
    pub files: Vec<String>,
    pub min_size: Size,
}

impl AddonInfoDialogModel {
    pub fn from_item(item: &AddonItem) -> Self {
        let mut html = format!("<b>Type:</b> {}<br/>\n", item.addon_type.label());
        if !item.version.is_empty() {
            html.push_str(&format!("<b>Version:</b> {}<br/>\n", item.version));
        }
        if !item.author.is_empty() {
            html.push_str(&format!("<b>Author:</b> {}<br/>\n", item.author));
        }
        html.push_str(&format!("{}<br/>\n", item.summary));
        if !item.description.is_empty() {
            let desc_html = item.description.replace('\n', "<br/>");
            html.push_str(&format!("<hr/>\n{desc_html}"));
        }

        let base_font = Font::default();
        let title_font = Font {
            bold: true,
            point_size: base_font.point_size * 1.3,
        };

        Self {
            window_title: format!("About {}", item.name),
            modal: true,
            icon: item.icon.scaled(ADDON_INFO_ICON_SIZE, true),
            icon_size: ADDON_INFO_ICON_SIZE,
            title: item.name.clone(),
            title_font,
            html_content: html,
            source_url: (!item.link.is_empty()).then(|| item.link.clone()),
            files: item.filenames.clone(),
            min_size: ADDON_INFO_MIN_SIZE,
        }
    }
}

/// Switch stack index in `AddonsTab` (`ONLYLOCALADDONS`, `WITHONLINEADDONS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum AddonSwitchPage {
    #[default]
    OnlyLocalAddons = 0,
    WithOnlineAddons = 1,
}

/// Category button descriptor on the left pane of `AddonsTab`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AddonCategoryButton {
    pub addon_type: AddonType,
    pub label: &'static str,
    pub tooltip: &'static str,
    pub icon_path: &'static str,
    pub checked: bool,
}

/// Drag-and-drop or paint event handled by `AddonsTab::eventFilter`.
#[derive(Debug, Clone, PartialEq)]
pub enum AddonsViewportEvent {
    Paint { viewport_rect: Rect },
    DragEnter { is_copy_action: bool, urls: Vec<String> },
    DragMove { is_copy_action: bool },
    Drop { is_copy_action: bool, urls: Vec<String> },
    Other,
}

/// Addons Manager tab (`AddonsTab`).
#[derive(Debug, Clone, PartialEq)]
pub struct AddonsTab {
    pub b_localdone: bool,
    pub categories: Vec<AddonCategoryButton>,
    pub switch_page: AddonSwitchPage,
    pub installed_only: bool,
    pub selected_row: Option<usize>,
    pub model: AddonsModel,
    pub delegate: AddonItemDelegate,
    pub spinner: SpinnerAnimator,
}

impl Default for AddonsTab {
    fn default() -> Self {
        Self::new()
    }
}

impl AddonsTab {
    /// Initializes `AddonsTab` with the 7 upstream category buttons and local-addons switcher.
    pub fn new() -> Self {
        let types = [
            AddonType::None,
            AddonType::Skin2,
            AddonType::PlaylistParser,
            AddonType::ServiceDiscovery,
            AddonType::Interface,
            AddonType::Meta,
            AddonType::Extension,
        ];
        let categories = types
            .into_iter()
            .map(|t| AddonCategoryButton {
                addon_type: t,
                label: t.label(),
                tooltip: t.tooltip(),
                icon_path: t.icon_path(),
                checked: t == AddonType::None,
            })
            .collect();

        let mut delegate = AddonItemDelegate::default();
        delegate.set_animator(DelegateAnimationHelper::default());

        Self {
            b_localdone: false,
            categories,
            switch_page: AddonSwitchPage::OnlyLocalAddons,
            installed_only: false,
            selected_row: None,
            model: AddonsModel::default(),
            delegate,
            spinner: SpinnerAnimator::default(),
        }
    }

    pub fn select_category(&mut self, addon_type: AddonType) {
        for btn in &mut self.categories {
            btn.checked = btn.addon_type == addon_type;
        }
        self.model.set_type_filter(addon_type);
    }

    /// Mirrors `AddonsTab::installChecked`.
    pub fn install_checked(&mut self, checked: bool) {
        self.installed_only = checked;
        if checked {
            self.model.set_state_filter(AddonState::Installed);
        } else {
            self.model.set_state_filter(AddonState::None);
        }
    }

    /// Mirrors `AddonsTab::reposync`.
    pub fn reposync(&mut self) {
        self.switch_page = AddonSwitchPage::WithOnlineAddons;
        self.spinner.start();
        self.model.load_from_default_repository();
    }

    /// Stops spinner when `AddonsModel::loadingChanged` emits `loading == false`.
    pub fn on_loading_finished(&mut self) {
        self.model.finish_loading();
        if !self.model.loading {
            self.spinner.stop();
        }
    }

    /// Mirrors `AddonsTab::moreInformation`.
    pub fn more_information(&self) -> Option<AddonInfoDialogModel> {
        let row = self.selected_row?;
        let item = self.model.item_at(row)?;
        Some(AddonInfoDialogModel::from_item(item))
    }

    /// Mirrors `AddonsTab::eventFilter` on the `addonsView` viewport.
    pub fn event_filter(
        &mut self,
        event: &AddonsViewportEvent,
        metrics: &dyn FontMetrics,
        commands: &mut Vec<PaintCommand>,
    ) -> bool {
        match event {
            AddonsViewportEvent::Paint { viewport_rect } => {
                if self.spinner.running {
                    let spinner_pix = self.spinner.current_pixmap();
                    let center = viewport_rect.center();
                    commands.push(PaintCommand::DrawPixmap {
                        pos: Point::new(
                            center.x - spinner_pix.width / 2,
                            center.y - spinner_pix.height / 2,
                        ),
                        pixmap: spinner_pix.clone(),
                    });
                    let text = "Retrieving addons...";
                    let text_size = metrics.text_size(text);
                    commands.push(PaintCommand::DrawTextAt {
                        pos: Point::new(
                            center.x - text_size.width / 2,
                            center.y + spinner_pix.height,
                        ),
                        text: text.to_string(),
                    });
                } else if self.model.row_count() == 0 {
                    let text = "No addons found";
                    let text_size = metrics.text_size(text);
                    let center = viewport_rect.center();
                    commands.push(PaintCommand::DrawTextAt {
                        pos: Point::new(
                            center.x - text_size.width / 2,
                            center.y - text_size.height / 2,
                        ),
                        text: text.to_string(),
                    });
                }
                false
            }
            AddonsViewportEvent::DragEnter {
                is_copy_action,
                urls,
            } => {
                if !*is_copy_action || urls.len() != 1 {
                    return false;
                }
                let url = &urls[0];
                url.starts_with("file://") && url.ends_with(".vlp")
            }
            AddonsViewportEvent::DragMove { is_copy_action } => *is_copy_action,
            AddonsViewportEvent::Drop {
                is_copy_action,
                urls,
            } => {
                if !*is_copy_action {
                    return false;
                }
                if let Some(first) = urls.first() {
                    self.model.load_from_external_repository(first.clone());
                }
                true
            }
            AddonsViewportEvent::Other => false,
        }
    }

    pub fn key_press_event(&self, event: &mut KeyEvent) {
        handle_tab_key_press(event);
    }
}

/// Top-level "Plugins and extensions" dialog (`PluginDialog`).
#[derive(Debug, Clone)]
pub struct PluginDialog {
    pub window_title: &'static str,
    pub window_role: &'static str,
    pub tab_titles: [&'static str; 3],
    pub active_tab: usize,
    pub addons_tab: AddonsTab,
    pub extension_tab: ExtensionTab,
    pub plugin_tab: PluginTab,
    pub geometry: WidgetGeometry,
    pub open: bool,
}

impl PluginDialog {
    pub fn new(modules: &[ModuleDescriptor], extensions_mgr: &mut ExtensionsManager) -> Self {
        Self {
            window_title: PLUGIN_DIALOG_TITLE,
            window_role: PLUGIN_DIALOG_ROLE,
            tab_titles: ["Addons Manager", "Active Extensions", "Plugins"],
            active_tab: 0,
            addons_tab: AddonsTab::new(),
            extension_tab: ExtensionTab::new(extensions_mgr),
            plugin_tab: PluginTab::new(modules, false),
            geometry: WidgetGeometry {
                size: PLUGIN_DIALOG_DEFAULT_SIZE,
                pos: Point::default(),
            },
            open: true,
        }
    }

    pub fn close(&mut self) {
        self.open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_tab_fill_sort_and_search() {
        let modules = vec![
            ModuleDescriptor::new("Empty cap", "", 50),
            ModuleDescriptor::new("Zeta Decoder", "video decoder", 100),
            ModuleDescriptor::new("Alpha Decoder", "video decoder", 300),
            ModuleDescriptor::new("PulseAudio", "audio output", 200),
        ];
        let mut tab = PluginTab::new(&modules, false);
        assert_eq!(tab.tree_plugins.len(), 3);
        // Sorted by Capability ascending, tie-breaking on Name ascending.
        assert_eq!(tab.tree_plugins[0].text(PluginColumn::Name), "PulseAudio");
        assert_eq!(tab.tree_plugins[1].text(PluginColumn::Name), "Alpha Decoder");
        assert_eq!(tab.tree_plugins[2].text(PluginColumn::Name), "Zeta Decoder");

        tab.sort_by_column(PluginColumn::Score, SortOrder::DescendingOrder);
        assert_eq!(tab.tree_plugins[0].text(PluginColumn::Name), "Alpha Decoder");
        assert_eq!(tab.tree_plugins[2].text(PluginColumn::Name), "Zeta Decoder");

        tab.search("AUDIO");
        let visible = tab.visible_items();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].text(PluginColumn::Name), "PulseAudio");
    }

    #[test]
    fn extension_copy_fallbacks_and_pixmap_loader() {
        // Minimal valid 2x3 PNG signature + IHDR chunk.
        let mut png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
        png.extend_from_slice(&2u32.to_be_bytes());
        png.extend_from_slice(&3u32.to_be_bytes());

        let ext = ExtensionInfo {
            name: "subtitles.lua".to_string(),
            title: "SubFetcher".to_string(),
            description: String::new(),
            short_description: "Fetch subtitles".to_string(),
            author: "VideoLAN".to_string(),
            version: "1.2".to_string(),
            url: "https://www.videolan.org".to_string(),
            icon_data: Some(png),
        };
        let copy = ExtensionCopy::from_extension(&ext);
        assert_eq!(copy.description, "Fetch subtitles");
        assert_eq!(copy.shortdesc, "Fetch subtitles");
        let pix = copy.data(ExtensionRole::DecorationRole);
        assert_eq!(pix.as_pixmap().map(|p| (p.width, p.height)), Some((2, 3)));

        assert!(load_pixmap_from_data(Some(b"not-an-image")).is_none());
        assert!(load_pixmap_from_data(None).is_none());
    }

    #[test]
    fn addons_tab_drag_drop_spinner_and_editor_transitions() {
        let mut tab = AddonsTab::new();
        assert_eq!(tab.categories.len(), 7);
        assert!(tab.categories[0].checked);

        // Reject invalid drop URLs, accept single .vlp file URL.
        assert!(!tab.event_filter(
            &AddonsViewportEvent::DragEnter {
                is_copy_action: true,
                urls: vec!["https://example.com/test.vlp".to_string()],
            },
            &FixedFontMetrics::default(),
            &mut Vec::new(),
        ));
        assert!(tab.event_filter(
            &AddonsViewportEvent::DragEnter {
                is_copy_action: true,
                urls: vec!["file:///tmp/addon.vlp".to_string()],
            },
            &FixedFontMetrics::default(),
            &mut Vec::new(),
        ));
        assert!(tab.event_filter(
            &AddonsViewportEvent::Drop {
                is_copy_action: true,
                urls: vec!["file:///tmp/addon.vlp".to_string()],
            },
            &FixedFontMetrics::default(),
            &mut Vec::new(),
        ));
        assert_eq!(tab.model.loaded_external_urls, vec!["file:///tmp/addon.vlp"]);

        tab.reposync();
        assert_eq!(tab.switch_page, AddonSwitchPage::WithOnlineAddons);
        assert!(tab.spinner.running);

        let mut cmds = Vec::new();
        tab.event_filter(
            &AddonsViewportEvent::Paint {
                viewport_rect: Rect::new(0, 0, 400, 300),
            },
            &FixedFontMetrics::default(),
            &mut cmds,
        );
        assert!(cmds.iter().any(|c| matches!(c, PaintCommand::DrawTextAt { text, .. } if text == "Retrieving addons...")));

        tab.on_loading_finished();
        assert!(!tab.spinner.running);

        let item = AddonItem {
            name: "Dark Skin".to_string(),
            addon_type: AddonType::Skin2,
            state: AddonState::Installed,
            score: 4,
            download_count: 42,
            ..AddonItem::default()
        };
        let mut editor = AddonEditorState::for_addon(&item);
        assert_eq!(editor.install_button_text, Some("&Uninstall"));
        editor.edit_button_clicked();
        assert_eq!(editor.state, AddonState::Uninstalling);
        assert!(editor.committed && editor.closed);
    }

    #[test]
    fn key_events_and_info_dialogs() {
        let tab = PluginTab::default();
        let mut ev_enter = KeyEvent::new(KeyCode::Return);
        tab.key_press_event(&mut ev_enter);
        assert!(ev_enter.accepted);

        let mut ev_esc = KeyEvent::new(KeyCode::Escape);
        tab.key_press_event(&mut ev_esc);
        assert!(!ev_esc.accepted);

        let item = AddonItem {
            name: "Lyrics Finder".to_string(),
            addon_type: AddonType::Extension,
            version: "0.9".to_string(),
            author: "Alice".to_string(),
            summary: "Shows lyrics".to_string(),
            description: "Line 1\nLine 2".to_string(),
            link: "https://example.org".to_string(),
            filenames: vec!["lyrics.lua".to_string()],
            ..AddonItem::default()
        };
        let dlg = AddonInfoDialogModel::from_item(&item);
        assert_eq!(dlg.window_title, "About Lyrics Finder");
        assert!(dlg.html_content.contains("<b>Type:</b> Extensions<br/>"));
        assert!(dlg.html_content.contains("Line 1<br/>Line 2"));
        assert_eq!(dlg.min_size, ADDON_INFO_MIN_SIZE);
    }
}
