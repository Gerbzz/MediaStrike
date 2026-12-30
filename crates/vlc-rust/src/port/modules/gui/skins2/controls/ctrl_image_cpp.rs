//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_image.cpp`
//! (and its companion interface `modules/gui/skins2/controls/ctrl_image.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/controls/ctrl_image.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Event string matching VLC skins2 `mouse:right:up:none`.
pub const EVT_MOUSE_RIGHT_UP: &str = "mouse:right:up:none";
/// Event string matching VLC skins2 `mouse:left:up:none`.
pub const EVT_MOUSE_LEFT_UP: &str = "mouse:left:up:none";
/// Event string matching VLC skins2 `mouse:left:dblclick:none`.
pub const EVT_MOUSE_LEFT_DBLCLICK: &str = "mouse:left:dblclick:none";

/// Resize strategy for `CtrlImage` (`CtrlImage::resize_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ResizeMethod {
    /// Repeat the base image in a tiled mosaic (`kMosaic`).
    #[default]
    Mosaic,
    /// Stretch/scale the base image to match control bounds (`kScale`).
    Scale,
    /// Scale the base image preserving aspect ratio and centering (`kScaleAndRatioPreserved`).
    ScaleAndRatioPreserved,
}

/// Axis-aligned integer rectangle (`rect` in `utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinsRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinsRect {
    /// Creates a new rectangle.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    /// Computes the intersection of two rectangles (`rect::intersect`),
    /// returning `None` if the intersection is empty.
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

/// Control bounding position (`Position`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Position {
    /// Creates a new control `Position`.
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    /// Left coordinate (`getLeft`).
    pub const fn left(self) -> i32 {
        self.left
    }

    /// Top coordinate (`getTop`).
    pub const fn top(self) -> i32 {
        self.top
    }

    /// Control width (`getWidth`).
    pub const fn width(self) -> i32 {
        self.width
    }

    /// Control height (`getHeight`).
    pub const fn height(self) -> i32 {
        self.height
    }
}

/// RGBA8888 bitmap buffer (`GenericBitmap` / `ScaledBitmap`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SkinsBitmap {
    width: i32,
    height: i32,
    /// Row-major packed `[R, G, B, A]` pixels (`width * height` entries).
    pixels: Vec<[u8; 4]>,
}

impl SkinsBitmap {
    /// Creates a bitmap filled with transparent black (`[0, 0, 0, 0]`).
    pub fn new(width: i32, height: i32) -> Self {
        let w = width.max(0) as usize;
        let h = height.max(0) as usize;
        let len = w.saturating_mul(h);
        Self {
            width: w as i32,
            height: h as i32,
            pixels: vec![[0, 0, 0, 0]; len],
        }
    }

    /// Creates a bitmap filled with a single solid RGBA color.
    pub fn filled(width: i32, height: i32, rgba: [u8; 4]) -> Self {
        let w = width.max(0) as usize;
        let h = height.max(0) as usize;
        let len = w.saturating_mul(h);
        Self {
            width: w as i32,
            height: h as i32,
            pixels: vec![rgba; len],
        }
    }

    /// Creates a bitmap from explicit RGBA pixel data.
    pub fn from_pixels(width: i32, height: i32, pixels: Vec<[u8; 4]>) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "bitmap dimensions must be non-negative".to_string(),
            ));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| VlcError::InvalidArg("bitmap size overflow".to_string()))?;
        if pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected} pixels, got {}",
                pixels.len()
            )));
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// Returns bitmap width in pixels (`getWidth`).
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns bitmap height in pixels (`getHeight`).
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Gets the RGBA pixel at `(x, y)`, or `None` if out of bounds.
    pub fn get_pixel(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.pixels.get(idx).copied()
    }

    /// Sets the RGBA pixel at `(x, y)` if in bounds.
    pub fn set_pixel(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        if let Some(slot) = self.pixels.get_mut(idx) {
            *slot = rgba;
        }
    }

    /// Returns `true` if `(x, y)` is inside bounds and has non-zero alpha (`hit`).
    pub fn hit(&self, x: i32, y: i32) -> bool {
        self.get_pixel(x, y).is_some_and(|px| px[3] > 0)
    }

    /// Produces a scaled copy of this bitmap (`ScaledBitmap`), preserving pixel coverage
    /// via nearest-neighbor sampling when dimensions are positive.
    pub fn scaled(&self, target_width: i32, target_height: i32) -> Self {
        let mut out = Self::new(target_width, target_height);
        if self.width <= 0 || self.height <= 0 || out.width <= 0 || out.height <= 0 {
            return out;
        }
        let sw = self.width as usize;
        let sh = self.height as usize;
        let dw = out.width as usize;
        let dh = out.height as usize;
        for dy in 0..dh {
            let sy = (dy * sh) / dh;
            for dx in 0..dw {
                let sx = (dx * sw) / dw;
                out.pixels[dy * dw + dx] = self.pixels[sy * sw + sx];
            }
        }
        out
    }
}

/// Offscreen / target graphics surface (`OSGraphics`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsGraphics {
    buffer: SkinsBitmap,
}

impl OsGraphics {
    /// Creates a new graphics surface of size `(width, height)` (`OSFactory::createOSGraphics`).
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            buffer: SkinsBitmap::new(width, height),
        }
    }

    /// Returns the surface width (`getWidth`).
    pub const fn width(&self) -> i32 {
        self.buffer.width()
    }

    /// Returns the surface height (`getHeight`).
    pub const fn height(&self) -> i32 {
        self.buffer.height()
    }

    /// Returns `true` if `(x, y)` hits a non-transparent pixel (`OSGraphics::hit`).
    pub fn hit(&self, x: i32, y: i32) -> bool {
        self.buffer.hit(x, y)
    }

    /// Returns the RGBA pixel at `(x, y)` if inside bounds.
    pub fn pixel(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        self.buffer.get_pixel(x, y)
    }

    /// Draws `bitmap` onto this surface at `(x_dest, y_dest)` (`OSGraphics::drawBitmap`).
    pub fn draw_bitmap(&mut self, bitmap: &SkinsBitmap, x_dest: i32, y_dest: i32) {
        if bitmap.width() <= 0 || bitmap.height() <= 0 || self.width() <= 0 || self.height() <= 0 {
            return;
        }
        for sy in 0..bitmap.height() {
            let dy = y_dest.saturating_add(sy);
            if dy < 0 || dy >= self.height() {
                continue;
            }
            for sx in 0..bitmap.width() {
                let dx = x_dest.saturating_add(sx);
                if dx < 0 || dx >= self.width() {
                    continue;
                }
                if let Some(px) = bitmap.get_pixel(sx, sy) {
                    if px[3] > 0 {
                        self.buffer.set_pixel(dx, dy, px);
                    }
                }
            }
        }
    }

    /// Blits a sub-rectangle from `src` onto `self` (`OSGraphics::drawGraphics`).
    pub fn draw_graphics(
        &mut self,
        src: &OsGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        if width <= 0 || height <= 0 {
            return;
        }
        for row in 0..height {
            let sy = y_src.saturating_add(row);
            let dy = y_dest.saturating_add(row);
            if sy < 0 || sy >= src.height() || dy < 0 || dy >= self.height() {
                continue;
            }
            for col in 0..width {
                let sx = x_src.saturating_add(col);
                let dx = x_dest.saturating_add(col);
                if sx < 0 || sx >= src.width() || dx < 0 || dx >= self.width() {
                    continue;
                }
                if let Some(px) = src.pixel(sx, sy) {
                    if px[3] > 0 {
                        self.buffer.set_pixel(dx, dy, px);
                    }
                }
            }
        }
    }
}

/// Generic skins2 event (`EvtGeneric`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct SkinsEvent {
    name: String,
}

impl SkinsEvent {
    /// Creates a new event from its string identifier.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    /// Returns the event string (`EvtGeneric::getAsString`).
    pub fn as_str(&self) -> &str {
        &self.name
    }
}

/// Dialog commands triggered by `CtrlImage::handleEvent` (`cmd_dialogs.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogCommand {
    ShowPopupMenu,
    HidePopupMenu,
    HideVideoPopupMenu,
    HideAudioPopupMenu,
    HideMiscPopupMenu,
}

/// Sink for dialog commands emitted during event handling.
pub trait DialogDispatcher {
    fn dispatch(&mut self, command: DialogCommand);
}

/// Executable command associated with image double-click (`CmdGeneric`).
pub trait SkinsCommand {
    fn execute(&mut self);
}

/// Art lookup provider corresponding to `ArtManager::getArtBitmap`.
pub trait ArtProvider {
    fn get_art_bitmap(&self, art_uri: &str) -> Option<SkinsBitmap>;
}

/// No-op command implementation.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopCommand;

impl SkinsCommand for NoopCommand {
    fn execute(&mut self) {}
}

/// Helper dispatcher that records emitted dialog commands in order.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct RecordingDialogs {
    pub commands: Vec<DialogCommand>,
}

impl DialogDispatcher for RecordingDialogs {
    fn dispatch(&mut self, command: DialogCommand) {
        self.commands.push(command);
    }
}

/// Skins2 image control (`CtrlImage`).
///
/// Supports static or album-art-backed bitmaps, three resize strategies
/// (`Mosaic`, `Scale`, `ScaleAndRatioPreserved`), alpha-aware hit testing,
/// and mouse click / double-click event handling.
#[derive(Debug, Clone)]
pub struct CtrlImage {
    bitmap: SkinsBitmap,
    original_bitmap: SkinsBitmap,
    image: OsGraphics,
    resize_method: ResizeMethod,
    help: String,
    visible: bool,
    art: bool,
    x_offset: i32,
    y_offset: i32,
    position: Option<Position>,
    layout_notified: bool,
}

impl CtrlImage {
    /// Constructs a new `CtrlImage` (`CtrlImage::CtrlImage`).
    ///
    /// If `art` is `true` and `initial_art` resolves to an art bitmap via `art_provider`,
    /// the art bitmap overrides `bitmap` for initial rendering while keeping `bitmap`
    /// as `original_bitmap`.
    pub fn new(
        bitmap: SkinsBitmap,
        resize_method: ResizeMethod,
        help: impl Into<String>,
        visible: bool,
        art: bool,
        initial_art: Option<(&str, &dyn ArtProvider)>,
    ) -> Self {
        let original_bitmap = bitmap.clone();
        let active_bitmap = if art {
            initial_art
                .and_then(|(uri, provider)| provider.get_art_bitmap(uri))
                .unwrap_or(bitmap)
        } else {
            bitmap
        };

        let mut image = OsGraphics::new(active_bitmap.width(), active_bitmap.height());
        image.draw_bitmap(&active_bitmap, 0, 0);

        Self {
            bitmap: active_bitmap,
            original_bitmap,
            image,
            resize_method,
            help: help.into(),
            visible,
            art,
            x_offset: 0,
            y_offset: 0,
            position: None,
            layout_notified: false,
        }
    }

    /// Returns the custom RTTI control type string (`CtrlImage::getType`).
    pub const fn get_type(&self) -> &'static str {
        "image"
    }

    /// Returns the help text associated with this control.
    pub fn help(&self) -> &str {
        &self.help
    }

    /// Returns whether the control is visible.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Sets control visibility.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Returns the active resize method.
    pub const fn resize_method(&self) -> ResizeMethod {
        self.resize_method
    }

    /// Returns whether this image tracks stream art updates.
    pub const fn is_art(&self) -> bool {
        self.art
    }

    /// Returns the current control position, if assigned.
    pub const fn position(&self) -> Option<Position> {
        self.position
    }

    /// Assigns the control's layout position.
    pub fn set_position(&mut self, position: Option<Position>) {
        self.position = position;
    }

    /// Returns `(x_offset, y_offset)` inside the control (used by `ScaleAndRatioPreserved`).
    pub const fn image_offset(&self) -> (i32, i32) {
        (self.x_offset, self.y_offset)
    }

    /// Returns a reference to the rendered graphics buffer.
    pub const fn rendered_image(&self) -> &OsGraphics {
        &self.image
    }

    /// Returns `true` if `notify_layout` was triggered since the last `take_layout_notified`.
    pub const fn is_layout_notified(&self) -> bool {
        self.layout_notified
    }

    /// Consumes and resets the `layout_notified` flag.
    pub fn take_layout_notified(&mut self) -> bool {
        let was = self.layout_notified;
        self.layout_notified = false;
        was
    }

    /// Handles a skins2 event (`CtrlImage::handleEvent`).
    pub fn handle_event(
        &mut self,
        event: &SkinsEvent,
        dialogs: &mut dyn DialogDispatcher,
        command: &mut dyn SkinsCommand,
    ) {
        match event.as_str() {
            EVT_MOUSE_RIGHT_UP => {
                dialogs.dispatch(DialogCommand::ShowPopupMenu);
            }
            EVT_MOUSE_LEFT_UP => {
                dialogs.dispatch(DialogCommand::HidePopupMenu);
                dialogs.dispatch(DialogCommand::HideVideoPopupMenu);
                dialogs.dispatch(DialogCommand::HideAudioPopupMenu);
                dialogs.dispatch(DialogCommand::HideMiscPopupMenu);
            }
            EVT_MOUSE_LEFT_DBLCLICK => {
                command.execute();
            }
            _ => {}
        }
    }

    /// Checks whether control-local coordinates `(x, y)` hit the control (`CtrlImage::mouseOver`).
    pub fn mouse_over(&self, mut x: i32, mut y: i32) -> bool {
        let Some(pos) = self.position else {
            return false;
        };
        if x < 0 || x >= pos.width() || y < 0 || y >= pos.height() {
            return false;
        }

        match self.resize_method {
            ResizeMethod::Mosaic => {
                let iw = self.image.width();
                let ih = self.image.height();
                if iw <= 0 || ih <= 0 {
                    return false;
                }
                x %= iw;
                y %= ih;
            }
            ResizeMethod::ScaleAndRatioPreserved => {
                x = x.saturating_sub(self.x_offset);
                y = y.saturating_sub(self.y_offset);
            }
            ResizeMethod::Scale => {}
        }

        self.image.hit(x, y)
    }

    /// Draws the control onto `dest` clipped to `(x_dest, y_dest, w, h)` (`CtrlImage::draw`).
    pub fn draw(
        &mut self,
        dest: &mut OsGraphics,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
    ) {
        let Some(pos) = self.position else {
            return;
        };

        let width = pos.width();
        let height = pos.height();
        if width <= 0 || height <= 0 {
            return;
        }

        let region = SkinsRect::new(pos.left(), pos.top(), width, height);
        let clip = SkinsRect::new(x_dest, y_dest, w, h);
        let Some(inter) = SkinsRect::intersect(region, clip) else {
            return;
        };

        match self.resize_method {
            ResizeMethod::Scale => {
                if width != self.image.width() || height != self.image.height() {
                    let bmp = self.bitmap.scaled(width, height);
                    self.image = OsGraphics::new(width, height);
                    self.image.draw_bitmap(&bmp, 0, 0);
                }
                dest.draw_graphics(
                    &self.image,
                    inter.x - pos.left(),
                    inter.y - pos.top(),
                    inter.x,
                    inter.y,
                    inter.width,
                    inter.height,
                );
            }
            ResizeMethod::Mosaic => {
                let img_w = self.image.width();
                let img_h = self.image.height();
                if img_w <= 0 || img_h <= 0 {
                    return;
                }

                let mut x_dest0 = pos.left();
                let y_dest0 = pos.top();
                let mut rem_width = width;

                while rem_width > 0 {
                    let cur_width = rem_width.min(img_w);
                    let mut rem_height = pos.height();
                    let mut cur_y_dest = y_dest0;
                    while rem_height > 0 {
                        let cur_height = rem_height.min(img_h);
                        let region1 = SkinsRect::new(x_dest0, cur_y_dest, cur_width, cur_height);
                        if let Some(inter1) = SkinsRect::intersect(region1, clip) {
                            dest.draw_graphics(
                                &self.image,
                                inter1.x - region1.x,
                                inter1.y - region1.y,
                                inter1.x,
                                inter1.y,
                                inter1.width,
                                inter1.height,
                            );
                        }
                        cur_y_dest = cur_y_dest.saturating_add(cur_height);
                        rem_height -= img_h;
                    }
                    x_dest0 = x_dest0.saturating_add(cur_width);
                    rem_width -= img_w;
                }
            }
            ResizeMethod::ScaleAndRatioPreserved => {
                let w0 = self.bitmap.width();
                let h0 = self.bitmap.height();
                if w0 <= 0 || h0 <= 0 {
                    return;
                }

                let scaled_height = ((width as i64 * h0 as i64) / w0 as i64) as i32;
                let scaled_width = ((height as i64 * w0 as i64) / h0 as i64) as i32;

                let (target_w, target_h) = if scaled_height > height {
                    self.x_offset = (width - scaled_width) / 2;
                    self.y_offset = 0;
                    (scaled_width, height)
                } else {
                    self.x_offset = 0;
                    self.y_offset = (height - scaled_height) / 2;
                    (width, scaled_height)
                };

                if target_w <= 0 || target_h <= 0 {
                    return;
                }

                if target_w != self.image.width() || target_h != self.image.height() {
                    let bmp = self.bitmap.scaled(target_w, target_h);
                    self.image = OsGraphics::new(target_w, target_h);
                    self.image.draw_bitmap(&bmp, 0, 0);
                }

                let region1 = SkinsRect::new(
                    pos.left() + self.x_offset,
                    pos.top() + self.y_offset,
                    target_w,
                    target_h,
                );
                if let Some(inter1) = SkinsRect::intersect(region1, inter) {
                    dest.draw_graphics(
                        &self.image,
                        inter1.x - pos.left() - self.x_offset,
                        inter1.y - pos.top() - self.y_offset,
                        inter1.x,
                        inter1.y,
                        inter1.width,
                        inter1.height,
                    );
                }
            }
        }
    }

    /// Updates the displayed bitmap when the stream art variable changes (`CtrlImage::onUpdate`).
    ///
    /// Falls back to `original_bitmap` when `art_provider` returns `None`, rebuilds the
    /// rendered `OsGraphics` buffer, and marks the layout dirty (`notifyLayout`).
    pub fn on_stream_art_update(&mut self, stream_art: &str, art_provider: &dyn ArtProvider) {
        if !self.art {
            return;
        }
        self.bitmap = art_provider
            .get_art_bitmap(stream_art)
            .unwrap_or_else(|| self.original_bitmap.clone());

        self.image = OsGraphics::new(self.bitmap.width(), self.bitmap.height());
        self.image.draw_bitmap(&self.bitmap, 0, 0);
        self.layout_notified = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct CounterCommand {
        count: u32,
    }

    impl SkinsCommand for CounterCommand {
        fn execute(&mut self) {
            self.count += 1;
        }
    }

    struct MapArtProvider {
        items: HashMap<String, SkinsBitmap>,
    }

    impl ArtProvider for MapArtProvider {
        fn get_art_bitmap(&self, art_uri: &str) -> Option<SkinsBitmap> {
            self.items.get(art_uri).cloned()
        }
    }

    #[test]
    fn handle_event_dispatches_dialogs_and_double_click_command() {
        let bmp = SkinsBitmap::filled(4, 4, [255, 0, 0, 255]);
        let mut ctrl = CtrlImage::new(bmp, ResizeMethod::Scale, "help", true, false, None);
        assert_eq!(ctrl.get_type(), "image");

        let mut dialogs = RecordingDialogs::default();
        let mut cmd = CounterCommand { count: 0 };

        ctrl.handle_event(&SkinsEvent::new(EVT_MOUSE_RIGHT_UP), &mut dialogs, &mut cmd);
        ctrl.handle_event(&SkinsEvent::new(EVT_MOUSE_LEFT_UP), &mut dialogs, &mut cmd);
        ctrl.handle_event(
            &SkinsEvent::new(EVT_MOUSE_LEFT_DBLCLICK),
            &mut dialogs,
            &mut cmd,
        );
        ctrl.handle_event(&SkinsEvent::new("mouse:move"), &mut dialogs, &mut cmd);

        assert_eq!(
            dialogs.commands,
            vec![
                DialogCommand::ShowPopupMenu,
                DialogCommand::HidePopupMenu,
                DialogCommand::HideVideoPopupMenu,
                DialogCommand::HideAudioPopupMenu,
                DialogCommand::HideMiscPopupMenu,
            ]
        );
        assert_eq!(cmd.count, 1);
    }

    #[test]
    fn mosaic_draw_tiles_and_mouse_over_wraps_coordinates() {
        let mut bmp = SkinsBitmap::new(2, 2);
        bmp.set_pixel(0, 0, [10, 20, 30, 255]);
        bmp.set_pixel(1, 0, [0, 0, 0, 0]);
        bmp.set_pixel(0, 1, [0, 0, 0, 0]);
        bmp.set_pixel(1, 1, [40, 50, 60, 255]);

        let mut ctrl = CtrlImage::new(bmp, ResizeMethod::Mosaic, "", true, false, None);
        ctrl.set_position(Some(Position::new(1, 1, 5, 4)));

        // (2, 2) wraps to (0, 0) -> opaque; (3, 2) wraps to (1, 0) -> transparent.
        assert!(ctrl.mouse_over(2, 2));
        assert!(!ctrl.mouse_over(3, 2));
        assert!(!ctrl.mouse_over(-1, 0));
        assert!(!ctrl.mouse_over(5, 0));

        let mut canvas = OsGraphics::new(8, 8);
        ctrl.draw(&mut canvas, 0, 0, 8, 8);

        assert_eq!(canvas.pixel(1, 1), Some([10, 20, 30, 255]));
        assert_eq!(canvas.pixel(2, 1), Some([0, 0, 0, 0]));
        assert_eq!(canvas.pixel(3, 1), Some([10, 20, 30, 255]));
        assert_eq!(canvas.pixel(5, 1), Some([10, 20, 30, 255]));
        assert_eq!(canvas.pixel(4, 4), Some([40, 50, 60, 255]));
        assert_eq!(canvas.pixel(6, 1), Some([0, 0, 0, 0]));
    }

    #[test]
    fn scale_and_ratio_preserved_centers_and_clips_hit_test() {
        // 4x2 source bitmap inside 8x8 control => scaled to 8x4 centered at (0, 2).
        let bmp = SkinsBitmap::filled(4, 2, [0, 128, 255, 255]);
        let mut ctrl = CtrlImage::new(
            bmp,
            ResizeMethod::ScaleAndRatioPreserved,
            "art",
            true,
            false,
            None,
        );
        ctrl.set_position(Some(Position::new(0, 0, 8, 8)));

        let mut canvas = OsGraphics::new(8, 8);
        ctrl.draw(&mut canvas, 0, 0, 8, 8);

        assert_eq!(ctrl.image_offset(), (0, 2));
        assert_eq!(ctrl.rendered_image().width(), 8);
        assert_eq!(ctrl.rendered_image().height(), 4);

        // Top and bottom margins are outside the centered image.
        assert!(!ctrl.mouse_over(4, 0));
        assert!(!ctrl.mouse_over(4, 1));
        assert!(ctrl.mouse_over(4, 2));
        assert!(ctrl.mouse_over(4, 5));
        assert!(!ctrl.mouse_over(4, 6));
        assert_eq!(canvas.pixel(3, 1), Some([0, 0, 0, 0]));
        assert_eq!(canvas.pixel(3, 3), Some([0, 128, 255, 255]));
    }

    #[test]
    fn scale_mode_and_stream_art_update_lifecycle() {
        let orig = SkinsBitmap::filled(2, 2, [1, 2, 3, 255]);
        let cover = SkinsBitmap::filled(3, 3, [200, 100, 50, 255]);
        let mut items = HashMap::new();
        items.insert("file:///cover.png".to_string(), cover);
        let provider = MapArtProvider { items };

        let mut ctrl = CtrlImage::new(
            orig,
            ResizeMethod::Scale,
            "cover",
            true,
            true,
            Some(("file:///cover.png", &provider)),
        );
        assert_eq!(ctrl.rendered_image().width(), 3);
        assert_eq!(ctrl.rendered_image().pixel(0, 0), Some([200, 100, 50, 255]));

        ctrl.set_position(Some(Position::new(0, 0, 6, 4)));
        let mut canvas = OsGraphics::new(6, 4);
        ctrl.draw(&mut canvas, 0, 0, 6, 4);
        assert_eq!(ctrl.rendered_image().width(), 6);
        assert_eq!(ctrl.rendered_image().height(), 4);
        assert_eq!(canvas.pixel(5, 3), Some([200, 100, 50, 255]));

        // Clearing art falls back to original_bitmap and marks layout dirty.
        ctrl.on_stream_art_update("", &provider);
        assert!(ctrl.take_layout_notified());
        assert!(!ctrl.is_layout_notified());
        assert_eq!(ctrl.rendered_image().width(), 2);
        assert_eq!(ctrl.rendered_image().pixel(0, 0), Some([1, 2, 3, 255]));
    }
}
