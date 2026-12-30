//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/style/gtkthemeprovider/gtk_util.h`.
//!
//! Upstream provenance:
//! - `modules/gui/qt/style/gtkthemeprovider/gtk_util.h`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).
//! - Original code derived from the Chromium project (Copyright 2012 The Chromium Authors,
//!   BSD-style license).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};

use crate::prelude::*;

/// Default simulated GTK runtime version (GTK 3.24.0).
const DEFAULT_GTK_MAJOR: u32 = 3;
const DEFAULT_GTK_MINOR: u32 = 24;
const DEFAULT_GTK_MICRO: u32 = 0;

/// Global device scale factor stored as `f32::to_bits`.
static DEVICE_SCALE_FACTOR_BITS: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());

/// Semantic GTK version tuple `(major, minor, micro)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct GtkVersion {
    pub major: u32,
    pub minor: u32,
    pub micro: u32,
}

impl GtkVersion {
    /// Creates a new GTK version descriptor.
    pub const fn new(major: u32, minor: u32, micro: u32) -> Self {
        Self {
            major,
            minor,
            micro,
        }
    }
}

impl Default for GtkVersion {
    fn default() -> Self {
        Self::new(DEFAULT_GTK_MAJOR, DEFAULT_GTK_MINOR, DEFAULT_GTK_MICRO)
    }
}

/// Checks whether `installed` is at least `major.minor.micro`.
pub const fn gtk_check_version_for(
    installed: GtkVersion,
    major: u32,
    minor: u32,
    micro: u32,
) -> bool {
    if major < installed.major {
        true
    } else if major > installed.major {
        false
    } else if minor < installed.minor {
        true
    } else if minor > installed.minor {
        false
    } else {
        micro <= installed.micro
    }
}

/// Mirrors `gtk::GtkCheckVersion(major, minor = 0, micro = 0)` against the default GTK version.
pub const fn gtk_check_version(major: u32, minor: u32, micro: u32) -> bool {
    gtk_check_version_for(
        GtkVersion::new(DEFAULT_GTK_MAJOR, DEFAULT_GTK_MINOR, DEFAULT_GTK_MICRO),
        major,
        minor,
        micro,
    )
}

/// Returns the CSS selector for a GTK menu for a specific GTK major generation.
pub const fn gtk_css_menu_for_version(is_gtk4: bool) -> &'static str {
    if is_gtk4 {
        "#popover.background.menu #contents"
    } else {
        "GtkMenu#menu"
    }
}

/// Mirrors `gtk::GtkCssMenu()`.
pub const fn gtk_css_menu() -> &'static str {
    gtk_css_menu_for_version(gtk_check_version(4, 0, 0))
}

/// Returns the CSS selector for a GTK menu item for a specific GTK major generation.
pub const fn gtk_css_menu_item_for_version(is_gtk4: bool) -> &'static str {
    if is_gtk4 {
        "#modelbutton.flat"
    } else {
        "GtkMenuItem#menuitem"
    }
}

/// Mirrors `gtk::GtkCssMenuItem()`.
pub const fn gtk_css_menu_item() -> &'static str {
    gtk_css_menu_item_for_version(gtk_check_version(4, 0, 0))
}

/// Returns the CSS selector for a GTK menu scrollbar for a specific GTK major generation.
pub const fn gtk_css_menu_scrollbar_for_version(is_gtk4: bool) -> &'static str {
    if is_gtk4 {
        "#scrollbar #range"
    } else {
        "GtkScrollbar#scrollbar #trough"
    }
}

/// Mirrors `gtk::GtkCssMenuScrollbar()`.
pub const fn gtk_css_menu_scrollbar() -> &'static str {
    gtk_css_menu_scrollbar_for_version(gtk_check_version(4, 0, 0))
}

/// Mirrors `gtk::GtkInitFromCommandLine(int* argc, char** argv)`.
///
/// Consumes recognized GTK CLI flags (`--gtk-module`, `--gtk-debug`, `--gtk-no-debug`,
/// `--g-fatal-warnings`, `--display=`, `--class=`, `--name=`) from `args` while preserving
/// application arguments. Returns `false` if any argument contains an interior NUL byte.
pub fn gtk_init_from_command_line(args: &mut Vec<String>) -> bool {
    if args.iter().any(|arg| arg.contains('\0')) {
        return false;
    }

    let mut filtered = Vec::with_capacity(args.len());
    let mut skip_next = false;

    for (idx, arg) in args.iter().enumerate() {
        if skip_next {
            skip_next = false;
            continue;
        }
        if idx == 0 {
            filtered.push(arg.clone());
            continue;
        }
        if matches!(
            arg.as_str(),
            "--gtk-module" | "--gtk-debug" | "--gtk-no-debug" | "--display" | "--class" | "--name"
        ) {
            skip_next = true;
            continue;
        }
        if arg == "--g-fatal-warnings"
            || arg.starts_with("--gtk-module=")
            || arg.starts_with("--gtk-debug=")
            || arg.starts_with("--gtk-no-debug=")
            || arg.starts_with("--display=")
            || arg.starts_with("--class=")
            || arg.starts_with("--name=")
        {
            continue;
        }
        filtered.push(arg.clone());
    }

    *args = filtered;
    true
}

/// Integer 2D size mirroring `gtk::MySize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MySize {
    width: i32,
    height: i32,
}

impl MySize {
    /// Creates a size clamping negative dimensions to zero.
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width: width.max(0),
            height: height.max(0),
        }
    }

    /// Returns `true` when either width or height is zero.
    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    pub const fn width(self) -> i32 {
        self.width
    }

    pub const fn height(self) -> i32 {
        self.height
    }

    pub fn set_width(&mut self, width: i32) {
        self.width = width.max(0);
    }

    pub fn set_height(&mut self, height: i32) {
        self.height = height.max(0);
    }
}

/// Normalized RGBA color mirroring `GdkRGBA`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct GdkRgba {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl GdkRgba {
    pub const TRANSPARENT: Self = Self::new(0.0, 0.0, 0.0, 0.0);
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);

    pub const fn new(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    /// Converts RGBA channels in `[0.0, 1.0]` into premultiplied ARGB32 bytes `[B, G, R, A]`.
    pub fn to_premultiplied_argb32(self) -> [u8; 4] {
        let a = (self.alpha.clamp(0.0, 1.0) * 255.0).round();
        let r = (self.red.clamp(0.0, 1.0) * a).round() as u8;
        let g = (self.green.clamp(0.0, 1.0) * a).round() as u8;
        let b = (self.blue.clamp(0.0, 1.0) * a).round() as u8;
        [b, g, r, a as u8]
    }
}

/// Pure-Rust representation of `VLCPicturePtr` carrying ARGB32 pixel data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPictureBitmap {
    pub chroma: VlcFourcc,
    pub width: i32,
    pub height: i32,
    pub pitch: usize,
    pub pixels: Vec<u8>,
}

impl VlcPictureBitmap {
    /// Creates an ARGB32 picture buffer (`RV32` / `BGRA` compatible byte layout).
    pub fn new_argb32(width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "bitmap dimensions must be non-negative".to_string(),
            ));
        }
        let pitch = (width as usize)
            .checked_mul(4)
            .ok_or(VlcError::NoMem)?;
        let len = pitch
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            chroma: VlcFourcc::from_bytes(*b"BGRA"),
            width,
            height,
            pitch,
            pixels: vec![0u8; len],
        })
    }
}

/// Cairo compositing operator subset used by `CairoSurface`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum CairoOperator {
    #[default]
    Over,
    Source,
}

/// Drawing context handle returned by `CairoSurface::cairo`.
#[derive(Debug)]
pub struct CairoContext<'a> {
    surface: &'a mut CairoSurface,
    source: GdkRgba,
    operator: CairoOperator,
    saved_stack: Vec<(GdkRgba, CairoOperator)>,
}

impl<'a> CairoContext<'a> {
    pub fn save(&mut self) {
        self.saved_stack.push((self.source, self.operator));
    }

    pub fn restore(&mut self) {
        if let Some((source, operator)) = self.saved_stack.pop() {
            self.source = source;
            self.operator = operator;
        }
    }

    pub fn set_source_rgba(&mut self, red: f64, green: f64, blue: f64, alpha: f64) {
        self.source = GdkRgba::new(red, green, blue, alpha);
    }

    pub fn set_operator(&mut self, operator: CairoOperator) {
        self.operator = operator;
    }

    /// Paints the entire surface with the active source color and operator.
    pub fn paint(&mut self) {
        let w = self.surface.width;
        let h = self.surface.height;
        self.fill_rect(0, 0, w, h);
    }

    /// Fills `[x, x+w) x [y, y+h)` on the underlying ARGB32 surface.
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        if w <= 0 || h <= 0 || self.surface.width <= 0 || self.surface.height <= 0 {
            return;
        }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = x.saturating_add(w).min(self.surface.width);
        let y1 = y.saturating_add(h).min(self.surface.height);
        if x0 >= x1 || y0 >= y1 {
            return;
        }

        let src_bgra = self.source.to_premultiplied_argb32();
        let src_a = src_bgra[3] as f64 / 255.0;

        for row in y0..y1 {
            let row_offset = (row as usize) * self.surface.stride;
            for col in x0..x1 {
                let idx = row_offset + (col as usize) * 4;
                if idx + 3 >= self.surface.data.len() {
                    continue;
                }
                match self.operator {
                    CairoOperator::Source => {
                        self.surface.data[idx..idx + 4].copy_from_slice(&src_bgra);
                    }
                    CairoOperator::Over => {
                        let inv_a = 1.0 - src_a;
                        for c in 0..4 {
                            let dst = self.surface.data[idx + c] as f64;
                            let out = src_bgra[c] as f64 + dst * inv_a;
                            self.surface.data[idx + c] = out.round().clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            }
        }
    }

    /// Renders a 1-pixel frame border around `[x, x+w) x [y, y+h)`.
    pub fn stroke_frame(&mut self, x: i32, y: i32, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.fill_rect(x, y, w, 1);
        if h > 1 {
            self.fill_rect(x, y + h - 1, w, 1);
        }
        if h > 2 {
            self.fill_rect(x, y + 1, 1, h - 2);
            if w > 1 {
                self.fill_rect(x + w - 1, y + 1, 1, h - 2);
            }
        }
    }
}

/// ARGB32 image surface mirroring `gtk::CairoSurface`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CairoSurface {
    width: i32,
    height: i32,
    stride: usize,
    data: Vec<u8>,
}

impl CairoSurface {
    /// Mirrors `CairoSurface::CairoSurface(VLCPicturePtr& bitmap)`.
    pub fn from_bitmap(bitmap: &VlcPictureBitmap) -> VlcResult<Self> {
        if bitmap.width < 0 || bitmap.height < 0 {
            return Err(VlcError::InvalidArg(
                "bitmap dimensions must be non-negative".to_string(),
            ));
        }
        let min_stride = (bitmap.width as usize)
            .checked_mul(4)
            .ok_or(VlcError::NoMem)?;
        if bitmap.pitch < min_stride {
            return Err(VlcError::InvalidArg(
                "bitmap pitch is smaller than row byte width".to_string(),
            ));
        }
        let required = bitmap
            .pitch
            .checked_mul(bitmap.height as usize)
            .ok_or(VlcError::NoMem)?;
        if bitmap.pixels.len() < required {
            return Err(VlcError::InvalidArg(
                "bitmap pixel buffer shorter than height * pitch".to_string(),
            ));
        }
        Ok(Self {
            width: bitmap.width,
            height: bitmap.height,
            stride: bitmap.pitch,
            data: bitmap.pixels[..required].to_vec(),
        })
    }

    /// Mirrors `CairoSurface::CairoSurface(const MySize& size)`, cleared to transparent black.
    pub fn new(size: MySize) -> Self {
        let width = size.width();
        let height = size.height();
        let stride = (width as usize).saturating_mul(4);
        let data = vec![0u8; stride.saturating_mul(height as usize)];
        Self {
            width,
            height,
            stride,
            data,
        }
    }

    /// Returns a mutable drawing context (`cairo_t*`).
    pub fn cairo(&mut self) -> CairoContext<'_> {
        CairoContext {
            surface: self,
            source: GdkRgba::BLACK,
            operator: CairoOperator::Over,
            saved_stack: Vec::new(),
        }
    }

    pub const fn width(&self) -> i32 {
        self.width
    }

    pub const fn height(&self) -> i32 {
        self.height
    }

    pub const fn stride(&self) -> usize {
        self.stride
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Mirrors `CairoSurface::GetAveragePixelValue(bool frame)`.
    ///
    /// Computes average RGB un-premultiplied by summed alpha; alpha is the maximum pixel
    /// alpha across the surface if `frame` is `true`, otherwise the mean pixel alpha.
    pub fn get_average_pixel_value(&self, frame: bool) -> GdkRgba {
        if self.width <= 0 || self.height <= 0 {
            return GdkRgba::TRANSPARENT;
        }

        let mut a_sum: u64 = 0;
        let mut r_sum: u64 = 0;
        let mut g_sum: u64 = 0;
        let mut b_sum: u64 = 0;
        let mut max_alpha: u8 = 0;

        for line in 0..(self.height as usize) {
            let row_start = line * self.stride;
            for i in 0..(self.width as usize) {
                let idx = row_start + i * 4;
                if idx + 3 >= self.data.len() {
                    continue;
                }
                let word = u32::from_le_bytes([
                    self.data[idx],
                    self.data[idx + 1],
                    self.data[idx + 2],
                    self.data[idx + 3],
                ]);
                let alpha = ((word >> 24) & 0xFF) as u8;
                let red = (word >> 16) & 0xFF;
                let green = (word >> 8) & 0xFF;
                let blue = word & 0xFF;

                max_alpha = max_alpha.max(alpha);
                a_sum += u64::from(alpha);
                r_sum += u64::from(red);
                g_sum += u64::from(green);
                b_sum += u64::from(blue);
            }
        }

        if a_sum == 0 {
            return GdkRgba::TRANSPARENT;
        }

        let pixel_count = (self.width as f64) * (self.height as f64);
        GdkRgba {
            red: (r_sum as f64) / (a_sum as f64),
            green: (g_sum as f64) / (a_sum as f64),
            blue: (b_sum as f64) / (a_sum as f64),
            alpha: if frame {
                f64::from(max_alpha) / 255.0
            } else {
                (a_sum as f64) / (pixel_count * 255.0)
            },
        }
    }
}

/// Bitflag wrapper mirroring `GtkStateFlags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct GtkStateFlags(pub u32);

impl GtkStateFlags {
    pub const NORMAL: Self = Self(0);
    pub const ACTIVE: Self = Self(1 << 0);
    pub const PRELIGHT: Self = Self(1 << 1);
    pub const SELECTED: Self = Self(1 << 2);
    pub const INSENSITIVE: Self = Self(1 << 3);
    pub const INCONSISTENT: Self = Self(1 << 4);
    pub const FOCUSED: Self = Self(1 << 5);
    pub const BACKDROP: Self = Self(1 << 6);
    pub const LINK: Self = Self(1 << 7);
    pub const VISITED: Self = Self(1 << 8);
    pub const CHECKED: Self = Self(1 << 11);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    /// Maps CSS pseudo-class names from `AppendCssNodeToStyleContext` to `GtkStateFlags`.
    pub fn from_pseudo_class(name: &str) -> Self {
        match name {
            "active" => Self::ACTIVE,
            "hover" => Self::PRELIGHT,
            "selected" => Self::SELECTED,
            "disabled" => Self::INSENSITIVE,
            "indeterminate" => Self::INCONSISTENT,
            "focus" => Self::FOCUSED,
            "backdrop" => Self::BACKDROP,
            "link" => Self::LINK,
            "visited" => Self::VISITED,
            "checked" => Self::CHECKED,
            _ => Self::NORMAL,
        }
    }
}

/// Parsed CSS rule properties applied to a `GtkCssContext` via `ScopedCssProvider`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScopedCssProvider {
    pub raw_css: String,
    pub properties: HashMap<String, String>,
}

impl ScopedCssProvider {
    /// Parses simple CSS `key: value;` declarations from `css`.
    pub fn from_css(css: impl Into<String>) -> Self {
        let raw_css = css.into();
        let mut properties = HashMap::new();
        for segment in raw_css.split(';') {
            let trimmed = segment.trim();
            let body = trimmed
                .rsplit('{')
                .next()
                .unwrap_or(trimmed)
                .trim()
                .trim_end_matches('}')
                .trim();
            if let Some((key, value)) = body.split_once(':') {
                let k = key.trim().to_ascii_lowercase();
                let v = value.trim().trim_end_matches('}').trim().to_string();
                if !k.is_empty() && !v.is_empty() {
                    properties.insert(k, v);
                }
            }
        }
        Self {
            raw_css,
            properties,
        }
    }
}

/// Lightweight widget handle used in GTK4 `GtkCssContext` mode and `GetDummyWindow`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GtkWidget {
    pub id: u64,
    pub type_name: String,
    pub realized: bool,
    pub destroyed: bool,
}

impl GtkWidget {
    pub fn new(id: u64, type_name: impl Into<String>) -> Self {
        Self {
            id,
            type_name: type_name.into(),
            realized: true,
            destroyed: false,
        }
    }
}

/// Style node data backing `GtkCssContext`.
#[derive(Debug, Clone, PartialEq)]
pub struct GtkStyleContext {
    pub gtype_name: String,
    pub name: String,
    pub object_name: String,
    pub classes: Vec<String>,
    pub state: GtkStateFlags,
    pub scale: f32,
    pub providers: Vec<ScopedCssProvider>,
    pub parent: Option<Arc<GtkStyleContext>>,
}

impl Default for GtkStyleContext {
    fn default() -> Self {
        Self {
            gtype_name: String::new(),
            name: String::new(),
            object_name: String::new(),
            classes: Vec::new(),
            state: GtkStateFlags::NORMAL,
            scale: 1.0,
            providers: Vec::new(),
            parent: None,
        }
    }
}

impl GtkStyleContext {
    pub fn has_class(&self, style_class: &str) -> bool {
        self.classes.iter().any(|c| c == style_class)
    }

    pub fn lookup_property(&self, key: &str) -> Option<&str> {
        let lower = key.to_ascii_lowercase();
        for provider in self.providers.iter().rev() {
            if let Some(val) = provider.properties.get(&lower) {
                return Some(val.as_str());
            }
        }
        None
    }

    /// Resolves a color property from attached CSS providers or GTK defaults by widget/state.
    pub fn resolve_color(&self, property: &str) -> GdkRgba {
        if let Some(raw) = self.lookup_property(property)
            && let Some(parsed) = parse_css_color(raw)
        {
            return parsed;
        }
        if let Some(parent) = &self.parent
            && property == "color"
        {
            return parent.resolve_color(property);
        }
        default_theme_color(self, property)
    }
}

/// Mirrors `gtk::GtkCssContext` supporting both GTK3 (`GtkStyleContext`) and GTK4 (`widget`/`root`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GtkCssContext {
    context: Option<Arc<GtkStyleContext>>,
    widget: Option<GtkWidget>,
    root: Option<GtkWidget>,
}

impl GtkCssContext {
    pub fn new() -> Self {
        Self::default()
    }

    /// GTK3 constructor (`explicit GtkCssContext(GtkStyleContext* context)`).
    pub fn from_style_context(context: GtkStyleContext) -> Self {
        Self {
            context: Some(Arc::new(context)),
            widget: None,
            root: None,
        }
    }

    /// GTK4 constructor (`GtkCssContext(GtkWidget* widget, GtkWidget* root)`).
    pub fn from_widget_and_root(widget: GtkWidget, root: Option<GtkWidget>) -> Self {
        Self {
            context: Some(Arc::new(GtkStyleContext {
                gtype_name: widget.type_name.clone(),
                ..GtkStyleContext::default()
            })),
            widget: Some(widget),
            root,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.context.is_some() || self.widget.is_some()
    }

    pub fn as_style_context(&self) -> Option<&GtkStyleContext> {
        self.context.as_deref()
    }

    pub fn get_parent(&self) -> Option<Self> {
        let ctx = self.context.as_ref()?;
        let parent = ctx.parent.as_ref()?;
        Some(Self {
            context: Some(Arc::clone(parent)),
            widget: None,
            root: self.root.clone(),
        })
    }

    pub fn widget(&self) -> Option<&GtkWidget> {
        self.widget.as_ref()
    }

    pub fn root(&self) -> Option<&GtkWidget> {
        self.root.as_ref()
    }

    pub fn has_class(&self, style_class: &str) -> bool {
        self.context
            .as_ref()
            .is_some_and(|ctx| ctx.has_class(style_class))
    }

    pub fn apply_provider(&mut self, provider: ScopedCssProvider) {
        if let Some(ctx) = &mut self.context {
            let mut updated = (**ctx).clone();
            updated.providers.push(provider);
            *ctx = Arc::new(updated);
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum CssPartType {
    Type,
    Name,
    ObjectName,
    Class,
    PseudoClass,
    None,
}

/// Mirrors `gtk::AppendCssNodeToStyleContext(GtkCssContext, const std::string&)`.
///
/// Parses a single CSS node token formatted with `(name)`, `#object_name`, `.class`, and
/// `:pseudoclass` delimiters, appends the `"vlc"` class, and attaches `context` as parent.
pub fn append_css_node_to_style_context(
    context: Option<GtkCssContext>,
    css_node: &str,
) -> VlcResult<GtkCssContext> {
    let mut part_type = CssPartType::Type;
    let mut gtype_name = String::new();
    let mut name = String::new();
    let mut object_name = String::new();
    let mut classes = Vec::new();
    let mut state = GtkStateFlags::NORMAL;

    let mut pos = 0usize;
    let bytes = css_node.as_bytes();
    while pos <= bytes.len() {
        let next_delim = css_node[pos..]
            .find(['.', ':', '#', '(', ')'])
            .map(|offset| pos + offset);
        let end = next_delim.unwrap_or(css_node.len());
        let token = &css_node[pos..end];

        if !token.is_empty() {
            match part_type {
                CssPartType::Name => name = token.to_string(),
                CssPartType::ObjectName => object_name = token.to_string(),
                CssPartType::Type => gtype_name = token.to_string(),
                CssPartType::Class => classes.push(token.to_string()),
                CssPartType::PseudoClass => {
                    state = state.union(GtkStateFlags::from_pseudo_class(token));
                }
                CssPartType::None => {
                    return Err(VlcError::InvalidArg(format!(
                        "unexpected trailing token '{token}' after ')' in CSS node '{css_node}'"
                    )));
                }
            }
        }

        let Some(delim_idx) = next_delim else {
            break;
        };

        part_type = match bytes[delim_idx] {
            b'(' => CssPartType::Name,
            b')' => CssPartType::None,
            b'#' => CssPartType::ObjectName,
            b'.' => CssPartType::Class,
            b':' => CssPartType::PseudoClass,
            _ => unreachable!(),
        };
        pos = delim_idx + 1;
    }

    classes.push("vlc".to_string());
    let scale = get_device_scale_factor().round();

    let parent_arc = context.and_then(|c| c.context);
    let node = GtkStyleContext {
        gtype_name,
        name,
        object_name,
        classes,
        state,
        scale,
        providers: Vec::new(),
        parent: parent_arc,
    };

    Ok(GtkCssContext::from_style_context(node))
}

/// Mirrors `gtk::GetStyleContextFromCss(const std::string& css_selector)`.
pub fn get_style_context_from_css(css_selector: &str) -> VlcResult<GtkCssContext> {
    let mut context = append_css_node_to_style_context(None, "GtkWindow#window.background")?;
    for widget_type in css_selector.split(' ') {
        if !widget_type.is_empty() {
            context = append_css_node_to_style_context(Some(context), widget_type)?;
        }
    }
    Ok(context)
}

/// Mirrors `gtk::GtkStyleContextGetColor(GtkStyleContext*)`.
pub fn gtk_style_context_get_color(context: &GtkStyleContext) -> GdkRgba {
    context.resolve_color("color")
}

/// Mirrors `gtk::GetBgColorFromStyleContext(GtkCssContext)`.
pub fn get_bg_color_from_style_context(mut context: GtkCssContext) -> GdkRgba {
    apply_css_to_context(
        &mut context,
        "* { border-radius: 0px; border-style: none; box-shadow: none; }",
    );
    let size = MySize::new(24, 24);
    let mut surface = CairoSurface::new(size);
    {
        let mut cr = surface.cairo();
        render_background(size, &mut cr, &context);
    }
    surface.get_average_pixel_value(false)
}

/// Mirrors `gtk::ApplyCssToContext(GtkCssContext, const std::string&)`.
pub fn apply_css_to_context(context: &mut GtkCssContext, css: &str) {
    let provider = get_css_provider(css);
    let mut chain = Vec::new();
    let mut cursor = context.context.clone();
    while let Some(node) = cursor {
        let mut cloned = (*node).clone();
        cloned.providers.push(provider.clone());
        cursor = cloned.parent.clone();
        chain.push(cloned);
    }

    let mut rebuilt: Option<Arc<GtkStyleContext>> = None;
    for mut node in chain.into_iter().rev() {
        node.parent = rebuilt;
        rebuilt = Some(Arc::new(node));
    }
    context.context = rebuilt;
}

/// Mirrors `gtk::GetFgColor(const std::string& css_selector)`.
pub fn get_fg_color(css_selector: &str) -> VlcResult<GdkRgba> {
    let context = get_style_context_from_css(css_selector)?;
    let style = context
        .as_style_context()
        .ok_or_else(|| VlcError::Generic("missing style context".to_string()))?;
    Ok(gtk_style_context_get_color(style))
}

/// Mirrors `gtk::GetCssProvider(const std::string& css)`.
pub fn get_css_provider(css: &str) -> ScopedCssProvider {
    ScopedCssProvider::from_css(css)
}

/// Mirrors `gtk::RenderBackground(const MySize&, cairo_t*, GtkCssContext)`.
pub fn render_background(size: MySize, cr: &mut CairoContext<'_>, context: &GtkCssContext) {
    if !context.is_valid() {
        return;
    }
    if let Some(parent) = context.get_parent() {
        render_background(size, cr, &parent);
    }
    if let Some(style) = context.as_style_context() {
        let bg = style.resolve_color("background-color");
        if bg.alpha > 0.0 {
            cr.save();
            cr.set_operator(CairoOperator::Over);
            cr.set_source_rgba(bg.red, bg.green, bg.blue, bg.alpha);
            cr.fill_rect(0, 0, size.width(), size.height());
            cr.restore();
        }
    }
}

/// Mirrors `gtk::GetBgColor(const std::string& css_selector)`.
pub fn get_bg_color(css_selector: &str) -> VlcResult<GdkRgba> {
    let context = get_style_context_from_css(css_selector)?;
    Ok(get_bg_color_from_style_context(context))
}

/// Mirrors `gtk::GetBorderColor(const std::string& css_selector)`.
pub fn get_border_color(css_selector: &str) -> VlcResult<GdkRgba> {
    let context = get_style_context_from_css(css_selector)?;
    let size = MySize::new(24, 24);
    let mut surface = CairoSurface::new(size);
    let border = context
        .as_style_context()
        .map_or(GdkRgba::TRANSPARENT, |s| s.resolve_color("border-color"));
    {
        let mut cr = surface.cairo();
        cr.set_source_rgba(border.red, border.green, border.blue, border.alpha);
        cr.stroke_frame(0, 0, size.width(), size.height());
    }
    Ok(surface.get_average_pixel_value(true))
}

/// Mirrors `gtk::GetFocusColorFromContext(GtkCssContext)`.
pub fn get_focus_color_from_context(context: &GtkCssContext) -> GdkRgba {
    let size = MySize::new(24, 24);
    let mut surface = CairoSurface::new(size);
    let focus = context
        .as_style_context()
        .map_or(GdkRgba::TRANSPARENT, |s| s.resolve_color("outline-color"));
    {
        let mut cr = surface.cairo();
        cr.set_source_rgba(focus.red, focus.green, focus.blue, focus.alpha);
        cr.stroke_frame(1, 1, size.width() - 2, size.height() - 2);
    }
    surface.get_average_pixel_value(true)
}

/// Mirrors `gtk::GetFocusColor(const std::string& css_selector)`.
pub fn get_focus_color(css_selector: &str) -> VlcResult<GdkRgba> {
    let context = get_style_context_from_css(css_selector)?;
    Ok(get_focus_color_from_context(&context))
}

/// Mirrors `gtk::GetSelectionBgColor(const std::string& css_selector)`.
pub fn get_selection_bg_color(css_selector: &str) -> VlcResult<GdkRgba> {
    let context = get_style_context_from_css(css_selector)?;
    Ok(get_bg_color_from_style_context(context))
}

/// Mirrors `gtk::GetSeparatorColor(const std::string& css_selector)`.
pub fn get_separator_color(css_selector: &str) -> VlcResult<GdkRgba> {
    let context = get_style_context_from_css(css_selector)?;
    let horizontal = context.has_class("horizontal");
    let vertical = context.has_class("vertical");
    if !horizontal && !vertical {
        return Err(VlcError::InvalidArg(format!(
            "separator selector '{css_selector}' must include .horizontal or .vertical"
        )));
    }

    let sep_size = get_separator_size(horizontal);
    let (w, h) = if horizontal {
        (24, sep_size.height().max(1))
    } else {
        (sep_size.width().max(1), 24)
    };

    let size = MySize::new(w, h);
    let mut surface = CairoSurface::new(size);
    {
        let mut cr = surface.cairo();
        render_background(size, &mut cr, &context);
        let border = context
            .as_style_context()
            .map_or(GdkRgba::TRANSPARENT, |s| s.resolve_color("border-color"));
        cr.set_source_rgba(border.red, border.green, border.blue, border.alpha);
        cr.stroke_frame(0, 0, w, h);
    }
    Ok(surface.get_average_pixel_value(false))
}

/// Pure-Rust representation of `GtkSettings` string properties.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GtkSettings {
    pub string_properties: HashMap<String, String>,
}

impl GtkSettings {
    pub fn with_defaults() -> Self {
        let mut props = HashMap::new();
        props.insert("gtk-theme-name".to_string(), "Adwaita".to_string());
        props.insert("gtk-icon-theme-name".to_string(), "Adwaita".to_string());
        props.insert(
            "gtk-decoration-layout".to_string(),
            "menu:minimize,maximize,close".to_string(),
        );
        Self {
            string_properties: props,
        }
    }
}

/// Mirrors `gtk::GetGtkSettingsStringProperty(GtkSettings*, const gchar*)`.
pub fn get_gtk_settings_string_property(
    settings: &GtkSettings,
    prop_name: &str,
) -> VlcResult<String> {
    if prop_name.is_empty() {
        return Err(VlcError::InvalidArg(
            "GTK settings property name must not be empty".to_string(),
        ));
    }
    settings
        .string_properties
        .get(prop_name)
        .cloned()
        .ok_or_else(|| VlcError::NotFound(format!("GtkSettings property '{prop_name}'")))
}

/// Pure-Rust representation of `GtkIconTheme`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GtkIconTheme {
    pub name: String,
    pub search_paths: Vec<String>,
}

/// Mirrors `gtk::GetDefaultIconTheme()`.
pub fn get_default_icon_theme() -> GtkIconTheme {
    GtkIconTheme {
        name: "Adwaita".to_string(),
        search_paths: vec![
            "/usr/share/icons".to_string(),
            "/usr/local/share/icons".to_string(),
        ],
    }
}

/// Mirrors `gtk::GtkWindowDestroy(GtkWidget*)`.
pub fn gtk_window_destroy(widget: &mut GtkWidget) {
    widget.realized = false;
    widget.destroyed = true;
}

/// Mirrors `gtk::GetDummyWindow()`.
pub fn get_dummy_window() -> &'static GtkWidget {
    static DUMMY_WINDOW: OnceLock<GtkWidget> = OnceLock::new();
    DUMMY_WINDOW.get_or_init(|| GtkWidget::new(1, "GtkWindow"))
}

/// Mirrors `gtk::GetSeparatorSize(bool horizontal)`.
pub const fn get_separator_size(horizontal: bool) -> MySize {
    if horizontal {
        MySize {
            width: 1,
            height: 1,
        }
    } else {
        MySize {
            width: 1,
            height: 1,
        }
    }
}

/// Mirrors `gtk::SetDeviceScaleFactor(float scaleFactor)`.
pub fn set_device_scale_factor(scale_factor: f32) {
    let sanitized = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    DEVICE_SCALE_FACTOR_BITS.store(sanitized.to_bits(), Ordering::Relaxed);
}

/// Mirrors `gtk::GetDeviceScaleFactor()`.
pub fn get_device_scale_factor() -> f32 {
    f32::from_bits(DEVICE_SCALE_FACTOR_BITS.load(Ordering::Relaxed))
}

fn parse_css_color(spec: &str) -> Option<GdkRgba> {
    let s = spec.trim();
    if let Some(hex) = s.strip_prefix('#') {
        if !hex.is_ascii() {
            return None;
        }
        match hex.len() {
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                return Some(GdkRgba::new(
                    f64::from(r) / 255.0,
                    f64::from(g) / 255.0,
                    f64::from(b) / 255.0,
                    1.0,
                ));
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                return Some(GdkRgba::new(
                    f64::from(r) / 255.0,
                    f64::from(g) / 255.0,
                    f64::from(b) / 255.0,
                    f64::from(a) / 255.0,
                ));
            }
            _ => return None,
        }
    }

    if let Some(inner) = s.strip_prefix("rgba(").and_then(|rest| rest.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 4 {
            let r: f64 = parts[0].parse().ok()?;
            let g: f64 = parts[1].parse().ok()?;
            let b: f64 = parts[2].parse().ok()?;
            let a: f64 = parts[3].parse().ok()?;
            return Some(GdkRgba::new(
                (r / 255.0).clamp(0.0, 1.0),
                (g / 255.0).clamp(0.0, 1.0),
                (b / 255.0).clamp(0.0, 1.0),
                a.clamp(0.0, 1.0),
            ));
        }
    }

    if let Some(inner) = s.strip_prefix("rgb(").and_then(|rest| rest.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 3 {
            let r: f64 = parts[0].parse().ok()?;
            let g: f64 = parts[1].parse().ok()?;
            let b: f64 = parts[2].parse().ok()?;
            return Some(GdkRgba::new(
                (r / 255.0).clamp(0.0, 1.0),
                (g / 255.0).clamp(0.0, 1.0),
                (b / 255.0).clamp(0.0, 1.0),
                1.0,
            ));
        }
    }

    None
}

fn default_theme_color(ctx: &GtkStyleContext, property: &str) -> GdkRgba {
    let is_selected = ctx.state.contains(GtkStateFlags::SELECTED);
    let is_disabled = ctx.state.contains(GtkStateFlags::INSENSITIVE);
    match property {
        "color" => {
            if is_selected {
                GdkRgba::WHITE
            } else if is_disabled {
                GdkRgba::new(0.55, 0.55, 0.55, 1.0)
            } else {
                GdkRgba::new(0.18, 0.20, 0.21, 1.0)
            }
        }
        "background-color" => {
            if is_selected {
                GdkRgba::new(0.21, 0.52, 0.89, 1.0)
            } else if ctx.has_class("background") || ctx.gtype_name == "GtkWindow" {
                GdkRgba::new(0.96, 0.96, 0.96, 1.0)
            } else {
                GdkRgba::TRANSPARENT
            }
        }
        "border-color" => GdkRgba::new(0.80, 0.80, 0.80, 1.0),
        "outline-color" => GdkRgba::new(0.21, 0.52, 0.89, 0.8),
        _ => GdkRgba::TRANSPARENT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_check_and_css_selectors_match_gtk_generations() {
        let gtk3 = GtkVersion::new(3, 24, 30);
        assert!(gtk_check_version_for(gtk3, 3, 20, 0));
        assert!(gtk_check_version_for(gtk3, 3, 24, 30));
        assert!(!gtk_check_version_for(gtk3, 3, 24, 31));
        assert!(!gtk_check_version_for(gtk3, 4, 0, 0));

        assert_eq!(gtk_css_menu_for_version(false), "GtkMenu#menu");
        assert_eq!(
            gtk_css_menu_for_version(true),
            "#popover.background.menu #contents"
        );
        assert_eq!(gtk_css_menu_item_for_version(false), "GtkMenuItem#menuitem");
        assert_eq!(gtk_css_menu_item_for_version(true), "#modelbutton.flat");
        assert_eq!(
            gtk_css_menu_scrollbar_for_version(false),
            "GtkScrollbar#scrollbar #trough"
        );
        assert_eq!(
            gtk_css_menu_scrollbar_for_version(true),
            "#scrollbar #range"
        );
    }

    #[test]
    fn css_selector_parsing_preserves_parent_classes_and_pseudoclasses() {
        let ctx = get_style_context_from_css("GtkButton#btn.suggested-action:hover:active")
            .expect("valid selector should parse");
        let style = ctx.as_style_context().expect("style context present");
        assert_eq!(style.gtype_name, "GtkButton");
        assert_eq!(style.object_name, "btn");
        assert!(ctx.has_class("suggested-action"));
        assert!(ctx.has_class("vlc"));
        assert!(style.state.contains(GtkStateFlags::PRELIGHT));
        assert!(style.state.contains(GtkStateFlags::ACTIVE));

        let parent = ctx.get_parent().expect("window parent should be prepended");
        let parent_style = parent.as_style_context().expect("parent style context");
        assert_eq!(parent_style.gtype_name, "GtkWindow");
        assert_eq!(parent_style.object_name, "window");
        assert!(parent.has_class("background"));
    }

    #[test]
    fn cairo_surface_average_pixel_value_unpremultiplies_and_respects_frame_flag() {
        let mut surface = CairoSurface::new(MySize::new(2, 1));
        {
            let mut cr = surface.cairo();
            cr.set_operator(CairoOperator::Source);
            cr.set_source_rgba(1.0, 0.5, 0.0, 1.0);
            cr.fill_rect(0, 0, 1, 1);
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
            cr.fill_rect(1, 0, 1, 1);
        }

        let avg_bg = surface.get_average_pixel_value(false);
        assert!((avg_bg.red - 1.0).abs() < 0.01);
        assert!((avg_bg.green - 0.502).abs() < 0.02);
        assert!((avg_bg.blue - 0.0).abs() < 0.01);
        assert!((avg_bg.alpha - 0.5).abs() < 0.01);

        let avg_frame = surface.get_average_pixel_value(true);
        assert!((avg_frame.alpha - 1.0).abs() < 0.01);
    }

    #[test]
    fn apply_css_and_settings_and_cli_init_work() {
        let mut ctx = get_style_context_from_css("GtkLabel.title").expect("selector parses");
        apply_css_to_context(&mut ctx, "* { color: #336699; background-color: rgb(20, 40, 60); }");
        let fg = gtk_style_context_get_color(ctx.as_style_context().expect("style"));
        assert!((fg.red - (0x33 as f64 / 255.0)).abs() < 1e-6);
        assert!((fg.green - (0x66 as f64 / 255.0)).abs() < 1e-6);
        assert!((fg.blue - (0x99 as f64 / 255.0)).abs() < 1e-6);

        let bg = get_bg_color_from_style_context(ctx);
        assert!((bg.red - (20.0 / 255.0)).abs() < 0.02);
        assert!((bg.green - (40.0 / 255.0)).abs() < 0.02);
        assert!((bg.blue - (60.0 / 255.0)).abs() < 0.02);

        let settings = GtkSettings::with_defaults();
        assert_eq!(
            get_gtk_settings_string_property(&settings, "gtk-theme-name").unwrap(),
            "Adwaita"
        );
        assert!(get_gtk_settings_string_property(&settings, "missing-prop").is_err());

        let mut args = vec![
            "vlc".to_string(),
            "--gtk-debug=misc".to_string(),
            "--display".to_string(),
            ":0".to_string(),
            "video.mp4".to_string(),
        ];
        assert!(gtk_init_from_command_line(&mut args));
        assert_eq!(args, vec!["vlc".to_string(), "video.mp4".to_string()]);
    }
}
