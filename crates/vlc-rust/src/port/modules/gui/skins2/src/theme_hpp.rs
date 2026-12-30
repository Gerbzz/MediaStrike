//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/theme.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/src/theme.hpp` (VideoLAN VLC media player)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::collections::BTreeMap;

use crate::prelude::*;

/// Resize anchor direction used by [`WindowManager`] when restoring a saved layout.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ResizeDirection {
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

/// Minimal skin interface context corresponding to `SkinObject` / `intf_thread_t*`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkinIntf {
    pub name: String,
    pub config_raw: Option<String>,
    pub logs: Vec<String>,
}

impl SkinIntf {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            config_raw: None,
            logs: Vec::new(),
        }
    }

    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(msg.into());
    }
}

/// Bitmap resource stored in a [`Theme`] (`GenericBitmap`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GenericBitmap {
    pub id: String,
    pub width: i32,
    pub height: i32,
    pub nb_frames: u32,
    pub fps: u32,
}

impl GenericBitmap {
    pub fn new(id: impl Into<String>, width: i32, height: i32) -> Self {
        Self {
            id: id.into(),
            width,
            height,
            nb_frames: 1,
            fps: 0,
        }
    }
}

/// Font resource stored in a [`Theme`] (`GenericFont`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GenericFont {
    pub id: String,
    pub name: String,
    pub size: u32,
}

impl GenericFont {
    pub fn new(id: impl Into<String>, name: impl Into<String>, size: u32) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            size,
        }
    }
}

/// Popup menu stored in a [`Theme`] (`Popup`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Popup {
    pub id: String,
    pub items: Vec<String>,
}

impl Popup {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
        }
    }
}

/// Layout geometry stored in a [`Theme`] (`GenericLayout`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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
            min_width: 0,
            max_width: i32::MAX,
            min_height: 0,
            max_height: i32::MAX,
        }
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width.clamp(self.min_width, self.max_width.max(self.min_width));
        self.height = height.clamp(self.min_height, self.max_height.max(self.min_height));
    }
}

/// Top-level skin window (`TopWindow`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TopWindow {
    pub id: String,
    pub left: i32,
    pub top: i32,
    pub visible: bool,
    pub active_layout_id: String,
}

impl TopWindow {
    pub fn new(id: impl Into<String>, active_layout_id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            left: 0,
            top: 0,
            visible: false,
            active_layout_id: active_layout_id.into(),
        }
    }

    pub fn left(&self) -> i32 {
        self.left
    }

    pub fn top(&self) -> i32 {
        self.top
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn active_layout_id(&self) -> &str {
        &self.active_layout_id
    }
}

/// Generic skin control (`CtrlGeneric`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CtrlGeneric {
    pub id: String,
    pub visible: bool,
    pub enabled: bool,
    pub help_text: String,
}

impl CtrlGeneric {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            visible: true,
            enabled: true,
            help_text: String::new(),
        }
    }
}

/// Control/panel position descriptor (`Position`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub width: i32,
    pub height: i32,
}

impl Position {
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            right: left.saturating_add(width),
            bottom: top.saturating_add(height),
            width,
            height,
        }
    }
}

/// Generic skin command (`CmdGeneric`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CmdGeneric {
    pub name: String,
    pub description: String,
}

impl CmdGeneric {
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
        }
    }
}

/// Bezier curve definition (`Bezier`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bezier {
    pub control_points: Vec<(f32, f32)>,
}

impl Bezier {
    pub fn new(control_points: Vec<(f32, f32)>) -> Self {
        Self { control_points }
    }
}

/// Named skin variable (`Variable`).
#[derive(Debug, Clone, PartialEq)]
pub struct Variable {
    pub name: String,
    pub value: VlcValue,
}

impl Variable {
    pub fn new(name: impl Into<String>, value: VlcValue) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }
}

/// Window manager coordinating window layout changes, moves, resizes, and visibility.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowManager {
    pub resizing_layout: Option<String>,
    pub resize_direction: Option<ResizeDirection>,
    pub moving_window: Option<String>,
    pub show_all_requested: Option<bool>,
}

impl WindowManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_active_layout(
        &mut self,
        win: &mut TopWindow,
        layout: &GenericLayout,
    ) {
        win.active_layout_id = layout.id.clone();
    }

    pub fn start_resize(&mut self, layout: &GenericLayout, dir: ResizeDirection) {
        self.resizing_layout = Some(layout.id.clone());
        self.resize_direction = Some(dir);
    }

    pub fn resize(&mut self, layout: &mut GenericLayout, width: i32, height: i32) {
        if self.resizing_layout.as_deref() == Some(layout.id.as_str()) {
            layout.resize(width, height);
        }
    }

    pub fn stop_resize(&mut self) {
        self.resizing_layout = None;
        self.resize_direction = None;
    }

    pub fn start_move(&mut self, win: &TopWindow) {
        self.moving_window = Some(win.id.clone());
    }

    pub fn move_window(&mut self, win: &mut TopWindow, x: i32, y: i32) {
        if self.moving_window.as_deref() == Some(win.id.as_str()) {
            win.left = x;
            win.top = y;
        }
    }

    pub fn stop_move(&mut self) {
        self.moving_window = None;
    }

    pub fn show(&mut self, win: &mut TopWindow) {
        win.visible = true;
    }

    pub fn hide(&mut self, win: &mut TopWindow) {
        win.visible = false;
    }

    pub fn show_all(&mut self, windows: &mut IdMap<TopWindow>, startup: bool) {
        self.show_all_requested = Some(startup);
        for (_, win) in windows.iter_mut() {
            win.visible = true;
        }
    }
}

/// Ordered ID-indexed container mirroring `Theme::IDmap<T>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdMap<T> {
    inner: BTreeMap<String, T>,
}

impl<T> Default for IdMap<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> IdMap<T> {
    pub fn new() -> Self {
        Self {
            inner: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, id: impl Into<String>, value: T) -> Option<T> {
        self.inner.insert(id.into(), value)
    }

    pub fn remove(&mut self, id: &str) -> Option<T> {
        self.inner.remove(id)
    }

    pub fn contains_key(&self, id: &str) -> bool {
        self.inner.contains_key(id)
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub fn clear(&mut self) {
        self.inner.clear();
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &T)> {
        self.inner.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&String, &mut T)> {
        self.inner.iter_mut()
    }

    /// Look up an exact object ID (`IDmap::find_object`).
    pub fn find_object(&self, id: &str) -> Option<&T> {
        self.inner.get(id)
    }

    /// Mutable lookup by exact object ID.
    pub fn find_object_mut(&mut self, id: &str) -> Option<&mut T> {
        self.inner.get_mut(id)
    }

    /// Look up an ID list of the form `"id1;id2;id3"` and return the first matching object
    /// (`IDmap::find_first_object`).
    pub fn find_first_object(&self, id: &str) -> Option<&T> {
        let mut right = id;
        loop {
            match right.find(';') {
                Some(pos) => {
                    let left = &right[..pos];
                    if let Some(obj) = self.find_object(left) {
                        return Some(obj);
                    }
                    let rest = &right[pos + 1..];
                    right = rest.trim_start_matches([' ', '\t', ';']);
                    if right.is_empty() {
                        return None;
                    }
                }
                None => return self.find_object(right),
            }
        }
    }
}

/// Saved window/layout entry mirroring `Theme::save_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveEntry {
    pub win_id: String,
    pub layout_id: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub visible: bool,
}

/// Class storing the data of the current theme (`Theme`).
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    intf: SkinIntf,
    bitmaps: IdMap<GenericBitmap>,
    fonts: IdMap<GenericFont>,
    popups: IdMap<Popup>,
    windows: IdMap<TopWindow>,
    layouts: IdMap<GenericLayout>,
    controls: IdMap<CtrlGeneric>,
    positions: IdMap<Position>,
    commands: Vec<CmdGeneric>,
    curves: Vec<Bezier>,
    vars: Vec<Variable>,
    saved: Vec<SaveEntry>,
    window_manager: WindowManager,
}

impl Theme {
    /// Construct a new empty [`Theme`] bound to `intf`.
    pub fn new(intf: SkinIntf) -> Self {
        Self {
            intf,
            bitmaps: IdMap::new(),
            fonts: IdMap::new(),
            popups: IdMap::new(),
            windows: IdMap::new(),
            layouts: IdMap::new(),
            controls: IdMap::new(),
            positions: IdMap::new(),
            commands: Vec::new(),
            curves: Vec::new(),
            vars: Vec::new(),
            saved: Vec::new(),
            window_manager: WindowManager::new(),
        }
    }

    pub fn intf(&self) -> &SkinIntf {
        &self.intf
    }

    pub fn intf_mut(&mut self) -> &mut SkinIntf {
        &mut self.intf
    }

    /// Load theme configuration from `intf.config_raw` and apply it, or show all windows on error.
    pub fn load_config(&mut self) {
        self.intf.msg_dbg("loading theme configuration");
        let cfg = self.intf.config_raw.clone();
        let ok = match cfg.as_deref() {
            Some(s) if !s.is_empty() => self.read_config_str(s).is_ok(),
            _ => false,
        };
        if ok {
            self.apply_config();
        } else {
            self.window_manager.show_all(&mut self.windows, true);
        }
    }

    /// Read and validate serialized `skins2-config` from `intf.config_raw`.
    pub fn read_config(&mut self) -> VlcResult<()> {
        let cfg = self
            .intf
            .config_raw
            .clone()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| VlcError::Generic("missing skins2-config".to_string()))?;
        self.read_config_str(&cfg)
    }

    /// Parse serialized `skins2-config` text into `saved` entries.
    pub fn read_config_str(&mut self, config: &str) -> VlcResult<()> {
        self.intf.msg_dbg("reading theme configuration");
        self.saved.clear();

        if config.trim().is_empty() {
            return Err(VlcError::Generic("empty skins2-config".to_string()));
        }

        let mut rest = config.trim_start();
        let mut something_visible = false;

        while !rest.is_empty() {
            let entry = match parse_save_entry(rest) {
                Ok((parsed, next)) => {
                    rest = next.trim_start();
                    parsed
                }
                Err(err) => {
                    self.intf.msg_dbg(format!("invalid config: {config}"));
                    self.saved.clear();
                    return Err(err);
                }
            };

            if !self.windows.contains_key(&entry.win_id)
                || !self.layouts.contains_key(&entry.layout_id)
            {
                self.intf.msg_dbg(format!("invalid config: {config}"));
                self.saved.clear();
                return Err(VlcError::NotFound(format!(
                    "unknown window '{}' or layout '{}'",
                    entry.win_id, entry.layout_id
                )));
            }

            if entry.visible {
                something_visible = true;
            }
            self.saved.push(entry);
        }

        if !something_visible {
            self.intf.msg_dbg(format!("invalid config: {config}"));
            self.saved.clear();
            return Err(VlcError::Generic(
                "no visible window in skins2-config".to_string(),
            ));
        }

        Ok(())
    }

    /// Serialize current window/layout geometry and visibility into `skins2-config` format.
    pub fn save_config(&mut self) -> String {
        self.intf.msg_dbg("saving theme configuration");
        let mut out = String::new();

        for (win_id, win) in self.windows.iter() {
            let layout_id = if self.layouts.contains_key(win.active_layout_id()) {
                win.active_layout_id()
            } else {
                ""
            };
            let (w, h) = self
                .layouts
                .find_object(layout_id)
                .map_or((0, 0), |l| (l.width(), l.height()));
            let vis = i32::from(win.is_visible());

            out.push_str(&format!(
                "[\"{}\" \"{}\" {} {} {} {} {}]",
                win_id, layout_id, win.left(), win.top(), w, h, vis
            ));
        }

        self.intf.config_raw = Some(out.clone());
        out
    }

    /// Apply previously parsed `saved` entries to windows, layouts, and `WindowManager`.
    pub fn apply_config(&mut self) {
        self.intf.msg_dbg("Apply saved configuration");
        let saved = self.saved.clone();

        for entry in &saved {
            let Some(win) = self.windows.find_object_mut(&entry.win_id) else {
                continue;
            };
            let Some(layout) = self.layouts.find_object_mut(&entry.layout_id) else {
                continue;
            };

            self.window_manager.set_active_layout(win, layout);
            if layout.width() != entry.width || layout.height() != entry.height {
                self.window_manager
                    .start_resize(layout, ResizeDirection::SouthEast);
                self.window_manager
                    .resize(layout, entry.width, entry.height);
                self.window_manager.stop_resize();
            }

            self.window_manager.start_move(win);
            self.window_manager.move_window(win, entry.x, entry.y);
            self.window_manager.stop_move();
        }

        for entry in &saved {
            if entry.visible {
                if let Some(win) = self.windows.find_object_mut(&entry.win_id) {
                    self.window_manager.show(win);
                }
            }
        }
    }

    pub fn get_bitmap_by_id(&self, id: &str) -> Option<&GenericBitmap> {
        self.bitmaps.find_first_object(id)
    }

    pub fn get_font_by_id(&self, id: &str) -> Option<&GenericFont> {
        self.fonts.find_first_object(id)
    }

    pub fn get_popup_by_id(&self, id: &str) -> Option<&Popup> {
        self.popups.find_object(id)
    }

    pub fn get_window_by_id(&self, id: &str) -> Option<&TopWindow> {
        self.windows.find_object(id)
    }

    pub fn get_layout_by_id(&self, id: &str) -> Option<&GenericLayout> {
        self.layouts.find_object(id)
    }

    pub fn get_control_by_id(&self, id: &str) -> Option<&CtrlGeneric> {
        self.controls.find_object(id)
    }

    pub fn get_position_by_id(&self, id: &str) -> Option<&Position> {
        self.positions.find_object(id)
    }

    pub fn get_window_manager(&self) -> &WindowManager {
        &self.window_manager
    }

    pub fn get_window_manager_mut(&mut self) -> &mut WindowManager {
        &mut self.window_manager
    }

    pub fn add_bitmap(&mut self, id: impl Into<String>, bitmap: GenericBitmap) {
        self.bitmaps.insert(id, bitmap);
    }

    pub fn add_font(&mut self, id: impl Into<String>, font: GenericFont) {
        self.fonts.insert(id, font);
    }

    pub fn add_popup(&mut self, id: impl Into<String>, popup: Popup) {
        self.popups.insert(id, popup);
    }

    pub fn add_window(&mut self, id: impl Into<String>, window: TopWindow) {
        self.windows.insert(id, window);
    }

    pub fn add_layout(&mut self, id: impl Into<String>, layout: GenericLayout) {
        self.layouts.insert(id, layout);
    }

    pub fn add_control(&mut self, id: impl Into<String>, control: CtrlGeneric) {
        self.controls.insert(id, control);
    }

    pub fn add_position(&mut self, id: impl Into<String>, position: Position) {
        self.positions.insert(id, position);
    }

    pub fn add_command(&mut self, command: CmdGeneric) {
        self.commands.push(command);
    }

    pub fn add_curve(&mut self, curve: Bezier) {
        self.curves.push(curve);
    }

    pub fn add_var(&mut self, var: Variable) {
        self.vars.push(var);
    }

    pub fn bitmaps(&self) -> &IdMap<GenericBitmap> {
        &self.bitmaps
    }

    pub fn fonts(&self) -> &IdMap<GenericFont> {
        &self.fonts
    }

    pub fn popups(&self) -> &IdMap<Popup> {
        &self.popups
    }

    pub fn windows(&self) -> &IdMap<TopWindow> {
        &self.windows
    }

    pub fn layouts(&self) -> &IdMap<GenericLayout> {
        &self.layouts
    }

    pub fn controls(&self) -> &IdMap<CtrlGeneric> {
        &self.controls
    }

    pub fn positions(&self) -> &IdMap<Position> {
        &self.positions
    }

    pub fn commands(&self) -> &[CmdGeneric] {
        &self.commands
    }

    pub fn curves(&self) -> &[Bezier] {
        &self.curves
    }

    pub fn vars(&self) -> &[Variable] {
        &self.vars
    }

    pub fn saved(&self) -> &[SaveEntry] {
        &self.saved
    }

    /// Release stored theme objects in upstream destructor order (`~Theme`).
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
}

impl Drop for Theme {
    fn drop(&mut self) {
        self.clear();
    }
}

fn parse_quoted_str(input: &str) -> VlcResult<(&str, &str)> {
    let s = input.trim_start();
    let after_open = s
        .strip_prefix('"')
        .ok_or_else(|| VlcError::InvalidArg("expected opening quote".to_string()))?;
    let end = after_open
        .find('"')
        .ok_or_else(|| VlcError::InvalidArg("expected closing quote".to_string()))?;
    Ok((&after_open[..end], &after_open[end + 1..]))
}

fn parse_next_i32(input: &str) -> VlcResult<(i32, &str)> {
    let s = input.trim_start();
    let end = s
        .find(|c: char| c.is_ascii_whitespace() || c == ']')
        .unwrap_or(s.len());
    if end == 0 {
        return Err(VlcError::InvalidArg("expected integer".to_string()));
    }
    let val = s[..end]
        .parse::<i32>()
        .map_err(|e| VlcError::InvalidArg(format!("invalid integer '{}': {e}", &s[..end])))?;
    Ok((val, &s[end..]))
}

fn parse_save_entry(input: &str) -> VlcResult<(SaveEntry, &str)> {
    let s = input
        .trim_start()
        .strip_prefix('[')
        .ok_or_else(|| VlcError::InvalidArg("expected '['".to_string()))?;
    let (win_id, s) = parse_quoted_str(s)?;
    let (layout_id, s) = parse_quoted_str(s)?;
    let (x, s) = parse_next_i32(s)?;
    let (y, s) = parse_next_i32(s)?;
    let (width, s) = parse_next_i32(s)?;
    let (height, s) = parse_next_i32(s)?;
    let (visible, s) = parse_next_i32(s)?;
    let rest = s
        .trim_start()
        .strip_prefix(']')
        .ok_or_else(|| VlcError::InvalidArg("expected ']'".to_string()))?;

    Ok((
        SaveEntry {
            win_id: win_id.to_string(),
            layout_id: layout_id.to_string(),
            x,
            y,
            width,
            height,
            visible: visible != 0,
        },
        rest,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_theme() -> Theme {
        let mut theme = Theme::new(SkinIntf::new("test-skins2"));
        theme.add_bitmap("bmp_main", GenericBitmap::new("bmp_main", 320, 240));
        theme.add_bitmap("bmp_alt", GenericBitmap::new("bmp_alt", 640, 480));
        theme.add_font("font_default", GenericFont::new("font_default", "Sans", 12));
        theme.add_popup("pop_ctx", Popup::new("pop_ctx"));
        theme.add_layout("lay_compact", GenericLayout::new("lay_compact", 300, 120));
        theme.add_layout("lay_full", GenericLayout::new("lay_full", 800, 600));
        theme.add_window("win_main", TopWindow::new("win_main", "lay_compact"));
        theme.add_window("win_playlist", TopWindow::new("win_playlist", "lay_full"));
        theme.add_control("btn_play", CtrlGeneric::new("btn_play"));
        theme.add_position("pos_play", Position::new(10, 20, 32, 32));
        theme
    }

    #[test]
    fn id_map_find_object_and_semicolon_fallback() {
        let theme = sample_theme();

        assert_eq!(theme.get_bitmap_by_id("bmp_main").map(|b| b.width), Some(320));
        assert_eq!(
            theme
                .get_bitmap_by_id("missing_bmp; \t; bmp_alt; bmp_main")
                .map(|b| b.id.as_str()),
            Some("bmp_alt")
        );
        assert_eq!(
            theme
                .get_font_by_id("missing_font;font_default")
                .map(|f| f.size),
            Some(12)
        );
        assert!(theme.get_bitmap_by_id("missing_a; missing_b;;").is_none());
        assert!(theme.get_popup_by_id("pop_ctx").is_some());
        assert!(theme.get_control_by_id("btn_play").is_some());
        assert_eq!(theme.get_position_by_id("pos_play").map(|p| p.right), Some(42));
    }

    #[test]
    fn config_save_read_and_apply_roundtrip() {
        let mut theme = sample_theme();

        {
            let mut other = theme.clone();
            let win = other.windows.find_object_mut("win_main").unwrap();
            win.left = 100;
            win.top = 150;
            win.visible = true;
            win.active_layout_id = "lay_full".to_string();
            other.layouts.find_object_mut("lay_full").unwrap().resize(1024, 768);
            let serialized = other.save_config();
            theme.intf_mut().config_raw = Some(serialized);
        }

        theme.load_config();
        assert_eq!(theme.saved().len(), 2);

        let main_win = theme.get_window_by_id("win_main").unwrap();
        assert_eq!(main_win.left(), 100);
        assert_eq!(main_win.top(), 150);
        assert!(main_win.is_visible());
        assert_eq!(main_win.active_layout_id(), "lay_full");

        let full_layout = theme.get_layout_by_id("lay_full").unwrap();
        assert_eq!((full_layout.width(), full_layout.height()), (1024, 768));

        let playlist_win = theme.get_window_by_id("win_playlist").unwrap();
        assert!(!playlist_win.is_visible());
    }

    #[test]
    fn invalid_or_all_hidden_config_falls_back_to_show_all() {
        let mut theme = sample_theme();

        // All windows hidden is rejected per upstream Theme::readConfig.
        let hidden_only = r#"["win_main" "lay_compact" 0 0 300 120 0]["win_playlist" "lay_full" 10 10 800 600 0]"#;
        assert!(theme.read_config_str(hidden_only).is_err());
        assert!(theme.saved().is_empty());

        // Unknown layout causes load_config to show all windows.
        theme.intf_mut().config_raw = Some(r#"["win_main" "no_such_layout" 0 0 100 100 1]"#.to_string());
        theme.load_config();
        assert!(theme.get_window_by_id("win_main").unwrap().is_visible());
        assert!(theme.get_window_by_id("win_playlist").unwrap().is_visible());
        assert_eq!(theme.get_window_manager().show_all_requested, Some(true));
    }

    #[test]
    fn clear_releases_all_theme_collections() {
        let mut theme = sample_theme();
        theme.add_command(CmdGeneric::new("play", "Start playback"));
        theme.add_curve(Bezier::new(vec![(0.0, 0.0), (1.0, 1.0)]));
        theme.add_var(Variable::new("volume", VlcValue::Float(0.75)));

        theme.clear();
        assert!(theme.bitmaps().is_empty());
        assert!(theme.fonts().is_empty());
        assert!(theme.windows().is_empty());
        assert!(theme.layouts().is_empty());
        assert!(theme.controls().is_empty());
        assert!(theme.commands().is_empty());
        assert!(theme.curves().is_empty());
        assert!(theme.vars().is_empty());
    }
}
