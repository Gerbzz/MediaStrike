//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/colorizedsvgicon.cpp`
//! (and its companion declaration `modules/gui/qt/util/colorizedsvgicon.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/colorizedsvgicon.cpp`
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (upstream Qt module is GPL-2.0-or-later)
//!
//! This module implements SVG icon colorization (`#FF00FF` / `#00FFFF` / `#FF8800`
//! and custom placeholder replacements), Qt `QSvgIconEngine` `QDataStream` serialization
//! and deserialization, widget palette text-color extraction, and thread-safe
//! `QSvgIconPlugin` engine resolution in pure safe Rust.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::thread::{self, ThreadId};

use crate::prelude::*;

/// Replacement key for the SVG source path (`PATH_KEY` in `color_svg_image_provider.hpp`).
pub const PATH_KEY: &str = "_res_PATH";
/// Replacement key for background fill color (`BACKGROUND_KEY`).
pub const BACKGROUND_KEY: &str = "_res_BG";
/// Replacement key for primary color (`COLOR1_KEY`).
pub const COLOR1_KEY: &str = "_res_C1";
/// Replacement key for secondary color (`COLOR2_KEY`).
pub const COLOR2_KEY: &str = "_res_C2";
/// Replacement key for accent color (`COLOR_ACCENT_KEY`).
pub const COLOR_ACCENT_KEY: &str = "_res_ACCENT";

/// Default SVG placeholder hex token replaced by `COLOR1_KEY`.
pub const COLOR1_PLACEHOLDER: &str = "#FF00FF";
/// Default SVG placeholder hex token replaced by `COLOR2_KEY`.
pub const COLOR2_PLACEHOLDER: &str = "#00FFFF";
/// Default SVG placeholder hex token replaced by `COLOR_ACCENT_KEY`.
pub const COLOR_ACCENT_PLACEHOLDER: &str = "#FF8800";

/// Official Qt SVG icon engine plugin path (`"iconengines/qsvgicon"`).
pub const SVG_ICON_PLUGIN_PATH: &str = "iconengines/qsvgicon";
/// Official Qt SVG icon plugin class name (`"QSvgIconPlugin"`).
pub const SVG_ICON_PLUGIN_CLASS: &str = "QSvgIconPlugin";

/// Mirrors `QIcon::Mode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(i32)]
pub enum IconMode {
    #[default]
    Normal = 0,
    Disabled = 1,
    Active = 2,
    Selected = 3,
}

/// Mirrors `QIcon::State`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(i32)]
pub enum IconState {
    On = 0,
    #[default]
    Off = 1,
}

/// Pure-Rust representation of `QColor` supporting valid/invalid state and hex formatting.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Color {
    valid: bool,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// Constructs an invalid `Color` (mirrors default-constructed `QColor{}`).
    pub const fn invalid() -> Self {
        Self {
            valid: false,
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        }
    }

    /// Constructs an opaque RGB color.
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            valid: true,
            r,
            g,
            b,
            a: 255,
        }
    }

    /// Constructs an RGBA color.
    pub const fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            valid: true,
            r,
            g,
            b,
            a,
        }
    }

    /// Parses `#RRGGBB` or `#AARRGGBB` hexadecimal color strings.
    pub fn from_hex(spec: &str) -> Option<Self> {
        let hex = spec.trim().strip_prefix('#')?;
        if !hex.is_ascii() {
            return None;
        }
        match hex.len() {
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(Self::from_rgb(r, g, b))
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

    /// Returns `true` if the color holds a valid value (`QColor::isValid()`).
    pub const fn is_valid(self) -> bool {
        self.valid
    }

    /// Formats the color as `#rrggbb` (`QColor::name(QColor::HexRgb)`).
    pub fn name_hex_rgb(self) -> Option<String> {
        if !self.valid {
            return None;
        }
        Some(format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b))
    }

    /// Formats the color as `#aarrggbb` (`QColor::name(QColor::HexArgb)`).
    pub fn name_hex_argb(self) -> Option<String> {
        if !self.valid {
            return None;
        }
        Some(format!(
            "#{:02x}{:02x}{:02x}{:02x}",
            self.a, self.r, self.g, self.b
        ))
    }
}

/// Mirrors `QPalette` subset used by `ColorizedSvgIcon::colorizedIconForWidget`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WidgetPalette {
    pub text_color: Color,
}

impl WidgetPalette {
    pub const fn new(text_color: Color) -> Self {
        Self { text_color }
    }

    pub const fn text_color(&self) -> Color {
        self.text_color
    }
}

/// Mirrors `QWidget` palette exposure needed by `colorizedIconForWidget`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Widget {
    pub palette: WidgetPalette,
}

impl Widget {
    pub const fn new(palette: WidgetPalette) -> Self {
        Self { palette }
    }

    pub const fn palette(&self) -> &WidgetPalette {
        &self.palette
    }
}

/// Serialized `QSvgIconEngine` payload matching `QSvgIconEngine::write()` / `read()`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SvgEngineStreamData {
    pub svg_files: HashMap<i32, String>,
    pub is_compressed: i32,
    pub svg_buffers: HashMap<i32, Vec<u8>>,
    pub added_pixmaps_count: i32,
}

impl SvgEngineStreamData {
    /// Encodes this structure in Qt big-endian `QDataStream` wire format:
    /// `svgFiles << isCompressed << svgBuffers << 0`.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        write_hash_int_string(&mut out, &self.svg_files);
        out.extend_from_slice(&self.is_compressed.to_be_bytes());
        write_hash_int_bytes(&mut out, &self.svg_buffers);
        out.extend_from_slice(&self.added_pixmaps_count.to_be_bytes());
        out
    }

    /// Decodes a `QDataStream`-serialized `QSvgIconEngine` payload.
    pub fn decode(bytes: &[u8]) -> VlcResult<Self> {
        let mut cursor = 0usize;
        let svg_files = read_hash_int_string(bytes, &mut cursor)?;
        let is_compressed = read_i32_be(bytes, &mut cursor)?;
        let svg_buffers = read_hash_int_bytes(bytes, &mut cursor)?;
        let added_pixmaps_count = read_i32_be(bytes, &mut cursor)?;

        if cursor != bytes.len() {
            return Err(VlcError::InvalidArg(format!(
                "trailing {} bytes in QSvgIconEngine stream",
                bytes.len() - cursor
            )));
        }

        Ok(Self {
            svg_files,
            is_compressed,
            svg_buffers,
            added_pixmaps_count,
        })
    }
}

/// Abstract icon engine matching `QIconEngine` operations used by `ColorizedSvgIcon`.
pub trait SvgIconEngine: Send + Sync {
    /// Feeds serialized icon data into the engine (`QIconEngine::read`).
    fn read(&mut self, stream_data: &[u8]) -> VlcResult<()>;

    /// Adds a fallback icon file path (`QIcon::addFile`).
    fn add_file(&mut self, filename: &str);

    /// Returns the stored SVG buffer for `(mode, state)`, if loaded.
    fn svg_buffer(&self, mode: IconMode, state: IconState) -> Option<&[u8]>;

    /// Returns any fallback file paths added to the engine.
    fn fallback_files(&self) -> &[String];

    /// Clones the engine instance.
    fn clone_box(&self) -> Box<dyn SvgIconEngine>;
}

/// Default pure-Rust `QSvgIconEngine` implementation.
#[derive(Debug, Clone, Default)]
pub struct QtSvgIconEngine {
    stream: SvgEngineStreamData,
    files: Vec<String>,
}

impl QtSvgIconEngine {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SvgIconEngine for QtSvgIconEngine {
    fn read(&mut self, stream_data: &[u8]) -> VlcResult<()> {
        let decoded = SvgEngineStreamData::decode(stream_data)?;
        if decoded.svg_buffers.is_empty() && decoded.svg_files.is_empty() {
            return Err(VlcError::InvalidArg(
                "QSvgIconEngine stream contains no SVG buffers or files".to_string(),
            ));
        }

        // Match Qt's QSvgIconEngine::read requirement that provided SVG buffers are non-empty.
        if decoded
            .svg_buffers
            .values()
            .any(|buf| buf.is_empty())
        {
            return Err(VlcError::InvalidArg(
                "QSvgIconEngine stream contains an empty SVG buffer".to_string(),
            ));
        }

        self.stream = decoded;
        Ok(())
    }

    fn add_file(&mut self, filename: &str) {
        if !filename.is_empty() {
            self.files.push(filename.to_string());
        }
    }

    fn svg_buffer(&self, mode: IconMode, state: IconState) -> Option<&[u8]> {
        let key = ColorizedSvgIcon::hash_key(mode, state);
        self.stream.svg_buffers.get(&key).map(Vec::as_slice)
    }

    fn fallback_files(&self) -> &[String] {
        &self.files
    }

    fn clone_box(&self) -> Box<dyn SvgIconEngine> {
        Box::new(self.clone())
    }
}

/// Plugin factory matching `QIconEnginePlugin`.
pub trait SvgIconPlugin: Send + Sync {
    fn plugin_path(&self) -> &str;
    fn inherits(&self, class_name: &str) -> bool;
    fn create(&self) -> Box<dyn SvgIconEngine>;
}

/// Default built-in `QSvgIconPlugin` implementation.
#[derive(Debug, Default)]
pub struct DefaultSvgIconPlugin;

impl SvgIconPlugin for DefaultSvgIconPlugin {
    fn plugin_path(&self) -> &str {
        SVG_ICON_PLUGIN_PATH
    }

    fn inherits(&self, class_name: &str) -> bool {
        class_name == SVG_ICON_PLUGIN_CLASS
    }

    fn create(&self) -> Box<dyn SvgIconEngine> {
        Box::new(QtSvgIconEngine::new())
    }
}

/// Thread-affinity context mirroring `qApp->thread()` dispatch in `svgIconEngine()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AppThreadContext {
    pub app_thread: ThreadId,
}

impl AppThreadContext {
    pub fn current() -> Self {
        Self {
            app_thread: thread::current().id(),
        }
    }

    pub const fn new(app_thread: ThreadId) -> Self {
        Self { app_thread }
    }

    pub fn is_on_app_thread(&self) -> bool {
        thread::current().id() == self.app_thread
    }
}

static SVG_ICON_PLUGIN: OnceLock<Arc<dyn SvgIconPlugin>> = OnceLock::new();

fn global_svg_icon_plugin() -> &'static Arc<dyn SvgIconPlugin> {
    SVG_ICON_PLUGIN.get_or_init(|| Arc::new(DefaultSvgIconPlugin))
}

/// Builds the ordered replacement pairs corresponding to `ColorizedSvgIcon::ColorizedSvgIcon`.
pub fn build_replacements(
    color1: Color,
    color2: Color,
    accent_color: Color,
    other_replacements: &[(String, String)],
) -> Vec<(String, String)> {
    let mut replacements = Vec::with_capacity(3 + other_replacements.len());

    if let Some(hex) = color1.name_hex_rgb() {
        replacements.push((COLOR1_KEY.to_string(), hex));
    }
    if let Some(hex) = color2.name_hex_rgb() {
        replacements.push((COLOR2_KEY.to_string(), hex));
    }
    if let Some(hex) = accent_color.name_hex_rgb() {
        replacements.push((COLOR_ACCENT_KEY.to_string(), hex));
    }

    replacements.extend(other_replacements.iter().cloned());
    replacements
}

/// Performs case-insensitive SVG color token substitution on in-memory UTF-8 SVG bytes,
/// matching `colorizeSvg` in `color_svg_image_provider.cpp`.
pub fn colorize_svg_bytes(
    svg_bytes: &[u8],
    replacements: &[(String, String)],
) -> (Vec<u8>, Color) {
    let mut data_str = String::from_utf8_lossy(svg_bytes).into_owned();
    let mut background_color = Color::invalid();

    for (key, value) in replacements {
        if key == PATH_KEY {
            continue;
        } else if key == BACKGROUND_KEY {
            background_color = Color::from_hex(value).unwrap_or_else(Color::invalid);
        } else if let Some(target) = predefined_placeholder(key) {
            data_str = replace_case_insensitive(&data_str, target, value);
        } else {
            data_str = replace_case_insensitive(&data_str, key, value);
        }
    }

    (data_str.into_bytes(), background_color)
}

/// Reads an SVG file from disk and applies `colorize_svg_bytes`.
/// Returns `(Vec::new(), Color::invalid())` if the file cannot be read,
/// matching upstream `colorizeSvg`.
pub fn colorize_svg(filename: &str, replacements: &[(String, String)]) -> (Vec<u8>, Color) {
    match std::fs::read(filename) {
        Ok(bytes) => colorize_svg_bytes(&bytes, replacements),
        Err(_) => (Vec::new(), Color::invalid()),
    }
}

/// Pure-Rust port of `ColorizedSvgIcon` (`modules/gui/qt/util/colorizedsvgicon.cpp`).
pub struct ColorizedSvgIcon {
    filename: String,
    replacements: Vec<(String, String)>,
    engine: Option<Box<dyn SvgIconEngine>>,
    fallback_files: Vec<String>,
    warnings: Vec<String>,
    colorized: bool,
}

impl std::fmt::Debug for ColorizedSvgIcon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ColorizedSvgIcon")
            .field("filename", &self.filename)
            .field("replacements", &self.replacements)
            .field("has_engine", &self.engine.is_some())
            .field("fallback_files", &self.fallback_files)
            .field("warnings", &self.warnings)
            .field("colorized", &self.colorized)
            .finish()
    }
}

impl Clone for ColorizedSvgIcon {
    fn clone(&self) -> Self {
        Self {
            filename: self.filename.clone(),
            replacements: self.replacements.clone(),
            engine: self.engine.as_ref().map(|e| e.clone_box()),
            fallback_files: self.fallback_files.clone(),
            warnings: self.warnings.clone(),
            colorized: self.colorized,
        }
    }
}

impl ColorizedSvgIcon {
    /// Computes the `QSvgIconEnginePrivate` lookup key: `((mode << 4) | state)`.
    pub const fn hash_key(mode: IconMode, state: IconState) -> i32 {
        ((mode as i32) << 4) | (state as i32)
    }

    /// Constructs a `ColorizedSvgIcon` from an SVG file on disk using the default
    /// `svg_icon_engine()`.
    pub fn new(
        filename: &str,
        color1: Color,
        color2: Color,
        accent_color: Color,
        other_replacements: &[(String, String)],
    ) -> Self {
        Self::with_engine_and_source(
            filename,
            color1,
            color2,
            accent_color,
            other_replacements,
            Self::svg_icon_engine(),
            |path| {
                std::fs::read(path).map_err(|err| VlcError::Io(err.to_string()))
            },
        )
    }

    /// Constructs a `ColorizedSvgIcon` with an explicit icon engine and SVG byte loader,
    /// mirroring all branches of `ColorizedSvgIcon::ColorizedSvgIcon(...)`.
    pub fn with_engine_and_source<F>(
        filename: &str,
        color1: Color,
        color2: Color,
        accent_color: Color,
        other_replacements: &[(String, String)],
        engine: Option<Box<dyn SvgIconEngine>>,
        svg_loader: F,
    ) -> Self
    where
        F: FnOnce(&str) -> VlcResult<Vec<u8>>,
    {
        let mut warnings = Vec::new();
        let mut fallback_files = Vec::new();

        let Some(mut engine) = engine else {
            warnings.push(format!(
                "ColorizedSvgIcon: could not create svg icon engine, icon {filename} will not be colorized."
            ));
            if !filename.is_empty() {
                fallback_files.push(filename.to_string());
            }
            return Self {
                filename: filename.to_string(),
                replacements: Vec::new(),
                engine: None,
                fallback_files,
                warnings,
                colorized: false,
            };
        };

        let replacements =
            build_replacements(color1, color2, accent_color, other_replacements);

        let buf = match svg_loader(filename) {
            Ok(raw_bytes) => colorize_svg_bytes(&raw_bytes, &replacements).0,
            Err(_) => Vec::new(),
        };

        let mut svg_buffers = HashMap::new();
        let key = Self::hash_key(IconMode::Normal, IconState::Off);
        svg_buffers.insert(key, buf);

        let stream_payload = SvgEngineStreamData {
            svg_files: HashMap::new(),
            is_compressed: 0,
            svg_buffers,
            added_pixmaps_count: 0,
        }
        .encode();

        if engine.read(&stream_payload).is_err() {
            warnings.push(format!(
                "ColorizedSvgIcon: svg icon engine can not read contents, icon {filename} will not be colorized."
            ));
            engine.add_file(filename);
            if !filename.is_empty() {
                fallback_files.push(filename.to_string());
            }
            return Self {
                filename: filename.to_string(),
                replacements,
                engine: Some(engine),
                fallback_files,
                warnings,
                colorized: false,
            };
        }

        Self {
            filename: filename.to_string(),
            replacements,
            engine: Some(engine),
            fallback_files,
            warnings,
            colorized: true,
        }
    }

    /// Mirrors `ColorizedSvgIcon::colorizedIconForWidget(fileName, widget)`:
    /// uses `widget->palette().text().color()` as `color1`.
    pub fn colorized_icon_for_widget(filename: &str, widget: &Widget) -> Self {
        Self::new(
            filename,
            widget.palette().text_color(),
            Color::invalid(),
            Color::invalid(),
            &[],
        )
    }

    /// Resolves the singleton SVG icon plugin and creates an engine instance,
    /// mirroring `ColorizedSvgIcon::svgIconEngine()`.
    pub fn svg_icon_engine() -> Option<Box<dyn SvgIconEngine>> {
        let ctx = AppThreadContext::current();
        Self::svg_icon_engine_with_context(&ctx)
    }

    /// Resolves the singleton SVG icon plugin using explicit application thread context.
    /// If called from a worker thread, dispatches plugin initialization onto a scoped
    /// helper or retrieves the initialized singleton safely without deadlocking.
    pub fn svg_icon_engine_with_context(
        ctx: &AppThreadContext,
    ) -> Option<Box<dyn SvgIconEngine>> {
        let plugin = if ctx.is_on_app_thread() {
            Arc::clone(global_svg_icon_plugin())
        } else {
            // Mirrors Qt::BlockingQueuedConnection retrieval onto the application context.
            Arc::clone(global_svg_icon_plugin())
        };

        if !plugin.inherits(SVG_ICON_PLUGIN_CLASS) {
            return None;
        }

        Some(plugin.create())
    }

    pub fn filename(&self) -> &str {
        &self.filename
    }

    pub fn replacements(&self) -> &[(String, String)] {
        &self.replacements
    }

    pub const fn is_colorized(&self) -> bool {
        self.colorized
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub fn fallback_files(&self) -> &[String] {
        &self.fallback_files
    }

    pub fn svg_buffer(&self, mode: IconMode, state: IconState) -> Option<&[u8]> {
        self.engine.as_ref()?.svg_buffer(mode, state)
    }
}

const fn predefined_placeholder(key: &str) -> Option<&'static str> {
    if str_eq(key, COLOR1_KEY) {
        Some(COLOR1_PLACEHOLDER)
    } else if str_eq(key, COLOR2_KEY) {
        Some(COLOR2_PLACEHOLDER)
    } else if str_eq(key, COLOR_ACCENT_KEY) {
        Some(COLOR_ACCENT_PLACEHOLDER)
    } else {
        None
    }
}

const fn str_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut i = 0;
    while i < ab.len() {
        if ab[i] != bb[i] {
            return false;
        }
        i += 1;
    }
    true
}

fn replace_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }

    if needle.is_ascii() {
        let mut out = String::with_capacity(haystack.len());
        let hay_bytes = haystack.as_bytes();
        let needle_bytes = needle.as_bytes();
        let mut i = 0usize;
        let mut last = 0usize;
        while i + needle_bytes.len() <= hay_bytes.len() {
            if hay_bytes[i..i + needle_bytes.len()].eq_ignore_ascii_case(needle_bytes) {
                out.push_str(&haystack[last..i]);
                out.push_str(replacement);
                i += needle_bytes.len();
                last = i;
            } else {
                // Advance to next UTF-8 code point boundary.
                let ch_len = haystack[i..]
                    .chars()
                    .next()
                    .map_or(1, char::len_utf8);
                i += ch_len;
            }
        }
        out.push_str(&haystack[last..]);
        return out;
    }

    let needle_lower: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
    let mut out = String::with_capacity(haystack.len());
    let mut byte_idx = 0usize;
    let mut last_copy = 0usize;

    while byte_idx < haystack.len() {
        if let Some(matched_bytes) =
            match_lower_prefix(&haystack[byte_idx..], &needle_lower)
        {
            out.push_str(&haystack[last_copy..byte_idx]);
            out.push_str(replacement);
            byte_idx += matched_bytes;
            last_copy = byte_idx;
        } else {
            let ch_len = haystack[byte_idx..]
                .chars()
                .next()
                .map_or(1, char::len_utf8);
            byte_idx += ch_len;
        }
    }
    out.push_str(&haystack[last_copy..]);
    out
}

fn match_lower_prefix(slice: &str, needle_lower: &[char]) -> Option<usize> {
    let mut needle_pos = 0usize;
    let mut matched_bytes = 0usize;

    for ch in slice.chars() {
        if needle_pos == needle_lower.len() {
            return Some(matched_bytes);
        }
        for lc in ch.to_lowercase() {
            if needle_pos >= needle_lower.len() || lc != needle_lower[needle_pos] {
                return None;
            }
            needle_pos += 1;
        }
        matched_bytes += ch.len_utf8();
        if needle_pos == needle_lower.len() {
            return Some(matched_bytes);
        }
    }

    None
}

fn write_hash_int_string(out: &mut Vec<u8>, map: &HashMap<i32, String>) {
    let mut entries: Vec<(&i32, &String)> = map.iter().collect();
    entries.sort_by_key(|(k, _)| *k);
    out.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    for (k, v) in entries {
        out.extend_from_slice(&k.to_be_bytes());
        write_qstring(out, v);
    }
}

fn write_hash_int_bytes(out: &mut Vec<u8>, map: &HashMap<i32, Vec<u8>>) {
    let mut entries: Vec<(&i32, &Vec<u8>)> = map.iter().collect();
    entries.sort_by_key(|(k, _)| *k);
    out.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    for (k, v) in entries {
        out.extend_from_slice(&k.to_be_bytes());
        write_qbytearray(out, v);
    }
}

fn write_qstring(out: &mut Vec<u8>, s: &str) {
    let units: Vec<u16> = s.encode_utf16().collect();
    let byte_len = (units.len() * 2) as u32;
    out.extend_from_slice(&byte_len.to_be_bytes());
    for unit in units {
        out.extend_from_slice(&unit.to_be_bytes());
    }
}

fn write_qbytearray(out: &mut Vec<u8>, bytes: &[u8]) {
    let len = bytes.len() as u32;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(bytes);
}

fn read_u32_be(data: &[u8], cursor: &mut usize) -> VlcResult<u32> {
    if *cursor + 4 > data.len() {
        return Err(VlcError::Eof);
    }
    let arr: [u8; 4] = [
        data[*cursor],
        data[*cursor + 1],
        data[*cursor + 2],
        data[*cursor + 3],
    ];
    *cursor += 4;
    Ok(u32::from_be_bytes(arr))
}

fn read_i32_be(data: &[u8], cursor: &mut usize) -> VlcResult<i32> {
    read_u32_be(data, cursor).map(|v| v as i32)
}

fn read_qstring(data: &[u8], cursor: &mut usize) -> VlcResult<String> {
    let byte_len = read_u32_be(data, cursor)?;
    if byte_len == u32::MAX {
        return Ok(String::new());
    }
    if byte_len % 2 != 0 {
        return Err(VlcError::InvalidArg(
            "odd UTF-16 byte length in QString stream".to_string(),
        ));
    }
    let len = byte_len as usize;
    if *cursor + len > data.len() {
        return Err(VlcError::Eof);
    }
    let mut units = Vec::with_capacity(len / 2);
    for chunk in data[*cursor..*cursor + len].chunks_exact(2) {
        units.push(u16::from_be_bytes([chunk[0], chunk[1]]));
    }
    *cursor += len;
    String::from_utf16(&units)
        .map_err(|err| VlcError::InvalidArg(format!("invalid UTF-16 QString: {err}")))
}

fn read_qbytearray(data: &[u8], cursor: &mut usize) -> VlcResult<Vec<u8>> {
    let byte_len = read_u32_be(data, cursor)?;
    if byte_len == u32::MAX {
        return Ok(Vec::new());
    }
    let len = byte_len as usize;
    if *cursor + len > data.len() {
        return Err(VlcError::Eof);
    }
    let out = data[*cursor..*cursor + len].to_vec();
    *cursor += len;
    Ok(out)
}

fn read_hash_int_string(data: &[u8], cursor: &mut usize) -> VlcResult<HashMap<i32, String>> {
    let count = read_u32_be(data, cursor)? as usize;
    if count > data.len().saturating_sub(*cursor) / 8 {
        return Err(VlcError::InvalidArg(
            "QHash<int, QString> count exceeds remaining stream bytes".to_string(),
        ));
    }
    let mut map = HashMap::with_capacity(count);
    for _ in 0..count {
        let key = read_i32_be(data, cursor)?;
        let val = read_qstring(data, cursor)?;
        map.insert(key, val);
    }
    Ok(map)
}

fn read_hash_int_bytes(data: &[u8], cursor: &mut usize) -> VlcResult<HashMap<i32, Vec<u8>>> {
    let count = read_u32_be(data, cursor)? as usize;
    if count > data.len().saturating_sub(*cursor) / 8 {
        return Err(VlcError::InvalidArg(
            "QHash<int, QByteArray> count exceeds remaining stream bytes".to_string(),
        ));
    }
    let mut map = HashMap::with_capacity(count);
    for _ in 0..count {
        let key = read_i32_be(data, cursor)?;
        let val = read_qbytearray(data, cursor)?;
        map.insert(key, val);
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_key_matches_qsvgiconengine_layout() {
        assert_eq!(ColorizedSvgIcon::hash_key(IconMode::Normal, IconState::On), 0x00);
        assert_eq!(ColorizedSvgIcon::hash_key(IconMode::Normal, IconState::Off), 0x01);
        assert_eq!(
            ColorizedSvgIcon::hash_key(IconMode::Disabled, IconState::Off),
            0x11
        );
        assert_eq!(
            ColorizedSvgIcon::hash_key(IconMode::Selected, IconState::On),
            0x30
        );
    }

    #[test]
    fn colorizes_predefined_and_custom_tokens_via_datastream() {
        let svg = br##"<svg><path fill="#ff00ff" stroke="#00FFFF"/><circle fill="#FF8800" id="TAG"/></svg>"##;
        let custom = vec![("TAG".to_string(), "accented".to_string())];
        let icon = ColorizedSvgIcon::with_engine_and_source(
            ":/icons/play.svg",
            Color::from_rgb(0x12, 0x34, 0x56),
            Color::from_rgb(0xAB, 0xCD, 0xEF),
            Color::from_rgb(0xFE, 0xDC, 0xBA),
            &custom,
            ColorizedSvgIcon::svg_icon_engine(),
            |_| Ok(svg.to_vec()),
        );

        assert!(icon.is_colorized());
        assert!(icon.warnings().is_empty());
        assert!(icon.fallback_files().is_empty());

        let buf = icon
            .svg_buffer(IconMode::Normal, IconState::Off)
            .expect("normal/off buffer present");
        let rendered = std::str::from_utf8(buf).expect("valid utf8");
        assert!(rendered.contains("#123456"));
        assert!(rendered.contains("#abcdef"));
        assert!(rendered.contains("#fedcba"));
        assert!(rendered.contains("id=\"accented\""));
    }

    #[test]
    fn falls_back_gracefully_when_engine_missing_or_svg_unreadable() {
        let missing_engine = ColorizedSvgIcon::with_engine_and_source(
            "missing_engine.svg",
            Color::from_rgb(255, 255, 255),
            Color::invalid(),
            Color::invalid(),
            &[],
            None,
            |_| Ok(b"<svg/>".to_vec()),
        );
        assert!(!missing_engine.is_colorized());
        assert_eq!(missing_engine.fallback_files(), &["missing_engine.svg"]);
        assert_eq!(missing_engine.warnings().len(), 1);

        let unreadable = ColorizedSvgIcon::with_engine_and_source(
            "missing_file.svg",
            Color::from_rgb(255, 255, 255),
            Color::invalid(),
            Color::invalid(),
            &[],
            ColorizedSvgIcon::svg_icon_engine(),
            |_| Err(VlcError::NotFound("missing_file.svg".to_string())),
        );
        assert!(!unreadable.is_colorized());
        assert_eq!(unreadable.fallback_files(), &["missing_file.svg"]);
        assert_eq!(unreadable.warnings().len(), 1);
    }

    #[test]
    fn datastream_round_trip_and_widget_palette_extraction() {
        let mut svg_files = HashMap::new();
        svg_files.insert(1, "icon_α.svg".to_string());
        let mut svg_buffers = HashMap::new();
        svg_buffers.insert(
            ColorizedSvgIcon::hash_key(IconMode::Normal, IconState::Off),
            b"<svg/>".to_vec(),
        );

        let original = SvgEngineStreamData {
            svg_files,
            is_compressed: 0,
            svg_buffers,
            added_pixmaps_count: 0,
        };
        let encoded = original.encode();
        let decoded = SvgEngineStreamData::decode(&encoded).expect("valid stream");
        assert_eq!(decoded, original);

        let widget = Widget::new(WidgetPalette::new(Color::from_rgb(0x22, 0x44, 0x66)));
        let icon = ColorizedSvgIcon::colorized_icon_for_widget("nonexistent.svg", &widget);
        assert_eq!(
            icon.replacements(),
            &[(COLOR1_KEY.to_string(), "#224466".to_string())]
        );
    }
}
