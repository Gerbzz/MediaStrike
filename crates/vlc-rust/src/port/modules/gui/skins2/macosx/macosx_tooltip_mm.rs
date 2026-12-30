//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_tooltip.mm`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/macosx/macosx_tooltip.mm` (paired with `macosx_tooltip.hpp`)
//! - Copyright (C) 2026 the VideoLAN team
//! - Authors: Fletcher Holt, Felix Paul Kühne
//! - License: GPL-2.0-or-later (and compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later codebase)
//!
//! Implements the macOS Cocoa tooltip window (`MacOSXTooltip` / `OSTooltip`) for
//! the VLC `skins2` interface: creates a borderless, non-opaque, click-through
//! popup-level floating window with an `NSImageView`-equivalent content view,
//! converts top-left skin coordinates into bottom-left Cocoa screen coordinates,
//! updates the rendered tooltip bitmap, and orders the window front or out.

use crate::prelude::{VlcError, VlcResult};

/// Default main-screen height (in Cocoa points) when no display override is supplied.
pub const DEFAULT_MAIN_SCREEN_HEIGHT: i32 = 1080;

/// Initial tooltip window origin X coordinate (`NSMakeRect(0, 0, 1, 1)`).
pub const TOOLTIP_INITIAL_X: i32 = 0;

/// Initial tooltip window origin Y coordinate (`NSMakeRect(0, 0, 1, 1)`).
pub const TOOLTIP_INITIAL_Y: i32 = 0;

/// Initial tooltip window width (`NSMakeRect(0, 0, 1, 1)`).
pub const TOOLTIP_INITIAL_WIDTH: i32 = 1;

/// Initial tooltip window height (`NSMakeRect(0, 0, 1, 1)`).
pub const TOOLTIP_INITIAL_HEIGHT: i32 = 1;

/// Calibrated white luminance for the tooltip window background (`0.95`).
pub const TOOLTIP_BG_CALIBRATED_WHITE: f64 = 0.95;

/// Alpha transparency for the tooltip window background (`0.95`).
pub const TOOLTIP_BG_ALPHA: f64 = 0.95;

/// AppKit `NSPopUpMenuWindowLevel` constant (`101`).
pub const NS_POP_UP_MENU_WINDOW_LEVEL: i32 = 101;

/// Equivalent of AppKit `NSWindowStyleMask` options used by `MacOSXTooltip`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowStyleMask {
    #[default]
    Borderless,
    Titled,
}

/// Equivalent of AppKit `NSBackingStoreType` options used by `MacOSXTooltip`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BackingStoreType {
    #[default]
    Buffered,
}

/// Equivalent of AppKit window levels used by `MacOSXTooltip`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowLevel {
    Normal,
    PopUpMenu,
    Custom(i32),
}

impl WindowLevel {
    /// Returns the numeric AppKit window level value.
    pub const fn raw_level(self) -> i32 {
        match self {
            Self::Normal => 0,
            Self::PopUpMenu => NS_POP_UP_MENU_WINDOW_LEVEL,
            Self::Custom(level) => level,
        }
    }
}

impl Default for WindowLevel {
    fn default() -> Self {
        Self::PopUpMenu
    }
}

/// Equivalent of AppKit `NSImageScaling`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ImageScaling {
    #[default]
    None,
    ProportionallyDown,
    AxesIndependently,
    ProportionallyUpOrDown,
}

/// Calibrated grayscale color with alpha (`[NSColor colorWithCalibratedWhite:alpha:]`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CalibratedColor {
    pub white: f64,
    pub alpha: f64,
}

impl CalibratedColor {
    /// Creates a calibrated white color with alpha.
    pub const fn calibrated_white(white: f64, alpha: f64) -> Self {
        Self { white, alpha }
    }
}

/// 2D rectangle matching `NSRect` (`x`, `y`, `width`, `height`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct TooltipRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl TooltipRect {
    /// Zero rectangle (`NSZeroRect`).
    pub const ZERO: Self = Self {
        x: 0,
        y: 0,
        width: 0,
        height: 0,
    };

    /// Constructs a rectangle (`NSMakeRect`).
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// 2D size matching `NSSize` (`width`, `height`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct TooltipSize {
    pub width: i32,
    pub height: i32,
}

impl TooltipSize {
    /// Constructs a size (`NSMakeSize`).
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// Rendered BGRA tooltip image transferred from `MacOSXGraphics::getImage()`
/// into an `NSImage` owned by the tooltip's `NSImageView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TooltipImage {
    pub size: TooltipSize,
    pub bgra_pixels: Vec<u8>,
}

impl TooltipImage {
    /// Creates an owned tooltip image from pixel dimensions and raw BGRA bytes.
    pub fn from_bgra(width: i32, height: i32, bgra_pixels: Vec<u8>) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "tooltip image dimensions must be non-negative: {width}x{height}"
            )));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| VlcError::InvalidArg("tooltip image byte size overflow".to_owned()))?;
        if bgra_pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected} BGRA bytes for {width}x{height}, got {}",
                bgra_pixels.len()
            )));
        }
        Ok(Self {
            size: TooltipSize::new(width, height),
            bgra_pixels,
        })
    }
}

/// Content view mirroring AppKit's `NSImageView` configured in `MacOSXTooltip`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TooltipImageView {
    pub frame: TooltipRect,
    pub image_scaling: ImageScaling,
    pub image: Option<TooltipImage>,
}

impl TooltipImageView {
    /// Creates a new `NSImageView` with `NSZeroRect` and `NSImageScaleNone`.
    pub const fn new() -> Self {
        Self {
            frame: TooltipRect::ZERO,
            image_scaling: ImageScaling::None,
            image: None,
        }
    }

    /// Updates the view frame (`setFrame:`).
    pub fn set_frame(&mut self, frame: TooltipRect) {
        self.frame = frame;
    }

    /// Sets the displayed image (`setImage:`).
    pub fn set_image(&mut self, image: Option<TooltipImage>) {
        self.image = image;
    }
}

impl Default for TooltipImageView {
    fn default() -> Self {
        Self::new()
    }
}

/// Pure-Rust model of the borderless Cocoa `NSWindow` managed by `MacOSXTooltip`.
#[derive(Debug, Clone, PartialEq)]
pub struct TooltipWindow {
    pub frame: TooltipRect,
    pub style_mask: WindowStyleMask,
    pub backing: BackingStoreType,
    pub defer: bool,
    pub opaque: bool,
    pub background_color: CalibratedColor,
    pub level: WindowLevel,
    pub ignores_mouse_events: bool,
    pub has_shadow: bool,
    pub visible: bool,
    pub last_set_frame_display: bool,
    pub content_view: TooltipImageView,
    order_front_calls: u64,
    order_out_calls: u64,
}

impl TooltipWindow {
    /// Initializes a tooltip `NSWindow` with the exact attributes from
    /// `MacOSXTooltip::MacOSXTooltip`.
    pub fn new() -> Self {
        Self {
            frame: TooltipRect::new(
                TOOLTIP_INITIAL_X,
                TOOLTIP_INITIAL_Y,
                TOOLTIP_INITIAL_WIDTH,
                TOOLTIP_INITIAL_HEIGHT,
            ),
            style_mask: WindowStyleMask::Borderless,
            backing: BackingStoreType::Buffered,
            defer: true,
            opaque: false,
            background_color: CalibratedColor::calibrated_white(
                TOOLTIP_BG_CALIBRATED_WHITE,
                TOOLTIP_BG_ALPHA,
            ),
            level: WindowLevel::PopUpMenu,
            ignores_mouse_events: true,
            has_shadow: true,
            visible: false,
            last_set_frame_display: false,
            content_view: TooltipImageView::new(),
            order_front_calls: 0,
            order_out_calls: 0,
        }
    }

    /// Mirrors `[m_pWindow setFrame:frame display:display]`.
    pub fn set_frame(&mut self, frame: TooltipRect, display: bool) {
        self.frame = frame;
        self.last_set_frame_display = display;
    }

    /// Mirrors `[m_pWindow orderFront:nil]`.
    pub fn order_front(&mut self) {
        self.visible = true;
        self.order_front_calls += 1;
    }

    /// Mirrors `[m_pWindow orderOut:nil]`.
    pub fn order_out(&mut self) {
        self.visible = false;
        self.order_out_calls += 1;
    }

    /// Number of times `order_front` has been invoked.
    pub const fn order_front_calls(&self) -> u64 {
        self.order_front_calls
    }

    /// Number of times `order_out` has been invoked.
    pub const fn order_out_calls(&self) -> u64 {
        self.order_out_calls
    }
}

impl Default for TooltipWindow {
    fn default() -> Self {
        Self::new()
    }
}

/// Abstract graphics surface corresponding to `OSGraphics` / `MacOSXGraphics`
/// consumed by `MacOSXTooltip::show`.
pub trait TooltipGraphics {
    /// Returns the graphics buffer width in pixels/points (`getWidth()`).
    fn width(&self) -> i32;

    /// Returns the graphics buffer height in pixels/points (`getHeight()`).
    fn height(&self) -> i32;

    /// Returns an owned snapshot of the rendered image (`getImage()`), or `None`
    /// if no backing image is available.
    fn image(&self) -> Option<TooltipImage>;
}

/// In-memory BGRA graphics buffer mirroring `MacOSXGraphics` for tooltip rendering.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MacOSXGraphicsBuffer {
    width: i32,
    height: i32,
    data: Vec<u8>,
}

impl MacOSXGraphicsBuffer {
    /// Creates a BGRA buffer of the given dimensions.
    pub fn new(width: i32, height: i32, data: Vec<u8>) -> VlcResult<Self> {
        let img = TooltipImage::from_bgra(width, height, data)?;
        Ok(Self {
            width,
            height,
            data: img.bgra_pixels,
        })
    }

    /// Creates a solid-filled BGRA buffer (useful for skins2 tooltip tests/callers).
    pub fn solid(width: i32, height: i32, bgra: [u8; 4]) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "graphics dimensions must be non-negative: {width}x{height}"
            )));
        }
        let pixels = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| VlcError::InvalidArg("graphics pixel count overflow".to_owned()))?;
        let mut data = Vec::with_capacity(pixels.saturating_mul(4));
        for _ in 0..pixels {
            data.extend_from_slice(&bgra);
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }

    /// Returns raw BGRA pixel bytes (`getData()`).
    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

impl TooltipGraphics for MacOSXGraphicsBuffer {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn image(&self) -> Option<TooltipImage> {
        if self.width <= 0 || self.height <= 0 {
            return None;
        }
        TooltipImage::from_bgra(self.width, self.height, self.data.clone()).ok()
    }
}

/// Abstract OS tooltip interface corresponding to `OSTooltip` (`os_tooltip.hpp`).
pub trait OsTooltip {
    /// Show the tooltip at top-down skin coordinates `(left, top)` with `text` graphics.
    fn show(&mut self, left: i32, top: i32, text: &dyn TooltipGraphics);

    /// Hide the tooltip window.
    fn hide(&mut self);
}

/// Converts top-down skin coordinates into bottom-up Cocoa screen Y coordinates:
/// `[NSScreen mainScreen].frame.size.height - top - height`.
pub const fn cocoa_y_from_top(screen_height: i32, top: i32, height: i32) -> i32 {
    screen_height.saturating_sub(top).saturating_sub(height)
}

/// macOS implementation of `OSTooltip` (`MacOSXTooltip`).
#[derive(Debug, Clone, PartialEq)]
pub struct MacOSXTooltip {
    intf_id: usize,
    screen_height: i32,
    window: TooltipWindow,
}

impl MacOSXTooltip {
    /// Creates a new `MacOSXTooltip` bound to an interface identifier (`pIntf`).
    pub fn new(intf_id: usize) -> Self {
        Self::with_screen_height(intf_id, DEFAULT_MAIN_SCREEN_HEIGHT)
    }

    /// Creates a new `MacOSXTooltip` with an explicit main-screen height (in points).
    pub fn with_screen_height(intf_id: usize, screen_height: i32) -> Self {
        Self {
            intf_id,
            screen_height,
            window: TooltipWindow::new(),
        }
    }

    /// Returns the associated interface identifier (`pIntf`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Returns the main-screen height used for Cocoa coordinate conversion.
    pub const fn screen_height(&self) -> i32 {
        self.screen_height
    }

    /// Updates the main-screen height used for Cocoa coordinate conversion.
    pub fn set_screen_height(&mut self, screen_height: i32) {
        self.screen_height = screen_height;
    }

    /// Returns an immutable reference to the underlying tooltip window state.
    pub const fn window(&self) -> &TooltipWindow {
        &self.window
    }

    /// Returns whether the tooltip window is currently visible.
    pub const fn is_visible(&self) -> bool {
        self.window.visible
    }
}

impl OsTooltip for MacOSXTooltip {
    fn show(&mut self, left: i32, top: i32, text: &dyn TooltipGraphics) {
        let width = text.width();
        let height = text.height();

        let y = cocoa_y_from_top(self.screen_height, top, height);
        let frame = TooltipRect::new(left, y, width, height);
        self.window.set_frame(frame, false);

        if let Some(cg_image) = text.image() {
            let sized_image = TooltipImage {
                size: TooltipSize::new(width, height),
                bgra_pixels: cg_image.bgra_pixels,
            };
            self.window
                .content_view
                .set_frame(TooltipRect::new(0, 0, width, height));
            self.window.content_view.set_image(Some(sized_image));
        }

        self.window.order_front();
    }

    fn hide(&mut self) {
        self.window.order_out();
    }
}

impl Drop for MacOSXTooltip {
    fn drop(&mut self) {
        self.window.order_out();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct EmptyImageGraphics {
        width: i32,
        height: i32,
    }

    impl TooltipGraphics for EmptyImageGraphics {
        fn width(&self) -> i32 {
            self.width
        }

        fn height(&self) -> i32 {
            self.height
        }

        fn image(&self) -> Option<TooltipImage> {
            None
        }
    }

    #[test]
    fn initial_window_properties_match_upstream_cocoa_setup() {
        let tooltip = MacOSXTooltip::new(42);
        let win = tooltip.window();

        assert_eq!(tooltip.intf_id(), 42);
        assert_eq!(win.frame, TooltipRect::new(0, 0, 1, 1));
        assert_eq!(win.style_mask, WindowStyleMask::Borderless);
        assert_eq!(win.backing, BackingStoreType::Buffered);
        assert!(win.defer);
        assert!(!win.opaque);
        assert_eq!(
            win.background_color,
            CalibratedColor::calibrated_white(0.95, 0.95)
        );
        assert_eq!(win.level, WindowLevel::PopUpMenu);
        assert_eq!(win.level.raw_level(), 101);
        assert!(win.ignores_mouse_events);
        assert!(win.has_shadow);
        assert!(!win.visible);
        assert_eq!(win.content_view.frame, TooltipRect::ZERO);
        assert_eq!(win.content_view.image_scaling, ImageScaling::None);
        assert!(win.content_view.image.is_none());
    }

    #[test]
    fn show_converts_top_to_cocoa_y_and_updates_image_view() {
        let mut tooltip = MacOSXTooltip::with_screen_height(1, 900);
        let gfx = MacOSXGraphicsBuffer::solid(120, 24, [10, 20, 30, 255]).unwrap();

        tooltip.show(150, 100, &gfx);

        let win = tooltip.window();
        // y = 900 - 100 - 24 = 776
        assert_eq!(win.frame, TooltipRect::new(150, 776, 120, 24));
        assert!(!win.last_set_frame_display);
        assert!(tooltip.is_visible());
        assert_eq!(win.order_front_calls(), 1);

        assert_eq!(win.content_view.frame, TooltipRect::new(0, 0, 120, 24));
        let img = win
            .content_view
            .image
            .as_ref()
            .expect("image view should hold rendered tooltip image");
        assert_eq!(img.size, TooltipSize::new(120, 24));
        assert_eq!(img.bgra_pixels.len(), 120 * 24 * 4);
    }

    #[test]
    fn show_without_image_still_positions_and_orders_front() {
        let mut tooltip = MacOSXTooltip::with_screen_height(7, 1000);
        let gfx = EmptyImageGraphics {
            width: 80,
            height: 20,
        };

        tooltip.show(50, 40, &gfx);

        let win = tooltip.window();
        assert_eq!(win.frame, TooltipRect::new(50, 940, 80, 20));
        assert!(win.visible);
        assert_eq!(win.content_view.frame, TooltipRect::ZERO);
        assert!(win.content_view.image.is_none());

        tooltip.hide();
        assert!(!tooltip.is_visible());
        assert_eq!(tooltip.window().order_out_calls(), 1);
    }

    #[test]
    fn graphics_buffer_validates_dimensions_and_byte_length() {
        assert!(MacOSXGraphicsBuffer::new(-1, 10, vec![]).is_err());
        assert!(MacOSXGraphicsBuffer::new(2, 2, vec![0; 12]).is_err());
        let ok = MacOSXGraphicsBuffer::new(2, 2, vec![255; 16]).unwrap();
        assert_eq!(ok.data().len(), 16);
    }
}
