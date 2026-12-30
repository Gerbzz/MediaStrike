//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/colorizedsvgicon.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/colorizedsvgicon.hpp`
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (GNU General Public License v2.0 or later)

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Replacement key for primary SVG color (`#FF00FF` in VLC Qt SVG assets).
pub const COLOR1_KEY: &str = "_res_C1";
/// Replacement key for secondary SVG color (`#00FFFF` in VLC Qt SVG assets).
pub const COLOR2_KEY: &str = "_res_C2";
/// Replacement key for accent SVG color (`#FF8800` in VLC Qt SVG assets).
pub const COLOR_ACCENT_KEY: &str = "_res_ACCENT";

/// Default SVG template tokens replaced by `color1`, `color2`, and `accentColor`.
pub const DEFAULT_COLOR1_TOKEN: &str = "#FF00FF";
pub const DEFAULT_COLOR2_TOKEN: &str = "#00FFFF";
pub const DEFAULT_ACCENT_TOKEN: &str = "#FF8800";

/// Icon rendering mode mirroring `QIcon::Mode`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum IconMode {
    #[default]
    Normal = 0,
    Disabled = 1,
    Active = 2,
    Selected = 3,
}

/// Icon toggle state mirroring `QIcon::State`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum IconState {
    On = 0,
    #[default]
    Off = 1,
}

/// RGB color representation mirroring the subset of `QColor` used by `ColorizedSvgIcon`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SvgColor {
    valid: bool,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl SvgColor {
    /// Returns an invalid/unset color, equivalent to default-constructed `QColor{}`.
    pub const fn invalid() -> Self {
        Self {
            valid: false,
            r: 0,
            g: 0,
            b: 0,
        }
    }

    /// Constructs a valid opaque RGB color.
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            valid: true,
            r,
            g,
            b,
        }
    }

    /// Parses a `#RRGGBB` or `RRGGBB` hex string into an `SvgColor`.
    pub fn from_hex(hex: &str) -> VlcResult<Self> {
        let trimmed = hex.trim();
        let digits = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if digits.len() != 6 || !digits.is_ascii() {
            return Err(VlcError::InvalidArg(format!(
                "invalid hex RGB color: {hex}"
            )));
        }
        let r = u8::from_str_radix(&digits[0..2], 16)
            .map_err(|_| VlcError::InvalidArg(format!("invalid red channel in {hex}")))?;
        let g = u8::from_str_radix(&digits[2..4], 16)
            .map_err(|_| VlcError::InvalidArg(format!("invalid green channel in {hex}")))?;
        let b = u8::from_str_radix(&digits[4..6], 16)
            .map_err(|_| VlcError::InvalidArg(format!("invalid blue channel in {hex}")))?;
        Ok(Self::from_rgb(r, g, b))
    }

    /// Returns `true` if this color is valid (`QColor::isValid()`).
    pub const fn is_valid(self) -> bool {
        self.valid
    }

    /// Formats a valid color as lowercase `#rrggbb` (`QColor::name(QColor::HexRgb)`).
    pub fn hex_rgb(self) -> Option<String> {
        if self.valid {
            Some(format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b))
        } else {
            None
        }
    }
}

impl fmt::Display for SvgColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.hex_rgb() {
            Some(hex) => f.write_str(&hex),
            None => f.write_str("<invalid>"),
        }
    }
}

/// Minimal widget palette model mirroring `widget->palette().text().color()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WidgetPalette {
    pub text_color: SvgColor,
}

impl WidgetPalette {
    /// Creates a palette with the given foreground text color.
    pub const fn with_text_color(text_color: SvgColor) -> Self {
        Self { text_color }
    }
}

/// Minimal widget handle mirroring `const QWidget *widget` for `colorizedIconForWidget`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WidgetContext {
    pub palette: WidgetPalette,
}

impl WidgetContext {
    /// Creates a widget context with a specific palette.
    pub const fn new(palette: WidgetPalette) -> Self {
        Self { palette }
    }

    /// Returns the widget palette (`QWidget::palette()`).
    pub const fn palette(&self) -> WidgetPalette {
        self.palette
    }
}

/// Abstract icon engine mirroring `QIconEngine` operations used by `ColorizedSvgIcon`.
pub trait SvgIconEngine: Send + Sync {
    /// Reads a serialized `QSvgIconEngine` stream (`QIconEngine::read`).
    fn read(&mut self, data: &[u8]) -> bool;

    /// Adds a fallback file path (`QIconEngine::addFile`).
    fn add_file(&mut self, filename: &str);

    /// Looks up the SVG payload stored for `(mode, state)`.
    fn svg_buffer(&self, mode: IconMode, state: IconState) -> Option<&[u8]>;

    /// Returns the fallback files registered via `add_file`.
    fn fallback_files(&self) -> &[String];

    /// Clones the boxed engine instance.
    fn clone_box(&self) -> Box<dyn SvgIconEngine>;
}

/// Pure-Rust `QSvgIconEngine`-compatible backend storing keyed SVG buffers and fallback files.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DefaultSvgIconEngine {
    pub svg_files: HashMap<i32, String>,
    pub is_compressed: i32,
    pub svg_buffers: HashMap<i32, Vec<u8>>,
    pub added_pixmap_count: i32,
    pub fallback_files: Vec<String>,
}

impl DefaultSvgIconEngine {
    /// Creates an empty SVG icon engine.
    pub fn new() -> Self {
        Self::default()
    }
}

impl SvgIconEngine for DefaultSvgIconEngine {
    fn read(&mut self, data: &[u8]) -> bool {
        match deserialize_svg_engine_stream(data) {
            Ok(parsed) => {
                self.svg_files = parsed.svg_files;
                self.is_compressed = parsed.is_compressed;
                self.svg_buffers = parsed.svg_buffers;
                self.added_pixmap_count = parsed.added_pixmap_count;
                true
            }
            Err(_) => false,
        }
    }

    fn add_file(&mut self, filename: &str) {
        self.fallback_files.push(filename.to_owned());
    }

    fn svg_buffer(&self, mode: IconMode, state: IconState) -> Option<&[u8]> {
        let key = ColorizedSvgIcon::hash_key(mode, state);
        self.svg_buffers.get(&key).map(Vec::as_slice)
    }

    fn fallback_files(&self) -> &[String] {
        &self.fallback_files
    }

    fn clone_box(&self) -> Box<dyn SvgIconEngine> {
        Box::new(self.clone())
    }
}

/// Parsed payload matching `QSvgIconEngine::write` / `read` stream layout.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SvgEngineStreamPayload {
    pub svg_files: HashMap<i32, String>,
    pub is_compressed: i32,
    pub svg_buffers: HashMap<i32, Vec<u8>>,
    pub added_pixmap_count: i32,
}

/// Serializes `(svgFiles, isCompressed, svgBuffers, addedPixmapCount)` into a deterministic binary stream.
pub fn serialize_svg_engine_stream(payload: &SvgEngineStreamPayload) -> Vec<u8> {
    let mut out = Vec::new();

    let mut file_entries: Vec<(&i32, &String)> = payload.svg_files.iter().collect();
    file_entries.sort_by_key(|(k, _)| *k);
    out.extend_from_slice(&(file_entries.len() as u32).to_be_bytes());
    for (&key, path) in file_entries {
        out.extend_from_slice(&key.to_be_bytes());
        let bytes = path.as_bytes();
        out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
        out.extend_from_slice(bytes);
    }

    out.extend_from_slice(&payload.is_compressed.to_be_bytes());

    let mut buf_entries: Vec<(&i32, &Vec<u8>)> = payload.svg_buffers.iter().collect();
    buf_entries.sort_by_key(|(k, _)| *k);
    out.extend_from_slice(&(buf_entries.len() as u32).to_be_bytes());
    for (&key, buf) in buf_entries {
        out.extend_from_slice(&key.to_be_bytes());
        out.extend_from_slice(&(buf.len() as u32).to_be_bytes());
        out.extend_from_slice(buf);
    }

    out.extend_from_slice(&payload.added_pixmap_count.to_be_bytes());
    out
}

/// Deserializes a stream produced by [`serialize_svg_engine_stream`].
pub fn deserialize_svg_engine_stream(data: &[u8]) -> VlcResult<SvgEngineStreamPayload> {
    let mut cursor = 0usize;

    let read_u32 = |pos: &mut usize| -> VlcResult<u32> {
        let end = pos.saturating_add(4);
        let slice = data
            .get(*pos..end)
            .ok_or_else(|| VlcError::InvalidArg("truncated SVG engine stream".into()))?;
        *pos = end;
        Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
    };

    let read_i32 = |pos: &mut usize| -> VlcResult<i32> {
        Ok(read_u32(pos)? as i32)
    };

    let read_bytes = |pos: &mut usize| -> VlcResult<Vec<u8>> {
        let len = read_u32(pos)? as usize;
        let end = pos.saturating_add(len);
        let slice = data
            .get(*pos..end)
            .ok_or_else(|| VlcError::InvalidArg("truncated byte field in SVG stream".into()))?;
        *pos = end;
        Ok(slice.to_vec())
    };

    let file_count = read_u32(&mut cursor)? as usize;
    let mut svg_files = HashMap::with_capacity(file_count.min(64));
    for _ in 0..file_count {
        let key = read_i32(&mut cursor)?;
        let raw_path = read_bytes(&mut cursor)?;
        let path = String::from_utf8(raw_path)
            .map_err(|_| VlcError::InvalidArg("non-UTF8 path in SVG engine stream".into()))?;
        svg_files.insert(key, path);
    }

    let is_compressed = read_i32(&mut cursor)?;

    let buf_count = read_u32(&mut cursor)? as usize;
    let mut svg_buffers = HashMap::with_capacity(buf_count.min(64));
    for _ in 0..buf_count {
        let key = read_i32(&mut cursor)?;
        let buf = read_bytes(&mut cursor)?;
        svg_buffers.insert(key, buf);
    }

    let added_pixmap_count = read_i32(&mut cursor)?;
    if cursor != data.len() {
        return Err(VlcError::InvalidArg(
            "trailing bytes in SVG engine stream".into(),
        ));
    }

    Ok(SvgEngineStreamPayload {
        svg_files,
        is_compressed,
        svg_buffers,
        added_pixmap_count,
    })
}

/// Applies key/value SVG token substitutions matching VLC's `colorizeSvg` contract.
pub fn apply_svg_replacements(svg_source: &str, replacements: &[(String, String)]) -> Vec<u8> {
    let mut output = svg_source.to_owned();
    for (key, value) in replacements {
        let target = match key.as_str() {
            COLOR1_KEY => DEFAULT_COLOR1_TOKEN,
            COLOR2_KEY => DEFAULT_COLOR2_TOKEN,
            COLOR_ACCENT_KEY => DEFAULT_ACCENT_TOKEN,
            other => other,
        };
        if !target.is_empty() {
            output = output.replace(target, value);
        }
    }
    output.into_bytes()
}

/// Pure-Rust representation of `ColorizedSvgIcon` (`class ColorizedSvgIcon : public QIcon`).
pub struct ColorizedSvgIcon {
    filename: String,
    replacements: Vec<(String, String)>,
    colorized: bool,
    fallback_files: Vec<String>,
    engine: Option<Box<dyn SvgIconEngine>>,
}

impl Clone for ColorizedSvgIcon {
    fn clone(&self) -> Self {
        Self {
            filename: self.filename.clone(),
            replacements: self.replacements.clone(),
            colorized: self.colorized,
            fallback_files: self.fallback_files.clone(),
            engine: self.engine.as_ref().map(|e| e.clone_box()),
        }
    }
}

impl fmt::Debug for ColorizedSvgIcon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ColorizedSvgIcon")
            .field("filename", &self.filename)
            .field("replacements", &self.replacements)
            .field("colorized", &self.colorized)
            .field("fallback_files", &self.fallback_files)
            .field("has_engine", &self.engine.is_some())
            .finish()
    }
}

impl ColorizedSvgIcon {
    /// Computes the `QSvgIconEnginePrivate` hash key `((mode << 4) | state)`.
    pub const fn hash_key(mode: IconMode, state: IconState) -> i32 {
        ((mode as i32) << 4) | (state as i32)
    }

    /// Builds the ordered `(key, value)` replacement list from optional colors and extra pairs.
    pub fn build_replacements(
        color1: SvgColor,
        color2: SvgColor,
        accent_color: SvgColor,
        other_replacements: &[(String, String)],
    ) -> Vec<(String, String)> {
        let mut replacements = Vec::with_capacity(3 + other_replacements.len());
        if let Some(hex) = color1.hex_rgb() {
            replacements.push((COLOR1_KEY.to_owned(), hex));
        }
        if let Some(hex) = color2.hex_rgb() {
            replacements.push((COLOR2_KEY.to_owned(), hex));
        }
        if let Some(hex) = accent_color.hex_rgb() {
            replacements.push((COLOR_ACCENT_KEY.to_owned(), hex));
        }
        replacements.extend(other_replacements.iter().cloned());
        replacements
    }

    /// Constructs a `ColorizedSvgIcon`, mirroring `ColorizedSvgIcon::ColorizedSvgIcon(...)`.
    ///
    /// Reads SVG bytes from `filename` if accessible on disk; otherwise falls back to an
    /// empty buffer while preserving the replacement table and engine pipeline.
    pub fn new(
        filename: impl Into<String>,
        color1: SvgColor,
        color2: SvgColor,
        accent_color: SvgColor,
        other_replacements: Vec<(String, String)>,
    ) -> Self {
        let filename = filename.into();
        let svg_source = std::fs::read_to_string(&filename).unwrap_or_default();
        Self::from_svg_source(
            filename,
            &svg_source,
            color1,
            color2,
            accent_color,
            other_replacements,
            Self::svg_icon_engine(),
        )
    }

    /// Constructs a `ColorizedSvgIcon` directly from in-memory SVG source and an optional engine.
    pub fn from_svg_source(
        filename: impl Into<String>,
        svg_source: &str,
        color1: SvgColor,
        color2: SvgColor,
        accent_color: SvgColor,
        other_replacements: Vec<(String, String)>,
        engine: Option<Box<dyn SvgIconEngine>>,
    ) -> Self {
        let filename = filename.into();
        let replacements =
            Self::build_replacements(color1, color2, accent_color, &other_replacements);

        let Some(mut engine) = engine else {
            return Self {
                fallback_files: vec![filename.clone()],
                filename,
                replacements,
                colorized: false,
                engine: None,
            };
        };

        let buf = apply_svg_replacements(svg_source, &replacements);
        let key = Self::hash_key(IconMode::Normal, IconState::Off);

        let mut svg_buffers = HashMap::new();
        svg_buffers.insert(key, buf);

        let payload = SvgEngineStreamPayload {
            svg_files: HashMap::new(),
            is_compressed: 0,
            svg_buffers,
            added_pixmap_count: 0,
        };
        let serialized = serialize_svg_engine_stream(&payload);

        if !engine.read(&serialized) {
            engine.add_file(&filename);
            return Self {
                fallback_files: engine.fallback_files().to_vec(),
                filename,
                replacements,
                colorized: false,
                engine: Some(engine),
            };
        }

        Self {
            filename,
            replacements,
            colorized: true,
            fallback_files: Vec::new(),
            engine: Some(engine),
        }
    }

    /// Creates a `ColorizedSvgIcon` tinted with the widget palette's text color.
    ///
    /// Mirrors `ColorizedSvgIcon::colorizedIconForWidget(const QString& fileName, const QWidget *widget)`.
    #[must_use]
    pub fn colorized_icon_for_widget(
        file_name: impl Into<String>,
        widget: &WidgetContext,
    ) -> Self {
        Self::new(
            file_name,
            widget.palette().text_color,
            SvgColor::invalid(),
            SvgColor::invalid(),
            Vec::new(),
        )
    }

    /// Checked variant of [`Self::colorized_icon_for_widget`] for nullable widget references.
    pub fn try_colorized_icon_for_widget(
        file_name: impl Into<String>,
        widget: Option<&WidgetContext>,
    ) -> VlcResult<Self> {
        let Some(widget) = widget else {
            return Err(VlcError::InvalidArg(
                "widget must not be null for colorized_icon_for_widget".into(),
            ));
        };
        Ok(Self::colorized_icon_for_widget(file_name, widget))
    }

    /// Creates an SVG icon engine instance (`ColorizedSvgIcon::svgIconEngine()`).
    #[must_use]
    pub fn svg_icon_engine() -> Option<Box<dyn SvgIconEngine>> {
        Some(Box::new(DefaultSvgIconEngine::new()))
    }

    /// Returns the icon file name passed at construction.
    pub fn filename(&self) -> &str {
        &self.filename
    }

    /// Returns the computed replacement pairs (`_res_C1`, `_res_C2`, `_res_ACCENT`, and extras).
    pub fn replacements(&self) -> &[(String, String)] {
        &self.replacements
    }

    /// Returns `true` if the SVG engine accepted the colorized buffer stream.
    pub const fn is_colorized(&self) -> bool {
        self.colorized
    }

    /// Returns fallback file paths recorded when colorization or engine setup failed.
    pub fn fallback_files(&self) -> &[String] {
        &self.fallback_files
    }

    /// Returns the colorized SVG payload stored for `(mode, state)`, if present.
    pub fn svg_buffer(&self, mode: IconMode, state: IconState) -> Option<&[u8]> {
        self.engine
            .as_ref()
            .and_then(|e| e.svg_buffer(mode, state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_key_matches_qsvgiconengine_formula() {
        assert_eq!(
            ColorizedSvgIcon::hash_key(IconMode::Normal, IconState::On),
            0x00
        );
        assert_eq!(
            ColorizedSvgIcon::hash_key(IconMode::Normal, IconState::Off),
            0x01
        );
        assert_eq!(
            ColorizedSvgIcon::hash_key(IconMode::Disabled, IconState::Off),
            0x11
        );
        assert_eq!(
            ColorizedSvgIcon::hash_key(IconMode::Active, IconState::On),
            0x20
        );
        assert_eq!(
            ColorizedSvgIcon::hash_key(IconMode::Selected, IconState::Off),
            0x31
        );
    }

    #[test]
    fn colorized_svg_icon_replaces_colors_and_populates_engine() {
        let svg = r##"<svg><path fill="#FF00FF" stroke="#00FFFF"/><circle fill="#FF8800" id="TAG"/></svg>"##;
        let icon = ColorizedSvgIcon::from_svg_source(
            "qrc:///icons/play.svg",
            svg,
            SvgColor::from_rgb(0x12, 0x34, 0x56),
            SvgColor::from_hex("#abcdef").unwrap(),
            SvgColor::invalid(),
            vec![("TAG".into(), "PLAY_ICON".into())],
            ColorizedSvgIcon::svg_icon_engine(),
        );

        assert!(icon.is_colorized());
        assert_eq!(icon.filename(), "qrc:///icons/play.svg");
        assert_eq!(
            icon.replacements(),
            &[
                (COLOR1_KEY.to_owned(), "#123456".to_owned()),
                (COLOR2_KEY.to_owned(), "#abcdef".to_owned()),
                ("TAG".to_owned(), "PLAY_ICON".to_owned()),
            ]
        );

        let rendered = std::str::from_utf8(
            icon.svg_buffer(IconMode::Normal, IconState::Off)
                .expect("normal/off svg buffer must exist"),
        )
        .unwrap();
        assert!(rendered.contains(r##"fill="#123456""##));
        assert!(rendered.contains(r##"stroke="#abcdef""##));
        assert!(rendered.contains(r##"fill="#FF8800""##));
        assert!(rendered.contains(r#"id="PLAY_ICON""#));
    }

    #[test]
    fn colorized_icon_for_widget_uses_palette_text_color() {
        let widget = WidgetContext::new(WidgetPalette::with_text_color(SvgColor::from_rgb(
            240, 244, 248,
        )));
        let icon = ColorizedSvgIcon::colorized_icon_for_widget("icon.svg", &widget);
        assert_eq!(
            icon.replacements(),
            &[(COLOR1_KEY.to_owned(), "#f0f4f8".to_owned())]
        );
        assert!(ColorizedSvgIcon::try_colorized_icon_for_widget("icon.svg", None).is_err());
    }

    #[test]
    fn missing_or_failing_engine_falls_back_to_filename() {
        struct RejectingEngine {
            fallbacks: Vec<String>,
        }
        impl SvgIconEngine for RejectingEngine {
            fn read(&mut self, _data: &[u8]) -> bool {
                false
            }
            fn add_file(&mut self, filename: &str) {
                self.fallbacks.push(filename.to_owned());
            }
            fn svg_buffer(&self, _mode: IconMode, _state: IconState) -> Option<&[u8]> {
                None
            }
            fn fallback_files(&self) -> &[String] {
                &self.fallbacks
            }
            fn clone_box(&self) -> Box<dyn SvgIconEngine> {
                Box::new(Self {
                    fallbacks: self.fallbacks.clone(),
                })
            }
        }

        let no_engine = ColorizedSvgIcon::from_svg_source(
            "fallback.svg",
            "<svg/>",
            SvgColor::from_rgb(1, 2, 3),
            SvgColor::invalid(),
            SvgColor::invalid(),
            Vec::new(),
            None,
        );
        assert!(!no_engine.is_colorized());
        assert_eq!(no_engine.fallback_files(), &["fallback.svg"]);

        let rejected = ColorizedSvgIcon::from_svg_source(
            "rejected.svg",
            "<svg/>",
            SvgColor::invalid(),
            SvgColor::invalid(),
            SvgColor::invalid(),
            Vec::new(),
            Some(Box::new(RejectingEngine {
                fallbacks: Vec::new(),
            })),
        );
        assert!(!rejected.is_colorized());
        assert_eq!(rejected.fallback_files(), &["rejected.svg"]);
    }
}
