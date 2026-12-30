//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_tooltip.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/macosx/macosx_tooltip.hpp`
//! - Copyright (C) 2026 the VideoLAN team
//! - Authors: Fletcher Holt <fletcherholt649@gmail.com>,
//!   Felix Paul Kühne <fkuehne@videolan.org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Declares `MacOsxTooltip` (upstream `MacOSXTooltip`), the macOS-specific
//! implementation of the skins2 `OsTooltip` (`OSTooltip`) interface backed by a
//! borderless, non-opaque popup window (`NsWindow`, modeling `NSWindow`).

use crate::prelude::*;
use std::fmt;

/// Upstream C++ header include-guard identifier (`MACOSX_TOOLTIP_HPP`).
pub const MACOSX_TOOLTIP_HPP: &str = "MACOSX_TOOLTIP_HPP";

/// Default macOS popup menu window level (`NSPopUpMenuWindowLevel`).
pub const NS_POPUP_MENU_WINDOW_LEVEL: i32 = 101;

/// Default calibrated white intensity for the tooltip background.
pub const TOOLTIP_BACKGROUND_WHITE: f32 = 0.95;

/// Default alpha opacity for the tooltip background.
pub const TOOLTIP_BACKGROUND_ALPHA: f32 = 0.95;

/// Rectangle in screen or view coordinates (`NSRect` equivalent).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct NsRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl NsRect {
    /// Creates a new rectangle from origin `(x, y)` and size `(width, height)`.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Pure-Rust representation of `intf_thread_t` context required by `SkinObject`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntfThread {
    /// Non-zero interface thread identifier (`0` represents a null pointer).
    pub thread_id: u64,
    /// Logical display name of the interface instance.
    pub name: String,
    /// Primary screen height in points, used for Cocoa bottom-left Y conversion.
    pub main_screen_height: i32,
    /// Creation timestamp in VLC ticks.
    pub created_at: VlcTick,
}

impl Default for IntfThread {
    fn default() -> Self {
        Self {
            thread_id: 1,
            name: String::from("skins2-macosx"),
            main_screen_height: 1080,
            created_at: VLC_TICK_0,
        }
    }
}

impl IntfThread {
    /// Creates a new interface thread descriptor with the given ID and screen height.
    pub fn new(thread_id: u64, main_screen_height: i32) -> Self {
        Self {
            thread_id,
            name: String::from("skins2-macosx"),
            main_screen_height,
            created_at: VLC_TICK_0,
        }
    }
}

/// Pure-Rust equivalent of skins2 `OSGraphics` consumed by `OSTooltip::show`.
pub trait OsGraphics {
    /// Width of the rendered tooltip graphic in pixels/points.
    fn width(&self) -> i32;

    /// Height of the rendered tooltip graphic in pixels/points.
    fn height(&self) -> i32;

    /// Optional raw RGBA/bitmap pixel payload for the rendered graphic.
    fn image_data(&self) -> Option<&[u8]> {
        None
    }
}

/// Upstream type alias matching `OSGraphics`.
#[allow(non_camel_case_types)]
pub type OSGraphics = dyn OsGraphics;

/// Standalone in-memory graphics surface implementing [`OsGraphics`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TooltipGraphics {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
}

impl TooltipGraphics {
    /// Creates a new graphics surface with the given dimensions and pixel buffer.
    pub fn new(width: i32, height: i32, pixels: Vec<u8>) -> Self {
        Self {
            width,
            height,
            pixels,
        }
    }
}

impl OsGraphics for TooltipGraphics {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn image_data(&self) -> Option<&[u8]> {
        if self.pixels.is_empty() {
            None
        } else {
            Some(&self.pixels)
        }
    }
}

/// Base interface for OS-specific tooltip windows (`OSTooltip` in `os_tooltip.hpp`).
pub trait OsTooltip {
    /// Show the tooltip at `(left, top)` with the rendered `text` graphic.
    fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics);

    /// Hide the tooltip window.
    fn hide(&mut self);
}

/// Pure-Rust state model of Cocoa's `NSWindow` (`NSWindow *m_pWindow`).
#[derive(Debug, Clone, PartialEq)]
pub struct NsWindow {
    pub frame: NsRect,
    pub borderless: bool,
    pub buffered_backing: bool,
    pub opaque: bool,
    pub background_rgba: [f32; 4],
    pub window_level: i32,
    pub ignores_mouse_events: bool,
    pub has_shadow: bool,
    pub visible: bool,
    pub content_image_size: Option<(i32, i32)>,
    pub content_image_bytes: Option<Vec<u8>>,
}

impl Default for NsWindow {
    fn default() -> Self {
        Self {
            frame: NsRect::new(0, 0, 1, 1),
            borderless: true,
            buffered_backing: true,
            opaque: false,
            background_rgba: [
                TOOLTIP_BACKGROUND_WHITE,
                TOOLTIP_BACKGROUND_WHITE,
                TOOLTIP_BACKGROUND_WHITE,
                TOOLTIP_BACKGROUND_ALPHA,
            ],
            window_level: NS_POPUP_MENU_WINDOW_LEVEL,
            ignores_mouse_events: true,
            has_shadow: true,
            visible: false,
            content_image_size: None,
            content_image_bytes: None,
        }
    }
}

impl NsWindow {
    /// Orders the window to the front (`[m_pWindow orderFront:nil]`).
    pub fn order_front(&mut self) {
        self.visible = true;
    }

    /// Orders the window out of the screen (`[m_pWindow orderOut:nil]`).
    pub fn order_out(&mut self) {
        self.visible = false;
    }
}

/// macOS implementation of [`OsTooltip`] (`MacOSXTooltip`).
#[derive(Debug, Clone, PartialEq)]
pub struct MacOsxTooltip {
    p_intf: IntfThread,
    /// Tooltip window (`NSWindow *m_pWindow`).
    m_p_window: NsWindow,
}

/// Upstream class name alias (`MacOSXTooltip`).
#[allow(non_camel_case_types)]
pub type MacOSXTooltip = MacOsxTooltip;

impl MacOsxTooltip {
    /// Constructs a new `MacOSXTooltip` (`MacOSXTooltip::MacOSXTooltip(intf_thread_t *pIntf)`).
    pub fn new(intf: IntfThread) -> Self {
        Self {
            p_intf: intf,
            m_p_window: NsWindow::default(),
        }
    }

    /// Fallible constructor validating that `intf` represents a live interface thread.
    pub fn try_new(intf: IntfThread) -> VlcResult<Self> {
        if intf.thread_id == 0 {
            return Err(VlcError::NoObj);
        }
        if intf.main_screen_height <= 0 {
            return Err(VlcError::InvalidArg(String::from(
                "main_screen_height must be positive",
            )));
        }
        Ok(Self::new(intf))
    }

    /// Returns a reference to the underlying interface thread descriptor.
    pub fn intf(&self) -> &IntfThread {
        &self.p_intf
    }

    /// Returns a reference to the underlying tooltip window state (`m_pWindow`).
    pub fn window(&self) -> &NsWindow {
        &self.m_p_window
    }

    /// Returns whether the tooltip window is currently visible.
    pub fn is_visible(&self) -> bool {
        self.m_p_window.visible
    }

    /// Applies validated dimensions and graphic contents to the tooltip window.
    fn apply_show(&mut self, left: i32, top: i32, width: i32, height: i32, text: &dyn OsGraphics) {
        // Cocoa screen coordinates have origin at bottom-left, whereas skins2
        // passes top-left coordinates: y = screen_height - top - height.
        let y = self
            .p_intf
            .main_screen_height
            .saturating_sub(top)
            .saturating_sub(height);
        self.m_p_window.frame = NsRect::new(left, y, width, height);
        self.m_p_window.content_image_size = Some((width, height));
        self.m_p_window.content_image_bytes = text.image_data().map(|bytes| bytes.to_vec());
        self.m_p_window.order_front();
    }

    /// Validates `text` dimensions and shows the tooltip at `(left, top)`.
    pub fn show_checked(&mut self, left: i32, top: i32, text: &dyn OsGraphics) -> VlcResult<()> {
        let width = text.width();
        let height = text.height();
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "tooltip graphics dimensions must be non-negative: {width}x{height}"
            )));
        }
        self.apply_show(left, top, width, height, text);
        Ok(())
    }

    /// Shows the tooltip (`MacOSXTooltip::show`).
    pub fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics) {
        let width = text.width().max(0);
        let height = text.height().max(0);
        self.apply_show(left, top, width, height, text);
    }

    /// Hides the tooltip (`MacOSXTooltip::hide`).
    pub fn hide(&mut self) {
        self.m_p_window.order_out();
    }
}

impl OsTooltip for MacOsxTooltip {
    fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics) {
        MacOsxTooltip::show(self, left, top, text);
    }

    fn hide(&mut self) {
        MacOsxTooltip::hide(self);
    }
}

impl Drop for MacOsxTooltip {
    /// Mirrors `MacOSXTooltip::~MacOSXTooltip()` by ordering out `m_pWindow`.
    fn drop(&mut self) {
        self.m_p_window.order_out();
    }
}

impl fmt::Display for MacOsxTooltip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "MacOSXTooltip(intf={}, visible={}, frame={}x{}+{}+{})",
            self.p_intf.name,
            self.m_p_window.visible,
            self.m_p_window.frame.width,
            self.m_p_window.frame.height,
            self.m_p_window.frame.x,
            self.m_p_window.frame.y
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_window_configuration_matches_upstream() {
        let tooltip = MacOSXTooltip::new(IntfThread::default());
        assert_eq!(MACOSX_TOOLTIP_HPP, "MACOSX_TOOLTIP_HPP");
        assert!(!tooltip.is_visible());
        assert_eq!(tooltip.window().frame, NsRect::new(0, 0, 1, 1));
        assert!(tooltip.window().borderless);
        assert!(tooltip.window().buffered_backing);
        assert!(!tooltip.window().opaque);
        assert_eq!(tooltip.window().window_level, NS_POPUP_MENU_WINDOW_LEVEL);
        assert!(tooltip.window().ignores_mouse_events);
        assert!(tooltip.window().has_shadow);
        assert_eq!(
            tooltip.window().background_rgba,
            [
                TOOLTIP_BACKGROUND_WHITE,
                TOOLTIP_BACKGROUND_WHITE,
                TOOLTIP_BACKGROUND_WHITE,
                TOOLTIP_BACKGROUND_ALPHA
            ]
        );
    }

    #[test]
    fn show_and_hide_update_frame_image_and_visibility() {
        let intf = IntfThread::new(42, 900);
        let mut tooltip = MacOSXTooltip::try_new(intf).expect("valid intf");
        let graphics = TooltipGraphics::new(120, 24, vec![0xAA; 16]);

        let trait_obj: &mut dyn OsTooltip = &mut tooltip;
        trait_obj.show(40, 100, &graphics);

        assert!(tooltip.is_visible());
        assert_eq!(tooltip.window().frame, NsRect::new(40, 776, 120, 24));
        assert_eq!(tooltip.window().content_image_size, Some((120, 24)));
        assert_eq!(
            tooltip.window().content_image_bytes.as_deref(),
            Some(&[0xAA; 16][..])
        );

        let trait_obj: &mut dyn OsTooltip = &mut tooltip;
        trait_obj.hide();
        assert!(!tooltip.is_visible());
    }

    #[test]
    fn show_checked_rejects_negative_dimensions() {
        let mut tooltip = MacOSXTooltip::new(IntfThread::default());
        let invalid_graphics = TooltipGraphics::new(-10, 20, Vec::new());

        let err = tooltip
            .show_checked(12, 34, &invalid_graphics)
            .expect_err("negative width must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert!(!tooltip.is_visible());
    }

    #[test]
    fn try_new_validates_interface_handle_and_screen_height() {
        let null_intf = IntfThread::new(0, 1080);
        assert_eq!(MacOSXTooltip::try_new(null_intf), Err(VlcError::NoObj));

        let bad_screen = IntfThread::new(7, 0);
        assert!(matches!(
            MacOSXTooltip::try_new(bad_screen),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
