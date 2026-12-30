//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/theme.cpp`
//! (with declarations from `modules/gui/skins2/src/theme.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - Licensed under GPL-2.0-or-later / LGPL-2.1-or-later per VideoLAN VLC upstream.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::prelude::*;

/// VLC configuration key storing serialized skins2 window/layout state.
pub const SKINS2_CONFIG_KEY: &str = "skins2-config";

/// Resize anchor/direction matching `WindowManager::Direction_t` (`kResizeSE`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ResizeDirection {
    None,
    N,
    S,
    E,
    W,
    NE,
    NW,
    SE,
    SW,
}

/// Ordered ID-keyed object registry mirroring `Theme::IDmap<T>` (`std::map<std::string, T>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdMap<T> {
    entries: BTreeMap<String, T>,
}

impl<T> Default for IdMap<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> IdMap<T> {
    /// Creates an empty `IdMap`.
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    /// Inserts or replaces an object under `id`.
    pub fn insert(&mut self, id: impl Into<String>, value: T) -> Option<T> {
        self.entries.insert(id.into(), value)
    }

    /// Finds an object by exact ID (`IDmap::find_object`).
    pub fn find_object(&self, id: &str) -> Option<&T> {
        self.entries.get(id)
    }

    /// Finds a mutable object by exact ID.
    pub fn find_object_mut(&mut self, id: &str) -> Option<&mut T> {
        self.entries.get_mut(id)
    }

    /// Takes an ID of the form `"id1;id2;id3"` and returns the object
    /// corresponding to the first valid ID, or `None` if no ID matches
    /// (`Theme::IDmap<T>::find_first_object`).
    pub fn find_first_object(&self, id: &str) -> Option<&T> {
        let mut right_part = id;
        loop {
            match right_part.find(';') {
                Some(pos) => {
                    let left_part = &right_part[..pos];
                    if let Some(obj) = self.find_object(left_part) {
                        return Some(obj);
                    }
                    let trimmed = right_part[pos..].trim_start_matches([' ', '\t', ';']);
                    if trimmed.is_empty() {
                        return None;
                    }
                    right_part = trimmed;
                }
                None => return self.find_object(right_part),
            }
        }
    }

    /// Removes all entries from the map.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns the number of entries in the map.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the map contains no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterates over `(id, value)` pairs in sorted ID order.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &T)> {
        self.entries.iter()
    }

    /// Iterates mutably over `(id, value)` pairs in sorted ID order.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&String, &mut T)> {
        self.entries.iter_mut()
    }
}

/// Bitmap descriptor stored in `Theme::m_bitmaps`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericBitmap {
    pub id: String,
    pub width: i32,
    pub height: i32,
}

impl GenericBitmap {
    pub fn new(id: impl Into<String>, width: i32, height: i32) -> Self {
        Self {
            id: id.into(),
            width,
            height,
        }
    }
}

/// Font descriptor stored in `Theme::m_fonts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericFont {
    pub id: String,
    pub size: i32,
}

impl GenericFont {
    pub fn new(id: impl Into<String>, size: i32) -> Self {
        Self {
            id: id.into(),
            size,
        }
    }
}

/// Popup menu descriptor stored in `Theme::m_popups`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Popup {
    pub id: String,
}

impl Popup {
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

/// Window layout descriptor stored in `Theme::m_layouts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericLayout {
    pub id: String,
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub max_width: i32,
    pub min_height: i32,
    pub max_height: i32,
}

impl GenericLayout {
    pub fn new(id: impl Into<String>, width: i32, height: i32) -> Self {
        Self {
            id: id.into(),
            width,
            height,
            min_width: -1,
            max_width: -1,
            min_height: -1,
            max_height: -1,
        }
    }

    pub fn get_width(&self) -> i32 {
        self.width
    }

    pub fn get_height(&self) -> i32 {
        self.height
    }
}

/// Top-level skin window stored in `Theme::m_windows`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopWindow {
    pub id: String,
    pub active_layout_id: String,
    pub left: i32,
    pub top: i32,
    pub visible: bool,
}

impl TopWindow {
    pub fn new(id: impl Into<String>, active_layout_id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            active_layout_id: active_layout_id.into(),
            left: 0,
            top: 0,
            visible: false,
        }
    }

    pub fn get_left(&self) -> i32 {
        self.left
    }

    pub fn get_top(&self) -> i32 {
        self.top
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn active_layout_id(&self) -> &str {
        &self.active_layout_id
    }
}

/// Generic skin control stored in `Theme::m_controls`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CtrlGeneric {
    pub id: String,
}

impl CtrlGeneric {
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

/// Panel position descriptor stored in `Theme::m_positions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub id: String,
    pub left: i32,
    pub top: i32,
}

impl Position {
    pub fn new(id: impl Into<String>, left: i32, top: i32) -> Self {
        Self {
            id: id.into(),
            left,
            top,
        }
    }
}

/// Generic command entry stored in `Theme::m_commands`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmdGeneric {
    pub name: String,
}

/// Bezier curve entry stored in `Theme::m_curves`.
#[derive(Debug, Clone, PartialEq)]
pub struct Bezier {
    pub points_x: Vec<f32>,
    pub points_y: Vec<f32>,
}

/// Dynamic variable entry stored in `Theme::m_vars`.
#[derive(Debug, Clone, PartialEq)]
pub struct Variable {
    pub name: String,
    pub value: VlcValue,
}

/// Saved per-window state parsed from or serialized to `skins2-config` (`Theme::save_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedWindowState {
    pub win_id: String,
    pub layout_id: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub visible: bool,
}

/// Manages window layout switching, moving, resizing, and visibility (`WindowManager`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowManager {
    active_resize_layout: Option<String>,
    active_resize_dir: ResizeDirection,
    active_move_window: Option<String>,
}

impl Default for ResizeDirection {
    fn default() -> Self {
        Self::None
    }
}

impl WindowManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Switches `win`'s active layout to `layout_id`.
    pub fn set_active_layout(&mut self, win: &mut TopWindow, layout_id: &str) {
        win.active_layout_id = layout_id.to_owned();
    }

    /// Begins a resize operation on `layout_id` in direction `dir`.
    pub fn start_resize(&mut self, layout_id: &str, dir: ResizeDirection) {
        self.active_resize_layout = Some(layout_id.to_owned());
        self.active_resize_dir = dir;
    }

    /// Applies new dimensions to `layout` during an active resize.
    pub fn resize(&mut self, layout: &mut GenericLayout, width: i32, height: i32) {
        if self.active_resize_layout.as_deref() == Some(layout.id.as_str()) {
            layout.width = width;
            layout.height = height;
        }
    }

    /// Ends the current resize operation.
    pub fn stop_resize(&mut self) {
        self.active_resize_layout = None;
        self.active_resize_dir = ResizeDirection::None;
    }

    /// Begins a move operation on `win_id`.
    pub fn start_move(&mut self, win_id: &str) {
        self.active_move_window = Some(win_id.to_owned());
    }

    /// Moves `win` to `(x, y)` during an active move.
    pub fn move_window(&mut self, win: &mut TopWindow, x: i32, y: i32) {
        if self.active_move_window.as_deref() == Some(win.id.as_str()) {
            win.left = x;
            win.top = y;
        }
    }

    /// Ends the current move operation.
    pub fn stop_move(&mut self) {
        self.active_move_window = None;
    }

    /// Shows `win`.
    pub fn show(&mut self, win: &mut TopWindow) {
        win.visible = true;
    }

    /// Shows or hides all windows in `windows` (`WindowManager::showAll`).
    pub fn show_all(&mut self, windows: &mut IdMap<TopWindow>, visible: bool) {
        for (_, win) in windows.iter_mut() {
            win.visible = visible;
        }
    }

    /// Returns the currently resizing layout ID and direction, if any.
    pub fn active_resize(&self) -> Option<(&str, ResizeDirection)> {
        self.active_resize_layout
            .as_deref()
            .map(|id| (id, self.active_resize_dir))
    }

    /// Returns the currently moving window ID, if any.
    pub fn active_move(&self) -> Option<&str> {
        self.active_move_window.as_deref()
    }
}

/// Class storing the data and saved layout configuration of the current skin theme (`Theme`).
#[derive(Debug, Clone, Default)]
pub struct Theme {
    pub bitmaps: IdMap<GenericBitmap>,
    pub fonts: IdMap<GenericFont>,
    pub popups: IdMap<Popup>,
    pub windows: IdMap<TopWindow>,
    pub layouts: IdMap<GenericLayout>,
    pub controls: IdMap<CtrlGeneric>,
    pub positions: IdMap<Position>,
    pub commands: Vec<CmdGeneric>,
    pub curves: Vec<Bezier>,
    pub vars: Vec<Variable>,
    pub saved: Vec<SavedWindowState>,
    pub window_manager: WindowManager,
    config_value: Option<String>,
}

impl Drop for Theme {
    fn drop(&mut self) {
        self.clear();
    }
}

impl Theme {
    /// Creates an empty `Theme`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Destroys owned theme objects in the upstream destruction order
    /// (`Theme::~Theme`).
    pub fn clear(&mut self) {
        self.layouts.clear();
        self.controls.clear();
        self.windows.clear();
        self.bitmaps.clear();
        self.fonts.clear();
        self.commands.clear();
        self.vars.clear();
        self.curves.clear();
        self.popups.clear();
        self.positions.clear();
        self.saved.clear();
    }

    /// Sets the raw `skins2-config` string (simulating VLC's config store).
    pub fn set_config(&mut self, config: Option<String>) {
        self.config_value = config;
    }

    /// Returns the current `skins2-config` string, if set.
    pub fn config(&self) -> Option<&str> {
        self.config_value.as_deref()
    }

    /// Loads and applies the saved theme configuration, or shows all windows if
    /// reading/validating the saved configuration fails (`Theme::loadConfig`).
    pub fn load_config(&mut self) {
        if self.read_config().is_ok() {
            self.apply_config();
        } else {
            self.window_manager.show_all(&mut self.windows, true);
        }
    }

    /// Applies the previously parsed `saved` window/layout states to the live
    /// windows and layouts via `window_manager` (`Theme::applyConfig`).
    pub fn apply_config(&mut self) {
        for entry in &self.saved {
            let Some(win) = self.windows.find_object_mut(&entry.win_id) else {
                continue;
            };
            let Some(layout) = self.layouts.find_object_mut(&entry.layout_id) else {
                continue;
            };

            // Restore the layout
            self.window_manager.set_active_layout(win, &entry.layout_id);
            if layout.get_width() != entry.width || layout.get_height() != entry.height {
                self.window_manager
                    .start_resize(&entry.layout_id, ResizeDirection::SE);
                self.window_manager
                    .resize(layout, entry.width, entry.height);
                self.window_manager.stop_resize();
            }

            // Move the window (which incidentally takes care of the anchoring)
            self.window_manager.start_move(&entry.win_id);
            self.window_manager.move_window(win, entry.x, entry.y);
            self.window_manager.stop_move();
        }

        for entry in &self.saved {
            if entry.visible {
                if let Some(win) = self.windows.find_object_mut(&entry.win_id) {
                    self.window_manager.show(win);
                }
            }
        }
    }

    /// Reads and validates the theme configuration from `self.config_value`
    /// (`Theme::readConfig`).
    pub fn read_config(&mut self) -> VlcResult<()> {
        let Some(raw) = self.config_value.clone() else {
            return Err(VlcError::Generic("missing skins2-config".to_owned()));
        };
        self.read_config_str(&raw)
    }

    /// Parses and validates a `skins2-config` string into `self.saved`.
    ///
    /// Expected format: one or more `[ "<winId>" "<layId>" x y width height visible ]`
    /// records, with at least one visible window (`visible != 0`).
    pub fn read_config_str(&mut self, raw: &str) -> VlcResult<()> {
        if raw.is_empty() {
            return Err(VlcError::Generic("empty skins2-config".to_owned()));
        }

        self.saved.clear();
        let mut cursor = ConfigCursor::new(raw);
        let mut something_visible = false;

        while !cursor.is_eof() {
            if !cursor.expect_char('[') {
                return self.invalid_config(raw);
            }
            let Some(win_id) = cursor.read_quoted() else {
                return self.invalid_config(raw);
            };
            let Some(lay_id) = cursor.read_quoted() else {
                return self.invalid_config(raw);
            };
            let Some(x) = cursor.read_i32() else {
                return self.invalid_config(raw);
            };
            let Some(y) = cursor.read_i32() else {
                return self.invalid_config(raw);
            };
            let Some(width) = cursor.read_i32() else {
                return self.invalid_config(raw);
            };
            let Some(height) = cursor.read_i32() else {
                return self.invalid_config(raw);
            };
            let Some(visible) = cursor.read_i32() else {
                return self.invalid_config(raw);
            };
            if !cursor.expect_char(']') {
                return self.invalid_config(raw);
            }
            cursor.skip_ws();

            // Try to find the window and the layout
            if self.windows.find_object(&win_id).is_none()
                || self.layouts.find_object(&lay_id).is_none()
            {
                return self.invalid_config(raw);
            }

            let is_visible = visible != 0;
            self.saved.push(SavedWindowState {
                win_id,
                layout_id: lay_id,
                x,
                y,
                width,
                height,
                visible: is_visible,
            });

            if is_visible {
                something_visible = true;
            }
        }

        if !something_visible {
            return self.invalid_config(raw);
        }

        Ok(())
    }

    fn invalid_config(&mut self, raw: &str) -> VlcResult<()> {
        self.saved.clear();
        Err(VlcError::InvalidArg(format!("invalid config: {raw}")))
    }

    /// Serializes the current window and layout state into `skins2-config` format,
    /// stores it in `self.config_value`, and returns it (`Theme::saveConfig`).
    pub fn save_config(&mut self) -> String {
        let mut out = String::new();
        for (win_id, win) in self.windows.iter() {
            let (layout_id, width, height) =
                if let Some(layout) = self.layouts.find_object(&win.active_layout_id) {
                    (win.active_layout_id.as_str(), layout.get_width(), layout.get_height())
                } else {
                    ("", 0, 0)
                };

            let _ = write!(
                out,
                "[\"{}\" \"{}\" {} {} {} {} {}]",
                win_id,
                layout_id,
                win.get_left(),
                win.get_top(),
                width,
                height,
                if win.is_visible() { 1 } else { 0 },
            );
        }

        self.config_value = Some(out.clone());
        out
    }

    /// Looks up the first matching bitmap for a semicolon-delimited ID list (`Theme::getBitmapById`).
    pub fn get_bitmap_by_id(&self, id: &str) -> Option<&GenericBitmap> {
        self.bitmaps.find_first_object(id)
    }

    /// Looks up the first matching font for a semicolon-delimited ID list (`Theme::getFontById`).
    pub fn get_font_by_id(&self, id: &str) -> Option<&GenericFont> {
        self.fonts.find_first_object(id)
    }

    /// Looks up a popup by exact ID (`Theme::getPopupById`).
    pub fn get_popup_by_id(&self, id: &str) -> Option<&Popup> {
        self.popups.find_object(id)
    }

    /// Looks up a window by exact ID (`Theme::getWindowById`).
    pub fn get_window_by_id(&self, id: &str) -> Option<&TopWindow> {
        self.windows.find_object(id)
    }

    /// Looks up a layout by exact ID (`Theme::getLayoutById`).
    pub fn get_layout_by_id(&self, id: &str) -> Option<&GenericLayout> {
        self.layouts.find_object(id)
    }

    /// Looks up a control by exact ID (`Theme::getControlById`).
    pub fn get_control_by_id(&self, id: &str) -> Option<&CtrlGeneric> {
        self.controls.find_object(id)
    }

    /// Looks up a panel position by exact ID (`Theme::getPositionById`).
    pub fn get_position_by_id(&self, id: &str) -> Option<&Position> {
        self.positions.find_object(id)
    }
}

/// Small non-allocating parser cursor mirroring `std::istringstream` token
/// extraction used in `Theme::readConfig`.
struct ConfigCursor<'a> {
    rest: &'a str,
}

impl<'a> ConfigCursor<'a> {
    fn new(input: &'a str) -> Self {
        Self { rest: input }
    }

    fn is_eof(&self) -> bool {
        self.rest.is_empty()
    }

    fn skip_ws(&mut self) {
        self.rest = self.rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
    }

    fn expect_char(&mut self, expected: char) -> bool {
        self.skip_ws();
        if let Some(after) = self.rest.strip_prefix(expected) {
            self.rest = after;
            true
        } else {
            false
        }
    }

    fn read_quoted(&mut self) -> Option<String> {
        self.skip_ws();
        let after_open = self.rest.strip_prefix('"')?;
        let close_idx = after_open.find('"')?;
        let value = &after_open[..close_idx];
        // Match C++ `inStream.get(buf, '"')` which fails on empty quoted strings.
        if value.is_empty() {
            return None;
        }
        self.rest = &after_open[close_idx + 1..];
        Some(value.to_owned())
    }

    fn read_i32(&mut self) -> Option<i32> {
        self.skip_ws();
        let bytes = self.rest.as_bytes();
        if bytes.is_empty() {
            return None;
        }
        let mut idx = 0;
        if bytes[idx] == b'+' || bytes[idx] == b'-' {
            idx += 1;
        }
        let digit_start = idx;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            idx += 1;
        }
        if idx == digit_start {
            return None;
        }
        let parsed = self.rest[..idx].parse::<i32>().ok()?;
        self.rest = &self.rest[idx..];
        Some(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_theme() -> Theme {
        let mut theme = Theme::new();
        theme
            .layouts
            .insert("main_lay", GenericLayout::new("main_lay", 400, 200));
        theme
            .layouts
            .insert("compact_lay", GenericLayout::new("compact_lay", 250, 80));
        theme
            .layouts
            .insert("pl_lay", GenericLayout::new("pl_lay", 300, 220));

        theme
            .windows
            .insert("main", TopWindow::new("main", "main_lay"));
        theme
            .windows
            .insert("playlist", TopWindow::new("playlist", "pl_lay"));

        theme
            .bitmaps
            .insert("bg_png", GenericBitmap::new("bg_png", 400, 200));
        theme
            .fonts
            .insert("default_font", GenericFont::new("default_font", 12));
        theme
    }

    #[test]
    fn test_find_first_object_semicolon_fallback() {
        let theme = sample_theme();
        assert_eq!(
            theme
                .get_bitmap_by_id("missing1; ; \tbg_png;fallback")
                .map(|b| b.id.as_str()),
            Some("bg_png")
        );
        assert_eq!(
            theme
                .get_font_by_id("default_font;other")
                .map(|f| f.id.as_str()),
            Some("default_font")
        );
        assert!(theme.get_bitmap_by_id("nope1;nope2;").is_none());
    }

    #[test]
    fn test_save_and_load_config_roundtrip() {
        let mut theme = sample_theme();
        {
            let main = theme.windows.find_object_mut("main").unwrap();
            main.left = 120;
            main.top = 45;
            main.active_layout_id = "compact_lay".to_owned();
            main.visible = true;
        }
        {
            let pl = theme.windows.find_object_mut("playlist").unwrap();
            pl.left = -10;
            pl.top = 260;
            pl.visible = false;
        }

        let serialized = theme.save_config();
        assert_eq!(
            serialized,
            "[\"main\" \"compact_lay\" 120 45 250 80 1][\"playlist\" \"pl_lay\" -10 260 300 220 0]"
        );

        let mut restored = sample_theme();
        restored.set_config(Some(serialized));
        restored.load_config();

        let main = restored.get_window_by_id("main").unwrap();
        assert_eq!(main.active_layout_id(), "compact_lay");
        assert_eq!((main.get_left(), main.get_top()), (120, 45));
        assert!(main.is_visible());

        let pl = restored.get_window_by_id("playlist").unwrap();
        assert_eq!((pl.get_left(), pl.get_top()), (-10, 260));
        assert!(!pl.is_visible());
    }

    #[test]
    fn test_apply_config_resizes_layout_when_dimensions_differ() {
        let mut theme = sample_theme();
        theme.set_config(Some(
            "[\"main\" \"main_lay\" 10 20 640 480 1]".to_owned(),
        ));
        theme.load_config();

        let layout = theme.get_layout_by_id("main_lay").unwrap();
        assert_eq!((layout.get_width(), layout.get_height()), (640, 480));
        let main = theme.get_window_by_id("main").unwrap();
        assert_eq!((main.get_left(), main.get_top()), (10, 20));
        assert!(main.is_visible());
    }

    #[test]
    fn test_invalid_config_falls_back_to_show_all() {
        let mut theme = sample_theme();
        // All windows invisible -> rejected by readConfig, falls back to showAll(true).
        theme.set_config(Some(
            "[\"main\" \"main_lay\" 0 0 400 200 0]".to_owned(),
        ));
        assert!(theme.read_config().is_err());
        assert!(theme.saved.is_empty());

        theme.load_config();
        assert!(theme.get_window_by_id("main").unwrap().is_visible());
        assert!(theme.get_window_by_id("playlist").unwrap().is_visible());

        // Unknown window or malformed syntax must also fail and clear saved entries.
        assert!(
            theme
                .read_config_str("[\"unknown\" \"main_lay\" 0 0 100 100 1]")
                .is_err()
        );
        assert!(theme.read_config_str("[\"main\" \"main_lay\" 0 0]").is_err());
        assert!(theme.saved.is_empty());
    }
}
