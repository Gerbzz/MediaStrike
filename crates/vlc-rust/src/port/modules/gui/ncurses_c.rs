//! Pure-Rust port of `videolan/vlc` `modules/gui/ncurses.c`
//! (with preset tables from `modules/audio_filter/equalizer_presets.h`
//! and disc-eject helper contract from `modules/gui/eject.c`).
//!
//! Upstream provenance:
//! - `modules/gui/ncurses.c`: Copyright © 2001-2011 the VideoLAN team,
//!   licensed under GPL-2.0-or-later.
//! - `modules/audio_filter/equalizer_presets.h`: Copyright (C) 2004 VLC authors
//!   and VideoLAN, licensed under LGPL-2.1-or-later.
//! - `modules/gui/eject.c`: Copyright (C) 2001-2011 the VideoLAN team,
//!   licensed under GPL-2.0-or-later.

use std::cmp::Ordering;
use std::collections::VecDeque;
use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Module descriptor metadata mirroring `vlc_module_begin()` in `ncurses.c`.
pub const MODULE_SHORTNAME: &str = "Ncurses";
pub const MODULE_DESCRIPTION: &str = "Ncurses interface";
pub const MODULE_CAPABILITY: &str = "interface";
pub const MODULE_SCORE: i32 = 10;
pub const MODULE_SHORTCUT: &str = "curses";
pub const PACKAGE_VERSION: &str = "4.0.0-rust";

pub const OPT_BROWSE_DIR: &str = "browse-dir";
pub const OPT_NCURSES_COLORS: &str = "ncurses-colors";
pub const OPT_NCURSES_THEME: &str = "ncurses-theme";

pub const BROWSE_TEXT: &str = "Filebrowser starting point";
pub const BROWSE_LONGTEXT: &str = "This option allows you to specify the directory the ncurses filebrowser will show you initially.";

/// Equalizer constants from `modules/audio_filter/equalizer_presets.h`.
pub const EQZ_BANDS_MAX: usize = 10;
pub const NB_PRESETS: usize = 18;

pub const F_VLC_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    60.0, 170.0, 310.0, 600.0, 1000.0, 3000.0, 6000.0, 12000.0, 14000.0, 16000.0,
];

pub const PRESET_LIST: [&str; NB_PRESETS] = [
    "flat",
    "classical",
    "club",
    "dance",
    "fullbass",
    "fullbasstreble",
    "fulltreble",
    "headphones",
    "largehall",
    "live",
    "party",
    "pop",
    "reggae",
    "rock",
    "ska",
    "soft",
    "softrock",
    "techno",
];

pub const PRESET_LIST_TEXT: [&str; NB_PRESETS] = [
    "Flat",
    "Classical",
    "Club",
    "Dance",
    "Full bass",
    "Full bass and treble",
    "Full treble",
    "Headphones",
    "Large Hall",
    "Live",
    "Party",
    "Pop",
    "Reggae",
    "Rock",
    "Ska",
    "Soft",
    "Soft rock",
    "Techno",
];

/// Message ring buffer capacity (`msgs[50]` in `intf_sys_t`).
pub const MSG_RING_SIZE: usize = 50;

/// Active UI box modes (`BOX_*` enum in `ncurses.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum BoxType {
    None = 0,
    Help = 1,
    Info = 2,
    Log = 3,
    #[default]
    Playlist = 4,
    Search = 5,
    Open = 6,
    Browse = 7,
    FSearch = 8,
    Meta = 9,
    Stats = 10,
    Equalizer = 11,
    Presets = 12,
}

impl BoxType {
    /// Box border title matching `box_title[][19]` in `ncurses.c`.
    pub const fn title(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Help => " Help ",
            Self::Info => " Information ",
            Self::Log => " Messages ",
            Self::Playlist | Self::Search | Self::Open => " Playlist ",
            Self::Browse | Self::FSearch => " Browse ",
            Self::Meta => " Meta-information ",
            Self::Stats => " Stats ",
            Self::Equalizer => " Equalizer ",
            Self::Presets => " Presets ",
        }
    }

    pub const fn is_edit_box(self) -> bool {
        matches!(self, Self::Search | Self::Open | Self::FSearch)
    }
}

/// Standard 8 terminal palette color indices (`COLOR_BLACK..COLOR_WHITE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum ColorId {
    Black = 0,
    Red = 1,
    Green = 2,
    Yellow = 3,
    Blue = 4,
    Magenta = 5,
    Cyan = 6,
    White = 7,
}

pub const COLOR_NAMES: [&str; 8] = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
];

impl ColorId {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "black" => Some(Self::Black),
            "red" => Some(Self::Red),
            "green" => Some(Self::Green),
            "yellow" => Some(Self::Yellow),
            "blue" => Some(Self::Blue),
            "magenta" => Some(Self::Magenta),
            "cyan" => Some(Self::Cyan),
            "white" => Some(Self::White),
            _ => None,
        }
    }

    pub const fn as_name(self) -> &'static str {
        COLOR_NAMES[self as usize]
    }
}

/// UI color pair slots (`C_*` enum in `ncurses.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(usize)]
pub enum ColorElement {
    Default = 0,
    Title = 1,
    Box = 2,
    Status = 3,
    Info = 4,
    Error = 5,
    Warning = 6,
    Debug = 7,
    Category = 8,
    Folder = 9,
    Progress = 10,
    Bands = 11,
    Playlist = 12,
}

pub const ELEMENT_NAMES: [&str; 12] = [
    "",
    "title",
    "box",
    "status",
    "info",
    "error",
    "warning",
    "debug",
    "category",
    "folder",
    "progress",
    "bands",
];

impl ColorElement {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "title" => Some(Self::Title),
            "box" => Some(Self::Box),
            "status" => Some(Self::Status),
            "info" => Some(Self::Info),
            "error" => Some(Self::Error),
            "warning" => Some(Self::Warning),
            "debug" => Some(Self::Debug),
            "category" => Some(Self::Category),
            "folder" => Some(Self::Folder),
            "progress" => Some(Self::Progress),
            "bands" => Some(Self::Bands),
            _ => None,
        }
    }
}

/// Foreground / background color pair.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ColorPair {
    pub fg: ColorId,
    pub bg: ColorId,
}

/// Default color pairs mirroring `default_color_pairs[]` in `ncurses.c`.
pub const DEFAULT_COLOR_PAIRS: [ColorPair; 15] = [
    // C_DEFAULT (unused slot 0)
    ColorPair {
        fg: ColorId::White,
        bg: ColorId::Black,
    },
    // C_TITLE
    ColorPair {
        fg: ColorId::Yellow,
        bg: ColorId::Black,
    },
    // C_BOX
    ColorPair {
        fg: ColorId::Cyan,
        bg: ColorId::Black,
    },
    // C_STATUS
    ColorPair {
        fg: ColorId::Blue,
        bg: ColorId::Black,
    },
    // C_INFO
    ColorPair {
        fg: ColorId::Black,
        bg: ColorId::White,
    },
    // C_ERROR
    ColorPair {
        fg: ColorId::Red,
        bg: ColorId::Black,
    },
    // C_WARNING
    ColorPair {
        fg: ColorId::Yellow,
        bg: ColorId::Black,
    },
    // C_DEBUG
    ColorPair {
        fg: ColorId::White,
        bg: ColorId::Black,
    },
    // C_CATEGORY
    ColorPair {
        fg: ColorId::Magenta,
        bg: ColorId::Black,
    },
    // C_FOLDER
    ColorPair {
        fg: ColorId::Red,
        bg: ColorId::Black,
    },
    // C_PROGRESS
    ColorPair {
        fg: ColorId::White,
        bg: ColorId::White,
    },
    // C_BANDS
    ColorPair {
        fg: ColorId::Cyan,
        bg: ColorId::White,
    },
    // C_PLAYLIST + 0..=2 (Jamaican playlist colors)
    ColorPair {
        fg: ColorId::Green,
        bg: ColorId::Black,
    },
    ColorPair {
        fg: ColorId::Yellow,
        bg: ColorId::Black,
    },
    ColorPair {
        fg: ColorId::Red,
        bg: ColorId::Black,
    },
];

/// RGB color triplet scaled to ncurses `0..=1000` range (`struct short_color`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ShortColor {
    pub r: i16,
    pub g: i16,
    pub b: i16,
}

impl ShortColor {
    /// Default orange override applied to `COLOR_YELLOW` in `load_colors_config()`.
    pub const ORANGE_YELLOW: Self = Self {
        r: 960,
        g: 500,
        b: 0,
    };

    /// Convert 24-bit RGB (`0xRRGGBB`) to ncurses `0..=1000` components.
    pub const fn from_rgb24(rgb: u32) -> Self {
        let r = (((rgb >> 16) & 0xFF) * 1000 / 255) as i16;
        let g = (((rgb >> 8) & 0xFF) * 1000 / 255) as i16;
        let b = ((rgb & 0xFF) * 1000 / 255) as i16;
        Self { r, g, b }
    }
}

/// Active theme configuration parsed from `ncurses-colors` and `ncurses-theme`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeConfig {
    pub pairs: Vec<ColorPair>,
    pub playlist_colors: usize,
    pub custom_colors: [Option<ShortColor>; 8],
}

impl Default for ThemeConfig {
    fn default() -> Self {
        let mut custom_colors = [None; 8];
        custom_colors[ColorId::Yellow as usize] = Some(ShortColor::ORANGE_YELLOW);
        Self {
            pairs: DEFAULT_COLOR_PAIRS.to_vec(),
            playlist_colors: 3,
            custom_colors,
        }
    }
}

/// Parse a `fg:bg` color pair string (matching `parse_color_pair`).
pub fn parse_color_pair(token: &str) -> VlcResult<ColorPair> {
    let mut parts = token.trim().split(':');
    let fg_str = parts
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| VlcError::InvalidArg(format!("Invalid color pair '{token}', expected 'fg:bg'")))?;
    let bg_str = parts
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| VlcError::InvalidArg(format!("Invalid color pair '{token}', expected 'fg:bg'")))?;
    if parts.next().is_some() {
        return Err(VlcError::InvalidArg(format!(
            "Invalid color pair '{token}', expected 'fg:bg'"
        )));
    }

    let fg = ColorId::from_name(fg_str)
        .ok_or_else(|| VlcError::InvalidArg(format!("Unknown foreground color '{fg_str}'")))?;
    let bg = ColorId::from_name(bg_str)
        .ok_or_else(|| VlcError::InvalidArg(format!("Unknown background color '{bg_str}'")))?;
    Ok(ColorPair { fg, bg })
}

/// Parse `ncurses-colors` option string, e.g. `"yellow=FF8000,cyan=00E5CC"`.
pub fn parse_colors_config(input: &str) -> VlcResult<Vec<(ColorId, ShortColor)>> {
    let mut overrides = Vec::new();
    for entry in input.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (name, val) = entry
            .split_once('=')
            .ok_or_else(|| VlcError::InvalidArg(format!("Couldn't load color value for '{entry}'")))?;
        let name = name.trim();
        let val = val.trim().trim_start_matches("0x").trim_start_matches("0X");
        let color = u32::from_str_radix(val, 16)
            .map_err(|_| VlcError::InvalidArg(format!("Invalid color value {val}")))?;
        let color_id = ColorId::from_name(name)
            .ok_or_else(|| VlcError::InvalidArg(format!("Invalid color name {name}")))?;
        overrides.push((color_id, ShortColor::from_rgb24(color)));
    }
    Ok(overrides)
}

/// Parse `ncurses-theme` option string into a [`ThemeConfig`], matching `load_pairs_config()`.
pub fn parse_theme_config(input: &str, max_color_pairs: usize) -> VlcResult<ThemeConfig> {
    let mut theme = ThemeConfig::default();
    let max_pairs = max_color_pairs.max(ColorElement::Playlist as usize + 3);

    for entry in input.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (name, value) = entry
            .split_once('=')
            .ok_or_else(|| VlcError::InvalidArg(format!("Missing '=' in theme entry '{entry}'")))?;
        let name = name.trim();
        let value = value.trim();
        if name.is_empty() {
            return Err(VlcError::InvalidArg("Couldn't load color name".into()));
        }
        if value.is_empty() {
            return Err(VlcError::InvalidArg("Couldn't load color value".into()));
        }

        if name == "playlist" {
            let mut playlist_id = 0usize;
            for tok in value.split('-').filter(|s| !s.is_empty()) {
                let pair = parse_color_pair(tok)?;
                let slot = ColorElement::Playlist as usize + playlist_id;
                if slot >= max_pairs {
                    return Err(VlcError::InvalidArg("Too many playlist colors".into()));
                }
                if slot >= theme.pairs.len() {
                    theme.pairs.resize(slot + 1, pair);
                }
                theme.pairs[slot] = pair;
                playlist_id += 1;
            }
            if playlist_id != 0 {
                theme.playlist_colors = playlist_id;
            }
        } else {
            let pair = parse_color_pair(value)?;
            let elem = ColorElement::from_name(name)
                .ok_or_else(|| VlcError::InvalidArg(format!("Invalid ui element {name}")))?;
            theme.pairs[elem as usize] = pair;
        }
    }

    Ok(theme)
}

/// Directory entry for the file browser (`struct dir_entry_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DirEntry {
    pub is_file: bool,
    pub path: String,
}

impl DirEntry {
    /// Comparison matching `comdir_entries()` in `ncurses.c`:
    /// directories sort before files, and ties sort ASCII-case-insensitively.
    pub fn cmp_vlc(&self, other: &Self) -> Ordering {
        if self.is_file == other.is_file {
            cmp_ascii_case_insensitive(&self.path, &other.path)
        } else if self.is_file {
            Ordering::Greater
        } else {
            Ordering::Less
        }
    }
}

fn cmp_ascii_case_insensitive(a: &str, b: &str) -> Ordering {
    let mut ia = a.bytes().map(|c| c.to_ascii_lowercase());
    let mut ib = b.bytes().map(|c| c.to_ascii_lowercase());
    loop {
        match (ia.next(), ib.next()) {
            (Some(ca), Some(cb)) => match ca.cmp(&cb) {
                Ordering::Equal => continue,
                non_eq => return non_eq,
            },
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (None, None) => return Ordering::Equal,
        }
    }
}

/// Read and sort directory entries for `BOX_BROWSE` (`ReadDir()`).
pub fn read_dir_entries(dir: &Path, show_hidden_files: bool) -> VlcResult<Vec<DirEntry>> {
    let read_dir = std::fs::read_dir(dir)
        .map_err(|e| VlcError::Io(format!("cannot open directory `{}` ({e})", dir.display())))?;

    let mut entries = Vec::new();
    if dir.parent().is_some() {
        entries.push(DirEntry {
            is_file: false,
            path: "..".to_string(),
        });
    }

    for item in read_dir {
        let entry = match item {
            Ok(e) => e,
            Err(_) => continue,
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        if !show_hidden_files && name.starts_with('.') && name != ".." {
            continue;
        }
        let is_dir = entry
            .path()
            .metadata()
            .map(|m| m.is_dir())
            .unwrap_or(false);
        entries.push(DirEntry {
            is_file: !is_dir,
            path: name,
        });
    }

    entries.sort_by(DirEntry::cmp_vlc);
    Ok(entries)
}

/// Check case-insensitive substring match (`strcasestr` equivalent).
pub fn contains_ascii_case_insensitive(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let h_lower = haystack.to_ascii_lowercase();
    let n_lower = needle.to_ascii_lowercase();
    h_lower.contains(&n_lower)
}

/// Remove the last UTF-8 scalar from `s` (`RemoveLastUTF8Entity()`).
pub fn remove_last_utf8_entity(s: &mut String) {
    s.pop();
}

/// Approximate terminal column width of a Unicode scalar (`wcwidth` equivalent).
pub fn char_display_width(ch: char) -> usize {
    if ch.is_control() {
        0
    } else if is_wide_east_asian(ch) {
        2
    } else {
        1
    }
}

fn is_wide_east_asian(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x1100..=0x115F
            | 0x2329..=0x232A
            | 0x2E80..=0x303E
            | 0x3040..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1F64F
            | 0x1F900..=0x1F9FF
            | 0x20000..=0x2FFFD
            | 0x30000..=0x3FFFD
    )
}

pub fn str_display_width(s: &str) -> usize {
    s.chars().map(char_display_width).sum()
}

/// Format/ellipsize text to fit `max_width` terminal columns, matching `mvnprintw()`.
///
/// - If `max_width == 0`, returns an empty string.
/// - If `str_display_width(s) <= max_width`, returns `s` padded with spaces to `max_width`.
/// - If `max_width <= 7`, truncates at `max_width` columns without ellipsis.
/// - If `max_width > 7`, replaces the middle with `...` while keeping prefix and suffix.
pub fn format_padded_ellipsized(s: &str, max_width: usize) -> String {
    if max_width == 0 {
        return String::new();
    }

    let chars: Vec<(char, usize)> = s.chars().map(|c| (c, char_display_width(c))).collect();
    let total_width: usize = chars.iter().map(|&(_, w)| w).sum();

    if total_width <= max_width {
        let mut out = String::with_capacity(s.len() + (max_width - total_width));
        out.push_str(s);
        for _ in 0..(max_width - total_width) {
            out.push(' ');
        }
        return out;
    }

    if max_width <= 7 {
        let mut out = String::new();
        let mut w = 0usize;
        for (c, cw) in chars {
            if w + cw > max_width {
                break;
            }
            out.push(c);
            w += cw;
        }
        while w < max_width {
            out.push(' ');
            w += 1;
        }
        return out;
    }

    // Middle ellipsis matching mvnprintw()
    let mut left_end = 0usize;
    let mut left_w = 0usize;
    while left_end < chars.len() {
        let cw = chars[left_end].1;
        if left_w + cw >= max_width / 2 {
            break;
        }
        left_w += cw;
        left_end += 1;
    }
    if left_end > 0 {
        left_end -= 1;
        left_w -= chars[left_end].1;
    }

    let ellipsis_w = 3usize;
    let remaining_w = max_width.saturating_sub(left_w + ellipsis_w);
    let mut right_start = chars.len();
    let mut right_w = 0usize;
    while right_start > left_end {
        let cw = chars[right_start - 1].1;
        if right_w + cw > remaining_w {
            break;
        }
        right_w += cw;
        right_start -= 1;
    }

    let mut out = String::new();
    for &(c, _) in &chars[..left_end] {
        out.push(c);
    }
    out.push_str("...");
    for &(c, _) in &chars[right_start..] {
        out.push(c);
    }
    let final_w = left_w + ellipsis_w + right_w;
    for _ in final_w..max_width {
        out.push(' ');
    }
    out
}

/// Format a `VlcTick` duration as `HH:MM:SS` or `MM:SS` (`vlc_tick_to_str`).
pub fn format_vlc_tick(tick: VlcTick) -> String {
    if tick <= VLC_TICK_INVALID {
        return "--:--".to_string();
    }
    let total_secs = sec_from_vlc_tick(tick).max(0);
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{hours:02}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

/// Extract optical/disc device path from an MRL (`GetDiscDevice()`).
pub fn get_disc_device<F>(name: &str, mut config_lookup: F) -> Option<String>
where
    F: FnMut(&str) -> Option<String>,
{
    const DEVS: [(&str, &str); 3] = [
        ("cdda://", "cd-audio"),
        ("dvd://", "dvd"),
        ("vcd://", "vcd"),
    ];

    for (prefix, cfg_var) in DEVS {
        if let Some(rest) = name.strip_prefix(prefix) {
            if rest.is_empty() || rest.starts_with('@') {
                return config_lookup(cfg_var);
            }
            return Some(rest.to_string());
        }
    }

    let before_at = name.split('@').next().unwrap_or(name);
    Some(before_at.to_string())
}

/// Parse `"equalizer-bands"` string into 10 band values (`EqualizerUpdateBands`).
pub fn parse_equalizer_bands(bands_str: &str) -> Option<[f32; EQZ_BANDS_MAX]> {
    let mut bands = [0.0f32; EQZ_BANDS_MAX];
    let mut tokens = bands_str.split_whitespace();
    for slot in &mut bands {
        let tok = tokens.next()?;
        let val = tok.parse::<f32>().ok()?;
        *slot = val;
    }
    Some(bands)
}

/// Serialize 10 equalizer band values (`EqualizerSetBands`).
pub fn format_equalizer_bands(bands: &[f32; EQZ_BANDS_MAX]) -> String {
    let mut out = String::new();
    for &val in bands {
        let scaled = (val * 10_000_000.0_f32).round() as i64;
        let quot = scaled / 10_000_000;
        let rem = (scaled % 10_000_000).unsigned_abs();
        out.push(' ');
        if scaled < 0 && quot == 0 {
            out.push_str(&format!("-0.{rem:07}"));
        } else {
            out.push_str(&format!("{quot}.{rem:07}"));
        }
    }
    out
}

/// Find equalizer preset index by canonical name (`EqualizerUpdatePreset`).
pub fn find_preset_index(name: &str) -> Option<usize> {
    PRESET_LIST.iter().position(|&p| p == name)
}

/// VLC message severity levels (`VLC_MSG_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum LogLevel {
    Info = 0,
    Err = 1,
    Warn = 2,
    Dbg = 3,
}

impl LogLevel {
    pub const fn color_element(self) -> ColorElement {
        match self {
            Self::Info => ColorElement::Info,
            Self::Err => ColorElement::Error,
            Self::Warn => ColorElement::Warning,
            Self::Dbg => ColorElement::Debug,
        }
    }
}

/// Metadata attached to a logged message (`vlc_log_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogEntry {
    pub object_id: u64,
    pub object_type: String,
    pub module: String,
    pub header: Option<String>,
}

/// Single slot in the 50-entry message ring buffer.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BufferedMsg {
    pub level: LogLevel,
    pub item: VlcLogEntry,
    pub msg: String,
}

/// Fixed 50-slot ring buffer matching `sys->msgs[50]` & `MsgCallback()`.
#[derive(Debug, Clone)]
pub struct MsgRingBuffer {
    slots: Vec<Option<BufferedMsg>>,
    cursor: usize,
    pub verbosity: i32,
}

impl Default for MsgRingBuffer {
    fn default() -> Self {
        Self::new(2)
    }
}

impl MsgRingBuffer {
    pub fn new(verbosity: i32) -> Self {
        Self {
            slots: vec![None; MSG_RING_SIZE],
            cursor: 0,
            verbosity,
        }
    }

    /// Push a message if allowed by `verbosity` (`sys->verbosity < (type - VLC_MSG_ERR)`).
    pub fn push(&mut self, level: LogLevel, item: VlcLogEntry, msg: impl Into<String>) -> bool {
        let rel = (level as i32) - (LogLevel::Err as i32);
        if self.verbosity < 0 || self.verbosity < rel {
            return false;
        }
        self.slots[self.cursor] = Some(BufferedMsg {
            level,
            item,
            msg: msg.into(),
        });
        self.cursor += 1;
        if self.cursor == MSG_RING_SIZE {
            self.cursor = 0;
        }
        true
    }

    /// Iterate oldest-to-newest around the ring buffer (`DrawMessages()`).
    pub fn iter_in_order(&self) -> Vec<&BufferedMsg> {
        let mut out = Vec::new();
        let mut i = self.cursor;
        loop {
            if let Some(ref entry) = self.slots[i] {
                out.push(entry);
            }
            i += 1;
            if i == MSG_RING_SIZE {
                i = 0;
            }
            if i == self.cursor {
                break;
            }
        }
        out
    }
}

/// Keyboard events handled by the ncurses UI.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KeyCode {
    Char(char),
    Enter,
    Backspace,
    Delete,
    Escape,
    CtrlL,
    CtrlW,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    Exit,
    Clear,
    Select,
    Err,
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Playlist repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playlist sort direction (`enum vlc_playlist_sort_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SortOrder {
    Ascending,
    Descending,
}

/// Player transport state (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
}

/// Input / decoder statistics (`input_stats_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InputStats {
    pub read_bytes: i64,
    pub input_bitrate: f32,
    pub demux_read_bytes: i64,
    pub demux_bitrate: f32,
    pub decoded_video: i64,
    pub displayed_pictures: i64,
    pub late_pictures: i64,
    pub lost_pictures: i64,
    pub decoded_audio: i64,
    pub played_abuffers: i64,
    pub lost_abuffers: i64,
}

/// Media information key-value entry (`info_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InfoItem {
    pub name: String,
    pub value: String,
}

/// Media information category (`info_category_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InfoCategory {
    pub name: String,
    pub hidden: bool,
    pub infos: Vec<InfoItem>,
}

/// Media title description (`struct vlc_player_title`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlayerTitle {
    pub name: String,
    pub chapter_count: usize,
}

/// Media item representation (`input_item_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct MediaItem {
    pub uri: String,
    pub name: String,
    pub meta: VlcMeta,
    pub categories: Vec<InfoCategory>,
    pub stats: InputStats,
    pub es_categories: Vec<EsCategory>,
}

impl MediaItem {
    pub fn new(uri: impl Into<String>, name: Option<String>) -> Self {
        let uri_str = uri.into();
        let resolved_name = name.unwrap_or_else(|| {
            uri_str
                .rsplit('/')
                .next()
                .filter(|s| !s.is_empty())
                .unwrap_or(&uri_str)
                .to_string()
        });
        Self {
            uri: uri_str,
            name: resolved_name,
            meta: VlcMeta::new(),
            categories: Vec::new(),
            stats: InputStats::default(),
            es_categories: Vec::new(),
        }
    }

    pub fn title_fb_name(&self) -> &str {
        self.meta
            .get("title")
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.name)
    }
}

/// Pure-Rust player state backing `DrawStatus`, `HandleCommonKey`, and `HandleKey`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerModel {
    pub state: PlayerState,
    pub time: VlcTick,
    pub length: VlcTick,
    pub position: f32,
    pub volume: f32,
    pub muted: bool,
    pub fullscreen: bool,
    pub error: bool,
    pub titles: Vec<PlayerTitle>,
    pub selected_title: isize,
    pub selected_chapter: isize,
    pub equalizer_enabled: bool,
    pub equalizer_preamp: f32,
    pub equalizer_bands: String,
    pub equalizer_preset: String,
    pub audio_tracks: usize,
    pub selected_audio_track: usize,
    pub video_tracks: usize,
    pub selected_video_track: usize,
    pub spu_tracks: usize,
    pub selected_spu_track: usize,
}

impl Default for PlayerModel {
    fn default() -> Self {
        Self {
            state: PlayerState::Stopped,
            time: VLC_TICK_INVALID,
            length: VLC_TICK_INVALID,
            position: 0.0,
            volume: 1.0,
            muted: false,
            fullscreen: false,
            error: false,
            titles: Vec::new(),
            selected_title: -1,
            selected_chapter: -1,
            equalizer_enabled: false,
            equalizer_preamp: 0.0,
            equalizer_bands: "0.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0".to_string(),
            equalizer_preset: "flat".to_string(),
            audio_tracks: 1,
            selected_audio_track: 0,
            video_tracks: 1,
            selected_video_track: 0,
            spu_tracks: 1,
            selected_spu_track: 0,
        }
    }
}

impl PlayerModel {
    pub fn is_started(&self) -> bool {
        self.state != PlayerState::Stopped
    }

    pub fn jump_pos(&mut self, increment: f32) {
        if self.state == PlayerState::Playing {
            self.position = (self.position + increment).clamp(0.0, 1.0);
            if self.length > VLC_TICK_INVALID {
                self.time = ((self.length as f64) * (self.position as f64)) as VlcTick;
            }
        }
    }

    pub fn toggle_pause(&mut self) {
        match self.state {
            PlayerState::Playing => self.state = PlayerState::Paused,
            PlayerState::Paused | PlayerState::Stopped | PlayerState::Started => {
                self.state = PlayerState::Playing
            }
        }
    }

    pub fn stop(&mut self) {
        self.state = PlayerState::Stopped;
        self.position = 0.0;
        self.time = VLC_TICK_INVALID;
    }

    pub fn increment_volume(&mut self, steps: i32) {
        self.volume = (self.volume + 0.05 * (steps as f32)).clamp(0.0, 2.0);
    }

    pub fn decrement_volume(&mut self, steps: i32) {
        self.volume = (self.volume - 0.05 * (steps as f32)).clamp(0.0, 2.0);
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
    }

    pub fn toggle_fullscreen(&mut self) {
        self.fullscreen = !self.fullscreen;
    }

    pub fn select_prev_title(&mut self) {
        if !self.titles.is_empty() && self.selected_title > 0 {
            self.selected_title -= 1;
            self.selected_chapter = 0;
        }
    }

    pub fn select_next_title(&mut self) {
        if (self.selected_title + 1) < self.titles.len() as isize {
            self.selected_title += 1;
            self.selected_chapter = 0;
        }
    }

    pub fn select_prev_chapter(&mut self) {
        if self.selected_chapter > 0 {
            self.selected_chapter -= 1;
        }
    }

    pub fn select_next_chapter(&mut self) {
        if let Some(title) = usize::try_from(self.selected_title)
            .ok()
            .and_then(|idx| self.titles.get(idx))
        {
            if (self.selected_chapter + 1) < title.chapter_count as isize {
                self.selected_chapter += 1;
            }
        }
    }

    pub fn select_next_track(&mut self, cat: EsCategory) {
        match cat {
            EsCategory::Audio if self.audio_tracks > 0 => {
                self.selected_audio_track = (self.selected_audio_track + 1) % self.audio_tracks;
            }
            EsCategory::Spu if self.spu_tracks > 0 => {
                self.selected_spu_track = (self.selected_spu_track + 1) % self.spu_tracks;
            }
            EsCategory::Video if self.video_tracks > 0 => {
                self.selected_video_track = (self.selected_video_track + 1) % self.video_tracks;
            }
            _ => {}
        }
    }
}

/// Pure-Rust playlist state mirroring `vlc_playlist_t`.
#[derive(Debug, Clone, Default)]
pub struct PlaylistModel {
    pub items: Vec<MediaItem>,
    pub current_index: isize,
    pub order: PlaybackOrder,
    pub repeat: PlaybackRepeat,
    pub player: PlayerModel,
}

impl PlaylistModel {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            current_index: -1,
            order: PlaybackOrder::Normal,
            repeat: PlaybackRepeat::None,
            player: PlayerModel::default(),
        }
    }

    pub fn current_media(&self) -> Option<&MediaItem> {
        usize::try_from(self.current_index)
            .ok()
            .and_then(|idx| self.items.get(idx))
    }

    pub fn append_one(&mut self, item: MediaItem) {
        self.items.push(item);
        if self.current_index < 0 {
            self.current_index = 0;
        }
    }

    pub fn remove_one(&mut self, index: usize) -> bool {
        if index >= self.items.len() {
            return false;
        }
        self.items.remove(index);
        if self.items.is_empty() {
            self.current_index = -1;
            self.player.stop();
        } else if (index as isize) < self.current_index {
            self.current_index -= 1;
        } else if (index as isize) == self.current_index
            && self.current_index >= self.items.len() as isize
        {
            self.current_index = (self.items.len() as isize) - 1;
        }
        true
    }

    pub fn play_at(&mut self, index: usize) -> bool {
        if index >= self.items.len() {
            return false;
        }
        self.current_index = index as isize;
        self.player.state = PlayerState::Playing;
        true
    }

    pub fn next(&mut self) -> bool {
        if self.items.is_empty() {
            return false;
        }
        let next = if self.current_index < 0 {
            0
        } else {
            ((self.current_index as usize) + 1) % self.items.len()
        };
        self.play_at(next)
    }

    pub fn prev(&mut self) -> bool {
        if self.items.is_empty() {
            return false;
        }
        let prev = if self.current_index <= 0 {
            self.items.len() - 1
        } else {
            (self.current_index as usize) - 1
        };
        self.play_at(prev)
    }

    pub fn sort_by_title(&mut self, order: SortOrder) {
        let current_uri = self.current_media().map(|m| m.uri.clone());
        self.items.sort_by(|a, b| {
            let cmp = cmp_ascii_case_insensitive(a.title_fb_name(), b.title_fb_name());
            match order {
                SortOrder::Ascending => cmp,
                SortOrder::Descending => cmp.reverse(),
            }
        });
        if let Some(uri) = current_uri {
            self.current_index = self
                .items
                .iter()
                .position(|m| m.uri == uri)
                .map(|i| i as isize)
                .unwrap_or(-1);
        }
    }
}

/// Draw target abstraction replacing raw `ncurses` screen functions.
pub trait NcursesScreen {
    fn cols(&self) -> usize;
    fn lines(&self) -> usize;
    fn clear(&mut self);
    fn refresh(&mut self);
    fn set_color(&mut self, elem: ColorElement);
    fn set_playlist_color(&mut self, slot_offset: usize);
    fn set_reverse(&mut self, enabled: bool);
    fn draw_box(&mut self, y: usize, height: usize, color: bool, title: &str);
    fn draw_empty_line(&mut self, y: usize, x: usize, width: usize);
    fn write_clipped(&mut self, y: usize, x: usize, width: usize, text: &str);
    fn next_key(&mut self) -> KeyCode;
}

/// Deterministic in-memory screen buffer for headless UI rendering and unit testing.
#[derive(Debug, Clone)]
pub struct VirtualScreen {
    pub width: usize,
    pub height: usize,
    pub rows: Vec<String>,
    pub current_color: ColorElement,
    pub current_playlist_offset: usize,
    pub reverse: bool,
    pub refresh_count: usize,
    pub input_queue: VecDeque<KeyCode>,
}

impl Default for VirtualScreen {
    fn default() -> Self {
        Self::new(80, 24)
    }
}

impl VirtualScreen {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            rows: vec![" ".repeat(width); height],
            current_color: ColorElement::Default,
            current_playlist_offset: 0,
            reverse: false,
            refresh_count: 0,
            input_queue: VecDeque::new(),
        }
    }

    pub fn push_key(&mut self, key: KeyCode) {
        self.input_queue.push_back(key);
    }

    fn paint_str(&mut self, y: usize, x: usize, text: &str) {
        if y >= self.height || x >= self.width {
            return;
        }
        let mut chars: Vec<char> = self.rows[y].chars().collect();
        if chars.len() < self.width {
            chars.resize(self.width, ' ');
        }
        let mut col = x;
        for ch in text.chars() {
            if col >= self.width {
                break;
            }
            chars[col] = ch;
            col += 1;
        }
        self.rows[y] = chars.into_iter().collect();
    }
}

impl NcursesScreen for VirtualScreen {
    fn cols(&self) -> usize {
        self.width
    }

    fn lines(&self) -> usize {
        self.height
    }

    fn clear(&mut self) {
        for row in &mut self.rows {
            *row = " ".repeat(self.width);
        }
    }

    fn refresh(&mut self) {
        self.refresh_count += 1;
    }

    fn set_color(&mut self, elem: ColorElement) {
        self.current_color = elem;
    }

    fn set_playlist_color(&mut self, slot_offset: usize) {
        self.current_color = ColorElement::Playlist;
        self.current_playlist_offset = slot_offset;
    }

    fn set_reverse(&mut self, enabled: bool) {
        self.reverse = enabled;
    }

    fn draw_box(&mut self, y: usize, height: usize, color: bool, title: &str) {
        let w = self.width;
        if w <= 3 || height == 0 || y >= self.height {
            return;
        }
        if color {
            self.set_color(ColorElement::Box);
        }
        let title_trimmed: String = title.chars().take(w.saturating_sub(2)).collect();
        let len = title_trimmed.chars().count();
        let left_dashes = (w - len - 2) / 2;
        let right_start = (w - len) / 2 + len;
        let right_dashes = w.saturating_sub(1).saturating_sub(right_start);

        let mut top = String::with_capacity(w);
        top.push('+');
        for _ in 0..left_dashes {
            top.push('-');
        }
        top.push_str(&title_trimmed);
        while top.chars().count() < right_start {
            top.push('-');
        }
        for _ in 0..right_dashes {
            top.push('-');
        }
        while top.chars().count() < w.saturating_sub(1) {
            top.push('-');
        }
        top.push('+');
        self.paint_str(y, 0, &top);

        let mut row = y;
        for _ in 0..height {
            row += 1;
            if row >= self.height {
                break;
            }
            self.paint_str(row, 0, "|");
            self.paint_str(row, w - 1, "|");
        }
        let bottom_y = row + 1;
        if bottom_y < self.height {
            let mut bot = String::with_capacity(w);
            bot.push('+');
            for _ in 0..w.saturating_sub(2) {
                bot.push('-');
            }
            bot.push('+');
            self.paint_str(bottom_y, 0, &bot);
        }
        if color {
            self.set_color(ColorElement::Default);
        }
    }

    fn draw_empty_line(&mut self, y: usize, x: usize, width: usize) {
        if width == 0 {
            return;
        }
        let spaces = " ".repeat(width);
        self.paint_str(y, x, &spaces);
    }

    fn write_clipped(&mut self, y: usize, x: usize, width: usize, text: &str) {
        if width == 0 {
            return;
        }
        let formatted = format_padded_ellipsized(text, width);
        self.paint_str(y, x, &formatted);
    }

    fn next_key(&mut self) -> KeyCode {
        self.input_queue.pop_front().unwrap_or(KeyCode::Err)
    }
}

/// Core state machine mirroring `struct intf_sys_t` in `modules/gui/ncurses.c`.
pub struct NcursesIntf {
    pub alive: Arc<AtomicBool>,
    pub quit_requested: bool,
    pub color: bool,
    pub theme: ThemeConfig,

    pub box_type: BoxType,
    pub previous_box_type: BoxType,
    pub box_y: usize,
    pub box_height: usize,
    pub box_lines_total: usize,
    pub box_start: usize,
    pub box_idx: usize,

    pub msgs: Arc<Mutex<MsgRingBuffer>>,

    pub search_chain: String,
    pub fsearch_chain: String,
    pub open_chain: String,

    pub current_dir: String,
    pub dir_entries: Vec<DirEntry>,
    pub show_hidden_files: bool,

    pub playlist: Arc<Mutex<PlaylistModel>>,
    pub pl_item_names: Vec<String>,
    pub need_update: bool,
    pub plidx_follow: bool,

    pub preset_id: usize,
    pub bands: [f32; EQZ_BANDS_MAX],
    pub preamp: f32,
    pub eq_enabled: bool,

    pub last_ejected_device: Option<String>,
    pub saved_config: Vec<(String, String)>,
}

impl Default for NcursesIntf {
    fn default() -> Self {
        Self::new(".")
    }
}

impl NcursesIntf {
    pub fn new(initial_dir: impl Into<String>) -> Self {
        Self {
            alive: Arc::new(AtomicBool::new(true)),
            quit_requested: false,
            color: true,
            theme: ThemeConfig::default(),
            box_type: BoxType::Playlist,
            previous_box_type: BoxType::Playlist,
            box_y: 0,
            box_height: 0,
            box_lines_total: 0,
            box_start: 0,
            box_idx: 0,
            msgs: Arc::new(Mutex::new(MsgRingBuffer::default())),
            search_chain: String::new(),
            fsearch_chain: String::new(),
            open_chain: String::new(),
            current_dir: initial_dir.into(),
            dir_entries: Vec::new(),
            show_hidden_files: false,
            playlist: Arc::new(Mutex::new(PlaylistModel::new())),
            pl_item_names: Vec::new(),
            need_update: false,
            plidx_follow: true,
            preset_id: 0,
            bands: [0.0; EQZ_BANDS_MAX],
            preamp: 0.0,
            eq_enabled: false,
            last_ejected_device: None,
            saved_config: Vec::new(),
        }
    }

    /// Shutdown lifecycle mirroring `Close()`.
    pub fn close(&mut self) {
        self.alive.store(false, AtomicOrdering::Relaxed);
        self.pl_item_names.clear();
        self.dir_entries.clear();
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(AtomicOrdering::Relaxed)
    }

    /// Adjust `box_idx` and `box_start` after navigation (`CheckIdx()`).
    pub fn check_idx(&mut self, screen_lines: usize) {
        let lines = self.box_lines_total as isize;
        let mut height = (screen_lines as isize) - (self.box_y as isize) - 2;
        if height > lines - 1 {
            height = lines - 1;
        }
        if height < 0 {
            height = 0;
        }

        let mut idx = self.box_idx as isize;
        let mut start = self.box_start as isize;

        if idx <= 0 {
            idx = 0;
            start = 0;
        } else if lines > 0 && idx >= lines - 1 {
            idx = lines - 1;
            start = (idx - height).max(0);
        }

        if idx < start || idx > height + start + 1 {
            start = idx - height / 2;
            if start < 0 {
                start = 0;
            }
        } else if idx == start - 1 {
            start = (start - 1).max(0);
        } else if idx == height + start + 1 {
            start += 1;
        }

        self.box_idx = idx.max(0) as usize;
        self.box_start = start.max(0) as usize;
    }

    /// Rebuild cached playlist display titles (`PlaylistRebuild()`).
    pub fn playlist_rebuild(&mut self) {
        if let Ok(pl) = self.playlist.lock() {
            self.pl_item_names = pl
                .items
                .iter()
                .map(|m| m.title_fb_name().to_string())
                .collect();
        }
        self.need_update = false;
    }

    /// Switch active box, preserving `previous_box_type` (`BoxSwitch()`).
    pub fn box_switch(&mut self, target: BoxType) {
        let prev = self.box_type;
        self.box_type = if self.box_type == target {
            self.previous_box_type
        } else {
            target
        };
        self.previous_box_type = prev;
        self.box_start = 0;
        self.box_idx = 0;
    }

    /// Reload directory entries from `self.current_dir` (`ReadDir()`).
    pub fn read_dir(&mut self) {
        if self.current_dir.is_empty() {
            return;
        }
        if let Ok(entries) = read_dir_entries(Path::new(&self.current_dir), self.show_hidden_files) {
            self.dir_entries = entries;
        }
    }

    /// Search current list for next matching entry (`Search()` / `SearchIn()`).
    pub fn search(&mut self, screen_lines: usize) {
        let query = match self.box_type {
            BoxType::Browse | BoxType::FSearch => self.fsearch_chain.clone(),
            BoxType::Playlist | BoxType::Search => self.search_chain.clone(),
            _ => return,
        };
        if query.is_empty() {
            return;
        }

        let count = match self.box_type {
            BoxType::Browse | BoxType::FSearch => self.dir_entries.len(),
            BoxType::Playlist | BoxType::Search => self.pl_item_names.len(),
            _ => 0,
        };
        if count == 0 {
            return;
        }

        let first = self.box_idx.min(count - 1);
        let mut found: Option<usize> = None;

        for i in (first + 1)..count {
            let candidate = self.search_candidate(i);
            if contains_ascii_case_insensitive(candidate, &query) {
                found = Some(i);
                break;
            }
        }
        if found.is_none() {
            for i in 0..=first {
                let candidate = self.search_candidate(i);
                if contains_ascii_case_insensitive(candidate, &query) {
                    found = Some(i);
                    break;
                }
            }
        }

        if let Some(idx) = found {
            self.box_idx = idx;
            self.check_idx(screen_lines);
        }
    }

    fn search_candidate(&self, idx: usize) -> &str {
        match self.box_type {
            BoxType::Browse | BoxType::FSearch => {
                self.dir_entries.get(idx).map(|e| e.path.as_str()).unwrap_or("")
            }
            BoxType::Playlist | BoxType::Search => {
                self.pl_item_names.get(idx).map(String::as_str).unwrap_or("")
            }
            _ => "",
        }
    }

    fn main_box_write(&self, screen: &mut dyn NcursesScreen, line: usize, text: &str) {
        if line < self.box_start || line - self.box_start >= self.box_height {
            return;
        }
        let selected = line == self.box_idx;
        if selected {
            screen.set_reverse(true);
        }
        let y = self.box_y + line - self.box_start;
        let width = screen.cols().saturating_sub(2);
        screen.write_clipped(y, 1, width, text);
        if selected {
            screen.set_reverse(false);
        }
    }

    /// Render the top status header and progress bar (`DrawStatus()`).
    pub fn draw_status(&self, screen: &mut dyn NcursesScreen) -> usize {
        let cols = screen.cols();
        let title_str = format!("VLC media player {PACKAGE_VERSION}");
        let padding = cols.saturating_sub(title_str.len());
        let mut y = 0usize;

        screen.set_reverse(true);
        if self.color {
            screen.set_color(ColorElement::Title);
        }
        screen.draw_empty_line(y, 0, cols);
        screen.write_clipped(y, padding / 2, cols.saturating_sub(padding / 2), &title_str);
        y += 1;
        if self.color {
            screen.set_color(ColorElement::Status);
        }
        screen.set_reverse(false);

        y += 1; // blank line

        let mut progress = 0.0f32;
        let mut started = false;
        if let Ok(pl) = self.playlist.lock() {
            let repeat = match pl.repeat {
                PlaybackRepeat::Current => "[Repeat]",
                _ => "",
            };
            let loop_str = match pl.repeat {
                PlaybackRepeat::All => "[Loop]",
                _ => "",
            };
            let random = match pl.order {
                PlaybackOrder::Random => "[Random]",
                PlaybackOrder::Normal => "",
            };

            started = pl.player.is_started();
            progress = pl.player.position;

            if started {
                let src = pl
                    .current_media()
                    .map(|m| m.uri.as_str())
                    .unwrap_or("<unknown>");
                screen.write_clipped(y, 0, cols, &format!(" Source   : {src}"));
                y += 1;

                match pl.player.state {
                    PlayerState::Stopped => y += 2,
                    PlayerState::Playing | PlayerState::Started | PlayerState::Paused => {
                        let label = match pl.player.state {
                            PlayerState::Playing => "Playing",
                            PlayerState::Started => "Opening/Connecting",
                            PlayerState::Paused => "Paused",
                            PlayerState::Stopped => "",
                        };
                        screen.write_clipped(
                            y,
                            0,
                            cols,
                            &format!(" State    : {label} {repeat}{random}{loop_str}"),
                        );
                        y += 1;

                        let pos_s = format_vlc_tick(pl.player.time);
                        let len_s = format_vlc_tick(pl.player.length);
                        screen.write_clipped(y, 0, cols, &format!(" Position : {pos_s}/{len_s}"));
                        y += 1;

                        let vol_str = if pl.player.muted {
                            " Volume   : Mute".to_string()
                        } else if pl.player.volume >= 0.0 {
                            let pct = (pl.player.volume * 100.0).round() as i64;
                            format!(" Volume   : {pct:3}%")
                        } else {
                            " Volume   : ----".to_string()
                        };
                        screen.write_clipped(y, 0, cols, &vol_str);
                        y += 1;

                        if !pl.player.titles.is_empty() {
                            screen.write_clipped(
                                y,
                                0,
                                cols,
                                &format!(
                                    " Title    : {}/{}",
                                    pl.player.selected_title,
                                    pl.player.titles.len()
                                ),
                            );
                            y += 1;
                        }
                        if let Some(title) = usize::try_from(pl.player.selected_title)
                            .ok()
                            .and_then(|idx| pl.player.titles.get(idx))
                        {
                            if title.chapter_count > 0 {
                                screen.write_clipped(
                                    y,
                                    0,
                                    cols,
                                    &format!(
                                        " Chapter  : {}/{}",
                                        pl.player.selected_chapter, title.chapter_count
                                    ),
                                );
                                y += 1;
                            }
                        }
                    }
                }
                if pl.player.error {
                    y += 2;
                }
            } else {
                screen.write_clipped(y, 0, cols, " Source: <no current item>");
                y += 1;
                screen.write_clipped(y, 0, cols, &format!(" {repeat}{random}{loop_str}"));
                y += 1;
                screen.write_clipped(y, 0, cols, " [ h for help ]");
                y += 1;
                screen.draw_empty_line(y, 0, cols);
                y += 1;
            }
        }

        if self.color {
            screen.set_color(ColorElement::Default);
        }
        screen.draw_box(y, 1, self.color, "");
        y += 1;
        let inner_w = cols.saturating_sub(2);
        screen.draw_empty_line(y, 1, inner_w);
        if started {
            if self.color {
                screen.set_color(ColorElement::Progress);
            }
            let bar_w = ((inner_w as f32) * progress.clamp(0.0, 1.0)) as usize;
            screen.draw_empty_line(y, 1, bar_w);
            if self.color {
                screen.set_color(ColorElement::Default);
            }
        }
        y += 2;
        y
    }

    fn draw_help(&self, screen: &mut dyn NcursesScreen) -> usize {
        const HELP_SECTIONS: &[(&str, &[&str])] = &[
            (
                "[Display]",
                &[
                    " h,H                    Show/Hide help box",
                    " i                      Show/Hide info box",
                    " M                      Show/Hide metadata box",
                    " L                      Show/Hide messages box",
                    " P                      Show/Hide playlist box",
                    " B                      Show/Hide filebrowser",
                    " S                      Show/Hide statistics box",
                    " E                      Show/Hide equalizer box",
                    " Esc                    Close Add/Search entry",
                    " Ctrl-l                 Refresh the screen",
                ],
            ),
            (
                "[Global]",
                &[
                    " q, Q, Esc              Quit",
                    " s                      Stop",
                    " <space>                Pause/Play",
                    " f                      Toggle Fullscreen",
                    " c                      Cycle through audio tracks",
                    " v                      Cycle through subtitles tracks",
                    " b                      Cycle through video tracks",
                    " n, p                   Next/Previous playlist item",
                    " [, ]                   Next/Previous title",
                    " <, >                   Next/Previous chapter",
                    " <left>,<right>         Seek -/+ 1%",
                    " a, z                   Volume Up/Down",
                    " m                      Mute",
                    " <up>,<down>            Navigate through the box line by line",
                    " <pageup>,<pagedown>    Navigate through the box page by page",
                    " <start>,<end>          Navigate to start/end of box",
                ],
            ),
            (
                "[Equalizer]",
                &[
                    " +                      Increase value or enable field",
                    " -                      Decrease value or disable field",
                ],
            ),
            (
                "[Playlist]",
                &[
                    " r                      Toggle Random playing",
                    " l                      Toggle Loop Playlist",
                    " R                      Toggle Repeat item",
                    " o                      Order Playlist by title",
                    " O                      Reverse order Playlist by title",
                    " g                      Go to the current playing item",
                    " /                      Look for an item",
                    " ;                      Look for the next item",
                    " A                      Add an entry",
                    " D, <backspace>, <del>  Delete an entry",
                    " e                      Eject (if stopped)",
                ],
            ),
            (
                "[Filebrowser]",
                &[
                    " <enter>                Add the selected file to the playlist",
                    " <space>                Add the selected directory to the playlist",
                    " .                      Show/Hide hidden files",
                ],
            ),
            ("[Player]", &[" <up>,<down>            Seek +/-5%"]),
        ];

        let mut l = 0usize;
        for (idx, (header, lines)) in HELP_SECTIONS.iter().enumerate() {
            if idx > 0 {
                self.main_box_write(screen, l, "");
                l += 1;
            }
            if self.color {
                screen.set_color(ColorElement::Category);
            }
            self.main_box_write(screen, l, header);
            l += 1;
            if self.color {
                screen.set_color(ColorElement::Default);
            }
            for &line in *lines {
                self.main_box_write(screen, l, line);
                l += 1;
            }
        }
        l
    }

    fn draw_meta(&self, screen: &mut dyn NcursesScreen) -> usize {
        let mut l = 0usize;
        let Ok(pl) = self.playlist.lock() else {
            return 0;
        };
        let Some(item) = pl.current_media() else {
            return 0;
        };
        let mut keys: Vec<&String> = item.meta.fields.keys().collect();
        keys.sort();
        for key in keys {
            if let Some(val) = item.meta.fields.get(key) {
                if val.is_empty() {
                    continue;
                }
                if self.color {
                    screen.set_color(ColorElement::Category);
                }
                self.main_box_write(screen, l, &format!("  [{key}]"));
                l += 1;
                if self.color {
                    screen.set_color(ColorElement::Default);
                }
                self.main_box_write(screen, l, &format!("      {val}"));
                l += 1;
            }
        }
        l
    }

    fn draw_info(&self, screen: &mut dyn NcursesScreen) -> usize {
        let mut l = 0usize;
        let Ok(pl) = self.playlist.lock() else {
            return 0;
        };
        let Some(item) = pl.current_media() else {
            return 0;
        };
        for cat in &item.categories {
            if cat.hidden {
                continue;
            }
            if self.color {
                screen.set_color(ColorElement::Category);
            }
            self.main_box_write(screen, l, &format!("  [{}]", cat.name));
            l += 1;
            if self.color {
                screen.set_color(ColorElement::Default);
            }
            for info in &cat.infos {
                self.main_box_write(screen, l, &format!("      {}: {}", info.name, info.value));
                l += 1;
            }
        }
        l
    }

    fn draw_stats(&self, screen: &mut dyn NcursesScreen) -> usize {
        let mut l = 0usize;
        let Ok(pl) = self.playlist.lock() else {
            return 0;
        };
        let Some(item) = pl.current_media() else {
            return 0;
        };
        let stats = &item.stats;
        let i_audio = item
            .es_categories
            .iter()
            .filter(|&&c| c == EsCategory::Audio)
            .count();
        let i_video = item
            .es_categories
            .iter()
            .filter(|&&c| c == EsCategory::Video)
            .count();

        if self.color {
            screen.set_color(ColorElement::Category);
        }
        self.main_box_write(screen, l, "+-[Incoming]");
        l += 1;
        if self.color {
            screen.set_color(ColorElement::Default);
        }
        self.main_box_write(
            screen,
            l,
            &format!("| input bytes read : {:8.0} KiB", (stats.read_bytes as f32) / 1024.0),
        );
        l += 1;
        self.main_box_write(
            screen,
            l,
            &format!("| input bitrate    :   {:6.0} kb/s", stats.input_bitrate * 8000.0),
        );
        l += 1;
        self.main_box_write(
            screen,
            l,
            &format!(
                "| demux bytes read : {:8.0} KiB",
                (stats.demux_read_bytes as f32) / 1024.0
            ),
        );
        l += 1;
        self.main_box_write(
            screen,
            l,
            &format!("| demux bitrate    :   {:6.0} kb/s", stats.demux_bitrate * 8000.0),
        );
        l += 1;

        if i_video > 0 {
            if self.color {
                screen.set_color(ColorElement::Category);
            }
            self.main_box_write(screen, l, "+-[Video Decoding]");
            l += 1;
            if self.color {
                screen.set_color(ColorElement::Default);
            }
            self.main_box_write(screen, l, &format!("| video decoded    :    {:5}", stats.decoded_video));
            l += 1;
            self.main_box_write(screen, l, &format!("| frames displayed :    {:5}", stats.displayed_pictures));
            l += 1;
            self.main_box_write(screen, l, &format!("| frames late      :    {:5}", stats.late_pictures));
            l += 1;
            self.main_box_write(screen, l, &format!("| frames lost      :    {:5}", stats.lost_pictures));
            l += 1;
        }

        if i_audio > 0 {
            if self.color {
                screen.set_color(ColorElement::Category);
            }
            self.main_box_write(screen, l, "+-[Audio Decoding]");
            l += 1;
            if self.color {
                screen.set_color(ColorElement::Default);
            }
            self.main_box_write(screen, l, &format!("| audio decoded    :    {:5}", stats.decoded_audio));
            l += 1;
            self.main_box_write(screen, l, &format!("| buffers played   :    {:5}", stats.played_abuffers));
            l += 1;
            self.main_box_write(screen, l, &format!("| buffers lost     :    {:5}", stats.lost_abuffers));
            l += 1;
        }
        if self.color {
            screen.set_color(ColorElement::Default);
        }
        l
    }

    fn draw_browse(&self, screen: &mut dyn NcursesScreen) -> usize {
        for (i, entry) in self.dir_entries.iter().enumerate() {
            let kind = if entry.is_file { ' ' } else { '+' };
            if self.color {
                screen.set_color(if entry.is_file {
                    ColorElement::Default
                } else {
                    ColorElement::Folder
                });
            }
            self.main_box_write(screen, i, &format!(" {kind} {}", entry.path));
        }
        self.dir_entries.len()
    }

    fn draw_bands_bar(&self, screen: &mut dyn NcursesScreen, row: usize, db: f32) {
        if row < self.box_start || row - self.box_start >= self.box_height {
            return;
        }
        let y = self.box_y + row - self.box_start;
        if self.color {
            screen.set_color(ColorElement::Bands);
        }
        screen.draw_empty_line(y, 20, 40);
        screen.set_reverse(true);
        let fill = ((db as i32) + 20).clamp(0, 40) as usize;
        screen.draw_empty_line(y, 20, fill);
        screen.set_reverse(false);
        if self.color {
            screen.set_color(ColorElement::Default);
        }
        if row == self.box_idx {
            screen.set_reverse(true);
        }
        let sign = if db > 0.0 {
            '+'
        } else if db < 0.0 {
            '-'
        } else {
            ' '
        };
        let label = format!("{sign}{:.1}dB", db.abs());
        screen.write_clipped(y, 65, screen.cols().saturating_sub(66), &label);
        if row == self.box_idx {
            screen.set_reverse(false);
        }
    }

    fn draw_equalizer(&self, screen: &mut dyn NcursesScreen) -> usize {
        let mut l = 0usize;
        self.main_box_write(
            screen,
            l,
            &format!("Enabled: {}", if self.eq_enabled { 'x' } else { ' ' }),
        );
        l += 1;
        self.main_box_write(screen, l, "Preamp:");
        self.draw_bands_bar(screen, l, self.preamp);
        l += 1;
        let preset_text = PRESET_LIST_TEXT.get(self.preset_id).copied().unwrap_or("Flat");
        self.main_box_write(
            screen,
            l,
            &format!("Preset: {preset_text} (press + or - to open list)"),
        );
        l += 1;
        self.main_box_write(screen, l, "Press + or - here to save");
        l += 1;
        for (i, &freq) in F_VLC_FREQUENCY_TABLE_10B.iter().enumerate() {
            self.main_box_write(screen, l, &format!("{freq:.1}Hz Band:"));
            self.draw_bands_bar(screen, l, self.bands[i]);
            l += 1;
        }
        l
    }

    fn draw_presets(&self, screen: &mut dyn NcursesScreen) -> usize {
        for (i, &label) in PRESET_LIST_TEXT.iter().enumerate() {
            self.main_box_write(screen, i, label);
        }
        NB_PRESETS
    }

    fn draw_playlist(&mut self, screen: &mut dyn NcursesScreen) -> usize {
        let cur_idx = if let Ok(pl) = self.playlist.lock() {
            pl.current_index
        } else {
            -1
        };
        if self.need_update {
            self.playlist_rebuild();
        }
        if self.plidx_follow {
            self.box_idx = if cur_idx < 0 { 0 } else { cur_idx as usize };
        }
        let n_colors = self.theme.playlist_colors;
        for i in 0..self.pl_item_names.len() {
            if self.color {
                let offset = if n_colors > 0 { i % n_colors } else { 1 };
                screen.set_playlist_color(offset);
            }
            let marker = if i as isize == cur_idx { '>' } else { ' ' };
            self.main_box_write(screen, i, &format!("{marker} {}", self.pl_item_names[i]));
            if self.color {
                screen.set_color(ColorElement::Default);
            }
        }
        self.pl_item_names.len()
    }

    fn draw_messages(&self, screen: &mut dyn NcursesScreen) -> usize {
        let mut l = 0usize;
        if let Ok(msgs) = self.msgs.lock() {
            for entry in msgs.iter_in_order() {
                if self.color {
                    screen.set_color(entry.level.color_element());
                }
                self.main_box_write(screen, l, &format!("[{}] {}", entry.item.module, entry.msg));
                l += 1;
            }
        }
        if self.color {
            screen.set_color(ColorElement::Default);
        }
        l
    }

    fn fill_text_box(&self, screen: &mut dyn NcursesScreen) {
        let width = screen.cols().saturating_sub(2);
        screen.draw_empty_line(7, 1, width);
        let text = match self.box_type {
            BoxType::Open => format!("Open: {}", self.open_chain),
            BoxType::FSearch => format!("Find: {}", self.fsearch_chain),
            _ => format!("Find: {}", self.search_chain),
        };
        screen.write_clipped(7, 1, width, &text);
    }

    /// Redraw entire ncurses UI onto `screen` (`Redraw()` + `FillBox()`).
    pub fn redraw(&mut self, screen: &mut dyn NcursesScreen) {
        let cur_box = self.box_type;
        let mut y = self.draw_status(screen);
        let lines = screen.lines();
        self.box_height = lines.saturating_sub(y).saturating_sub(2);
        screen.draw_box(y, self.box_height, self.color, cur_box.title());
        y += 1;
        self.box_y = y;

        if cur_box != BoxType::None {
            self.box_lines_total = match cur_box {
                BoxType::Help => self.draw_help(screen),
                BoxType::Info => self.draw_info(screen),
                BoxType::Meta => self.draw_meta(screen),
                BoxType::Stats => self.draw_stats(screen),
                BoxType::Browse | BoxType::FSearch => self.draw_browse(screen),
                BoxType::Playlist | BoxType::Search | BoxType::Open => self.draw_playlist(screen),
                BoxType::Log => self.draw_messages(screen),
                BoxType::Equalizer => self.draw_equalizer(screen),
                BoxType::Presets => self.draw_presets(screen),
                BoxType::None => 0,
            };

            if cur_box.is_edit_box() {
                self.fill_text_box(screen);
            }

            if self.box_lines_total == 0 {
                self.box_start = 0;
            } else if self.box_start > self.box_lines_total - 1 {
                self.box_start = self.box_lines_total - 1;
            }
            let shown = self
                .box_lines_total
                .saturating_sub(self.box_start)
                .min(self.box_height);
            y += shown;
        }

        let inner_w = screen.cols().saturating_sub(2);
        while y < lines.saturating_sub(1) {
            screen.draw_empty_line(y, 1, inner_w);
            y += 1;
        }
        screen.refresh();
    }

    fn change_position(&self, increment: f32) {
        if let Ok(mut pl) = self.playlist.lock() {
            pl.player.jump_pos(increment);
        }
    }

    fn eject(&mut self) {
        let device = if let Ok(pl) = self.playlist.lock() {
            if pl.player.is_started() {
                return;
            }
            pl.current_media()
                .and_then(|m| get_disc_device(&m.name, |_| None))
        } else {
            None
        };
        if let Some(dev) = device {
            self.last_ejected_device = Some(dev);
        }
    }

    fn add_item(&mut self, path: &str) {
        if path.is_empty() {
            return;
        }
        let item = MediaItem::new(path, None);
        if let Ok(mut pl) = self.playlist.lock() {
            pl.append_one(item);
        }
        self.need_update = true;
    }

    fn handle_equalizer_key(&mut self, key: KeyCode) -> bool {
        let diff = match key {
            KeyCode::Char('+') => 1,
            KeyCode::Char('-') => -1,
            _ => return false,
        };
        match self.box_idx {
            0 => {
                self.eq_enabled = diff > 0;
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.equalizer_enabled = self.eq_enabled;
                }
            }
            1 => {
                self.preamp = (self.preamp + diff as f32).clamp(-20.0, 20.0);
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.equalizer_preamp = self.preamp;
                }
            }
            2 => {
                self.box_switch(BoxType::Presets);
            }
            3 => {
                if let Ok(pl) = self.playlist.lock() {
                    let filter = if pl.player.equalizer_enabled {
                        "equalizer"
                    } else {
                        ""
                    };
                    self.saved_config = vec![
                        ("audio-filter".into(), filter.into()),
                        (
                            "equalizer-preset".into(),
                            PRESET_LIST[self.preset_id].into(),
                        ),
                        (
                            "equalizer-bands".into(),
                            format_equalizer_bands(&self.bands),
                        ),
                        ("equalizer-preamp".into(), format!("{:.2}", self.preamp)),
                    ];
                }
            }
            idx => {
                let band_idx = idx - 4;
                if band_idx < EQZ_BANDS_MAX {
                    self.bands[band_idx] = (self.bands[band_idx] + diff as f32).clamp(-20.0, 20.0);
                    let serialized = format_equalizer_bands(&self.bands);
                    if let Ok(mut pl) = self.playlist.lock() {
                        pl.player.equalizer_bands = serialized;
                    }
                }
            }
        }
        true
    }

    fn handle_presets_key(&mut self, key: KeyCode) -> bool {
        match key {
            KeyCode::Enter | KeyCode::Char('\r') | KeyCode::Char('\n') | KeyCode::Char(' ') => {
                self.preset_id = self.box_idx.min(NB_PRESETS - 1);
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.equalizer_preset = PRESET_LIST[self.preset_id].to_string();
                }
                self.box_switch(BoxType::Equalizer);
                true
            }
            _ => false,
        }
    }

    fn handle_playlist_key(&mut self, key: KeyCode, screen_lines: usize) -> bool {
        match key {
            KeyCode::Char('r') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.order = match pl.order {
                        PlaybackOrder::Normal => PlaybackOrder::Random,
                        PlaybackOrder::Random => PlaybackOrder::Normal,
                    };
                }
                true
            }
            KeyCode::Char('l') | KeyCode::Char('R') => {
                let is_l = key == KeyCode::Char('l');
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.repeat = match pl.repeat {
                        PlaybackRepeat::None => {
                            if is_l {
                                PlaybackRepeat::All
                            } else {
                                PlaybackRepeat::Current
                            }
                        }
                        PlaybackRepeat::All => {
                            if is_l {
                                PlaybackRepeat::None
                            } else {
                                PlaybackRepeat::Current
                            }
                        }
                        PlaybackRepeat::Current => {
                            if is_l {
                                PlaybackRepeat::All
                            } else {
                                PlaybackRepeat::None
                            }
                        }
                    };
                }
                true
            }
            KeyCode::Char('o') | KeyCode::Char('O') => {
                let order = if key == KeyCode::Char('o') {
                    SortOrder::Ascending
                } else {
                    SortOrder::Descending
                };
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.sort_by_title(order);
                }
                self.need_update = true;
                self.playlist_rebuild();
                true
            }
            KeyCode::Char(';') => {
                self.search(screen_lines);
                true
            }
            KeyCode::Char('g') => {
                if let Ok(pl) = self.playlist.lock() {
                    self.box_idx = pl.current_index.max(0) as usize;
                }
                self.plidx_follow = true;
                true
            }
            KeyCode::Char('D')
            | KeyCode::Backspace
            | KeyCode::Char('\x7f')
            | KeyCode::Delete => {
                if !self.pl_item_names.is_empty() {
                    let idx = self.box_idx;
                    if let Ok(mut pl) = self.playlist.lock() {
                        pl.remove_one(idx);
                    }
                    if self.box_lines_total >= 2 && self.box_idx >= self.box_lines_total - 1 {
                        self.box_idx = self.box_lines_total - 2;
                    } else if self.box_lines_total <= 1 {
                        self.box_idx = 0;
                    }
                    self.need_update = true;
                    self.playlist_rebuild();
                }
                true
            }
            KeyCode::Enter | KeyCode::Char('\r') | KeyCode::Char('\n') => {
                if !self.pl_item_names.is_empty() {
                    let idx = self.box_idx;
                    if let Ok(mut pl) = self.playlist.lock() {
                        pl.play_at(idx);
                    }
                    self.plidx_follow = true;
                }
                true
            }
            _ => false,
        }
    }

    fn handle_browse_key(&mut self, key: KeyCode, screen_lines: usize) -> bool {
        match key {
            KeyCode::Char('.') => {
                self.show_hidden_files = !self.show_hidden_files;
                self.read_dir();
                true
            }
            KeyCode::Char(';') => {
                self.search(screen_lines);
                true
            }
            KeyCode::Enter
            | KeyCode::Char('\r')
            | KeyCode::Char('\n')
            | KeyCode::Char(' ') => {
                let Some(entry) = self.dir_entries.get(self.box_idx).cloned() else {
                    return true;
                };
                let joined = Path::new(&self.current_dir)
                    .join(&entry.path)
                    .to_string_lossy()
                    .into_owned();
                if !entry.is_file && key != KeyCode::Char(' ') {
                    self.current_dir = joined;
                    self.read_dir();
                    self.box_start = 0;
                    self.box_idx = 0;
                    return true;
                }
                self.add_item(&joined);
                self.playlist_rebuild();
                self.box_switch(BoxType::Playlist);
                true
            }
            _ => false,
        }
    }

    fn handle_edit_box_key(&mut self, key: KeyCode, screen: &mut dyn NcursesScreen) {
        let box_kind = self.box_type;
        let search = box_kind == BoxType::Search;
        let fsearch = box_kind == BoxType::FSearch;

        match key {
            KeyCode::CtrlL | KeyCode::Clear => {
                screen.clear();
                return;
            }
            KeyCode::Enter | KeyCode::Char('\r') | KeyCode::Char('\n') => {
                if search || fsearch {
                    self.search(screen.lines());
                } else {
                    let open_val = self.open_chain.clone();
                    self.add_item(&open_val);
                    self.playlist_rebuild();
                    self.plidx_follow = true;
                }
                self.box_type = self.previous_box_type;
                return;
            }
            KeyCode::Escape => {
                if screen.next_key() == KeyCode::Err {
                    self.box_type = BoxType::Playlist;
                }
                return;
            }
            KeyCode::CtrlW => {
                if search {
                    self.search_chain.clear();
                } else if fsearch {
                    self.fsearch_chain.clear();
                } else {
                    self.open_chain.clear();
                }
            }
            KeyCode::Backspace | KeyCode::Char('\x7f') => {
                if search {
                    remove_last_utf8_entity(&mut self.search_chain);
                } else if fsearch {
                    remove_last_utf8_entity(&mut self.fsearch_chain);
                } else {
                    remove_last_utf8_entity(&mut self.open_chain);
                }
            }
            KeyCode::Char(ch) => {
                if search {
                    if self.search_chain.len() < 19 {
                        self.search_chain.push(ch);
                    }
                } else if fsearch {
                    if self.fsearch_chain.len() < 254 {
                        self.fsearch_chain.push(ch);
                    }
                } else if self.open_chain.len() < 49 {
                    self.open_chain.push(ch);
                }
            }
            _ => {}
        }

        if search || fsearch {
            self.search(screen.lines());
        }
    }

    fn handle_common_key(&mut self, key: KeyCode, screen: &mut dyn NcursesScreen) {
        match key {
            KeyCode::Escape => {
                if screen.next_key() != KeyCode::Err {
                    return;
                }
                self.quit_requested = true;
                self.alive.store(false, AtomicOrdering::Relaxed);
                return;
            }
            KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Exit => {
                self.quit_requested = true;
                self.alive.store(false, AtomicOrdering::Relaxed);
                return;
            }
            KeyCode::Char('h') | KeyCode::Char('H') => {
                self.box_switch(BoxType::Help);
                return;
            }
            KeyCode::Char('i') => {
                self.box_switch(BoxType::Info);
                return;
            }
            KeyCode::Char('M') => {
                self.box_switch(BoxType::Meta);
                return;
            }
            KeyCode::Char('L') => {
                self.box_switch(BoxType::Log);
                return;
            }
            KeyCode::Char('P') => {
                self.box_switch(BoxType::Playlist);
                return;
            }
            KeyCode::Char('B') => {
                self.box_switch(BoxType::Browse);
                return;
            }
            KeyCode::Char('S') => {
                self.box_switch(BoxType::Stats);
                return;
            }
            KeyCode::Char('E') => {
                self.box_switch(BoxType::Equalizer);
                return;
            }
            KeyCode::Char('/') => {
                self.plidx_follow = false;
                if self.box_type == BoxType::Browse {
                    self.box_switch(BoxType::FSearch);
                } else {
                    self.box_switch(BoxType::Search);
                }
                return;
            }
            KeyCode::Char('A') => {
                self.open_chain.clear();
                self.box_switch(BoxType::Open);
                return;
            }
            KeyCode::Right => {
                self.change_position(0.01);
                return;
            }
            KeyCode::Left => {
                self.change_position(-0.01);
                return;
            }
            KeyCode::Char('f') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.toggle_fullscreen();
                }
                return;
            }
            KeyCode::Char(' ') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.toggle_pause();
                }
                return;
            }
            KeyCode::Char('s') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.stop();
                }
                return;
            }
            KeyCode::Char('e') => {
                self.eject();
                return;
            }
            KeyCode::Char('[') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.select_prev_title();
                }
                return;
            }
            KeyCode::Char(']') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.select_next_title();
                }
                return;
            }
            KeyCode::Char('<') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.select_prev_chapter();
                }
                return;
            }
            KeyCode::Char('>') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.select_next_chapter();
                }
                return;
            }
            KeyCode::Char('p') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.prev();
                }
            }
            KeyCode::Char('n') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.next();
                }
            }
            KeyCode::Char('a') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.increment_volume(1);
                }
            }
            KeyCode::Char('z') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.decrement_volume(1);
                }
            }
            KeyCode::Char('m') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.toggle_mute();
                }
            }
            KeyCode::Char('c') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.select_next_track(EsCategory::Audio);
                }
            }
            KeyCode::Char('v') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.select_next_track(EsCategory::Spu);
                }
            }
            KeyCode::Char('b') => {
                if let Ok(mut pl) = self.playlist.lock() {
                    pl.player.select_next_track(EsCategory::Video);
                }
            }
            KeyCode::CtrlL | KeyCode::Clear => {}
            _ => return,
        }

        screen.clear();
    }

    fn handle_list_key(&mut self, key: KeyCode, screen_lines: usize) -> bool {
        match key {
            KeyCode::Select | KeyCode::End => {
                self.box_idx = self.box_lines_total.saturating_sub(1);
            }
            KeyCode::Home => {
                self.box_idx = 0;
            }
            KeyCode::Up => {
                self.box_idx = self.box_idx.saturating_sub(1);
            }
            KeyCode::Down => {
                self.box_idx = self.box_idx.saturating_add(1);
            }
            KeyCode::PageUp => {
                self.box_idx = self.box_idx.saturating_sub(self.box_height);
            }
            KeyCode::PageDown => {
                self.box_idx = self.box_idx.saturating_add(self.box_height);
            }
            _ => return false,
        }

        self.check_idx(screen_lines);

        if self.box_type == BoxType::Playlist {
            if let Ok(pl) = self.playlist.lock() {
                self.plidx_follow = (self.box_idx as isize) == pl.current_index;
            }
        }
        true
    }

    /// Dispatch one key event from `screen` (`HandleKey()`).
    pub fn handle_key(&mut self, screen: &mut dyn NcursesScreen) {
        let key = screen.next_key();
        if key == KeyCode::Err {
            return;
        }
        let cur_box = self.box_type;
        let screen_lines = screen.lines();

        if cur_box.is_edit_box() {
            self.handle_edit_box_key(key, screen);
            return;
        }

        if cur_box == BoxType::None {
            match key {
                KeyCode::Select | KeyCode::End => self.change_position(0.99),
                KeyCode::Home => self.change_position(-1.0),
                KeyCode::Up => self.change_position(0.05),
                KeyCode::Down => self.change_position(-0.05),
                other => self.handle_common_key(other, screen),
            }
            return;
        }

        if cur_box == BoxType::Browse && self.handle_browse_key(key, screen_lines) {
            return;
        }
        if cur_box == BoxType::Playlist && self.handle_playlist_key(key, screen_lines) {
            return;
        }
        if cur_box == BoxType::Equalizer && self.handle_equalizer_key(key) {
            return;
        }
        if cur_box == BoxType::Presets && self.handle_presets_key(key) {
            return;
        }
        if self.handle_list_key(key, screen_lines) {
            return;
        }

        self.handle_common_key(key, screen);
    }

    /// Execute one render + input tick (equivalent to one iteration of `Run()`).
    pub fn step(&mut self, screen: &mut dyn NcursesScreen) {
        self.redraw(screen);
        self.handle_key(screen);
    }
}

impl fmt::Debug for NcursesIntf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NcursesIntf")
            .field("alive", &self.is_alive())
            .field("box_type", &self.box_type)
            .field("box_idx", &self.box_idx)
            .field("box_start", &self.box_start)
            .field("pl_items", &self.pl_item_names.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_and_theme_parsing() {
        let colors = parse_colors_config("yellow=FF8000,cyan=00E5CC").unwrap();
        assert_eq!(colors.len(), 2);
        assert_eq!(colors[0].0, ColorId::Yellow);
        assert_eq!(colors[0].1, ShortColor::from_rgb24(0xFF8000));
        assert_eq!(colors[1].0, ColorId::Cyan);

        let theme = parse_theme_config(
            "title=yellow:black,box=cyan:black,playlist=cyan:black-yellow:black",
            64,
        )
        .unwrap();
        assert_eq!(theme.playlist_colors, 2);
        assert_eq!(
            theme.pairs[ColorElement::Title as usize],
            ColorPair {
                fg: ColorId::Yellow,
                bg: ColorId::Black,
            }
        );
        assert_eq!(
            theme.pairs[ColorElement::Playlist as usize],
            ColorPair {
                fg: ColorId::Cyan,
                bg: ColorId::Black,
            }
        );
        assert!(parse_theme_config("bad_elem=red:black", 64).is_err());
    }

    #[test]
    fn test_ellipsize_and_utf8_helpers() {
        assert_eq!(format_padded_ellipsized("abc", 5), "abc  ");
        let ellipsized = format_padded_ellipsized("0123456789abcdef", 12);
        assert_eq!(str_display_width(&ellipsized), 12);
        assert!(ellipsized.contains("..."));

        let mut s = "café".to_string();
        remove_last_utf8_entity(&mut s);
        assert_eq!(s, "caf");
    }

    #[test]
    fn test_disc_device_and_equalizer_bands() {
        assert_eq!(
            get_disc_device("dvd:///dev/sr0", |_| Some("/dev/dvd".into())),
            Some("/dev/sr0".into())
        );
        assert_eq!(
            get_disc_device("cdda://@2", |_| Some("/dev/cdrom".into())),
            Some("/dev/cdrom".into())
        );
        assert_eq!(
            get_disc_device("/media/movie.mkv@1", |_| None),
            Some("/media/movie.mkv".into())
        );

        let mut bands = [0.0f32; EQZ_BANDS_MAX];
        bands[0] = 3.5;
        bands[1] = -2.25;
        let encoded = format_equalizer_bands(&bands);
        let decoded = parse_equalizer_bands(&encoded).unwrap();
        assert!((decoded[0] - 3.5).abs() < 1e-4);
        assert!((decoded[1] + 2.25).abs() < 1e-4);
        assert_eq!(find_preset_index("rock"), Some(13));
    }

    #[test]
    fn test_msg_ring_buffer_and_playlist_ui_flow() {
        let mut ring = MsgRingBuffer::new(1); // Warn and below
        let meta = VlcLogEntry {
            object_id: 1,
            object_type: "intf".into(),
            module: "ncurses".into(),
            header: None,
        };
        assert!(!ring.push(LogLevel::Dbg, meta.clone(), "ignored debug"));
        for i in 0..55 {
            assert!(ring.push(LogLevel::Info, meta.clone(), format!("msg-{i}")));
        }
        let ordered = ring.iter_in_order();
        assert_eq!(ordered.len(), MSG_RING_SIZE);
        assert_eq!(ordered.first().unwrap().msg, "msg-5");
        assert_eq!(ordered.last().unwrap().msg, "msg-54");

        let mut intf = NcursesIntf::new(".");
        {
            let mut pl = intf.playlist.lock().unwrap();
            pl.append_one(MediaItem::new("file:///b.mp3", Some("Beta".into())));
            pl.append_one(MediaItem::new("file:///a.mp3", Some("Alpha".into())));
        }
        intf.playlist_rebuild();

        let mut screen = VirtualScreen::new(80, 24);
        screen.push_key(KeyCode::Char('o')); // sort ascending
        screen.push_key(KeyCode::Char('n')); // play next
        screen.push_key(KeyCode::Char('h')); // switch to Help box
        screen.push_key(KeyCode::Char('q')); // quit

        for _ in 0..4 {
            intf.step(&mut screen);
        }

        assert_eq!(intf.pl_item_names, vec!["Alpha", "Beta"]);
        assert_eq!(intf.box_type, BoxType::Help);
        assert!(intf.quit_requested);
        assert!(!intf.is_alive());
        assert!(screen.rows[0].contains("VLC media player"));
    }
}
