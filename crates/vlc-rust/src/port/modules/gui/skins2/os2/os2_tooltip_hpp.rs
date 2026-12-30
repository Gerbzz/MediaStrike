//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/os2/os2_tooltip.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/os2/os2_tooltip.hpp`
//! - Copyright (C) 2003, 2013 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>,
//!   Olivier Teulière <ipkiss@via.ecp.fr>,
//!   KO Myung-Hun <komh@chollian.net>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Declares `Os2Tooltip` (upstream `OS2Tooltip`), the OS/2 Presentation Manager
//! implementation of the skins2 `OsTooltip` (`OSTooltip`) interface managing a
//! frame window (`m_hWnd`) and its child client window (`m_hWndClient`).

use crate::prelude::*;
use std::fmt;

/// Upstream C++ header include-guard identifier (`OS2_TOOLTIP_HPP`).
pub const OS2_TOOLTIP_HPP: &str = "OS2_TOOLTIP_HPP";

/// Null OS/2 handle value (`NULLHANDLE`).
pub const NULLHANDLE: u32 = 0;

/// Standard OS/2 desktop window handle (`HWND_DESKTOP`).
pub const HWND_DESKTOP: u32 = 1;

/// Standard OS/2 top-of-Z-order handle (`HWND_TOP`).
pub const HWND_TOP: u32 = 3;

/// Default window class registered for OS/2 skins2 windows.
pub const SKIN_WINDOW_CLASS: &str = "SkinWindowClass";

/// Default window title used when creating the tooltip window.
pub const TOOLTIP_WINDOW_TITLE: &str = "tooltip";

/// OS/2 module handle (`HMODULE`).
pub type Hmodule = u32;

/// Upstream OS/2 type alias matching `HMODULE`.
#[allow(non_camel_case_types)]
pub type HMODULE = Hmodule;

/// OS/2 Presentation Manager window handle (`HWND`).
pub type Hwnd = u32;

/// Upstream OS/2 type alias matching `HWND`.
#[allow(non_camel_case_types)]
pub type HWND = Hwnd;

/// OS/2 Presentation Manager rectangle (`RECTL`, bottom-left coordinate origin).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct Os2Rectl {
    pub x_left: i32,
    pub y_bottom: i32,
    pub x_right: i32,
    pub y_top: i32,
}

/// Upstream OS/2 type alias matching `RECTL`.
#[allow(non_camel_case_types)]
pub type RECTL = Os2Rectl;

impl Os2Rectl {
    /// Creates a new OS/2 rectangle from `(x_left, y_bottom, x_right, y_top)`.
    pub const fn new(x_left: i32, y_bottom: i32, x_right: i32, y_top: i32) -> Self {
        Self {
            x_left,
            y_bottom,
            x_right,
            y_top,
        }
    }

    /// Creates a rectangle from bottom-left `(x, y)` and size `(width, height)`.
    pub const fn from_origin_size(x: i32, y_bottom: i32, width: i32, height: i32) -> Self {
        Self {
            x_left: x,
            y_bottom,
            x_right: x.saturating_add(width),
            y_top: y_bottom.saturating_add(height),
        }
    }

    /// Returns the rectangle width (`x_right - x_left`).
    pub const fn width(&self) -> i32 {
        self.x_right.saturating_sub(self.x_left)
    }

    /// Returns the rectangle height (`y_top - y_bottom`).
    pub const fn height(&self) -> i32 {
        self.y_top.saturating_sub(self.y_bottom)
    }
}

/// Pure-Rust representation of `intf_thread_t` context required by `SkinObject`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntfThread {
    /// Non-zero interface thread identifier (`0` represents a null pointer).
    pub thread_id: u64,
    /// Logical display name of the interface instance.
    pub name: String,
    /// Parent desktop/screen height (`rclParent.yTop`) for bottom-left Y inversion.
    pub parent_y_top: i32,
    /// Creation timestamp in VLC ticks.
    pub created_at: VlcTick,
}

impl Default for IntfThread {
    fn default() -> Self {
        Self {
            thread_id: 1,
            name: String::from("skins2-os2"),
            parent_y_top: 1080,
            created_at: VLC_TICK_0,
        }
    }
}

impl IntfThread {
    /// Creates a new interface thread descriptor with the given ID and parent height.
    pub fn new(thread_id: u64, parent_y_top: i32) -> Self {
        Self {
            thread_id,
            name: String::from("skins2-os2"),
            parent_y_top,
            created_at: VLC_TICK_0,
        }
    }
}

/// Pure-Rust equivalent of skins2 `OSGraphics` consumed by `OSTooltip::show`.
pub trait OsGraphics {
    /// Width of the rendered tooltip graphic in pixels.
    fn width(&self) -> i32;

    /// Height of the rendered tooltip graphic in pixels.
    fn height(&self) -> i32;

    /// Source presentation space handle (`HPS`) equivalent for blitting.
    fn ps_handle(&self) -> u32 {
        1
    }

    /// Optional raw pixel payload for the rendered graphic.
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
    ps_handle: u32,
    pixels: Vec<u8>,
}

impl TooltipGraphics {
    /// Creates a new graphics surface with the given dimensions and pixel buffer.
    pub fn new(width: i32, height: i32, pixels: Vec<u8>) -> Self {
        Self {
            width,
            height,
            ps_handle: 1,
            pixels,
        }
    }

    /// Creates a new graphics surface with an explicit presentation space handle.
    pub fn with_ps_handle(width: i32, height: i32, ps_handle: u32, pixels: Vec<u8>) -> Self {
        Self {
            width,
            height,
            ps_handle,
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

    fn ps_handle(&self) -> u32 {
        self.ps_handle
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

/// Upstream type alias matching `OSTooltip`.
#[allow(non_camel_case_types)]
pub type OSTooltip = dyn OsTooltip;

/// Pure-Rust state tracking the OS/2 PM tooltip window created for `OS2Tooltip`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Os2WindowState {
    pub class_name: String,
    pub title: String,
    pub h_inst: Hmodule,
    pub h_parent_window: Hwnd,
    pub rect: Os2Rectl,
    pub z_order_top: bool,
    pub disabled: bool,
    pub visible: bool,
    pub last_source_ps: Option<u32>,
    pub content_image_bytes: Option<Vec<u8>>,
}

impl Os2WindowState {
    fn new(h_inst: Hmodule, h_parent_window: Hwnd) -> Self {
        Self {
            class_name: String::from(SKIN_WINDOW_CLASS),
            title: String::from(TOOLTIP_WINDOW_TITLE),
            h_inst,
            h_parent_window,
            rect: Os2Rectl::default(),
            z_order_top: false,
            disabled: true,
            visible: false,
            last_source_ps: None,
            content_image_bytes: None,
        }
    }
}

/// OS/2 Presentation Manager implementation of [`OsTooltip`] (`OS2Tooltip`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Os2Tooltip {
    p_intf: IntfThread,
    /// Window ID (`HWND m_hWnd`).
    m_h_wnd: Hwnd,
    /// Client window ID (`HWND m_hWndClient`).
    m_h_wnd_client: Hwnd,
    /// Tracked OS/2 PM window state.
    window_state: Os2WindowState,
}

/// Upstream class name alias (`OS2Tooltip`).
#[allow(non_camel_case_types)]
pub type OS2Tooltip = Os2Tooltip;

impl Os2Tooltip {
    /// Derives deterministic non-zero frame and client window IDs from `(thread_id, h_inst, h_parent_window)`.
    fn allocate_window_handles(thread_id: u64, h_inst: Hmodule, h_parent_window: Hwnd) -> (Hwnd, Hwnd) {
        let seed = ((thread_id as u32) ^ h_inst.rotate_left(7) ^ h_parent_window.rotate_left(13))
            | 0x0001_0000;
        let frame_hwnd = if seed == NULLHANDLE || seed == HWND_DESKTOP {
            0x0001_0002
        } else {
            seed
        };
        let client_hwnd = frame_hwnd.wrapping_add(1).max(2);
        (frame_hwnd, client_hwnd)
    }

    /// Converts top-left skins2 `(top, height)` coordinates into OS/2 PM bottom-left `yBottom`.
    ///
    /// Mirrors `(rclParent.yTop - 1) - (top + height - 1)`.
    pub const fn invert_y_to_pm_bottom(parent_y_top: i32, top: i32, height: i32) -> i32 {
        parent_y_top
            .saturating_sub(1)
            .saturating_sub(top.saturating_add(height).saturating_sub(1))
    }

    /// Constructs a new `OS2Tooltip` (`OS2Tooltip::OS2Tooltip(intf_thread_t *pIntf, HMODULE hInst, HWND hParentWindow)`).
    pub fn new(intf: IntfThread, h_inst: Hmodule, h_parent_window: Hwnd) -> Self {
        let (m_h_wnd, m_h_wnd_client) =
            Self::allocate_window_handles(intf.thread_id, h_inst, h_parent_window);
        Self {
            p_intf: intf,
            m_h_wnd,
            m_h_wnd_client,
            window_state: Os2WindowState::new(h_inst, h_parent_window),
        }
    }

    /// Fallible constructor validating interface handle and parent window parameters.
    pub fn try_new(intf: IntfThread, h_inst: Hmodule, h_parent_window: Hwnd) -> VlcResult<Self> {
        if intf.thread_id == 0 {
            return Err(VlcError::NoObj);
        }
        if intf.parent_y_top <= 0 {
            return Err(VlcError::InvalidArg(String::from(
                "parent_y_top must be positive",
            )));
        }
        if h_parent_window == NULLHANDLE {
            return Err(VlcError::InvalidArg(String::from(
                "h_parent_window must be a valid non-null HWND",
            )));
        }
        Ok(Self::new(intf, h_inst, h_parent_window))
    }

    /// Returns a reference to the underlying interface thread descriptor (`getIntf()`).
    pub fn intf(&self) -> &IntfThread {
        &self.p_intf
    }

    /// Returns the frame window handle (`m_hWnd`).
    pub fn hwnd(&self) -> Hwnd {
        self.m_h_wnd
    }

    /// Returns the client window handle (`m_hWndClient`).
    pub fn hwnd_client(&self) -> Hwnd {
        self.m_h_wnd_client
    }

    /// Returns whether the tooltip window is currently visible.
    pub fn is_visible(&self) -> bool {
        self.window_state.visible
    }

    /// Returns the current OS/2 window rectangle (`RECTL`).
    pub fn window_rect(&self) -> Os2Rectl {
        self.window_state.rect
    }

    /// Returns the full tracked OS/2 window state.
    pub fn window_state(&self) -> &Os2WindowState {
        &self.window_state
    }

    /// Updates window geometry, blitted source presentation space, and visibility.
    fn apply_show(&mut self, left: i32, top: i32, width: i32, height: i32, text: &dyn OsGraphics) {
        if self.m_h_wnd == NULLHANDLE {
            return;
        }
        let bottom = Self::invert_y_to_pm_bottom(self.p_intf.parent_y_top, top, height);
        self.window_state.rect = Os2Rectl::from_origin_size(left, bottom, width, height);
        self.window_state.z_order_top = true;
        self.window_state.visible = true;
        self.window_state.last_source_ps = Some(text.ps_handle());
        self.window_state.content_image_bytes = text.image_data().map(|bytes| bytes.to_vec());
    }

    /// Validates `text` dimensions and active `m_hWnd`, then shows the tooltip at `(left, top)`.
    pub fn show_checked(&mut self, left: i32, top: i32, text: &dyn OsGraphics) -> VlcResult<()> {
        if self.m_h_wnd == NULLHANDLE {
            return Err(VlcError::NoObj);
        }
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

    /// Shows the tooltip (`OS2Tooltip::show`).
    pub fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics) {
        let width = text.width().max(0);
        let height = text.height().max(0);
        self.apply_show(left, top, width, height, text);
    }

    /// Hides the tooltip (`OS2Tooltip::hide`).
    pub fn hide(&mut self) {
        self.window_state.visible = false;
    }

    /// Destroys the tooltip windows (`WinDestroyWindow(m_hWnd)`).
    pub fn destroy(&mut self) {
        self.window_state.visible = false;
        self.window_state.z_order_top = false;
        self.m_h_wnd = NULLHANDLE;
        self.m_h_wnd_client = NULLHANDLE;
    }
}

impl OsTooltip for Os2Tooltip {
    fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics) {
        Os2Tooltip::show(self, left, top, text);
    }

    fn hide(&mut self) {
        Os2Tooltip::hide(self);
    }
}

impl Drop for Os2Tooltip {
    /// Mirrors `OS2Tooltip::~OS2Tooltip()` by destroying `m_hWnd` if non-null.
    fn drop(&mut self) {
        if self.m_h_wnd != NULLHANDLE {
            self.destroy();
        }
    }
}

impl fmt::Display for Os2Tooltip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "OS2Tooltip(intf={}, hwnd=0x{:08x}, client=0x{:08x}, visible={}, rect={}x{}+{}+{})",
            self.p_intf.name,
            self.m_h_wnd,
            self.m_h_wnd_client,
            self.window_state.visible,
            self.window_state.rect.width(),
            self.window_state.rect.height(),
            self.window_state.rect.x_left,
            self.window_state.rect.y_bottom
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_initializes_handles_and_window_state() {
        let tooltip = OS2Tooltip::new(IntfThread::default(), 0x1234, HWND_DESKTOP);
        assert_eq!(OS2_TOOLTIP_HPP, "OS2_TOOLTIP_HPP");
        assert_ne!(tooltip.hwnd(), NULLHANDLE);
        assert_ne!(tooltip.hwnd_client(), NULLHANDLE);
        assert_ne!(tooltip.hwnd(), tooltip.hwnd_client());
        assert!(!tooltip.is_visible());
        assert_eq!(tooltip.window_state().class_name, SKIN_WINDOW_CLASS);
        assert_eq!(tooltip.window_state().title, TOOLTIP_WINDOW_TITLE);
        assert_eq!(tooltip.window_state().h_inst, 0x1234);
        assert_eq!(tooltip.window_state().h_parent_window, HWND_DESKTOP);
        assert!(tooltip.window_state().disabled);
    }

    #[test]
    fn show_and_hide_invert_y_and_update_visibility() {
        let intf = IntfThread::new(7, 900);
        let mut tooltip = OS2Tooltip::try_new(intf, 0x42, HWND_DESKTOP).expect("valid args");
        let graphics = TooltipGraphics::with_ps_handle(140, 28, 99, vec![0x5A; 12]);

        let trait_obj: &mut OSTooltip = &mut tooltip;
        trait_obj.show(40, 100, &graphics);

        assert!(tooltip.is_visible());
        assert!(tooltip.window_state().z_order_top);
        assert_eq!(tooltip.window_state().last_source_ps, Some(99));
        // (900 - 1) - (100 + 28 - 1) = 899 - 127 = 772
        assert_eq!(tooltip.window_rect(), Os2Rectl::new(40, 772, 180, 800));
        assert_eq!(
            tooltip.window_state().content_image_bytes.as_deref(),
            Some(&[0x5A; 12][..])
        );

        let trait_obj: &mut OSTooltip = &mut tooltip;
        trait_obj.hide();
        assert!(!tooltip.is_visible());
    }

    #[test]
    fn show_checked_rejects_negative_dimensions_and_destroyed_handle() {
        let mut tooltip = Os2Tooltip::new(IntfThread::default(), 1, HWND_DESKTOP);
        let bad_gfx = TooltipGraphics::new(-5, 20, Vec::new());

        let err = tooltip
            .show_checked(10, 10, &bad_gfx)
            .expect_err("negative width must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert!(!tooltip.is_visible());

        tooltip.destroy();
        assert_eq!(tooltip.hwnd(), NULLHANDLE);
        assert_eq!(tooltip.hwnd_client(), NULLHANDLE);
        let good_gfx = TooltipGraphics::new(50, 16, Vec::new());
        assert_eq!(tooltip.show_checked(10, 10, &good_gfx), Err(VlcError::NoObj));
    }

    #[test]
    fn try_new_validates_intf_parent_height_and_parent_hwnd() {
        assert_eq!(
            Os2Tooltip::try_new(IntfThread::new(0, 1080), 1, HWND_DESKTOP),
            Err(VlcError::NoObj)
        );
        assert!(matches!(
            Os2Tooltip::try_new(IntfThread::new(1, 0), 1, HWND_DESKTOP),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            Os2Tooltip::try_new(IntfThread::new(1, 1080), 1, NULLHANDLE),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
