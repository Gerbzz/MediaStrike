//! Pure-Rust port of `modules/gui/macosx/tests/VLCLibraryHomeBrowseCardTest.m` from `videolan/vlc`.
//!
//! Upstream file: `modules/gui/macosx/tests/VLCLibraryHomeBrowseCardTest.m`
//! Upstream copyright: (C) 2026 VLC authors and VideoLAN (Claudio Cambra)
//! Upstream license: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! Self-contained pure-Rust model and deterministic test suite for the macOS home
//! library bookmarked location browse card (`VLCLibraryHomeViewBrowseCarouselItemView`,
//! `VLCLibraryHomeViewBrowseCarouselItemCell`, `VLCLibraryHomeBrowseCollectionViewItem`),
//! covering MRL parsing, presentation metadata, async lookup request invalidation,
//! collection item reuse, accessibility & mouse forwarding, and aspect-preserving icon rendering.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::prelude::*;

/// Async expectation timeout matching `VLCHomeBrowseAsyncTimeout = 5.` seconds.
pub const VLC_HOME_BROWSE_ASYNC_TIMEOUT: VlcTick = vlc_tick_from_sec(5);

/// `VLCUIUnits.largeSpacing` (16 pt).
pub const LARGE_SPACING: f64 = 16.0;
/// `VLCUIUnits.mediumSpacing` (8 pt).
pub const MEDIUM_SPACING: f64 = 8.0;
/// `VLCUIUnits.smallSpacing` (4 pt).
pub const SMALL_SPACING: f64 = 4.0;
/// `VLCUIUnits.extraSmallSpacing` (2 pt).
pub const EXTRA_SMALL_SPACING: f64 = SMALL_SPACING / 2.0;
/// `VLCUIUnits.borderThickness` (1 pt).
pub const BORDER_THICKNESS: f64 = 1.0;
/// `VLCUIUnits.disabledOpacity` (0.5).
pub const DISABLED_OPACITY: f64 = 0.5;
/// `VLCUIUnits.mediumCornerRadius` (10 pt).
pub const MEDIUM_CORNER_RADIUS: f64 = 10.0;
/// `VLCUIUnits.largeCornerRadius` (12 pt).
pub const LARGE_CORNER_RADIUS: f64 = 12.0;
/// `VLCUIUnits.mediumIconSize` (`largeSpacing + smallSpacing` = 20 pt).
pub const MEDIUM_ICON_SIZE: f64 = LARGE_SPACING + SMALL_SPACING;
/// `VLCUIUnits.largeIconContainerSize` (40 pt).
pub const LARGE_ICON_CONTAINER_SIZE: f64 = 40.0;
/// Content padding (`mediumSpacing + smallSpacing` = 12 pt).
pub const CONTENT_PADDING: f64 = MEDIUM_SPACING + SMALL_SPACING;
/// `VLCUIUnits.libraryCompactCardSize` (200 x 72 pt).
pub const LIBRARY_COMPACT_CARD_SIZE: Size = Size::new(200.0, 72.0);

/// Returns `VLC_HOME_BROWSE_ASYNC_TIMEOUT` as a `std::time::Duration`.
pub fn home_browse_async_timeout() -> Duration {
    Duration::from_millis(ms_from_vlc_tick(VLC_HOME_BROWSE_ASYNC_TIMEOUT).max(0) as u64)
}

/// Mirrors `VLCHomeBrowseLocalized(message)` (`vlc_gettext`).
pub fn home_browse_localized(message: &str) -> String {
    message.to_string()
}

/// 2D point in points/pixels (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const ZERO: Self = Self {
        origin: Point::ZERO,
        size: Size::ZERO,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    pub const fn from_origin_size(origin: Point, size: Size) -> Self {
        Self { origin, size }
    }

    pub fn min_x(self) -> f64 {
        self.origin.x
    }

    pub fn max_x(self) -> f64 {
        self.origin.x + self.size.width
    }

    pub fn mid_x(self) -> f64 {
        self.origin.x + self.size.width / 2.0
    }

    pub fn min_y(self) -> f64 {
        self.origin.y
    }

    pub fn max_y(self) -> f64 {
        self.origin.y + self.size.height
    }

    pub fn mid_y(self) -> f64 {
        self.origin.y + self.size.height / 2.0
    }

    pub fn width(self) -> f64 {
        self.size.width
    }

    pub fn height(self) -> f64 {
        self.size.height
    }

    pub fn is_empty(self) -> bool {
        self.size.width <= 0.0 || self.size.height <= 0.0
    }

    pub fn inset(self, dx: f64, dy: f64) -> Self {
        Self::new(
            self.origin.x + dx,
            self.origin.y + dy,
            (self.size.width - 2.0 * dx).max(0.0),
            (self.size.height - 2.0 * dy).max(0.0),
        )
    }

    pub fn contains_point(self, x: f64, y: f64) -> bool {
        !self.is_empty()
            && x >= self.min_x()
            && x < self.max_x()
            && y >= self.min_y()
            && y < self.max_y()
    }

    pub fn contains_rect(self, other: Self) -> bool {
        !self.is_empty()
            && !other.is_empty()
            && other.min_x() >= self.min_x()
            && other.max_x() <= self.max_x()
            && other.min_y() >= self.min_y()
            && other.max_y() <= self.max_y()
    }
}

/// sRGB color with alpha (`NSColor`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct RgbaColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl RgbaColor {
    pub const CLEAR: Self = Self::new(0.0, 0.0, 0.0, 0.0);
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);
    pub const RED: Self = Self::new(1.0, 0.0, 0.0, 1.0);
    pub const SECONDARY_LABEL: Self = Self::new(0.55, 0.55, 0.58, 1.0);
    pub const SYSTEM_BLUE: Self = Self::new(0.0, 0.48, 1.0, 1.0);
    pub const SYSTEM_GREEN: Self = Self::new(0.16, 0.80, 0.25, 1.0);
    pub const SYSTEM_ORANGE: Self = Self::new(1.0, 0.58, 0.0, 1.0);
    pub const SELECTED_CONTROL: Self = Self::new(0.20, 0.45, 0.85, 1.0);
    pub const CARD_BACKGROUND: Self = Self::new(0.96, 0.96, 0.97, 1.0);
    pub const SUBTLE_BORDER: Self = Self::new(0.0, 0.0, 0.0, 0.12);

    pub const fn new(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }

    pub const fn with_alpha(self, alpha: f64) -> Self {
        Self { a: alpha, ..self }
    }

    /// Mirrors `NSColor.VLCSubtleTintColor` (translucent tile tint).
    pub const fn subtle_tint(self) -> Self {
        Self {
            a: self.a * 0.15,
            ..self
        }
    }

    /// Mirrors `NSColor.VLCHighlightedTintColor` (translucent highlighted tile tint).
    pub const fn highlighted_tint(self) -> Self {
        Self {
            a: self.a * 0.25,
            ..self
        }
    }

    /// Alpha-over compositing (`NSCompositingOperationSourceOver`).
    pub fn composite_over(self, dst: Self) -> Self {
        let src_a = self.a.clamp(0.0, 1.0);
        let dst_a = dst.a.clamp(0.0, 1.0);
        let out_a = src_a + dst_a * (1.0 - src_a);
        if out_a <= 0.0 {
            return Self::CLEAR;
        }
        Self {
            r: (self.r * src_a + dst.r * dst_a * (1.0 - src_a)) / out_a,
            g: (self.g * src_a + dst.g * dst_a * (1.0 - src_a)) / out_a,
            b: (self.b * src_a + dst.b * dst_a * (1.0 - src_a)) / out_a,
            a: out_a,
        }
    }
}

/// Rasterized RGBA8 bitmap (`NSBitmapImageRep`).
#[derive(Debug, Clone, PartialEq)]
pub struct BitmapImageRep {
    pub pixels_wide: usize,
    pub pixels_high: usize,
    pub size: Size,
    pub pixels: Vec<[u8; 4]>,
}

impl BitmapImageRep {
    pub fn new(size: Size) -> Self {
        let pixels_wide = size.width.ceil().max(0.0) as usize;
        let pixels_high = size.height.ceil().max(0.0) as usize;
        let len = pixels_wide.saturating_mul(pixels_high);
        Self {
            pixels_wide,
            pixels_high,
            size,
            pixels: vec![[0, 0, 0, 0]; len],
        }
    }

    pub fn color_at(&self, x: isize, y: isize) -> RgbaColor {
        if x < 0 || y < 0 {
            return RgbaColor::CLEAR;
        }
        let ux = x as usize;
        let uy = y as usize;
        if ux >= self.pixels_wide || uy >= self.pixels_high {
            return RgbaColor::CLEAR;
        }
        let [r, g, b, a] = self.pixels[uy * self.pixels_wide + ux];
        RgbaColor::new(
            r as f64 / 255.0,
            g as f64 / 255.0,
            b as f64 / 255.0,
            a as f64 / 255.0,
        )
    }

    pub fn set_pixel_over(&mut self, x: usize, y: usize, color: RgbaColor) {
        if x >= self.pixels_wide || y >= self.pixels_high {
            return;
        }
        let idx = y * self.pixels_wide + x;
        let [dr, dg, db, da] = self.pixels[idx];
        let dst = RgbaColor::new(
            dr as f64 / 255.0,
            dg as f64 / 255.0,
            db as f64 / 255.0,
            da as f64 / 255.0,
        );
        let out = color.composite_over(dst);
        self.pixels[idx] = [
            (out.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (out.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (out.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            (out.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        ];
    }

    pub fn fill_rect_over(&mut self, rect: Rect, color: RgbaColor) {
        if rect.is_empty() || color.a <= 0.0 {
            return;
        }
        let x0 = rect.min_x().floor().max(0.0) as usize;
        let x1 = rect.max_x().ceil().min(self.pixels_wide as f64).max(0.0) as usize;
        let y0 = rect.min_y().floor().max(0.0) as usize;
        let y1 = rect.max_y().ceil().min(self.pixels_high as f64).max(0.0) as usize;
        for y in y0..y1 {
            let py = y as f64 + 0.5;
            if py < rect.min_y() || py >= rect.max_y() {
                continue;
            }
            for x in x0..x1 {
                let px = x as f64 + 0.5;
                if px >= rect.min_x() && px < rect.max_x() {
                    self.set_pixel_over(x, y, color);
                }
            }
        }
    }
}

/// Source image representation (`NSImage`).
#[derive(Debug, Clone, PartialEq)]
pub struct CardImage {
    pub name: String,
    pub size: Size,
    pub opaque_fill: bool,
}

impl CardImage {
    pub fn symbol(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            size: Size::new(MEDIUM_ICON_SIZE, MEDIUM_ICON_SIZE),
            opaque_fill: true,
        }
    }

    pub fn with_size(size: Size) -> Self {
        Self {
            name: String::new(),
            size,
            opaque_fill: size.width > 0.0 && size.height > 0.0,
        }
    }
}

/// Mirrors `VLCHomeBrowseDrawCard(NSButton *card)`.
pub fn draw_card(card: &HomeBrowseCarouselItemView) -> BitmapImageRep {
    let mut bitmap = BitmapImageRep::new(card.frame.size);
    card.cell.draw_with_frame(
        Rect::from_origin_size(Point::ZERO, card.frame.size),
        &mut bitmap,
    );
    bitmap
}

/// Mirrors `VLCHomeBrowseOpaqueRedBounds(NSBitmapImageRep *bitmap, NSRect tileRect)`.
///
/// Only counts the opaque icon (`alpha > 0.9`, `red > 0.9`, `green < 0.35`, `blue < 0.35`),
/// excluding the translucent red tile background.
pub fn opaque_red_bounds(bitmap: &BitmapImageRep, tile_rect: Rect) -> Rect {
    let mut min_x = isize::MAX;
    let mut min_y = isize::MAX;
    let mut max_x = -1_isize;
    let mut max_y = -1_isize;

    let y_start = tile_rect.min_y().floor() as isize;
    let y_end = tile_rect.max_y().ceil() as isize;
    let x_start = tile_rect.min_x().floor() as isize;
    let x_end = tile_rect.max_x().ceil() as isize;

    for y in y_start..y_end {
        for x in x_start..x_end {
            let color = bitmap.color_at(x, y);
            if color.a > 0.9 && color.r > 0.9 && color.g < 0.35 && color.b < 0.35 {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }

    if max_x < min_x {
        Rect::ZERO
    } else {
        Rect::new(
            min_x as f64,
            min_y as f64,
            (max_x - min_x + 1) as f64,
            (max_y - min_y + 1) as f64,
        )
    }
}

/// Mouse down event (`NSEvent`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct MouseEvent {
    pub location: Point,
    pub modifier_flags: u64,
    pub timestamp: f64,
    pub window_number: i64,
    pub event_number: i64,
    pub click_count: u32,
    pub pressure: f32,
}

/// Mirrors `VLCHomeBrowseMouseDownEvent(void)`.
pub fn home_browse_mouse_down_event() -> MouseEvent {
    MouseEvent {
        location: Point::ZERO,
        modifier_flags: 0,
        timestamp: 0.0,
        window_number: 0,
        event_number: 1,
        click_count: 1,
        pressure: 1.0,
    }
}

/// Accessibility role reported by AppKit controls in test harness (`AXButton` or `AXUnknown`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AccessibilityRole {
    Unknown,
    Button,
}

/// Native button baseline model used to verify accessibility parity.
#[derive(Clone)]
pub struct NativeButton {
    pub frame: Rect,
    pub bordered: bool,
    pub enabled: bool,
    pub accessibility_role: AccessibilityRole,
    on_press: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl std::fmt::Debug for NativeButton {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeButton")
            .field("frame", &self.frame)
            .field("bordered", &self.bordered)
            .field("enabled", &self.enabled)
            .field("accessibility_role", &self.accessibility_role)
            .field("has_on_press", &self.on_press.is_some())
            .finish()
    }
}

impl NativeButton {
    pub fn new(frame: Rect) -> Self {
        Self {
            frame,
            bordered: false,
            enabled: true,
            accessibility_role: AccessibilityRole::Button,
            on_press: None,
        }
    }

    pub fn set_action(&mut self, action: impl Fn() + Send + Sync + 'static) {
        self.on_press = Some(Arc::new(action));
    }

    pub fn accessibility_perform_press(&self) -> bool {
        if !self.enabled {
            return false;
        }
        if let Some(action) = &self.on_press {
            action();
            true
        } else {
            false
        }
    }
}

/// Percent-decodes URL path/component UTF-8 bytes without altering literal `+`.
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Lightweight parsed URL representation matching `NSURL` fields used by the browse card.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ParsedUrl {
    pub scheme: String,
    pub host: String,
    pub path: String,
    pub is_file_url: bool,
    pub is_directory_hint: bool,
}

impl ParsedUrl {
    /// Parses either a raw filesystem path (`/foo/bar`) or a URL string (`scheme://...`).
    pub fn from_mrl(mrl: &str) -> VlcResult<Self> {
        if mrl.is_empty() {
            return Err(VlcError::InvalidArg("empty MRL".to_string()));
        }
        if mrl.starts_with('/') {
            let is_dir = mrl.ends_with('/');
            let normalized = if mrl.len() > 1 && mrl.ends_with('/') {
                mrl.trim_end_matches('/')
            } else {
                mrl
            };
            return Ok(Self {
                scheme: "file".to_string(),
                host: String::new(),
                path: normalized.to_string(),
                is_file_url: true,
                is_directory_hint: is_dir,
            });
        }

        let Some(colon_idx) = mrl.find(':') else {
            return Err(VlcError::InvalidArg(format!("MRL lacks scheme: {mrl}")));
        };
        let scheme = mrl[..colon_idx].to_ascii_lowercase();
        let after_colon = &mrl[colon_idx + 1..];

        if let Some(rest) = after_colon.strip_prefix("//") {
            let (authority, raw_path) = match rest.find('/') {
                Some(slash) => (&rest[..slash], &rest[slash..]),
                None => (rest, ""),
            };
            let decoded_path = percent_decode(raw_path);
            let is_dir = raw_path.ends_with('/');
            let clean_path = if decoded_path.len() > 1 && decoded_path.ends_with('/') {
                decoded_path.trim_end_matches('/').to_string()
            } else {
                decoded_path
            };
            let is_file_url = scheme == "file";
            Ok(Self {
                scheme,
                host: percent_decode(authority),
                path: clean_path,
                is_file_url,
                is_directory_hint: is_dir,
            })
        } else {
            Ok(Self {
                scheme,
                host: String::new(),
                path: percent_decode(after_colon),
                is_file_url: false,
                is_directory_hint: after_colon.ends_with('/'),
            })
        }
    }

    pub fn last_path_component(&self) -> &str {
        let trimmed = self.path.trim_end_matches('/');
        if trimmed.is_empty() {
            if self.path == "/" { "/" } else { "" }
        } else {
            trimmed.rsplit('/').next().unwrap_or("")
        }
    }

    /// Formats a local file path as an escaped `file://` URL string.
    pub fn file_url_string(path: &str, is_directory: bool) -> String {
        let mut out = String::from("file://");
        for &b in path.as_bytes() {
            if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~') {
                out.push(b as char);
            } else {
                out.push_str(&format!("%{b:02X}"));
            }
        }
        if is_directory && !out.ends_with('/') {
            out.push('/');
        }
        out
    }
}

/// Resource metadata corresponding to `NSURLResourceKey` dictionary values.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct UrlResourceValues {
    pub localized_name: Option<String>,
    pub is_volume: Option<bool>,
    pub is_directory: Option<bool>,
    pub is_ubiquitous_item: Option<bool>,
    pub volume_is_local: Option<bool>,
    pub volume_is_internal: Option<bool>,
    pub volume_localized_name: Option<String>,
}

impl UrlResourceValues {
    /// Converts resource metadata into `VlcMeta` key/value pairs.
    pub fn to_vlc_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        if let Some(name) = &self.localized_name {
            meta.set("localized_name", name.clone());
        }
        if let Some(v) = self.is_volume {
            meta.set("is_volume", v.to_string());
        }
        if let Some(v) = self.is_directory {
            meta.set("is_directory", v.to_string());
        }
        if let Some(v) = self.is_ubiquitous_item {
            meta.set("is_ubiquitous_item", v.to_string());
        }
        if let Some(v) = self.volume_is_local {
            meta.set("volume_is_local", v.to_string());
        }
        if let Some(v) = self.volume_is_internal {
            meta.set("volume_is_internal", v.to_string());
        }
        if let Some(v) = &self.volume_localized_name {
            meta.set("volume_localized_name", v.clone());
        }
        meta
    }
}

/// Provider callback for resolving `UrlResourceValues` for a `file://` URL.
pub type ResourceValuesResolver =
    Arc<dyn Fn(&ParsedUrl) -> Option<UrlResourceValues> + Send + Sync>;

/// Default filesystem-backed resolver using `std::fs::metadata`.
pub fn default_resource_resolver() -> ResourceValuesResolver {
    Arc::new(|url: &ParsedUrl| {
        if !url.is_file_url || url.path.is_empty() {
            return None;
        }
        let meta = std::fs::metadata(&url.path).ok()?;
        let name = url.last_path_component();
        Some(UrlResourceValues {
            localized_name: (!name.is_empty()).then(|| name.to_string()),
            is_volume: Some(false),
            is_directory: Some(meta.is_dir()),
            is_ubiquitous_item: Some(false),
            volume_is_local: Some(true),
            volume_is_internal: Some(true),
            volume_localized_name: None,
        })
    })
}

/// Main-thread dispatch queue for async metadata completion blocks.
#[derive(Clone, Default)]
pub struct MainQueue {
    tasks: Arc<Mutex<VecDeque<Box<dyn FnOnce() + Send>>>>,
}

impl MainQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn dispatch_async(&self, task: impl FnOnce() + Send + 'static) {
        if let Ok(mut guard) = self.tasks.lock() {
            guard.push_back(Box::new(task));
        }
    }

    /// Drains all currently queued main-thread callbacks.
    pub fn drain(&self) -> usize {
        let mut count = 0;
        loop {
            let next = match self.tasks.lock() {
                Ok(mut guard) => guard.pop_front(),
                Err(_) => None,
            };
            let Some(task) = next else {
                break;
            };
            task();
            count += 1;
        }
        count
    }
}

/// `VLCCarouselView` forwarding target for mouse-down events.
#[derive(Clone, Default)]
pub struct CarouselView {
    pub frame: Rect,
    mouse_down_handler: Arc<Mutex<Option<Box<dyn Fn(&CarouselView, MouseEvent) + Send + Sync>>>>,
}

impl CarouselView {
    pub fn new(frame: Rect) -> Self {
        Self {
            frame,
            mouse_down_handler: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_mouse_down_handler(
        &self,
        handler: impl Fn(&CarouselView, MouseEvent) + Send + Sync + 'static,
    ) {
        if let Ok(mut guard) = self.mouse_down_handler.lock() {
            *guard = Some(Box::new(handler));
        }
    }

    pub fn mouse_down(&self, event: MouseEvent) {
        if let Ok(guard) = self.mouse_down_handler.lock() {
            if let Some(handler) = guard.as_ref() {
                handler(self, event);
            }
        }
    }
}

/// `VLCLibraryHomeViewBrowseCarouselItemCell` (`NSButtonCell` subclass).
#[derive(Debug, Clone)]
pub struct HomeBrowseCarouselItemCell {
    pub title: String,
    pub subtitle: String,
    pub icon_tint: RgbaColor,
    pub image: Option<CardImage>,
    pub highlighted: bool,
    pub enabled: bool,
}

impl Default for HomeBrowseCarouselItemCell {
    fn default() -> Self {
        Self {
            title: String::new(),
            subtitle: home_browse_localized("Folder"),
            icon_tint: RgbaColor::SECONDARY_LABEL,
            image: None,
            highlighted: false,
            enabled: true,
        }
    }
}

impl HomeBrowseCarouselItemCell {
    pub fn cell_size(&self) -> Size {
        LIBRARY_COMPACT_CARD_SIZE
    }

    pub fn set_subtitle(&mut self, subtitle: impl Into<String>) {
        self.subtitle = subtitle.into();
    }

    /// Renders the card cell into `bitmap` using aspect-preserving icon scaling.
    pub fn draw_with_frame(&self, cell_frame: Rect, bitmap: &mut BitmapImageRep) {
        let card_rect = cell_frame.inset(BORDER_THICKNESS, BORDER_THICKNESS);
        let fill_color = if self.highlighted {
            RgbaColor::SELECTED_CONTROL
        } else {
            RgbaColor::CARD_BACKGROUND
        };
        bitmap.fill_rect_over(card_rect, fill_color);

        let tile_size = LARGE_ICON_CONTAINER_SIZE;
        let tile_rect = Rect::new(
            cell_frame.min_x() + CONTENT_PADDING,
            cell_frame.mid_y() - tile_size / 2.0,
            tile_size,
            tile_size,
        );
        let tile_color = if self.highlighted {
            self.icon_tint.highlighted_tint()
        } else {
            self.icon_tint.subtle_tint()
        };
        bitmap.fill_rect_over(tile_rect, tile_color);

        let icon_size = MEDIUM_ICON_SIZE;
        if let Some(source_image) = &self.image {
            let image_size = source_image.size;
            if image_size.width > 0.0 && image_size.height > 0.0 && source_image.opaque_fill {
                let icon_box = Rect::new(
                    tile_rect.mid_x() - icon_size / 2.0,
                    tile_rect.mid_y() - icon_size / 2.0,
                    icon_size,
                    icon_size,
                );
                let scale = (icon_box.width() / image_size.width)
                    .min(icon_box.height() / image_size.height);
                let scaled_width = image_size.width * scale;
                let scaled_height = image_size.height * scale;
                let image_rect = Rect::new(
                    icon_box.mid_x() - scaled_width / 2.0,
                    icon_box.mid_y() - scaled_height / 2.0,
                    scaled_width,
                    scaled_height,
                );
                let opacity = if self.enabled { 1.0 } else { DISABLED_OPACITY };
                let tinted = self.icon_tint.with_alpha(self.icon_tint.a * opacity);
                bitmap.fill_rect_over(image_rect, tinted);
            }
        }
    }
}

/// Shared interior state for `HomeBrowseCarouselItemView` so background lookups
/// can safely check weak/request-token validity on the main queue.
#[derive(Clone)]
struct CardState {
    mrl: String,
    cell: HomeBrowseCarouselItemCell,
    tooltip: String,
    accessibility_label: String,
    accessibility_help: String,
    needs_display: bool,
    resource_values_request: u64,
}

/// `VLCLibraryHomeViewBrowseCarouselItemView` (`NSButton` subclass).
#[derive(Clone)]
pub struct HomeBrowseCarouselItemView {
    pub frame: Rect,
    pub cell: HomeBrowseCarouselItemCell,
    pub carousel_view: Option<CarouselView>,
    pub accessibility_role: AccessibilityRole,
    mrl: String,
    pub tooltip: String,
    pub accessibility_label: String,
    pub accessibility_help: String,
    pub needs_display: bool,
    resource_values_request: u64,
    action: Option<Arc<dyn Fn(&HomeBrowseCarouselItemView) + Send + Sync>>,
    shared_state: Arc<Mutex<CardState>>,
    main_queue: MainQueue,
    resolver: ResourceValuesResolver,
}

impl HomeBrowseCarouselItemView {
    pub fn new(frame: Rect) -> Self {
        Self::with_dependencies(frame, MainQueue::new(), default_resource_resolver())
    }

    pub fn with_dependencies(
        frame: Rect,
        main_queue: MainQueue,
        resolver: ResourceValuesResolver,
    ) -> Self {
        let mut view = Self {
            frame,
            cell: HomeBrowseCarouselItemCell::default(),
            carousel_view: None,
            accessibility_role: AccessibilityRole::Button,
            mrl: String::new(),
            tooltip: String::new(),
            accessibility_label: String::new(),
            accessibility_help: String::new(),
            needs_display: false,
            resource_values_request: 0,
            action: None,
            shared_state: Arc::new(Mutex::new(CardState {
                mrl: String::new(),
                cell: HomeBrowseCarouselItemCell::default(),
                tooltip: String::new(),
                accessibility_label: String::new(),
                accessibility_help: String::new(),
                needs_display: false,
                resource_values_request: 0,
            })),
            main_queue,
            resolver,
        };
        view.set_mrl("");
        view
    }

    pub fn is_flipped(&self) -> bool {
        true
    }

    pub fn intrinsic_content_size(&self) -> Size {
        LIBRARY_COMPACT_CARD_SIZE
    }

    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    pub fn title(&self) -> &str {
        &self.cell.title
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.cell.title = title.into();
        self.sync_to_shared();
    }

    pub fn subtitle(&self) -> &str {
        &self.cell.subtitle
    }

    pub fn image(&self) -> Option<&CardImage> {
        self.cell.image.as_ref()
    }

    pub fn set_image(&mut self, image: Option<CardImage>) {
        self.cell.image = image;
        self.sync_to_shared();
    }

    pub fn is_enabled(&self) -> bool {
        self.cell.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.cell.enabled = enabled;
        self.sync_to_shared();
    }

    pub fn set_action(&mut self, action: impl Fn(&HomeBrowseCarouselItemView) + Send + Sync + 'static) {
        self.action = Some(Arc::new(action));
    }

    pub fn clear_action(&mut self) {
        self.action = None;
    }

    pub fn set_resolver(&mut self, resolver: ResourceValuesResolver) {
        self.resolver = resolver;
    }

    pub fn main_queue(&self) -> &MainQueue {
        &self.main_queue
    }

    /// Synchronizes local view fields from `shared_state` after `MainQueue::drain()`.
    pub fn refresh_from_main_queue(&mut self) {
        if let Ok(guard) = self.shared_state.lock() {
            if guard.resource_values_request == self.resource_values_request {
                self.mrl = guard.mrl.clone();
                self.cell = guard.cell.clone();
                self.tooltip = guard.tooltip.clone();
                self.accessibility_label = guard.accessibility_label.clone();
                self.accessibility_help = guard.accessibility_help.clone();
                self.needs_display = guard.needs_display;
            }
        }
    }

    fn sync_to_shared(&self) {
        if let Ok(mut guard) = self.shared_state.lock() {
            guard.mrl = self.mrl.clone();
            guard.cell = self.cell.clone();
            guard.tooltip = self.tooltip.clone();
            guard.accessibility_label = self.accessibility_label.clone();
            guard.accessibility_help = self.accessibility_help.clone();
            guard.needs_display = self.needs_display;
            guard.resource_values_request = self.resource_values_request;
        }
    }

    /// Updates `mrl`, applies immediate fallback presentation, and schedules
    /// off-main-thread resource value resolution for `file://` URLs.
    pub fn set_mrl(&mut self, mrl: &str) {
        self.mrl = mrl.to_string();
        self.resource_values_request = self.resource_values_request.wrapping_add(1);
        let request = self.resource_values_request;

        let parsed = ParsedUrl::from_mrl(mrl).ok();
        self.update_content_with_url(parsed.as_ref(), None);
        self.sync_to_shared();

        let Some(url) = parsed else {
            return;
        };
        if !url.is_file_url {
            return;
        }

        let shared = Arc::downgrade(&self.shared_state);
        let queue = self.main_queue.clone();
        let resolver = Arc::clone(&self.resolver);
        thread::spawn(move || {
            let Some(values) = resolver(&url) else {
                return;
            };
            queue.dispatch_async(move || {
                let Some(strong) = shared.upgrade() else {
                    return;
                };
                if let Ok(mut state) = strong.lock() {
                    if state.resource_values_request != request {
                        return;
                    }
                    apply_content_to_state(&mut state, Some(&url), Some(&values));
                }
            });
        });
    }

    fn update_content_with_url(
        &mut self,
        url: Option<&ParsedUrl>,
        resource_values: Option<&UrlResourceValues>,
    ) {
        let mut state = CardState {
            mrl: self.mrl.clone(),
            cell: self.cell.clone(),
            tooltip: self.tooltip.clone(),
            accessibility_label: self.accessibility_label.clone(),
            accessibility_help: self.accessibility_help.clone(),
            needs_display: self.needs_display,
            resource_values_request: self.resource_values_request,
        };
        apply_content_to_state(&mut state, url, resource_values);
        self.cell = state.cell;
        self.tooltip = state.tooltip;
        self.accessibility_label = state.accessibility_label;
        self.accessibility_help = state.accessibility_help;
        self.needs_display = state.needs_display;
    }

    pub fn perform_click(&self) {
        if !self.cell.enabled {
            return;
        }
        if let Some(action) = &self.action {
            action(self);
        }
    }

    pub fn accessibility_perform_press(&self) -> bool {
        if !self.cell.enabled {
            return false;
        }
        if let Some(action) = &self.action {
            action(self);
            true
        } else {
            false
        }
    }

    /// Forwards `mouseDown` to `carousel_view` with transient highlight when enabled.
    pub fn mouse_down(&mut self, event: MouseEvent) {
        if !self.cell.enabled {
            return;
        }
        let Some(carousel) = self.carousel_view.clone() else {
            self.perform_click();
            return;
        };
        self.cell.highlighted = true;
        self.sync_to_shared();
        carousel.mouse_down(event);
        self.cell.highlighted = false;
        self.sync_to_shared();
    }
}

fn apply_content_to_state(
    state: &mut CardState,
    url: Option<&ParsedUrl>,
    resource_values: Option<&UrlResourceValues>,
) {
    let scheme = url.map(|u| u.scheme.as_str()).unwrap_or("");
    let mut symbol_name = "folder";
    state.cell.icon_tint = RgbaColor::SECONDARY_LABEL;
    state.cell.subtitle = home_browse_localized("Folder");

    let last_component = url.map(ParsedUrl::last_path_component).unwrap_or("");
    let host = url.map(|u| u.host.as_str()).unwrap_or("");
    state.cell.title = if !last_component.is_empty() {
        last_component.to_string()
    } else if !host.is_empty() {
        host.to_string()
    } else {
        state.mrl.clone()
    };

    if let Some(u) = url {
        if u.is_file_url {
            if let Some(values) = resource_values {
                if let Some(localized) = &values.localized_name {
                    if !localized.is_empty() {
                        state.cell.title = localized.clone();
                    }
                }
                if values.is_ubiquitous_item == Some(true) {
                    state.cell.subtitle = home_browse_localized("Cloud");
                    symbol_name = "cloud";
                    state.cell.icon_tint = RgbaColor::SYSTEM_BLUE;
                } else if values.is_volume == Some(true) {
                    if let Some(vol_name) = &values.volume_localized_name {
                        if !vol_name.is_empty() {
                            state.cell.title = vol_name.clone();
                        }
                    }
                    if values.volume_is_local == Some(false) {
                        state.cell.subtitle = home_browse_localized("Network location");
                        symbol_name = "server.rack";
                        state.cell.icon_tint = RgbaColor::SYSTEM_GREEN;
                    } else if values.volume_is_internal == Some(false) {
                        state.cell.subtitle = home_browse_localized("External drive");
                        symbol_name = "externaldrive";
                        state.cell.icon_tint = RgbaColor::SYSTEM_BLUE;
                    } else {
                        state.cell.subtitle = home_browse_localized("Local disk");
                        symbol_name = "internaldrive";
                    }
                } else if values.is_directory == Some(false) {
                    state.cell.subtitle = home_browse_localized("File");
                    symbol_name = "doc";
                }
            }
        } else if matches!(scheme, "dvd" | "dvdnav" | "cdda" | "vcd" | "bluray") {
            let subtitle_key = if scheme == "cdda" {
                "Audio CD"
            } else if scheme == "dvd" || scheme == "dvdnav" {
                "DVD"
            } else {
                "Disc"
            };
            state.cell.subtitle = home_browse_localized(subtitle_key);
            symbol_name = "opticaldisc";
            state.cell.icon_tint = RgbaColor::SYSTEM_ORANGE;
        } else if !scheme.is_empty() {
            state.cell.subtitle = home_browse_localized("Network location");
            symbol_name = "server.rack";
            state.cell.icon_tint = RgbaColor::SYSTEM_GREEN;
        }
    }

    state.cell.image = Some(CardImage::symbol(symbol_name));
    state.tooltip = match url {
        Some(u) if u.is_file_url => u.path.clone(),
        _ => state.mrl.clone(),
    };
    state.accessibility_label = state.cell.title.clone();
    state.accessibility_help = format!("{} — {}", state.cell.subtitle, state.tooltip);
    state.needs_display = true;
}

/// `VLCLibraryHomeBrowseCollectionViewItem` (`NSCollectionViewItem` subclass).
pub struct HomeBrowseCollectionViewItem {
    pub view: HomeBrowseCarouselItemView,
    pub represented_object: Option<String>,
}

impl HomeBrowseCollectionViewItem {
    pub fn new() -> Self {
        Self::with_dependencies(MainQueue::new(), default_resource_resolver())
    }

    pub fn with_dependencies(main_queue: MainQueue, resolver: ResourceValuesResolver) -> Self {
        Self {
            view: HomeBrowseCarouselItemView::with_dependencies(
                Rect::from_origin_size(Point::ZERO, LIBRARY_COMPACT_CARD_SIZE),
                main_queue,
                resolver,
            ),
            represented_object: None,
        }
    }

    /// Mirrors `-[VLCLibraryHomeBrowseCollectionViewItem prepareForReuse]`.
    pub fn prepare_for_reuse(&mut self) {
        self.represented_object = None;
        self.view.set_mrl("");
        self.view.clear_action();
        self.view.carousel_view = None;
    }
}

impl Default for HomeBrowseCollectionViewItem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc;

    fn assert_card(
        card: &HomeBrowseCarouselItemView,
        name: &str,
        subtitle: &str,
        tooltip: &str,
    ) {
        assert_eq!(card.title(), name);
        assert_eq!(card.subtitle(), subtitle);
        assert_eq!(card.tooltip, tooltip);
        assert_eq!(card.accessibility_label, card.title());
        let expected_help = format!("{subtitle} — {tooltip}");
        assert_eq!(card.accessibility_help, expected_help);
        assert!(card.image().is_some());
    }

    #[test]
    fn test_accessibility_and_mouse_forwarding() {
        let mut card = HomeBrowseCarouselItemView::new(Rect::from_origin_size(
            Point::ZERO,
            LIBRARY_COMPACT_CARD_SIZE,
        ));
        let mrl = "smb://bookmarks.invalid/Accessible%20Library/";
        let activation_count = Arc::new(AtomicUsize::new(0));
        let activated_mrl = Arc::new(Mutex::new(String::new()));
        let count_clone = Arc::clone(&activation_count);
        let mrl_clone = Arc::clone(&activated_mrl);

        card.set_mrl(mrl);
        card.set_action(move |sender| {
            count_clone.fetch_add(1, Ordering::SeqCst);
            if let Ok(mut guard) = mrl_clone.lock() {
                *guard = sender.mrl().to_string();
            }
        });

        let native_count = Arc::new(AtomicUsize::new(0));
        let native_clone = Arc::clone(&native_count);
        let mut native_button = NativeButton::new(card.frame);
        native_button.set_action(move || {
            native_clone.fetch_add(1, Ordering::SeqCst);
        });

        assert_eq!(card.accessibility_role, native_button.accessibility_role);
        assert_eq!(
            card.accessibility_perform_press(),
            native_button.accessibility_perform_press()
        );
        assert_eq!(native_count.load(Ordering::SeqCst), 1);
        assert_eq!(activation_count.load(Ordering::SeqCst), 1);
        assert_eq!(*activated_mrl.lock().unwrap(), mrl);

        // Mouse forwarding honors enabled state and transient highlight.
        let carousel = CarouselView::new(Rect::ZERO);
        let forward_count = Arc::new(AtomicUsize::new(0));
        let forwarded_event = Arc::new(Mutex::new(None));
        let highlighted_during_forward = Arc::new(AtomicBool::new(false));
        let card_shared = card.shared_state.clone();
        let fc = Arc::clone(&forward_count);
        let fe = Arc::clone(&forwarded_event);
        let hdf = Arc::clone(&highlighted_during_forward);
        carousel.set_mouse_down_handler(move |_, ev| {
            fc.fetch_add(1, Ordering::SeqCst);
            if let Ok(mut guard) = fe.lock() {
                *guard = Some(ev);
            }
            if let Ok(state) = card_shared.lock() {
                hdf.store(state.cell.highlighted, Ordering::SeqCst);
            }
        });
        card.carousel_view = Some(carousel);

        let event = home_browse_mouse_down_event();
        card.set_enabled(false);
        card.mouse_down(event);
        assert_eq!(forward_count.load(Ordering::SeqCst), 0);
        assert!(!card.cell.highlighted);

        card.set_enabled(true);
        card.mouse_down(event);
        assert_eq!(forward_count.load(Ordering::SeqCst), 1);
        assert_eq!(*forwarded_event.lock().unwrap(), Some(event));
        assert!(highlighted_during_forward.load(Ordering::SeqCst));
        assert!(!card.cell.highlighted);
    }

    #[test]
    fn test_local_remote_and_disc_mrl_presentations() {
        // Local folder raw path and escaped file:// URL + folder-name independence.
        let queue = MainQueue::new();
        let folder_resolver: ResourceValuesResolver = Arc::new(|url: &ParsedUrl| {
            if url.path.ends_with("Épisode 1.mov") {
                Some(UrlResourceValues {
                    localized_name: Some("Épisode 1.mov".to_string()),
                    is_directory: Some(false),
                    ..Default::default()
                })
            } else if url.path.ends_with("Unavailable Music") {
                None
            } else {
                Some(UrlResourceValues {
                    localized_name: Some(url.last_path_component().to_string()),
                    is_directory: Some(true),
                    ..Default::default()
                })
            }
        });

        let mut card = HomeBrowseCarouselItemView::with_dependencies(
            Rect::from_origin_size(Point::ZERO, LIBRARY_COMPACT_CARD_SIZE),
            queue.clone(),
            folder_resolver,
        );

        let dir_path = "/tmp/vlc-test/Música & Cinema";
        let dir_url = ParsedUrl::file_url_string(dir_path, true);
        for mrl in [dir_path, dir_url.as_str()] {
            card.set_mrl(mrl);
            assert_eq!(card.mrl(), mrl);
            assert_card(&card, "Música & Cinema", "Folder", dir_path);
        }

        // Folder names like "DVD NAS OneDrive" must not spoof disc/network/cloud types.
        let spoof_path = "/tmp/vlc-test/DVD NAS OneDrive";
        let spoof_url = ParsedUrl::file_url_string(spoof_path, true);
        card.set_mrl(&spoof_url);
        assert_card(&card, "DVD NAS OneDrive", "Folder", spoof_path);

        // Local file starts with Folder fallback and updates to File once metadata resolves.
        let file_path = "/tmp/vlc-test/Épisode 1.mov";
        let file_url = ParsedUrl::file_url_string(file_path, false);
        card.set_mrl(&file_url);
        assert_card(&card, "Épisode 1.mov", "Folder", file_path);
        for _ in 0..200 {
            queue.drain();
            card.refresh_from_main_queue();
            if card.subtitle() == "File" {
                break;
            }
            thread::sleep(Duration::from_micros(25));
        }
        assert_card(&card, "Épisode 1.mov", "File", file_path);

        // Unavailable local folder keeps URL fallback presentation.
        let missing_path = "/tmp/vlc-test/Unavailable Music";
        let missing_url = ParsedUrl::file_url_string(missing_path, true);
        card.set_mrl(&missing_url);
        for _ in 0..50 {
            queue.drain();
            card.refresh_from_main_queue();
            thread::yield_now();
        }
        assert_card(&card, "Unavailable Music", "Folder", missing_path);

        // Remote URLs decode display name and keep exact MRL tooltip.
        for remote in [
            "smb://bookmarks.invalid/Shared%20Library/",
            "https://bookmarks.invalid/Shared%20Library/",
        ] {
            card.set_mrl(remote);
            assert_eq!(card.mrl(), remote);
            assert_card(&card, "Shared Library", "Network location", remote);
        }

        // Disc schemes use their respective disc presentations.
        let disc_cases = [
            ("dvd:///Volumes/Feature%20Film/", "Feature Film", "DVD"),
            ("dvdnav:///Volumes/Feature%20Film/", "Feature Film", "DVD"),
            ("cdda:///dev/rdisk7", "rdisk7", "Audio CD"),
            ("vcd:///Volumes/Classic%20Disc/", "Classic Disc", "Disc"),
            ("bluray:///Volumes/Feature%20Film/", "Feature Film", "Disc"),
        ];
        for (mrl, expected_name, expected_subtitle) in disc_cases {
            card.set_mrl(mrl);
            assert_card(&card, expected_name, expected_subtitle, mrl);
        }
    }

    #[test]
    fn test_mrl_copy_and_collection_item_reuse() {
        let mut item = HomeBrowseCollectionViewItem::new();
        let activation_count = Arc::new(AtomicUsize::new(0));
        let activated_mrl = Arc::new(Mutex::new(String::new()));

        let mut owned_mrl = String::from("smb://bookmarks.invalid/Original/");
        item.view.set_mrl(&owned_mrl);
        owned_mrl.push_str("mutated");
        assert_eq!(item.view.mrl(), "smb://bookmarks.invalid/Original/");
        assert_eq!(item.view.tooltip, "smb://bookmarks.invalid/Original/");

        item.view.cell.set_subtitle("Canonical subtitle");
        assert_eq!(item.view.subtitle(), "Canonical subtitle");

        let count_c = Arc::clone(&activation_count);
        let mrl_c = Arc::clone(&activated_mrl);
        item.view.set_action(move |sender| {
            count_c.fetch_add(1, Ordering::SeqCst);
            if let Ok(mut guard) = mrl_c.lock() {
                *guard = sender.mrl().to_string();
            }
        });
        item.view.carousel_view = Some(CarouselView::new(Rect::ZERO));
        item.represented_object = Some(item.view.mrl().to_string());

        item.prepare_for_reuse();
        assert!(item.represented_object.is_none());
        assert_eq!(item.view.mrl(), "");
        assert!(item.view.carousel_view.is_none());
        assert_card(&item.view, "", "Folder", "");
        item.view.perform_click();
        assert_eq!(activation_count.load(Ordering::SeqCst), 0);

        let replacement = "smb://replacement.invalid/New%20Library/";
        item.view.set_mrl(replacement);
        let count_c2 = Arc::clone(&activation_count);
        let mrl_c2 = Arc::clone(&activated_mrl);
        item.view.set_action(move |sender| {
            count_c2.fetch_add(1, Ordering::SeqCst);
            if let Ok(mut guard) = mrl_c2.lock() {
                *guard = sender.mrl().to_string();
            }
        });
        item.view.perform_click();
        assert_eq!(activation_count.load(Ordering::SeqCst), 1);
        assert_eq!(*activated_mrl.lock().unwrap(), replacement);
        assert_card(&item.view, "New Library", "Network location", replacement);
    }

    #[test]
    fn test_async_metadata_non_blocking_and_stale_rejection() {
        let main_thread_id = thread::current().id();
        let queue = MainQueue::new();
        let (started_tx, started_rx) = mpsc::channel();
        let (gate_tx, gate_rx) = mpsc::channel::<()>();
        let gate_rx = Arc::new(Mutex::new(gate_rx));
        let (done_tx, done_rx) = mpsc::channel();
        let lookup_count = Arc::new(AtomicUsize::new(0));
        let lookup_on_main = Arc::new(AtomicBool::new(false));

        let lc = Arc::clone(&lookup_count);
        let lom = Arc::clone(&lookup_on_main);
        let grx = Arc::clone(&gate_rx);
        let resolver: ResourceValuesResolver = Arc::new(move |_url: &ParsedUrl| {
            let n = lc.fetch_add(1, Ordering::SeqCst) + 1;
            if n == 1 {
                lom.store(thread::current().id() == main_thread_id, Ordering::SeqCst);
                let _ = started_tx.send(());
                if let Ok(rx) = grx.lock() {
                    let _ = rx.recv_timeout(home_browse_async_timeout());
                }
                let _ = done_tx.send(());
                Some(UrlResourceValues {
                    localized_name: Some("Outdated Media".to_string()),
                    is_directory: Some(false),
                    ..Default::default()
                })
            } else {
                Some(UrlResourceValues {
                    localized_name: Some("Current Media".to_string()),
                    is_directory: Some(false),
                    ..Default::default()
                })
            }
        });

        let mut item = HomeBrowseCollectionViewItem::with_dependencies(queue.clone(), resolver);
        let file_path = "/tmp/vlc-test/Media.mov";
        let file_url = ParsedUrl::file_url_string(file_path, false);

        item.view.set_mrl(&file_url);
        assert_card(&item.view, "Media.mov", "Folder", file_path);

        started_rx
            .recv_timeout(home_browse_async_timeout())
            .expect("background lookup started");
        assert!(!lookup_on_main.load(Ordering::SeqCst));

        // Reuse and re-assign the exact same MRL (A -> empty -> A) before first lookup finishes.
        item.prepare_for_reuse();
        item.view.set_mrl(&file_url);
        // Drain until the fast second lookup posts and applies "Current Media".
        for _ in 0..100 {
            queue.drain();
            item.view.refresh_from_main_queue();
            if item.view.title() == "Current Media" {
                break;
            }
            thread::sleep(Duration::from_micros(50));
        }
        assert_card(&item.view, "Current Media", "File", file_path);

        // Release the old blocked lookup and confirm its stale metadata is queued & rejected.
        let _ = gate_tx.send(());
        done_rx
            .recv_timeout(home_browse_async_timeout())
            .expect("old lookup finished");
        for _ in 0..200 {
            let drained = queue.drain();
            item.view.refresh_from_main_queue();
            if drained > 0 {
                break;
            }
            thread::sleep(Duration::from_micros(25));
        }
        assert_card(&item.view, "Current Media", "File", file_path);
    }

    #[test]
    fn test_icon_rendering_aspect_ratios_and_empty_icons() {
        let mut card = HomeBrowseCarouselItemView::new(Rect::from_origin_size(
            Point::ZERO,
            LIBRARY_COMPACT_CARD_SIZE,
        ));
        card.set_title("");
        card.cell.set_subtitle("");
        card.cell.icon_tint = RgbaColor::RED;

        let tile_rect = Rect::new(
            CONTENT_PADDING,
            card.frame.mid_y() - LARGE_ICON_CONTAINER_SIZE / 2.0,
            LARGE_ICON_CONTAINER_SIZE,
            LARGE_ICON_CONTAINER_SIZE,
        );

        for shape in [
            Size::new(40.0, 20.0),
            Size::new(20.0, 40.0),
            Size::new(20.0, 20.0),
        ] {
            card.set_image(Some(CardImage::with_size(shape)));
            let bitmap = draw_card(&card);
            let ink = opaque_red_bounds(&bitmap, tile_rect);
            assert!(!ink.is_empty(), "shape {shape:?} must produce icon");
            let scale = MEDIUM_ICON_SIZE / shape.width.max(shape.height);
            assert!((ink.width() - shape.width * scale).abs() <= 1.0);
            assert!((ink.height() - shape.height * scale).abs() <= 1.0);
            assert!((ink.mid_x() - tile_rect.mid_x()).abs() <= 1.0);
            assert!((ink.mid_y() - tile_rect.mid_y()).abs() <= 1.0);
            assert!(tile_rect.contains_rect(ink));
        }

        card.set_image(None);
        assert!(opaque_red_bounds(&draw_card(&card), tile_rect).is_empty());

        card.set_image(Some(CardImage::with_size(Size::ZERO)));
        assert!(opaque_red_bounds(&draw_card(&card), tile_rect).is_empty());
    }
}
