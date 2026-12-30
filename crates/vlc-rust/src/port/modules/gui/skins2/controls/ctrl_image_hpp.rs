//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_image.hpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/skins2/controls/ctrl_image.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing)
//!
//! Defines the skins2 image control (`CtrlImage`) inheriting from `CtrlFlat`
//! and `Observer<VarString>`, its `resize_t` (`ResizeMethod`) scaling modes,
//! hit-testing (`mouse_over`), mosaic/scaled rendering (`draw`), event handling
//! (`handle_event`), and dynamic stream-art updates (`on_update`).

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream header guard mirror (`#ifndef CTRL_IMAGE_HPP`).
pub const CTRL_IMAGE_HPP: bool = true;

/// Control RTTI type string returned by [`CtrlImage::get_type`] (`"image"`).
pub const CTRL_IMAGE_TYPE: &str = "image";

/// Opaque identifier representing a skins2 `intf_thread_t *` interface context.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct SkinIntfId(pub usize);

impl SkinIntfId {
    /// Creates a new interface identifier from a raw numeric token.
    pub const fn new(id: usize) -> Self {
        Self(id)
    }

    /// Returns the underlying numeric token.
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

/// Resize methods for [`CtrlImage`] (`CtrlImage::resize_t` in `ctrl_image.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ResizeMethod {
    /// Repeat the base image in a mosaic (`kMosaic`).
    #[default]
    Mosaic,
    /// Scale the base image to fill the control (`kScale`).
    Scale,
    /// Scale the base image while preserving its aspect ratio (`kScaleAndRatioPreserved`).
    ScaleAndRatioPreserved,
}

impl ResizeMethod {
    /// Upstream C++ enumerator alias (`kMosaic`).
    pub const K_MOSAIC: Self = Self::Mosaic;
    /// Upstream C++ enumerator alias (`kScale`).
    pub const K_SCALE: Self = Self::Scale;
    /// Upstream C++ enumerator alias (`kScaleAndRatioPreserved`).
    pub const K_SCALE_AND_RATIO_PRESERVED: Self = Self::ScaleAndRatioPreserved;
}

/// Upstream C++ typedef alias (`CtrlImage::resize_t`).
#[allow(non_camel_case_types)]
pub type resize_t = ResizeMethod;

/// Integer axis-aligned rectangle (`rect` from skins2 `os_graphics.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    /// Constructs a new rectangle.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Computes the intersection of two rectangles, returning `None` if empty.
    pub fn intersect(a: Self, b: Self) -> Option<Self> {
        if a.width <= 0 || a.height <= 0 || b.width <= 0 || b.height <= 0 {
            return None;
        }
        let x1 = a.x.max(b.x);
        let y1 = a.y.max(b.y);
        let x2 = a.x.saturating_add(a.width).min(b.x.saturating_add(b.width));
        let y2 = a.y.saturating_add(a.height).min(b.y.saturating_add(b.height));
        let w = x2.saturating_sub(x1);
        let h = y2.saturating_sub(y1);
        if w > 0 && h > 0 {
            Some(Self::new(x1, y1, w, h))
        } else {
            None
        }
    }
}

/// Control bounding position within a layout (`Position` from `utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Position {
    /// Creates a new layout position rectangle.
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    /// Returns the left coordinate (`getLeft()`).
    pub const fn get_left(&self) -> i32 {
        self.left
    }

    /// Returns the top coordinate (`getTop()`).
    pub const fn get_top(&self) -> i32 {
        self.top
    }

    /// Returns the control width (`getWidth()`).
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Returns the control height (`getHeight()`).
    pub const fn get_height(&self) -> i32 {
        self.height
    }
}

/// UTF-8 string wrapper mirroring skins2 `UString`.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct UString {
    value: String,
}

impl UString {
    /// Creates a `UString` from any UTF-8 string slice.
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
        }
    }

    /// Returns the inner string slice.
    pub fn as_str(&self) -> &str {
        &self.value
    }
}

impl From<&str> for UString {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

impl From<String> for UString {
    fn from(s: String) -> Self {
        Self::new(s)
    }
}

/// Generic command interface (`CmdGeneric` from `commands/cmd_generic.hpp`).
pub trait CmdGeneric: Send {
    /// Executes the command (`virtual void execute() = 0`).
    fn execute(&mut self);

    /// Returns the command type string (`virtual std::string getType() const`).
    fn get_type(&self) -> &str {
        ""
    }

    /// Checks whether this command can be removed during queue reduction.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Generic skins2 event (`EvtGeneric` from `events/evt_generic.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EvtGeneric {
    event_spec: String,
}

impl EvtGeneric {
    /// Creates an event from its canonical string form (e.g. `"mouse:left:dblclick:none"`).
    pub fn new(event_spec: impl Into<String>) -> Self {
        Self {
            event_spec: event_spec.into(),
        }
    }

    /// Returns the canonical event string (`getAsString()`).
    pub fn get_as_string(&self) -> &str {
        &self.event_spec
    }
}

/// Observable subject state (`Subject<T>` from `utils/observer.hpp`).
pub trait Subject<T> {
    /// Returns a snapshot of the observed variable's current value.
    fn snapshot(&self) -> &T;
}

/// Observer interface (`Observer<S>` from `utils/observer.hpp`).
pub trait Observer<T> {
    /// Invoked when the observed subject changes (`onUpdate`).
    fn on_update(&mut self, variable: &dyn Subject<T>);
}

/// Boolean skin variable (`VarBool`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VarBool {
    name: String,
    value: bool,
}

impl VarBool {
    /// Creates a named boolean variable with an initial state.
    pub fn new(name: impl Into<String>, value: bool) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }

    /// Returns the variable name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the current boolean value (`get()`).
    pub const fn get(&self) -> bool {
        self.value
    }

    /// Sets a new boolean value (`set()`).
    pub fn set(&mut self, value: bool) {
        self.value = value;
    }
}

impl Subject<bool> for VarBool {
    fn snapshot(&self) -> &bool {
        &self.value
    }
}

/// String skin variable (`VarString`), used for `streamArt`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VarString {
    name: String,
    value: String,
}

impl VarString {
    /// Creates a named string variable with an initial value.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }

    /// Returns the variable name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the current string value (`get()`).
    pub fn get(&self) -> &str {
        &self.value
    }

    /// Updates the string value (`set()`).
    pub fn set(&mut self, value: impl Into<String>) {
        self.value = value.into();
    }
}

impl Subject<String> for VarString {
    fn snapshot(&self) -> &String {
        &self.value
    }
}

/// Read-only bitmap interface (`GenericBitmap` from `src/generic_bitmap.hpp`).
pub trait GenericBitmap: Send + Sync {
    /// Width of the bitmap in pixels (`getWidth()`).
    fn get_width(&self) -> i32;

    /// Height of the bitmap in pixels (`getHeight()`).
    fn get_height(&self) -> i32;

    /// Returns the ARGB32 pixel at `(x, y)` (`0xAARRGGBB`), or `0` if out of bounds.
    fn get_pixel(&self, x: i32, y: i32) -> u32;
}

/// In-memory ARGB32 bitmap backed by a `Vec<u32>`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MemoryBitmap {
    width: i32,
    height: i32,
    pixels: Vec<u32>,
}

impl MemoryBitmap {
    /// Creates a solid-filled bitmap of `width x height`.
    pub fn filled(width: i32, height: i32, argb: u32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "bitmap dimensions must be non-negative".to_owned(),
            ));
        }
        let len = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            width,
            height,
            pixels: vec![argb; len],
        })
    }

    /// Creates a bitmap from raw ARGB32 pixel data in row-major order.
    pub fn from_pixels(width: i32, height: i32, pixels: Vec<u32>) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "bitmap dimensions must be non-negative".to_owned(),
            ));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        if pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "pixel buffer length {} does not match {}x{}",
                pixels.len(),
                width,
                height
            )));
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// Returns a slice of all pixels in row-major order.
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }
}

impl GenericBitmap for MemoryBitmap {
    fn get_width(&self) -> i32 {
        self.width
    }

    fn get_height(&self) -> i32 {
        self.height
    }

    fn get_pixel(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return 0;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.pixels.get(idx).copied().unwrap_or(0)
    }
}

/// Nearest-neighbor scaled view of a [`GenericBitmap`] (`ScaledBitmap`).
pub struct ScaledBitmap {
    width: i32,
    height: i32,
    pixels: Vec<u32>,
}

impl ScaledBitmap {
    /// Resamples `source` to `(target_width, target_height)`.
    pub fn new(source: &dyn GenericBitmap, target_width: i32, target_height: i32) -> Self {
        if target_width <= 0 || target_height <= 0 {
            return Self {
                width: 0,
                height: 0,
                pixels: Vec::new(),
            };
        }
        let src_w = source.get_width();
        let src_h = source.get_height();
        let total = (target_width as usize).saturating_mul(target_height as usize);
        let mut pixels = vec![0u32; total];

        if src_w > 0 && src_h > 0 {
            for dy in 0..target_height {
                let sy = ((dy as i64) * (src_h as i64) / (target_height as i64)) as i32;
                let row_off = (dy as usize) * (target_width as usize);
                for dx in 0..target_width {
                    let sx = ((dx as i64) * (src_w as i64) / (target_width as i64)) as i32;
                    pixels[row_off + (dx as usize)] = source.get_pixel(sx, sy);
                }
            }
        }

        Self {
            width: target_width,
            height: target_height,
            pixels,
        }
    }
}

impl GenericBitmap for ScaledBitmap {
    fn get_width(&self) -> i32 {
        self.width
    }

    fn get_height(&self) -> i32 {
        self.height
    }

    fn get_pixel(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return 0;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.pixels.get(idx).copied().unwrap_or(0)
    }
}

/// Offscreen drawing surface interface (`OSGraphics` from `src/os_graphics.hpp`).
pub trait OSGraphics: Send {
    /// Width of the graphics buffer in pixels (`getWidth()`).
    fn get_width(&self) -> i32;

    /// Height of the graphics buffer in pixels (`getHeight()`).
    fn get_height(&self) -> i32;

    /// Hit-tests pixel `(x, y)` against non-zero alpha (`hit()`).
    fn hit(&self, x: i32, y: i32) -> bool;

    /// Draws `bitmap` onto this surface at `(x_dest, y_dest)` (`drawBitmap()`).
    fn draw_bitmap(&mut self, bitmap: &dyn GenericBitmap, x_dest: i32, y_dest: i32);

    /// Blits a rectangle from `src` onto this surface (`drawGraphics()`).
    fn draw_graphics(
        &mut self,
        src: &dyn OSGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    );

    /// Reads an ARGB32 pixel from the surface for composition or verification.
    fn pixel_at(&self, x: i32, y: i32) -> u32;
}

/// Default in-memory ARGB32 implementation of [`OSGraphics`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MemoryGraphics {
    width: i32,
    height: i32,
    pixels: Vec<u32>,
}

impl MemoryGraphics {
    /// Allocates a transparent `(width, height)` graphics buffer.
    pub fn new(width: i32, height: i32) -> Self {
        if width <= 0 || height <= 0 {
            return Self {
                width: 0,
                height: 0,
                pixels: Vec::new(),
            };
        }
        let len = (width as usize).saturating_mul(height as usize);
        Self {
            width,
            height,
            pixels: vec![0; len],
        }
    }

    /// Returns the raw ARGB32 pixel buffer.
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }
}

impl OSGraphics for MemoryGraphics {
    fn get_width(&self) -> i32 {
        self.width
    }

    fn get_height(&self) -> i32 {
        self.height
    }

    fn hit(&self, x: i32, y: i32) -> bool {
        let px = self.pixel_at(x, y);
        (px >> 24) != 0
    }

    fn draw_bitmap(&mut self, bitmap: &dyn GenericBitmap, x_dest: i32, y_dest: i32) {
        let bw = bitmap.get_width();
        let bh = bitmap.get_height();
        if bw <= 0 || bh <= 0 || self.width <= 0 || self.height <= 0 {
            return;
        }
        for sy in 0..bh {
            let dy = y_dest.saturating_add(sy);
            if dy < 0 || dy >= self.height {
                continue;
            }
            for sx in 0..bw {
                let dx = x_dest.saturating_add(sx);
                if dx < 0 || dx >= self.width {
                    continue;
                }
                let px = bitmap.get_pixel(sx, sy);
                let idx = (dy as usize) * (self.width as usize) + (dx as usize);
                self.pixels[idx] = px;
            }
        }
    }

    fn draw_graphics(
        &mut self,
        src: &dyn OSGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        if width <= 0 || height <= 0 || self.width <= 0 || self.height <= 0 {
            return;
        }
        let sw = src.get_width();
        let sh = src.get_height();
        for row in 0..height {
            let sy = y_src.saturating_add(row);
            let dy = y_dest.saturating_add(row);
            if sy < 0 || sy >= sh || dy < 0 || dy >= self.height {
                continue;
            }
            for col in 0..width {
                let sx = x_src.saturating_add(col);
                let dx = x_dest.saturating_add(col);
                if sx < 0 || sx >= sw || dx < 0 || dx >= self.width {
                    continue;
                }
                let idx = (dy as usize) * (self.width as usize) + (dx as usize);
                self.pixels[idx] = src.pixel_at(sx, sy);
            }
        }
    }

    fn pixel_at(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return 0;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.pixels.get(idx).copied().unwrap_or(0)
    }
}

/// Factory creating [`OSGraphics`] surfaces (`OSFactory::createOSGraphics`).
pub trait OSGraphicsFactory: Send + Sync {
    /// Creates an offscreen graphics buffer of dimensions `(width, height)`.
    fn create_os_graphics(&self, width: i32, height: i32) -> Box<dyn OSGraphics>;
}

/// Default [`OSGraphicsFactory`] creating [`MemoryGraphics`] instances.
#[derive(Debug, Default, Copy, Clone)]
pub struct MemoryGraphicsFactory;

impl OSGraphicsFactory for MemoryGraphicsFactory {
    fn create_os_graphics(&self, width: i32, height: i32) -> Box<dyn OSGraphics> {
        Box::new(MemoryGraphics::new(width, height))
    }
}

/// Popup menu commands dispatched by [`CtrlImage::handle_event`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogPopupCommand {
    /// `CmdDlgShowPopupMenu`
    ShowPopupMenu,
    /// `CmdDlgHidePopupMenu`
    HidePopupMenu,
    /// `CmdDlgHideVideoPopupMenu`
    HideVideoPopupMenu,
    /// `CmdDlgHideAudioPopupMenu`
    HideAudioPopupMenu,
    /// `CmdDlgHideMiscPopupMenu`
    HideMiscPopupMenu,
}

/// Handler for popup menu dialog commands triggered by mouse events.
pub trait DialogCommandSink: Send {
    /// Dispatches a popup menu command.
    fn dispatch_popup(&mut self, command: DialogPopupCommand);
}

/// Default sink that records dispatched popup commands for inspection/testing.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct RecordingDialogSink {
    pub commands: Vec<DialogPopupCommand>,
}

impl DialogCommandSink for RecordingDialogSink {
    fn dispatch_popup(&mut self, command: DialogPopupCommand) {
        self.commands.push(command);
    }
}

/// Provider resolving stream album-art URIs into bitmaps (`ArtManager`).
pub trait ArtProvider: Send + Sync {
    /// Returns a bitmap for `art_uri`, or `None` if unavailable.
    fn get_art_bitmap(&self, art_uri: &str) -> Option<Arc<dyn GenericBitmap>>;
}

/// Layout invalidation notification emitted when [`CtrlImage`] swaps bitmaps.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LayoutInvalidation {
    pub width: i32,
    pub height: i32,
    pub x_offset: i32,
    pub y_offset: i32,
}

/// Base trait for skins2 controls (`CtrlGeneric` and `CtrlFlat`).
pub trait CtrlGeneric {
    /// Handles an incoming UI event (`handleEvent`).
    fn handle_event(&mut self, event: &EvtGeneric);

    /// Checks whether coordinates `(x, y)` relative to the control hit an opaque pixel.
    fn mouse_over(&self, x: i32, y: i32) -> bool;

    /// Draws the control into `image` clipped to `(x_dest, y_dest, w, h)`.
    fn draw(&mut self, image: &mut dyn OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32);

    /// Returns the custom RTTI type string (`getType()`).
    fn get_type(&self) -> &str;

    /// Returns the control's layout position, if attached.
    fn get_position(&self) -> Option<&Position>;

    /// Attaches a layout position to the control (`setLayout`).
    fn set_position(&mut self, position: Position);

    /// Clears the attached layout position (`unsetLayout`).
    fn unset_position(&mut self);

    /// Returns the help text (`getHelpText()`).
    fn get_help_text(&self) -> &UString;

    /// Returns `true` if the control is visible (`isVisible()`).
    fn is_visible(&self) -> bool;
}

/// Marker trait corresponding to `CtrlFlat` (`controls/ctrl_flat.hpp`).
pub trait CtrlFlat: CtrlGeneric {}

/// Skins2 image control (`CtrlImage` from `modules/gui/skins2/controls/ctrl_image.hpp`).
///
/// Inherits from `CtrlFlat` (`CtrlGeneric`) and `Observer<VarString>`.
pub struct CtrlImage {
    intf: Option<SkinIntfId>,
    help: UString,
    visible: Option<Arc<Mutex<VarBool>>>,
    position: Option<Position>,
    bitmap: Arc<dyn GenericBitmap>,
    original_bitmap: Arc<dyn GenericBitmap>,
    image: Box<dyn OSGraphics>,
    command: Box<dyn CmdGeneric>,
    resize_method: ResizeMethod,
    art: bool,
    x: i32,
    y: i32,
    graphics_factory: Arc<dyn OSGraphicsFactory>,
    art_provider: Option<Arc<dyn ArtProvider>>,
    dialog_sink: Box<dyn DialogCommandSink>,
    layout_dirty_count: usize,
    last_invalidation: Option<LayoutInvalidation>,
}

impl fmt::Debug for CtrlImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CtrlImage")
            .field("intf", &self.intf)
            .field("help", &self.help)
            .field("position", &self.position)
            .field("resize_method", &self.resize_method)
            .field("art", &self.art)
            .field("x", &self.x)
            .field("y", &self.y)
            .field("image_width", &self.image.get_width())
            .field("image_height", &self.image.get_height())
            .field("layout_dirty_count", &self.layout_dirty_count)
            .finish()
    }
}

impl CtrlImage {
    /// Creates an image control with the given bitmap, double-click command,
    /// resize mode, help text, visibility variable, and art-tracking flag.
    ///
    /// Mirrors `CtrlImage(intf_thread_t *pIntf, GenericBitmap &rBitmap,
    /// CmdGeneric &rCommand, resize_t resizeMethod, const UString &rHelp,
    /// VarBool *pVisible, bool art)`.
    pub fn new(
        intf: Option<SkinIntfId>,
        bitmap: Arc<dyn GenericBitmap>,
        command: Box<dyn CmdGeneric>,
        resize_method: ResizeMethod,
        help: UString,
        visible: Option<Arc<Mutex<VarBool>>>,
        art: bool,
    ) -> Self {
        Self::with_services(
            intf,
            bitmap,
            command,
            resize_method,
            help,
            visible,
            art,
            Arc::new(MemoryGraphicsFactory),
            None,
            None,
            Box::new(RecordingDialogSink::default()),
        )
    }

    /// Creates an image control with explicit graphics factory, art provider,
    /// initial stream-art URI, and dialog command sink.
    #[allow(clippy::too_many_arguments)]
    pub fn with_services(
        intf: Option<SkinIntfId>,
        bitmap: Arc<dyn GenericBitmap>,
        command: Box<dyn CmdGeneric>,
        resize_method: ResizeMethod,
        help: UString,
        visible: Option<Arc<Mutex<VarBool>>>,
        art: bool,
        graphics_factory: Arc<dyn OSGraphicsFactory>,
        art_provider: Option<Arc<dyn ArtProvider>>,
        initial_art_uri: Option<&str>,
        dialog_sink: Box<dyn DialogCommandSink>,
    ) -> Self {
        let original_bitmap = Arc::clone(&bitmap);
        let active_bitmap = if art {
            if let (Some(provider), Some(uri)) = (&art_provider, initial_art_uri) {
                provider.get_art_bitmap(uri).unwrap_or(bitmap)
            } else {
                bitmap
            }
        } else {
            bitmap
        };

        let mut image = graphics_factory
            .create_os_graphics(active_bitmap.get_width(), active_bitmap.get_height());
        image.draw_bitmap(active_bitmap.as_ref(), 0, 0);

        Self {
            intf,
            help,
            visible,
            position: None,
            bitmap: active_bitmap,
            original_bitmap,
            image,
            command,
            resize_method,
            art,
            x: 0,
            y: 0,
            graphics_factory,
            art_provider,
            dialog_sink,
            layout_dirty_count: 0,
            last_invalidation: None,
        }
    }

    /// Returns the associated interface handle (`getIntf()`).
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.intf
    }

    /// Returns the configured resize method (`m_resizeMethod`).
    pub const fn resize_method(&self) -> ResizeMethod {
        self.resize_method
    }

    /// Returns `true` if this image tracks stream cover art (`m_art`).
    pub const fn is_art(&self) -> bool {
        self.art
    }

    /// Returns the current inner image offset `(m_x, m_y)` computed for
    /// [`ResizeMethod::ScaleAndRatioPreserved`].
    pub const fn inner_offset(&self) -> (i32, i32) {
        (self.x, self.y)
    }

    /// Returns the current rendered buffer dimensions `(width, height)`.
    pub fn rendered_size(&self) -> (i32, i32) {
        (self.image.get_width(), self.image.get_height())
    }

    /// Returns the number of layout repaint notifications triggered via `on_update`.
    pub const fn layout_dirty_count(&self) -> usize {
        self.layout_dirty_count
    }

    /// Returns the most recent layout invalidation payload, if any.
    pub const fn last_invalidation(&self) -> Option<LayoutInvalidation> {
        self.last_invalidation
    }

    /// Provides read-only access to the underlying offscreen image buffer.
    pub fn rendered_graphics(&self) -> &dyn OSGraphics {
        self.image.as_ref()
    }

    /// Replaces the dialog sink used by [`CtrlImage::handle_event`].
    pub fn set_dialog_sink(&mut self, sink: Box<dyn DialogCommandSink>) {
        self.dialog_sink = sink;
    }

    /// Handles an incoming event (`CtrlImage::handleEvent`).
    pub fn handle_event(&mut self, event: &EvtGeneric) {
        match event.get_as_string() {
            "mouse:right:up:none" => {
                self.dialog_sink
                    .dispatch_popup(DialogPopupCommand::ShowPopupMenu);
            }
            "mouse:left:up:none" => {
                self.dialog_sink
                    .dispatch_popup(DialogPopupCommand::HidePopupMenu);
                self.dialog_sink
                    .dispatch_popup(DialogPopupCommand::HideVideoPopupMenu);
                self.dialog_sink
                    .dispatch_popup(DialogPopupCommand::HideAudioPopupMenu);
                self.dialog_sink
                    .dispatch_popup(DialogPopupCommand::HideMiscPopupMenu);
            }
            "mouse:left:dblclick:none" => {
                self.command.execute();
            }
            _ => {}
        }
    }

    /// Checks whether coordinates `(x, y)` inside the control hit an opaque pixel
    /// (`CtrlImage::mouseOver`).
    pub fn mouse_over(&self, mut x: i32, mut y: i32) -> bool {
        let Some(pos) = self.position.as_ref() else {
            return false;
        };
        if x < 0 || x >= pos.get_width() || y < 0 || y >= pos.get_height() {
            return false;
        }

        match self.resize_method {
            ResizeMethod::Mosaic => {
                let img_w = self.image.get_width();
                let img_h = self.image.get_height();
                if img_w <= 0 || img_h <= 0 {
                    return false;
                }
                x %= img_w;
                y %= img_h;
            }
            ResizeMethod::ScaleAndRatioPreserved => {
                x = x.saturating_sub(self.x);
                y = y.saturating_sub(self.y);
            }
            ResizeMethod::Scale => {}
        }

        self.image.hit(x, y)
    }

    /// Draws the control onto `target` within the clip rectangle `(x_dest, y_dest, w, h)`
    /// (`CtrlImage::draw`).
    pub fn draw(&mut self, target: &mut dyn OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        let Some(pos) = self.position else {
            return;
        };

        let mut width = pos.get_width();
        let mut height = pos.get_height();
        if width <= 0 || height <= 0 {
            return;
        }

        let region = Rect::new(pos.get_left(), pos.get_top(), width, height);
        let clip = Rect::new(x_dest, y_dest, w, h);
        let Some(inter) = Rect::intersect(region, clip) else {
            return;
        };

        match self.resize_method {
            ResizeMethod::Scale => {
                if width != self.image.get_width() || height != self.image.get_height() {
                    let scaled = ScaledBitmap::new(self.bitmap.as_ref(), width, height);
                    self.image = self.graphics_factory.create_os_graphics(width, height);
                    self.image.draw_bitmap(&scaled, 0, 0);
                }
                target.draw_graphics(
                    self.image.as_ref(),
                    inter.x - pos.get_left(),
                    inter.y - pos.get_top(),
                    inter.x,
                    inter.y,
                    inter.width,
                    inter.height,
                );
            }
            ResizeMethod::Mosaic => {
                let img_w = self.image.get_width();
                let img_h = self.image.get_height();
                if img_w <= 0 || img_h <= 0 {
                    return;
                }

                let mut x_dest_cur = pos.get_left();
                let y_dest_base = pos.get_top();
                while width > 0 {
                    let cur_width = width.min(img_w);
                    height = pos.get_height();
                    let mut y_dest_cur = y_dest_base;
                    while height > 0 {
                        let cur_height = height.min(img_h);
                        let tile = Rect::new(x_dest_cur, y_dest_cur, cur_width, cur_height);
                        if let Some(tile_inter) = Rect::intersect(tile, clip) {
                            target.draw_graphics(
                                self.image.as_ref(),
                                tile_inter.x - tile.x,
                                tile_inter.y - tile.y,
                                tile_inter.x,
                                tile_inter.y,
                                tile_inter.width,
                                tile_inter.height,
                            );
                        }
                        y_dest_cur = y_dest_cur.saturating_add(cur_height);
                        height -= img_h;
                    }
                    x_dest_cur = x_dest_cur.saturating_add(cur_width);
                    width -= img_w;
                }
            }
            ResizeMethod::ScaleAndRatioPreserved => {
                let w0 = self.bitmap.get_width();
                let h0 = self.bitmap.get_height();
                if w0 <= 0 || h0 <= 0 {
                    return;
                }

                let scaled_height = ((width as i64) * (h0 as i64) / (w0 as i64)) as i32;
                let scaled_width = ((height as i64) * (w0 as i64) / (h0 as i64)) as i32;

                let (draw_w, draw_h) = if scaled_height > height {
                    self.x = (width - scaled_width) / 2;
                    self.y = 0;
                    (scaled_width, height)
                } else {
                    self.x = 0;
                    self.y = (height - scaled_height) / 2;
                    (width, scaled_height)
                };

                if draw_w <= 0 || draw_h <= 0 {
                    return;
                }

                if draw_w != self.image.get_width() || draw_h != self.image.get_height() {
                    let scaled = ScaledBitmap::new(self.bitmap.as_ref(), draw_w, draw_h);
                    self.image = self.graphics_factory.create_os_graphics(draw_w, draw_h);
                    self.image.draw_bitmap(&scaled, 0, 0);
                }

                let scaled_region = Rect::new(
                    pos.get_left().saturating_add(self.x),
                    pos.get_top().saturating_add(self.y),
                    draw_w,
                    draw_h,
                );
                if let Some(inter1) = Rect::intersect(scaled_region, inter) {
                    target.draw_graphics(
                        self.image.as_ref(),
                        inter1.x - pos.get_left() - self.x,
                        inter1.y - pos.get_top() - self.y,
                        inter1.x,
                        inter1.y,
                        inter1.width,
                        inter1.height,
                    );
                }
            }
        }
    }

    /// Returns `"image"`, matching `CtrlImage::getType()`.
    pub fn get_type(&self) -> &str {
        CTRL_IMAGE_TYPE
    }

    /// Notifies the associated layout that the image requires repainting.
    fn notify_layout(&mut self, width: i32, height: i32, x_offset: i32, y_offset: i32) {
        self.layout_dirty_count = self.layout_dirty_count.saturating_add(1);
        self.last_invalidation = Some(LayoutInvalidation {
            width,
            height,
            x_offset,
            y_offset,
        });
    }
}

impl CtrlGeneric for CtrlImage {
    fn handle_event(&mut self, event: &EvtGeneric) {
        CtrlImage::handle_event(self, event);
    }

    fn mouse_over(&self, x: i32, y: i32) -> bool {
        CtrlImage::mouse_over(self, x, y)
    }

    fn draw(&mut self, image: &mut dyn OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        CtrlImage::draw(self, image, x_dest, y_dest, w, h);
    }

    fn get_type(&self) -> &str {
        CtrlImage::get_type(self)
    }

    fn get_position(&self) -> Option<&Position> {
        self.position.as_ref()
    }

    fn set_position(&mut self, position: Position) {
        self.position = Some(position);
    }

    fn unset_position(&mut self) {
        self.position = None;
    }

    fn get_help_text(&self) -> &UString {
        &self.help
    }

    fn is_visible(&self) -> bool {
        match &self.visible {
            Some(v) => v.lock().map(|g| g.get()).unwrap_or(true),
            None => true,
        }
    }
}

impl CtrlFlat for CtrlImage {}

impl Observer<String> for CtrlImage {
    /// Updates the displayed bitmap when the observed `VarString` changes
    /// (`CtrlImage::onUpdate(Subject<VarString> &rVariable, void*)`).
    fn on_update(&mut self, variable: &dyn Subject<String>) {
        if !self.art {
            return;
        }
        let uri = variable.snapshot().as_str();
        let next_bitmap = self
            .art_provider
            .as_ref()
            .and_then(|provider| provider.get_art_bitmap(uri))
            .unwrap_or_else(|| Arc::clone(&self.original_bitmap));

        self.bitmap = next_bitmap;
        self.image = self
            .graphics_factory
            .create_os_graphics(self.bitmap.get_width(), self.bitmap.get_height());
        self.image.draw_bitmap(self.bitmap.as_ref(), 0, 0);
        self.notify_layout(-1, -1, 0, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountCmd {
        hits: Arc<AtomicUsize>,
    }

    impl CmdGeneric for CountCmd {
        fn execute(&mut self) {
            self.hits.fetch_add(1, Ordering::SeqCst);
        }

        fn get_type(&self) -> &str {
            "count"
        }
    }

    struct MapArtProvider {
        items: HashMap<String, Arc<dyn GenericBitmap>>,
    }

    impl ArtProvider for MapArtProvider {
        fn get_art_bitmap(&self, art_uri: &str) -> Option<Arc<dyn GenericBitmap>> {
            self.items.get(art_uri).map(Arc::clone)
        }
    }

    struct SharedDialogSink {
        commands: Arc<Mutex<Vec<DialogPopupCommand>>>,
    }

    impl DialogCommandSink for SharedDialogSink {
        fn dispatch_popup(&mut self, command: DialogPopupCommand) {
            if let Ok(mut guard) = self.commands.lock() {
                guard.push(command);
            }
        }
    }

    #[test]
    fn type_and_event_dispatch_match_upstream() {
        assert!(CTRL_IMAGE_HPP);
        assert_eq!(ResizeMethod::K_MOSAIC, resize_t::Mosaic);
        assert_eq!(ResizeMethod::K_SCALE, resize_t::Scale);
        assert_eq!(
            ResizeMethod::K_SCALE_AND_RATIO_PRESERVED,
            resize_t::ScaleAndRatioPreserved
        );

        let bmp = Arc::new(MemoryBitmap::filled(4, 4, 0xFF112233).unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let popup_log = Arc::new(Mutex::new(Vec::new()));
        let mut ctrl = CtrlImage::new(
            Some(SkinIntfId::new(1)),
            bmp,
            Box::new(CountCmd {
                hits: Arc::clone(&hits),
            }),
            ResizeMethod::Scale,
            UString::new("album art"),
            None,
            false,
        );
        ctrl.set_dialog_sink(Box::new(SharedDialogSink {
            commands: Arc::clone(&popup_log),
        }));

        assert_eq!(ctrl.get_type(), "image");
        assert_eq!(ctrl.get_help_text().as_str(), "album art");
        assert!(ctrl.is_visible());

        ctrl.handle_event(&EvtGeneric::new("mouse:right:up:none"));
        ctrl.handle_event(&EvtGeneric::new("mouse:left:up:none"));
        ctrl.handle_event(&EvtGeneric::new("mouse:left:dblclick:none"));
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(
            *popup_log.lock().unwrap(),
            vec![
                DialogPopupCommand::ShowPopupMenu,
                DialogPopupCommand::HidePopupMenu,
                DialogPopupCommand::HideVideoPopupMenu,
                DialogPopupCommand::HideAudioPopupMenu,
                DialogPopupCommand::HideMiscPopupMenu,
            ]
        );
    }

    #[test]
    fn mosaic_draw_and_mouse_over_wrap_coordinates() {
        // 2x2 tile with opaque top-left pixel and transparent others.
        let tile = Arc::new(
            MemoryBitmap::from_pixels(2, 2, vec![0xFFFF0000, 0x00000000, 0x00000000, 0x00000000])
                .unwrap(),
        );
        let hits = Arc::new(AtomicUsize::new(0));
        let mut ctrl = CtrlImage::new(
            None,
            tile,
            Box::new(CountCmd { hits }),
            ResizeMethod::Mosaic,
            UString::default(),
            None,
            false,
        );
        ctrl.set_position(Position::new(10, 20, 4, 4));

        // Tiled modulo hit-testing: (0,0), (2,0), (0,2), (2,2) hit opaque pixel.
        assert!(ctrl.mouse_over(0, 0));
        assert!(ctrl.mouse_over(2, 2));
        assert!(!ctrl.mouse_over(1, 0));
        assert!(!ctrl.mouse_over(4, 0));

        let mut canvas = MemoryGraphics::new(20, 30);
        ctrl.draw(&mut canvas, 0, 0, 20, 30);
        assert_eq!(canvas.pixel_at(10, 20), 0xFFFF0000);
        assert_eq!(canvas.pixel_at(12, 22), 0xFFFF0000);
        assert_eq!(canvas.pixel_at(11, 20), 0);
    }

    #[test]
    fn aspect_ratio_preserved_draw_centers_and_hit_tests() {
        // 4x2 source bitmap drawn inside an 8x8 control -> scaled to 8x4 at offset (0, 2).
        let bmp = Arc::new(MemoryBitmap::filled(4, 2, 0xFF00FF00).unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let mut ctrl = CtrlImage::new(
            None,
            bmp,
            Box::new(CountCmd { hits }),
            ResizeMethod::ScaleAndRatioPreserved,
            UString::default(),
            None,
            false,
        );
        ctrl.set_position(Position::new(0, 0, 8, 8));

        let mut canvas = MemoryGraphics::new(8, 8);
        ctrl.draw(&mut canvas, 0, 0, 8, 8);

        assert_eq!(ctrl.inner_offset(), (0, 2));
        assert_eq!(ctrl.rendered_size(), (8, 4));
        assert!(!ctrl.mouse_over(4, 1));
        assert!(ctrl.mouse_over(4, 3));
        assert!(!ctrl.mouse_over(4, 7));
        assert_eq!(canvas.pixel_at(3, 2), 0xFF00FF00);
        assert_eq!(canvas.pixel_at(3, 0), 0);
    }

    #[test]
    fn observer_updates_art_bitmap_and_falls_back_to_original() {
        let orig = Arc::new(MemoryBitmap::filled(2, 2, 0xFF101010).unwrap());
        let cover = Arc::new(MemoryBitmap::filled(6, 4, 0xFFABCDEF).unwrap());
        let mut map: HashMap<String, Arc<dyn GenericBitmap>> = HashMap::new();
        map.insert("file:///cover.png".to_owned(), cover);
        let provider = Arc::new(MapArtProvider { items: map });

        let hits = Arc::new(AtomicUsize::new(0));
        let mut ctrl = CtrlImage::with_services(
            None,
            orig,
            Box::new(CountCmd { hits }),
            ResizeMethod::Scale,
            UString::default(),
            None,
            true,
            Arc::new(MemoryGraphicsFactory),
            Some(provider),
            None,
            Box::new(RecordingDialogSink::default()),
        );
        assert_eq!(ctrl.rendered_size(), (2, 2));

        let mut art_var = VarString::new("streamArt", "file:///cover.png");
        ctrl.on_update(&art_var);
        assert_eq!(ctrl.rendered_size(), (6, 4));
        assert_eq!(ctrl.rendered_graphics().pixel_at(0, 0), 0xFFABCDEF);
        assert_eq!(ctrl.layout_dirty_count(), 1);

        art_var.set("file:///missing.png");
        ctrl.on_update(&art_var);
        assert_eq!(ctrl.rendered_size(), (2, 2));
        assert_eq!(ctrl.rendered_graphics().pixel_at(0, 0), 0xFF101010);
        assert_eq!(ctrl.layout_dirty_count(), 2);
    }
}
