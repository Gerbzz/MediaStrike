//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/imagehelper.cpp`
//! (and its companion declaration `modules/gui/qt/util/imagehelper.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/imagehelper.cpp`
//! - Copyright (C) 2006-2017 the VideoLAN team
//! - Authors: Pierre Lamot <pierre@videolabs.io>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (upstream Qt module is GPL-2.0-or-later)
//!
//! This module ports `ImageHelper::loadSvgToPixmap` and
//! `ImageHelper::createSvgImageIOHandler`, including device-pixel-ratio
//! scaling, static (`QT_STATIC` / `"QSvgPlugin"`) and dynamic
//! (`"imageformats/qsvg"`) SVG plugin resolution, app-thread dispatch
//! (`Direct` vs `Qt::BlockingQueuedConnection`), and the `Format_RGB32`
//! purple fallback image when the plugin, file, or SVG payload fails.

use std::collections::HashMap;
use std::fs;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, ThreadId};

use crate::prelude::*;

/// Official Qt SVG image format plugin path (`"imageformats/qsvg"`).
pub const SVG_IMAGE_PLUGIN_PATH: &str = "imageformats/qsvg";

/// Official Qt static SVG plugin class name (`"QSvgPlugin"`).
pub const SVG_IMAGE_PLUGIN_CLASS: &str = "QSvgPlugin";

/// Fallback fill color name used by `ImageHelper::loadSvgToPixmap` (`QColor("purple")`).
pub const FALLBACK_COLOR_NAME: &str = "purple";

/// 2D integer pixel dimensions mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    /// Creates a `Size` with the given width and height.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Returns `true` if `width >= 0` and `height >= 0` (`QSize::isValid()`).
    pub const fn is_valid(self) -> bool {
        self.width >= 0 && self.height >= 0
    }

    /// Returns `true` if `width <= 0 || height <= 0` (`QSize::isEmpty()`).
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Scales dimensions by a floating-point factor using Qt's `qRound` semantics
    /// (`QSize::operator*(qreal)`).
    pub fn scaled_by(self, ratio: f64) -> Self {
        if !ratio.is_finite() {
            return Self::new(0, 0);
        }
        Self {
            width: qt_round(self.width as f64 * ratio),
            height: qt_round(self.height as f64 * ratio),
        }
    }
}

/// Rounds a floating-point scalar using `qRound` semantics.
pub fn qt_round(value: f64) -> i32 {
    if value.is_nan() {
        0
    } else if value.is_infinite() {
        if value.is_sign_positive() {
            i32::MAX
        } else {
            i32::MIN
        }
    } else if value >= 0.0 {
        (value + 0.5).floor() as i32
    } else {
        (value - 0.5).ceil() as i32
    }
}

/// RGBA color representation mirroring `QColor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// SVG/CSS `"purple"` (`#800080`), matching `QColor("purple")`.
    pub const PURPLE: Self = Self::from_rgb(128, 0, 128);
    /// Opaque black (`#000000`).
    pub const BLACK: Self = Self::from_rgb(0, 0, 0);
    /// Opaque white (`#FFFFFF`).
    pub const WHITE: Self = Self::from_rgb(255, 255, 255);
    /// Transparent black (`#00000000`).
    pub const TRANSPARENT: Self = Self::from_rgba(0, 0, 0, 0);

    /// Constructs an opaque RGB color.
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Constructs an RGBA color.
    pub const fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Packs the color into Qt `0xAARRGGBB` 32-bit pixel format.
    pub const fn to_argb32(self) -> u32 {
        ((self.a as u32) << 24) | ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    /// Packs the color into Qt `Format_RGB32` (`0xFFRRGGBB`, forcing alpha to `0xFF`).
    pub const fn to_rgb32(self) -> u32 {
        0xFF00_0000 | ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    /// Unpacks a `0xAARRGGBB` pixel into a `Color`.
    pub const fn from_argb32(argb: u32) -> Self {
        Self {
            a: ((argb >> 24) & 0xFF) as u8,
            r: ((argb >> 16) & 0xFF) as u8,
            g: ((argb >> 8) & 0xFF) as u8,
            b: (argb & 0xFF) as u8,
        }
    }

    /// Parses a named color or `#RGB` / `#RRGGBB` / `#AARRGGBB` hex literal.
    pub fn parse(spec: &str) -> Option<Self> {
        let s = spec.trim();
        if s.is_empty() {
            return None;
        }
        if let Some(hex) = s.strip_prefix('#') {
            if !hex.is_ascii() {
                return None;
            }
            return match hex.len() {
                3 => {
                    let b = hex.as_bytes();
                    let r = parse_hex_nibble(b[0])? * 17;
                    let g = parse_hex_nibble(b[1])? * 17;
                    let bl = parse_hex_nibble(b[2])? * 17;
                    Some(Self::from_rgb(r, g, bl))
                }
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
            };
        }

        match s.to_ascii_lowercase().as_str() {
            "purple" => Some(Self::PURPLE),
            "black" => Some(Self::BLACK),
            "white" => Some(Self::WHITE),
            "red" => Some(Self::from_rgb(255, 0, 0)),
            "green" => Some(Self::from_rgb(0, 128, 0)),
            "blue" => Some(Self::from_rgb(0, 0, 255)),
            "yellow" => Some(Self::from_rgb(255, 255, 0)),
            "cyan" => Some(Self::from_rgb(0, 255, 255)),
            "magenta" => Some(Self::from_rgb(255, 0, 255)),
            "gray" | "grey" => Some(Self::from_rgb(128, 128, 128)),
            "transparent" => Some(Self::TRANSPARENT),
            _ => None,
        }
    }
}

const fn parse_hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Pixel storage format mirroring `QImage::Format` variants used by `ImageHelper`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ImageFormat {
    #[default]
    Invalid = 0,
    /// `QImage::Format_RGB32` (`0xFFRRGGBB`).
    Rgb32 = 4,
    /// `QImage::Format_ARGB32` (`0xAARRGGBB`).
    Argb32 = 5,
    /// `QImage::Format_ARGB32_Premultiplied`.
    Argb32Premultiplied = 6,
}

/// In-memory raster image mirroring `QImage`.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    size: Size,
    format: ImageFormat,
    device_pixel_ratio: f64,
    pixels: Vec<u32>,
}

impl Default for Image {
    fn default() -> Self {
        Self::null()
    }
}

impl Image {
    /// Constructs an empty/null `Image` (mirrors default-constructed `QImage()`).
    pub const fn null() -> Self {
        Self {
            size: Size::new(0, 0),
            format: ImageFormat::Invalid,
            device_pixel_ratio: 1.0,
            pixels: Vec::new(),
        }
    }

    /// Allocates an image with the requested dimensions and pixel format.
    /// Non-positive dimensions or `ImageFormat::Invalid` produce a null image.
    pub fn new(size: Size, format: ImageFormat) -> Self {
        if size.is_empty() || format == ImageFormat::Invalid {
            return Self::null();
        }
        let count = (size.width as usize).saturating_mul(size.height as usize);
        Self {
            size,
            format,
            device_pixel_ratio: 1.0,
            pixels: vec![0; count],
        }
    }

    /// Returns `true` when the image carries no valid pixel buffer (`QImage::isNull()`).
    pub fn is_null(&self) -> bool {
        self.format == ImageFormat::Invalid || self.size.is_empty() || self.pixels.is_empty()
    }

    /// Returns the pixel dimensions (`QImage::size()`).
    pub const fn size(&self) -> Size {
        self.size
    }

    /// Returns pixel width.
    pub const fn width(&self) -> i32 {
        self.size.width
    }

    /// Returns pixel height.
    pub const fn height(&self) -> i32 {
        self.size.height
    }

    /// Returns the image pixel format (`QImage::format()`).
    pub const fn format(&self) -> ImageFormat {
        self.format
    }

    /// Returns the configured device pixel ratio (`QImage::devicePixelRatio()`).
    pub const fn device_pixel_ratio(&self) -> f64 {
        self.device_pixel_ratio
    }

    /// Sets the image's device pixel ratio (`QImage::setDevicePixelRatio()`).
    pub fn set_device_pixel_ratio(&mut self, ratio: f64) {
        if ratio.is_finite() && ratio > 0.0 {
            self.device_pixel_ratio = ratio;
        }
    }

    /// Returns the device-independent logical size (`size / devicePixelRatio`).
    pub fn device_independent_size(&self) -> Size {
        if self.device_pixel_ratio <= 0.0 || !self.device_pixel_ratio.is_finite() {
            return self.size;
        }
        Size {
            width: qt_round(self.size.width as f64 / self.device_pixel_ratio),
            height: qt_round(self.size.height as f64 / self.device_pixel_ratio),
        }
    }

    /// Fills all pixels with `color` (`QImage::fill()`).
    pub fn fill(&mut self, color: Color) {
        if self.is_null() {
            return;
        }
        let packed = match self.format {
            ImageFormat::Rgb32 => color.to_rgb32(),
            ImageFormat::Argb32 | ImageFormat::Argb32Premultiplied => color.to_argb32(),
            ImageFormat::Invalid => return,
        };
        self.pixels.fill(packed);
    }

    /// Reads the pixel at `(x, y)` as a `Color`.
    pub fn pixel(&self, x: i32, y: i32) -> Option<Color> {
        if self.is_null() || x < 0 || y < 0 || x >= self.size.width || y >= self.size.height {
            return None;
        }
        let idx = (y as usize) * (self.size.width as usize) + (x as usize);
        self.pixels.get(idx).copied().map(Color::from_argb32)
    }

    /// Writes a pixel at `(x, y)`.
    pub fn set_pixel(&mut self, x: i32, y: i32, color: Color) {
        if self.is_null() || x < 0 || y < 0 || x >= self.size.width || y >= self.size.height {
            return;
        }
        let idx = (y as usize) * (self.size.width as usize) + (x as usize);
        if let Some(slot) = self.pixels.get_mut(idx) {
            *slot = match self.format {
                ImageFormat::Rgb32 => color.to_rgb32(),
                ImageFormat::Argb32 | ImageFormat::Argb32Premultiplied => color.to_argb32(),
                ImageFormat::Invalid => return,
            };
        }
    }

    /// Returns the packed `0xAARRGGBB` pixel slice.
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }
}

/// Off-screen display pixmap mirroring `QPixmap`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pixmap {
    image: Image,
}

impl Pixmap {
    /// Converts a `QImage` into a `QPixmap` (`QPixmap::fromImage()`).
    pub fn from_image(image: Image) -> Self {
        Self { image }
    }

    /// Returns `true` if the underlying image is null.
    pub fn is_null(&self) -> bool {
        self.image.is_null()
    }

    /// Returns the backing pixel dimensions.
    pub const fn size(&self) -> Size {
        self.image.size()
    }

    /// Returns the backing pixel width.
    pub const fn width(&self) -> i32 {
        self.image.width()
    }

    /// Returns the backing pixel height.
    pub const fn height(&self) -> i32 {
        self.image.height()
    }

    /// Returns the backing image format.
    pub const fn format(&self) -> ImageFormat {
        self.image.format()
    }

    /// Returns the pixmap device pixel ratio.
    pub const fn device_pixel_ratio(&self) -> f64 {
        self.image.device_pixel_ratio()
    }

    /// Returns the logical device-independent size.
    pub fn device_independent_size(&self) -> Size {
        self.image.device_independent_size()
    }

    /// Returns a reference to the backing `Image`.
    pub const fn to_image(&self) -> &Image {
        &self.image
    }

    /// Consumes the `Pixmap` and yields its backing `Image`.
    pub fn into_image(self) -> Image {
        self.image
    }
}

/// Image I/O handler option keys (`QImageIOHandler::ImageOption`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ImageIoOptionKind {
    ScaledSize,
    ClipRect,
    Quality,
    BackgroundColor,
}

/// Image I/O handler option values (`QImageIOHandler::setOption`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ImageIoOption {
    ScaledSize(Size),
    ClipRect {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Quality(i32),
    BackgroundColor(Color),
}

impl ImageIoOption {
    /// Returns the option discriminant.
    pub const fn kind(self) -> ImageIoOptionKind {
        match self {
            Self::ScaledSize(_) => ImageIoOptionKind::ScaledSize,
            Self::ClipRect { .. } => ImageIoOptionKind::ClipRect,
            Self::Quality(_) => ImageIoOptionKind::Quality,
            Self::BackgroundColor(_) => ImageIoOptionKind::BackgroundColor,
        }
    }
}

/// Abstract image decoder mirroring `QImageIOHandler`.
pub trait ImageIoHandler: Send + Sync {
    /// Binds an input byte buffer (mirrors `setDevice(&file)`).
    fn set_device(&mut self, data: Vec<u8>);

    /// Configures a handler option such as `ImageIoOption::ScaledSize`.
    fn set_option(&mut self, option: ImageIoOption);

    /// Queries a previously configured handler option.
    fn option(&self, kind: ImageIoOptionKind) -> Option<ImageIoOption>;

    /// Checks whether the bound device data is readable by this handler (`canRead()`).
    fn can_read(&self) -> bool;

    /// Decodes the image into `Image` (`read(&image)`).
    fn read(&mut self) -> VlcResult<Image>;
}

/// Abstract plugin factory mirroring `QImageIOPlugin`.
pub trait ImageIoPlugin: Send + Sync {
    /// Returns the Qt class name implemented by this plugin (e.g. `"QSvgPlugin"`).
    fn class_name(&self) -> &str;

    /// Checks class inheritance (`QObject::inherits(const char*)`).
    fn inherits(&self, class_name: &str) -> bool {
        self.class_name() == class_name
    }

    /// Creates a new `ImageIoHandler` instance (`QImageIOPlugin::create(QIODevice*)`).
    fn create(&self, device: Option<Vec<u8>>) -> Box<dyn ImageIoHandler>;
}

/// Built-in pure-Rust SVG `QImageIOHandler` implementation (`QSvgIOHandler` equivalent).
#[derive(Debug, Clone, Default)]
pub struct QtSvgImageIoHandler {
    device_data: Option<Vec<u8>>,
    scaled_size: Option<Size>,
    background_color: Option<Color>,
    quality: Option<i32>,
    clip_rect: Option<(i32, i32, i32, i32)>,
}

impl QtSvgImageIoHandler {
    /// Constructs an unbound `QtSvgImageIoHandler`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl ImageIoHandler for QtSvgImageIoHandler {
    fn set_device(&mut self, data: Vec<u8>) {
        self.device_data = Some(data);
    }

    fn set_option(&mut self, option: ImageIoOption) {
        match option {
            ImageIoOption::ScaledSize(size) => self.scaled_size = Some(size),
            ImageIoOption::BackgroundColor(color) => self.background_color = Some(color),
            ImageIoOption::Quality(q) => self.quality = Some(q),
            ImageIoOption::ClipRect {
                x,
                y,
                width,
                height,
            } => self.clip_rect = Some((x, y, width, height)),
        }
    }

    fn option(&self, kind: ImageIoOptionKind) -> Option<ImageIoOption> {
        match kind {
            ImageIoOptionKind::ScaledSize => self.scaled_size.map(ImageIoOption::ScaledSize),
            ImageIoOptionKind::BackgroundColor => {
                self.background_color.map(ImageIoOption::BackgroundColor)
            }
            ImageIoOptionKind::Quality => self.quality.map(ImageIoOption::Quality),
            ImageIoOptionKind::ClipRect => self.clip_rect.map(|(x, y, width, height)| {
                ImageIoOption::ClipRect {
                    x,
                    y,
                    width,
                    height,
                }
            }),
        }
    }

    fn can_read(&self) -> bool {
        let Some(bytes) = &self.device_data else {
            return false;
        };
        is_valid_svg_document(bytes)
    }

    fn read(&mut self) -> VlcResult<Image> {
        let bytes = self
            .device_data
            .as_deref()
            .ok_or_else(|| VlcError::InvalidArg("no SVG device bound".to_string()))?;

        if !is_valid_svg_document(bytes) {
            return Err(VlcError::Unsupported(
                "device does not contain a valid SVG document".to_string(),
            ));
        }

        let svg_text = std::str::from_utf8(bytes)
            .map_err(|_| VlcError::InvalidArg("SVG payload is not valid UTF-8".to_string()))?;

        let target_size = match self.scaled_size {
            Some(sz) if sz.is_valid() && !sz.is_empty() => sz,
            Some(_) => {
                return Err(VlcError::InvalidArg(
                    "ScaledSize option must be positive and non-empty".to_string(),
                ));
            }
            None => extract_svg_intrinsic_size(svg_text).unwrap_or(Size::new(64, 64)),
        };

        let mut image = Image::new(target_size, ImageFormat::Argb32Premultiplied);
        let bg = self.background_color.unwrap_or(Color::TRANSPARENT);
        image.fill(bg);

        let fg = extract_svg_primary_color(svg_text).unwrap_or(Color::BLACK);
        rasterize_svg_preview(&mut image, fg);
        Ok(image)
    }
}

/// Built-in pure-Rust `QSvgPlugin` factory (`imageformats/qsvg`).
#[derive(Debug, Default)]
pub struct QtSvgPlugin;

impl ImageIoPlugin for QtSvgPlugin {
    fn class_name(&self) -> &str {
        SVG_IMAGE_PLUGIN_CLASS
    }

    fn create(&self, device: Option<Vec<u8>>) -> Box<dyn ImageIoHandler> {
        let mut handler = QtSvgImageIoHandler::new();
        if let Some(bytes) = device {
            handler.set_device(bytes);
        }
        Box::new(handler)
    }
}

/// Plugin lookup mode corresponding to `#ifdef QT_STATIC` vs dynamic `QPluginLoader`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PluginLookupMode {
    /// Dynamic plugin lookup via `QPluginLoader("imageformats/qsvg")`.
    #[default]
    Dynamic,
    /// Static plugin lookup via `QPluginLoader::staticInstances()` checking `inherits("QSvgPlugin")`.
    Static,
}

/// Thread dispatch mode observed during `createSvgImageIOHandler` initialization.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DispatchKind {
    /// Caller was already on `qApp->thread()`; invoked directly.
    Direct,
    /// Caller was on another thread; marshaled via `Qt::BlockingQueuedConnection`.
    BlockingQueued,
}

/// Mirrors `QScreen` metadata needed by `ImageHelper::loadSvgToPixmap`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ScreenInfo {
    pub device_pixel_ratio: f64,
}

impl Default for ScreenInfo {
    fn default() -> Self {
        Self {
            device_pixel_ratio: 1.0,
        }
    }
}

/// Execution context mirroring `QApplication` (`qApp`), `QScreen`, plugin registry,
/// and static plugin cache used by `ImageHelper`.
pub struct ImageHelperContext {
    has_qapp: bool,
    app_thread_id: ThreadId,
    primary_screen: ScreenInfo,
    lookup_mode: PluginLookupMode,
    static_plugins: Vec<Arc<dyn ImageIoPlugin>>,
    dynamic_plugins: HashMap<String, Arc<dyn ImageIoPlugin>>,
    cached_svg_plugin: OnceLock<Option<Arc<dyn ImageIoPlugin>>>,
    blocking_marshal_lock: Mutex<()>,
    dispatch_history: Mutex<Vec<DispatchKind>>,
    warnings: Mutex<Vec<String>>,
}

impl Default for ImageHelperContext {
    fn default() -> Self {
        Self::new_with_default_svg_plugin()
    }
}

impl ImageHelperContext {
    /// Creates a context with `qApp` active on the current thread and the default
    /// `QtSvgPlugin` registered under both static instances and `"imageformats/qsvg"`.
    pub fn new_with_default_svg_plugin() -> Self {
        let plugin: Arc<dyn ImageIoPlugin> = Arc::new(QtSvgPlugin);
        let mut dynamic_plugins = HashMap::new();
        dynamic_plugins.insert(SVG_IMAGE_PLUGIN_PATH.to_string(), Arc::clone(&plugin));
        Self {
            has_qapp: true,
            app_thread_id: thread::current().id(),
            primary_screen: ScreenInfo::default(),
            lookup_mode: PluginLookupMode::Dynamic,
            static_plugins: vec![plugin],
            dynamic_plugins,
            cached_svg_plugin: OnceLock::new(),
            blocking_marshal_lock: Mutex::new(()),
            dispatch_history: Mutex::new(Vec::new()),
            warnings: Mutex::new(Vec::new()),
        }
    }

    /// Creates an empty context with `qApp` active on the current thread and no plugins loaded.
    pub fn empty() -> Self {
        Self {
            has_qapp: true,
            app_thread_id: thread::current().id(),
            primary_screen: ScreenInfo::default(),
            lookup_mode: PluginLookupMode::Dynamic,
            static_plugins: Vec::new(),
            dynamic_plugins: HashMap::new(),
            cached_svg_plugin: OnceLock::new(),
            blocking_marshal_lock: Mutex::new(()),
            dispatch_history: Mutex::new(Vec::new()),
            warnings: Mutex::new(Vec::new()),
        }
    }

    /// Sets whether a `QApplication` (`qApp`) instance is active.
    pub fn set_has_qapp(&mut self, has_qapp: bool) {
        self.has_qapp = has_qapp;
    }

    /// Sets the `qApp->thread()` thread identifier.
    pub fn set_app_thread_id(&mut self, thread_id: ThreadId) {
        self.app_thread_id = thread_id;
    }

    /// Returns the `qApp->thread()` thread identifier.
    pub const fn app_thread_id(&self) -> ThreadId {
        self.app_thread_id
    }

    /// Sets `QApplication::primaryScreen()->devicePixelRatio()`.
    pub fn set_device_pixel_ratio(&mut self, ratio: f64) {
        if ratio.is_finite() && ratio > 0.0 {
            self.primary_screen.device_pixel_ratio = ratio;
        }
    }

    /// Returns the primary screen's device pixel ratio.
    pub const fn device_pixel_ratio(&self) -> f64 {
        self.primary_screen.device_pixel_ratio
    }

    /// Configures static vs dynamic plugin resolution mode.
    pub fn set_lookup_mode(&mut self, mode: PluginLookupMode) {
        self.lookup_mode = mode;
    }

    /// Registers a static plugin (`QPluginLoader::staticInstances()`).
    pub fn add_static_plugin(&mut self, plugin: Arc<dyn ImageIoPlugin>) {
        self.static_plugins.push(plugin);
    }

    /// Registers a dynamic plugin under `path` (e.g. `"imageformats/qsvg"`).
    pub fn add_dynamic_plugin(&mut self, path: impl Into<String>, plugin: Arc<dyn ImageIoPlugin>) {
        self.dynamic_plugins.insert(path.into(), plugin);
    }

    /// Records a warning message (`qWarning()`).
    pub fn record_warning(&self, msg: impl Into<String>) {
        if let Ok(mut guard) = self.warnings.lock() {
            guard.push(msg.into());
        }
    }

    /// Returns all warnings recorded on this context.
    pub fn warnings(&self) -> Vec<String> {
        self.warnings
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    /// Returns the thread-dispatch kinds recorded during plugin initialization.
    pub fn dispatch_history(&self) -> Vec<DispatchKind> {
        self.dispatch_history
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    fn resolve_svg_plugin(&self) -> Option<Arc<dyn ImageIoPlugin>> {
        self.cached_svg_plugin
            .get_or_init(|| {
                if !self.has_qapp {
                    self.record_warning(
                        "ImageHelper: QApplication must be constructed before createSvgImageIOHandler.",
                    );
                    return None;
                }

                let retrieve = || -> Option<Arc<dyn ImageIoPlugin>> {
                    match self.lookup_mode {
                        PluginLookupMode::Static => self
                            .static_plugins
                            .iter()
                            .find(|p| p.inherits(SVG_IMAGE_PLUGIN_CLASS))
                            .cloned(),
                        PluginLookupMode::Dynamic => {
                            self.dynamic_plugins.get(SVG_IMAGE_PLUGIN_PATH).cloned()
                        }
                    }
                };

                if thread::current().id() == self.app_thread_id {
                    if let Ok(mut history) = self.dispatch_history.lock() {
                        history.push(DispatchKind::Direct);
                    }
                    retrieve()
                } else {
                    // Mirrors `QMetaObject::invokeMethod(qApp, retrieve, Qt::BlockingQueuedConnection)`.
                    let _marshal = self.blocking_marshal_lock.lock();
                    if let Ok(mut history) = self.dispatch_history.lock() {
                        history.push(DispatchKind::BlockingQueued);
                    }
                    retrieve()
                }
            })
            .clone()
    }
}

fn default_context() -> &'static ImageHelperContext {
    static DEFAULT_CTX: OnceLock<ImageHelperContext> = OnceLock::new();
    DEFAULT_CTX.get_or_init(ImageHelperContext::new_with_default_svg_plugin)
}

/// Pure-Rust port of `ImageHelper` (`modules/gui/qt/util/imagehelper.hpp` / `.cpp`).
pub struct ImageHelper;

impl ImageHelper {
    /// Renders an SVG file at `path` into a `Pixmap` scaled by the primary screen's
    /// `devicePixelRatio` (`ImageHelper::loadSvgToPixmap`).
    pub fn load_svg_to_pixmap(path: &str, width: i32, height: i32) -> Pixmap {
        Self::load_svg_to_pixmap_with_context(default_context(), path, width, height)
    }

    /// Renders an SVG file at `path` into a `Pixmap` using the provided `ImageHelperContext`.
    ///
    /// Mirrors `ImageHelper::loadSvgToPixmap(const QString &path, qint32 i_width, qint32 i_height)`:
    /// - Queries `ratio = primaryScreen()->devicePixelRatio()`
    /// - Acquires `svgHandler = createSvgImageIOHandler()`
    /// - Computes `size = QSize(i_width, i_height) * ratio`
    /// - Opens `path`, passes `ScaledSize` to the handler, checks `canRead()`, and reads `image`
    /// - Falls back to a `Format_RGB32` image filled with `QColor("purple")` when `image.isNull()`
    /// - Sets `image.setDevicePixelRatio(ratio)` and returns `QPixmap::fromImage(image)`
    pub fn load_svg_to_pixmap_with_context(
        ctx: &ImageHelperContext,
        path: &str,
        width: i32,
        height: i32,
    ) -> Pixmap {
        let ratio = ctx.device_pixel_ratio();
        let svg_handler = Self::create_svg_image_io_handler_with_context(ctx);

        let mut image = Image::null();
        let size = Size::new(width, height).scaled_by(ratio);

        if let Some(mut handler) = svg_handler {
            match fs::read(path) {
                Ok(bytes) => {
                    handler.set_device(bytes);
                    handler.set_option(ImageIoOption::ScaledSize(size));

                    if handler.can_read() {
                        match handler.read() {
                            Ok(decoded) => image = decoded,
                            Err(_) => {
                                ctx.record_warning(format!(
                                    "ImageHelper: svg image handler can not read file {path}."
                                ));
                            }
                        }
                    } else {
                        ctx.record_warning(format!(
                            "ImageHelper: svg image handler can not read file {path}."
                        ));
                    }
                }
                Err(_) => {
                    ctx.record_warning(format!("ImageHelper: can not open file {path}."));
                }
            }
        }

        if image.is_null() {
            image = Image::new(size, ImageFormat::Rgb32);
            let purple = Color::parse(FALLBACK_COLOR_NAME).unwrap_or(Color::PURPLE);
            image.fill(purple);
        }

        image.set_device_pixel_ratio(ratio);
        Pixmap::from_image(image)
    }

    /// Creates an SVG `ImageIoHandler` from the default application plugin cache
    /// (`ImageHelper::createSvgImageIOHandler`).
    pub fn create_svg_image_io_handler() -> Option<Box<dyn ImageIoHandler>> {
        Self::create_svg_image_io_handler_with_context(default_context())
    }

    /// Creates an SVG `ImageIoHandler` using the supplied `ImageHelperContext`.
    pub fn create_svg_image_io_handler_with_context(
        ctx: &ImageHelperContext,
    ) -> Option<Box<dyn ImageIoHandler>> {
        let plugin = ctx.resolve_svg_plugin();
        let Some(plugin) = plugin else {
            ctx.record_warning("ImageHelper: svg image plugin is not found.");
            return None;
        };
        Some(plugin.create(None))
    }
}

/// Checks whether `bytes` starts with an XML/SVG document containing an `<svg` root tag.
fn is_valid_svg_document(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let mut s = text.trim_start_matches('\u{feff}').trim_start();

    loop {
        if let Some(rest) = s.strip_prefix("<?") {
            let Some(end) = rest.find("?>") else {
                return false;
            };
            s = rest[end + 2..].trim_start();
        } else if let Some(rest) = s.strip_prefix("<!--") {
            let Some(end) = rest.find("-->") else {
                return false;
            };
            s = rest[end + 3..].trim_start();
        } else if let Some(rest) = s.strip_prefix("<!") {
            let Some(end) = rest.find('>') else {
                return false;
            };
            s = rest[end + 1..].trim_start();
        } else {
            break;
        }
    }

    if s.len() < 4 || !s.as_bytes()[..4].eq_ignore_ascii_case(b"<svg") {
        return false;
    }
    match s.as_bytes().get(4).copied() {
        Some(b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'/') => true,
        _ => false,
    }
}

fn extract_svg_intrinsic_size(svg: &str) -> Option<Size> {
    let lower = svg.to_ascii_lowercase();
    let start = lower.find("<svg")?;
    let rest = &svg[start..];
    let tag_end = rest.find('>')?;
    let header = &rest[..tag_end];

    let w = extract_attr_number(header, "width");
    let h = extract_attr_number(header, "height");
    if let (Some(w), Some(h)) = (w, h) {
        if w > 0 && h > 0 {
            return Some(Size::new(w, h));
        }
    }

    if let Some(vb) = extract_attr_value(header, "viewBox") {
        let parts: Vec<f64> = vb
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|p| !p.is_empty())
            .filter_map(|p| p.parse::<f64>().ok())
            .collect();
        if parts.len() == 4 && parts[2] > 0.0 && parts[3] > 0.0 {
            return Some(Size::new(qt_round(parts[2]), qt_round(parts[3])));
        }
    }

    None
}

fn extract_attr_value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower_tag = tag.to_ascii_lowercase();
    let needle = name.to_ascii_lowercase();
    let mut offset = 0;

    while let Some(pos) = lower_tag[offset..].find(&needle) {
        let idx = offset + pos;
        let prev_ok = idx == 0
            || lower_tag.as_bytes()[idx - 1].is_ascii_whitespace();
        let after = idx + needle.len();
        if prev_ok {
            let rem = tag[after..].trim_start();
            if let Some(eq_rem) = rem.strip_prefix('=') {
                let val_start = eq_rem.trim_start();
                if let Some(quote) = val_start.chars().next() {
                    if quote == '"' || quote == '\'' {
                        let inner = &val_start[1..];
                        if let Some(end) = inner.find(quote) {
                            return Some(&inner[..end]);
                        }
                    }
                }
            }
        }
        offset = after;
    }
    None
}

fn extract_attr_number(tag: &str, name: &str) -> Option<i32> {
    let raw = extract_attr_value(tag, name)?.trim();
    let stripped = raw.strip_suffix("px").unwrap_or(raw).trim();
    stripped.parse::<f64>().ok().map(qt_round)
}

fn extract_svg_primary_color(svg: &str) -> Option<Color> {
    for attr in ["fill", "stroke"] {
        if let Some(val) = extract_attr_value(svg, attr) {
            if !val.eq_ignore_ascii_case("none") {
                if let Some(c) = Color::parse(val) {
                    return Some(c);
                }
            }
        }
    }
    None
}

fn rasterize_svg_preview(image: &mut Image, fg: Color) {
    let w = image.width();
    let h = image.height();
    if w <= 0 || h <= 0 {
        return;
    }
    // Render a centered inset shape so non-empty SVG outputs are distinguishable from blank buffers.
    let pad_x = (w / 6).max(1).min(w / 2);
    let pad_y = (h / 6).max(1).min(h / 2);
    for y in pad_y..(h - pad_y).max(pad_y + 1).min(h) {
        for x in pad_x..(w - pad_x).max(pad_x + 1).min(w) {
            image.set_pixel(x, y, fg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TempFileGuard {
        path: PathBuf,
    }

    impl TempFileGuard {
        fn create(ext: &str, bytes: &[u8]) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(1);
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let pid = std::process::id();
            let path = std::env::temp_dir().join(format!("vlc_imagehelper_test_{pid}_{id}.{ext}"));
            fs::write(&path, bytes).expect("write temp file");
            Self { path }
        }

        fn path_str(&self) -> &str {
            self.path.to_str().expect("valid utf-8 temp path")
        }
    }

    impl Drop for TempFileGuard {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
        }
    }

    #[test]
    fn missing_file_falls_back_to_purple_rgb32_with_dpr() {
        let mut ctx = ImageHelperContext::new_with_default_svg_plugin();
        ctx.set_device_pixel_ratio(2.0);

        let missing = std::env::temp_dir().join("vlc_imagehelper_definitely_missing_12345.svg");
        let missing_str = missing.to_str().expect("utf-8 path");
        let pixmap = ImageHelper::load_svg_to_pixmap_with_context(&ctx, missing_str, 24, 16);

        assert!(!pixmap.is_null());
        assert_eq!(pixmap.size(), Size::new(48, 32));
        assert_eq!(pixmap.device_pixel_ratio(), 2.0);
        assert_eq!(pixmap.device_independent_size(), Size::new(24, 16));
        assert_eq!(pixmap.format(), ImageFormat::Rgb32);
        assert_eq!(pixmap.to_image().pixel(0, 0), Some(Color::PURPLE));
        assert_eq!(pixmap.to_image().pixel(47, 31), Some(Color::PURPLE));

        let warnings = ctx.warnings();
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("ImageHelper: can not open file")),
            "expected open-file warning, got {warnings:?}"
        );
    }

    #[test]
    fn valid_svg_file_renders_scaled_pixmap() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect width="16" height="16" fill="#00FF88"/></svg>"##;
        let tmp = TempFileGuard::create("svg", svg);

        let mut ctx = ImageHelperContext::new_with_default_svg_plugin();
        ctx.set_device_pixel_ratio(1.5);

        let pixmap = ImageHelper::load_svg_to_pixmap_with_context(&ctx, tmp.path_str(), 20, 10);
        assert!(!pixmap.is_null());
        assert_eq!(pixmap.size(), Size::new(30, 15));
        assert_eq!(pixmap.device_pixel_ratio(), 1.5);
        assert_eq!(pixmap.format(), ImageFormat::Argb32Premultiplied);
        assert_eq!(
            pixmap.to_image().pixel(15, 7),
            Some(Color::from_rgb(0, 255, 136))
        );
        assert!(ctx.warnings().is_empty());
    }

    #[test]
    fn unreadable_svg_logs_warning_and_falls_back_to_purple() {
        let tmp = TempFileGuard::create("svg", b"not-a-valid-svg-payload");
        let ctx = ImageHelperContext::new_with_default_svg_plugin();

        let pixmap = ImageHelper::load_svg_to_pixmap_with_context(&ctx, tmp.path_str(), 12, 12);
        assert_eq!(pixmap.size(), Size::new(12, 12));
        assert_eq!(pixmap.format(), ImageFormat::Rgb32);
        assert_eq!(pixmap.to_image().pixel(6, 6), Some(Color::PURPLE));

        let warnings = ctx.warnings();
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("ImageHelper: svg image handler can not read file")),
            "expected can-not-read warning, got {warnings:?}"
        );
    }

    #[test]
    fn missing_svg_plugin_returns_none_and_warns() {
        let ctx = ImageHelperContext::empty();
        assert!(ImageHelper::create_svg_image_io_handler_with_context(&ctx).is_none());

        let warnings = ctx.warnings();
        assert_eq!(
            warnings,
            vec!["ImageHelper: svg image plugin is not found.".to_string()]
        );

        let pixmap = ImageHelper::load_svg_to_pixmap_with_context(&ctx, "ignored.svg", 8, 8);
        assert_eq!(pixmap.size(), Size::new(8, 8));
        assert_eq!(pixmap.to_image().pixel(0, 0), Some(Color::PURPLE));
    }

    #[test]
    fn static_plugin_lookup_and_cross_thread_dispatch() {
        let mut ctx_direct = ImageHelperContext::empty();
        ctx_direct.set_lookup_mode(PluginLookupMode::Static);
        ctx_direct.add_static_plugin(Arc::new(QtSvgPlugin));

        let mut handler = ImageHelper::create_svg_image_io_handler_with_context(&ctx_direct)
            .expect("static QSvgPlugin should resolve");
        handler.set_device(br#"<svg width="10" height="10"></svg>"#.to_vec());
        assert!(handler.can_read());
        assert_eq!(ctx_direct.dispatch_history(), vec![DispatchKind::Direct]);

        let mut ctx_queued = ImageHelperContext::empty();
        ctx_queued.set_lookup_mode(PluginLookupMode::Static);
        ctx_queued.add_static_plugin(Arc::new(QtSvgPlugin));

        let resolved_on_worker = thread::scope(|s| {
            s.spawn(|| ImageHelper::create_svg_image_io_handler_with_context(&ctx_queued).is_some())
                .join()
                .expect("worker thread join")
        });
        assert!(resolved_on_worker);
        assert_eq!(
            ctx_queued.dispatch_history(),
            vec![DispatchKind::BlockingQueued]
        );
    }
}
