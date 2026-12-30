//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/mainctx_win32.cpp`
//! (and its paired declarations in `modules/gui/qt/maininterface/mainctx_win32.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/maininterface/mainctx_win32.cpp`
//! - Copyright (C) 2006-2010 VideoLAN and AUTHORS
//! - Authors: Jean-Baptiste Kempf, Hugo Beauzée-Luyssen
//! - License: GPL-2.0-or-later (VLC upstream provenance: LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! This module provides a 100% safe, self-contained pure-Rust implementation of:
//! - Win32 `WM_APPCOMMAND` / `WM_NC*` / `WM_NCLBUTTON*` / `WM_NCHITTEST` constants and `LPARAM` decoders
//! - `CSDWin32EventHandler`: client-side decoration frame calculation, non-client hit testing,
//!   hover/press tracking, and DWM frame margin updates
//! - `WinTaskbarWidget`: Windows 7+ taskbar thumbbar button creation, state updates, and command routing
//! - `MainCtxWin32`: Win32 preference reload (`qt-disable-volume-keys`), CSD capability queries,
//!   and `WS_EX_NOREDIRECTIONBITMAP` redirection-surface handling
//! - `InterfaceWindowHandlerWin32`: Z-order visibility toggling, Aero-Snap / tiled placement detection,
//!   and `WM_APPCOMMAND` media key dispatch.

#![allow(dead_code)]

use crate::prelude::*;

/// Win32 `WM_SHOWWINDOW` message identifier.
pub const WM_SHOWWINDOW: u32 = 0x0018;
/// Win32 `WM_NCCALCSIZE` message identifier.
pub const WM_NCCALCSIZE: u32 = 0x0083;
/// Win32 `WM_NCHITTEST` message identifier.
pub const WM_NCHITTEST: u32 = 0x0084;
/// Win32 `WM_NCMOUSEMOVE` message identifier.
pub const WM_NCMOUSEMOVE: u32 = 0x00A0;
/// Win32 `WM_NCLBUTTONDOWN` message identifier.
pub const WM_NCLBUTTONDOWN: u32 = 0x00A1;
/// Win32 `WM_NCLBUTTONUP` message identifier.
pub const WM_NCLBUTTONUP: u32 = 0x00A2;
/// Undocumented Vista+ non-client caption draw message blocked by CSD.
pub const WM_NCUAHDRAWCAPTION: u32 = 0x00AE;
/// Undocumented Vista+ non-client frame draw message blocked by CSD.
pub const WM_NCUAHDRAWFRAME: u32 = 0x00AF;
/// Win32 `WM_COMMAND` message identifier.
pub const WM_COMMAND: u32 = 0x0111;
/// Win32 `WM_NCMOUSELEAVE` message identifier.
pub const WM_NCMOUSELEAVE: u32 = 0x02A2;
/// Win32 `WM_MOUSELEAVE` message identifier.
pub const WM_MOUSELEAVE: u32 = 0x02A3;
/// Win32 `WM_APPCOMMAND` message identifier.
pub const WM_APPCOMMAND: u32 = 0x0319;

/// `WVR_HREDRAW | WVR_VREDRAW` returned by `WM_NCCALCSIZE` when no non-client adjustment was made.
pub const WVR_REDRAW: isize = 0x0300;

/// Win32 `WM_NCHITTEST` codes handled by CSD.
pub const HTMINBUTTON: isize = 8;
pub const HTMAXBUTTON: isize = 9;
pub const HTTOP: isize = 12;
pub const HTTOPLEFT: isize = 13;
pub const HTTOPRIGHT: isize = 14;
pub const HTCLOSE: isize = 20;

/// Win32 `TrackMouseEvent` flags.
pub const TME_LEAVE: u32 = 0x0000_0002;
pub const TME_NONCLIENT: u32 = 0x0000_0010;
pub const HOVER_DEFAULT: u32 = 0xFFFF_FFFF;

/// Win32 window style / placement / Z-order constants.
pub const WS_EX_TOPMOST: u32 = 0x0000_0008;
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
pub const WS_EX_NOREDIRECTIONBITMAP: u32 = 0x0020_0000;
pub const SW_SHOWNORMAL: i32 = 1;

/// `SetWindowPos` flags used when updating CSD frame settings.
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_FRAMECHANGED: u32 = 0x0020;
pub const SWP_NOCOPYBITS: u32 = 0x0100;
pub const SWP_NOOWNERZORDER: u32 = 0x0200;
pub const SWP_NOSENDCHANGING: u32 = 0x0400;
pub const SWP_NOREPOSITION: u32 = SWP_NOOWNERZORDER;

/// Taskbar thumbbar notification code (`HIWORD(wParam)` in `WM_COMMAND`).
pub const THBN_CLICKED: u16 = 0x1800;

/// `THUMBBUTTONMASK` bitflags.
pub const THB_BITMAP: u32 = 0x0001;
pub const THB_FLAGS: u32 = 0x0008;

/// `THUMBBUTTONFLAGS` values.
pub const THBF_ENABLED: u32 = 0x0000;
pub const THBF_DISABLED: u32 = 0x0001;

/// Windows `APPCOMMAND_*` constants from `mainctx_win32.cpp`.
pub const APPCOMMAND_VOLUME_MUTE: i16 = 8;
pub const APPCOMMAND_VOLUME_DOWN: i16 = 9;
pub const APPCOMMAND_VOLUME_UP: i16 = 10;
pub const APPCOMMAND_MEDIA_NEXTTRACK: i16 = 11;
pub const APPCOMMAND_MEDIA_PREVIOUSTRACK: i16 = 12;
pub const APPCOMMAND_MEDIA_STOP: i16 = 13;
pub const APPCOMMAND_MEDIA_PLAY_PAUSE: i16 = 14;
pub const APPCOMMAND_LAUNCH_MEDIA_SELECT: i16 = 16;
pub const APPCOMMAND_BASS_DOWN: i16 = 19;
pub const APPCOMMAND_BASS_BOOST: i16 = 20;
pub const APPCOMMAND_BASS_UP: i16 = 21;
pub const APPCOMMAND_TREBLE_DOWN: i16 = 22;
pub const APPCOMMAND_TREBLE_UP: i16 = 23;
pub const APPCOMMAND_MICROPHONE_VOLUME_MUTE: i16 = 24;
pub const APPCOMMAND_MICROPHONE_VOLUME_DOWN: i16 = 25;
pub const APPCOMMAND_MICROPHONE_VOLUME_UP: i16 = 26;
pub const APPCOMMAND_HELP: i16 = 27;
pub const APPCOMMAND_OPEN: i16 = 30;
pub const APPCOMMAND_DICTATE_OR_COMMAND_CONTROL_TOGGLE: i16 = 43;
pub const APPCOMMAND_MIC_ON_OFF_TOGGLE: i16 = 44;
pub const APPCOMMAND_MEDIA_PLAY: i16 = 46;
pub const APPCOMMAND_MEDIA_PAUSE: i16 = 47;
pub const APPCOMMAND_MEDIA_RECORD: i16 = 48;
pub const APPCOMMAND_MEDIA_FAST_FORWARD: i16 = 49;
pub const APPCOMMAND_MEDIA_REWIND: i16 = 50;
pub const APPCOMMAND_MEDIA_CHANNEL_UP: i16 = 51;
pub const APPCOMMAND_MEDIA_CHANNEL_DOWN: i16 = 52;

/// `FAPPCOMMAND_*` device flags and mask.
pub const FAPPCOMMAND_MOUSE: u16 = 0x8000;
pub const FAPPCOMMAND_KEY: u16 = 0x0000;
pub const FAPPCOMMAND_OEM: u16 = 0x1000;
pub const FAPPCOMMAND_MASK: u16 = 0xF000;

/// Environment variable controlling Qt's redirection surface creation on Win32.
pub const ENV_QT_QPA_DISABLE_REDIRECTION_SURFACE: &str = "QT_QPA_DISABLE_REDIRECTION_SURFACE";

/// Extracts the low 16 bits of an `LPARAM`/`WPARAM`.
#[inline]
pub const fn loword(val: usize) -> u16 {
    (val & 0xFFFF) as u16
}

/// Extracts the high 16 bits of a 32-bit `LPARAM`/`WPARAM`.
#[inline]
pub const fn hiword(val: usize) -> u16 {
    ((val >> 16) & 0xFFFF) as u16
}

/// Equivalent to `GET_APPCOMMAND_LPARAM(lParam)`.
#[inline]
pub const fn get_appcommand_lparam(l_param: isize) -> i16 {
    (hiword(l_param as usize) & !FAPPCOMMAND_MASK) as i16
}

/// Equivalent to `GET_DEVICE_LPARAM(lParam)`.
#[inline]
pub const fn get_device_lparam(l_param: isize) -> u16 {
    hiword(l_param as usize) & FAPPCOMMAND_MASK
}

/// Equivalent to `GET_MOUSEORKEY_LPARAM`.
#[inline]
pub const fn get_mouse_or_key_lparam(l_param: isize) -> u16 {
    get_device_lparam(l_param)
}

/// Equivalent to `GET_FLAGS_LPARAM(lParam)`.
#[inline]
pub const fn get_flags_lparam(l_param: isize) -> u16 {
    loword(l_param as usize)
}

/// Equivalent to `GET_KEYSTATE_LPARAM(lParam)`.
#[inline]
pub const fn get_keystate_lparam(l_param: isize) -> u16 {
    get_flags_lparam(l_param)
}

/// Equivalent to `GET_X_LPARAM(lParam)` with signed 16-bit sign extension.
#[inline]
pub const fn get_x_lparam(l_param: isize) -> i32 {
    (l_param as i16) as i32
}

/// Equivalent to `GET_Y_LPARAM(lParam)` with signed 16-bit sign extension.
#[inline]
pub const fn get_y_lparam(l_param: isize) -> i32 {
    ((l_param >> 16) as i16) as i32
}

/// 2D integer point (`POINT` / `QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Win32 integer rectangle (`RECT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Equivalent to Win32 `OffsetRect`.
    pub fn offset(&mut self, dx: i32, dy: i32) {
        self.left += dx;
        self.right += dx;
        self.top += dy;
        self.bottom += dy;
    }

    /// Returns `true` if `point` lies inside `[left, right) x [top, bottom)`.
    pub const fn contains(&self, point: Point) -> bool {
        point.x >= self.left && point.x < self.right && point.y >= self.top && point.y < self.bottom
    }
}

/// DWM margins (`MARGINS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Margins {
    pub cx_left_width: i32,
    pub cx_right_width: i32,
    pub cy_top_height: i32,
    pub cy_bottom_height: i32,
}

/// Abstracted Win32 window message (`MSG`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WinMsg {
    pub hwnd: u64,
    pub message: u32,
    pub w_param: usize,
    pub l_param: isize,
}

/// Captured `TRACKMOUSEEVENT` descriptor from `WM_NCMOUSEMOVE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TrackMouseEvent {
    pub cb_size: u32,
    pub dw_flags: u32,
    pub hwnd_track: u64,
    pub dw_hover_time: u32,
}

/// DPI-aware system metrics supplied to `CSDWin32EventHandler`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WinSystemMetrics {
    pub resize_border_width: i32,
    pub resize_border_height: i32,
    pub small_icon_cx: i32,
    pub small_icon_cy: i32,
}

impl Default for WinSystemMetrics {
    fn default() -> Self {
        Self {
            resize_border_width: 8,
            resize_border_height: 8,
            small_icon_cx: 16,
            small_icon_cy: 16,
        }
    }
}

/// Qt window state subset used by `CSDWin32EventHandler`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum WindowState {
    #[default]
    Normal,
    Minimized,
    Maximized,
    FullScreen,
}

/// Qt window visibility subset used by `InterfaceWindowHandlerWin32::toggleWindowVisibility`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum WindowVisibility {
    Hidden,
    #[default]
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
}

/// Client-side decoration button kind (`CSDButton::ButtonType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CSDButtonType {
    Close,
    Minimize,
    MaximizeRestore,
}

/// State of an individual CSD button in `CSDButtonModel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CSDButton {
    pub button_type: CSDButtonType,
    pub rect: Rect,
    pub visible: bool,
    pub enabled: bool,
    pub show_hovered: bool,
    pub external_pressed: bool,
    pub external_press_count: u32,
    pub external_release_count: u32,
}

impl CSDButton {
    pub fn new(button_type: CSDButtonType, rect: Rect) -> Self {
        Self {
            button_type,
            rect,
            visible: true,
            enabled: true,
            show_hovered: false,
            external_pressed: false,
            external_press_count: 0,
            external_release_count: 0,
        }
    }

    pub fn set_show_hovered(&mut self, hovered: bool) {
        self.show_hovered = hovered;
    }

    pub fn external_press(&mut self) {
        self.external_pressed = true;
        self.external_press_count = self.external_press_count.saturating_add(1);
    }

    pub fn external_release(&mut self) {
        self.external_pressed = false;
        self.external_release_count = self.external_release_count.saturating_add(1);
    }

    pub fn unset_external_pressed(&mut self) {
        self.external_pressed = false;
    }
}

/// Collection of registered CSD titlebar buttons (`CSDButtonModel`).
#[derive(Debug, Clone, Default)]
pub struct CSDButtonModel {
    pub buttons: Vec<CSDButton>,
}

impl CSDButtonModel {
    pub fn new(buttons: Vec<CSDButton>) -> Self {
        Self { buttons }
    }

    /// Hit-tests visible and enabled buttons against a logical Qt point.
    pub fn button_at(&self, qt_point: Point) -> Option<&CSDButton> {
        self.buttons
            .iter()
            .find(|b| b.visible && b.enabled && b.rect.contains(qt_point))
    }
}

/// Native Win32 event handler for client-side decorations (`CSDWin32EventHandler`).
#[derive(Debug, Clone)]
pub struct CSDWin32EventHandler {
    pub use_client_side_decoration: bool,
    pub platform_handles_resize: bool,
    pub tracking_mouse: bool,
    pub window_hwnd: u64,
    pub frameless_window_hint: bool,
    pub window_state: WindowState,
    pub is_zoomed: bool,
    pub window_fullscreen_prop: i32,
    pub window_width: i32,
    pub device_pixel_ratio: f64,
    pub intf_scale_factor: f64,
    pub app_is_dying: bool,
    pub button_model: CSDButtonModel,
    pub last_dwm_margins: Option<Margins>,
    pub frame_changed_count: u32,
    pub last_track_mouse_event: Option<TrackMouseEvent>,
}

impl CSDWin32EventHandler {
    /// Mirrors `CSDWin32EventHandler` construction: clears `FramelessWindowHint` and
    /// applies initial CSD frame settings.
    pub fn new(
        use_client_side_decoration: bool,
        platform_handles_resize: bool,
        window_hwnd: u64,
        window_width: i32,
        device_pixel_ratio: f64,
        intf_scale_factor: f64,
        button_model: CSDButtonModel,
    ) -> Self {
        let mut handler = Self {
            use_client_side_decoration,
            platform_handles_resize,
            tracking_mouse: false,
            window_hwnd,
            frameless_window_hint: false,
            window_state: WindowState::Normal,
            is_zoomed: false,
            window_fullscreen_prop: 0,
            window_width,
            device_pixel_ratio: if device_pixel_ratio > 0.0 {
                device_pixel_ratio
            } else {
                1.0
            },
            intf_scale_factor: if intf_scale_factor > 0.0 {
                intf_scale_factor
            } else {
                1.0
            },
            app_is_dying: false,
            button_model,
            last_dwm_margins: None,
            frame_changed_count: 0,
            last_track_mouse_event: None,
        };
        handler.update_csd_settings();
        handler
    }

    /// Updates `use_client_side_decoration` and refreshes the DWM / `SWP_FRAMECHANGED` state.
    pub fn set_use_client_side_decoration(&mut self, use_csd: bool) {
        self.use_client_side_decoration = use_csd;
        self.update_csd_settings();
    }

    /// Mirrors `CSDWin32EventHandler::updateClientFrame()`.
    pub fn update_client_frame(&mut self) {
        if self.platform_handles_resize || self.window_hwnd == 0 {
            return;
        }
        let margin = Margins {
            cx_left_width: if self.use_client_side_decoration { 1 } else { 0 },
            cx_right_width: 0,
            cy_top_height: 0,
            cy_bottom_height: 0,
        };
        self.last_dwm_margins = Some(margin);
    }

    /// Mirrors `CSDWin32EventHandler::updateCSDSettings()`.
    pub fn update_csd_settings(&mut self) {
        if self.window_hwnd == 0 {
            return;
        }
        self.update_client_frame();
        self.frame_changed_count = self.frame_changed_count.saturating_add(1);
    }

    /// Maps screen coordinates from `msg.l_param` into client coordinates and hit-tests CSD buttons.
    pub fn button_at_msg_point(
        &self,
        msg: &WinMsg,
        screen_to_client_offset: Point,
    ) -> Option<&CSDButton> {
        let client_x = get_x_lparam(msg.l_param) + screen_to_client_offset.x;
        let client_y = get_y_lparam(msg.l_param) + screen_to_client_offset.y;
        let scale = self.device_pixel_ratio;
        let qt_point = Point::new((client_x as f64 / scale) as i32, (client_y as f64 / scale) as i32);
        self.button_model.button_at(qt_point)
    }

    fn hover_exclusive(&mut self, button_type: CSDButtonType) {
        if self.app_is_dying {
            return;
        }
        for button in &mut self.button_model.buttons {
            button.set_show_hovered(button.button_type == button_type);
        }
    }

    fn handle_button_action_exclusive(&mut self, button_type: CSDButtonType, pressed: bool) {
        if self.app_is_dying {
            return;
        }
        for button in &mut self.button_model.buttons {
            if pressed {
                if button.button_type == button_type {
                    button.external_press();
                }
            } else if button.button_type == button_type {
                button.external_release();
            } else {
                button.unset_external_pressed();
            }
        }
    }

    fn reset_pressed_state(&mut self) {
        if self.app_is_dying {
            return;
        }
        for button in &mut self.button_model.buttons {
            button.unset_external_pressed();
        }
    }

    fn set_all_unhovered(&mut self) {
        if self.app_is_dying {
            return;
        }
        for button in &mut self.button_model.buttons {
            button.set_show_hovered(false);
        }
    }

    /// Processes a Win32 message for the attached CSD window.
    ///
    /// Returns `(handled, result)` matching Qt's `nativeEventFilter(..., qintptr *result)`.
    pub fn native_event_filter(
        &mut self,
        msg: &WinMsg,
        client_rect: Option<&mut Rect>,
        screen_to_client_offset: Point,
        metrics: &WinSystemMetrics,
    ) -> (bool, isize) {
        if !self.use_client_side_decoration || msg.hwnd != self.window_hwnd {
            return (false, 0);
        }

        match msg.message {
            WM_SHOWWINDOW => {
                if msg.w_param != 0 {
                    self.update_client_frame();
                }
                (false, 0)
            }
            WM_NCCALCSIZE => {
                if msg.w_param == 0 {
                    return (true, 0);
                }

                let mut non_client_area_exists = false;
                if let Some(rect) = client_rect {
                    if self.is_zoomed && self.window_state != WindowState::FullScreen {
                        let rbh = metrics.resize_border_height;
                        rect.top += rbh;
                        rect.bottom -= rbh;

                        let rbw = metrics.resize_border_width;
                        rect.left += rbw;
                        rect.right -= rbw;
                        non_client_area_exists = true;
                    } else if self.platform_handles_resize && !self.is_zoomed {
                        if self.window_fullscreen_prop == 0 {
                            let resize_width = metrics.resize_border_width;
                            rect.left += resize_width;
                            rect.right -= resize_width;
                            rect.bottom -= metrics.resize_border_height;
                            non_client_area_exists = true;
                        }
                    }
                }

                (true, if non_client_area_exists { 0 } else { WVR_REDRAW })
            }
            WM_NCUAHDRAWCAPTION | WM_NCUAHDRAWFRAME => (true, 0),
            WM_NCHITTEST => {
                let point = Point::new(
                    get_x_lparam(msg.l_param) + screen_to_client_offset.x,
                    get_y_lparam(msg.l_param) + screen_to_client_offset.y,
                );

                if let Some(button_type) = self
                    .button_at_msg_point(msg, screen_to_client_offset)
                    .map(|b| b.button_type)
                {
                    let hit = match button_type {
                        CSDButtonType::Close => HTCLOSE,
                        CSDButtonType::Minimize => HTMINBUTTON,
                        CSDButtonType::MaximizeRestore => HTMAXBUTTON,
                    };
                    return (true, hit);
                }

                if !self.platform_handles_resize {
                    return (false, 0);
                }

                if !self.is_zoomed && self.window_state != WindowState::FullScreen {
                    let unscaled_resize_handle_size = metrics.resize_border_height;
                    let resize_handle_size = if self.intf_scale_factor < 1.0 {
                        let scaled =
                            (unscaled_resize_handle_size as f64 * self.intf_scale_factor) as i32;
                        scaled.max(2)
                    } else {
                        unscaled_resize_handle_size
                    };

                    if point.y >= 0 && point.y <= resize_handle_size {
                        let window_width = self.window_width as f64 * self.device_pixel_ratio;
                        let px = point.x as f64;
                        let hit = if point.x >= -unscaled_resize_handle_size
                            && point.x <= resize_handle_size
                        {
                            HTTOPLEFT
                        } else if px >= window_width - resize_handle_size as f64
                            && px <= window_width + unscaled_resize_handle_size as f64
                        {
                            HTTOPRIGHT
                        } else if point.x > resize_handle_size
                            && px < window_width - resize_handle_size as f64
                        {
                            HTTOP
                        } else {
                            return (false, 0);
                        };
                        return (true, hit);
                    }
                }

                (false, 0)
            }
            WM_NCMOUSEMOVE => {
                let hit = msg.w_param as isize;
                match hit {
                    HTCLOSE => self.hover_exclusive(CSDButtonType::Close),
                    HTMINBUTTON => self.hover_exclusive(CSDButtonType::Minimize),
                    HTMAXBUTTON => self.hover_exclusive(CSDButtonType::MaximizeRestore),
                    _ => self.set_all_unhovered(),
                }

                let on_system_button = matches!(hit, HTCLOSE | HTMINBUTTON | HTMAXBUTTON);
                if !self.tracking_mouse && on_system_button {
                    self.last_track_mouse_event = Some(TrackMouseEvent {
                        cb_size: 24,
                        dw_flags: TME_LEAVE | TME_NONCLIENT,
                        hwnd_track: msg.hwnd,
                        dw_hover_time: HOVER_DEFAULT,
                    });
                    self.tracking_mouse = true;
                }

                (false, 0)
            }
            WM_NCLBUTTONUP | WM_NCLBUTTONDOWN => {
                let hit = msg.w_param as isize;
                let button_type = match hit {
                    HTCLOSE => CSDButtonType::Close,
                    HTMINBUTTON => CSDButtonType::Minimize,
                    HTMAXBUTTON => CSDButtonType::MaximizeRestore,
                    _ => {
                        self.reset_pressed_state();
                        return (false, 0);
                    }
                };

                if msg.message == WM_NCLBUTTONDOWN {
                    self.handle_button_action_exclusive(button_type, true);
                    return (true, 0);
                }

                let release_matches = self
                    .button_at_msg_point(msg, screen_to_client_offset)
                    .is_some_and(|b| b.button_type == button_type);
                if release_matches {
                    self.handle_button_action_exclusive(button_type, false);
                } else {
                    self.reset_pressed_state();
                }

                (true, 0)
            }
            WM_NCMOUSELEAVE | WM_MOUSELEAVE => {
                self.tracking_mouse = false;
                self.set_all_unhovered();
                (false, 0)
            }
            _ => (false, 0),
        }
    }
}

/// Bitmap format enum matching `HBitmapFormat` in `mainctx_win32.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum HBitmapFormat {
    NoAlpha = 0,
    PremultipliedAlpha = 1,
    Alpha = 2,
}

/// `PlayerController::PlayingState` subset used by `WinTaskbarWidget`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PlayingState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Win32 `THUMBBUTTON` descriptor.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ThumbButton {
    pub dw_mask: u32,
    pub i_id: u32,
    pub i_bitmap: u32,
    pub dw_flags: u32,
}

/// Commands emitted when taskbar thumbbar buttons are clicked.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TaskbarButtonCommand {
    Prev,
    TogglePlayPause,
    Next,
}

/// Pure-Rust state machine for `WinTaskbarWidget`.
#[derive(Debug, Clone)]
pub struct WinTaskbarWidget {
    pub window_hwnd: u64,
    pub taskbar_wmsg: u32,
    pub himl_created: bool,
    pub taskbar_list_initialized: bool,
    pub buttons: [ThumbButton; 3],
    pub thumbnail_clip_cleared: bool,
    pub has_prev: bool,
    pub has_next: bool,
    pub playlist_count: usize,
    pub playing_state: PlayingState,
    pub has_video_output: bool,
    pub emitted_commands: Vec<TaskbarButtonCommand>,
}

impl WinTaskbarWidget {
    pub fn new(window_hwnd: u64, taskbar_wmsg: u32) -> Self {
        Self {
            window_hwnd,
            taskbar_wmsg,
            himl_created: false,
            taskbar_list_initialized: false,
            buttons: [ThumbButton::default(); 3],
            thumbnail_clip_cleared: false,
            has_prev: false,
            has_next: false,
            playlist_count: 0,
            playing_state: PlayingState::Stopped,
            has_video_output: false,
            emitted_commands: Vec::new(),
        }
    }

    /// Mirrors `WinTaskbarWidget::createTaskBarButtons()`.
    pub fn create_taskbar_buttons(&mut self) -> VlcResult<()> {
        if self.window_hwnd == 0 {
            return Ok(());
        }

        self.taskbar_list_initialized = true;
        self.himl_created = true;

        let dw_mask = THB_BITMAP | THB_FLAGS;
        self.buttons[0] = ThumbButton {
            dw_mask,
            i_id: 0,
            i_bitmap: 0,
            dw_flags: if self.has_prev { THBF_ENABLED } else { THBF_DISABLED },
        };
        self.buttons[1] = ThumbButton {
            dw_mask,
            i_id: 1,
            i_bitmap: 2,
            dw_flags: if self.playlist_count > 0 {
                THBF_ENABLED
            } else {
                THBF_DISABLED
            },
        };
        self.buttons[2] = ThumbButton {
            dw_mask,
            i_id: 2,
            i_bitmap: 3,
            dw_flags: if self.has_next { THBF_ENABLED } else { THBF_DISABLED },
        };

        if self.playing_state == PlayingState::Playing {
            self.change_thumbbar_buttons();
        }

        Ok(())
    }

    /// Mirrors `WinTaskbarWidget::playlistItemCountChanged(size_t)`.
    pub fn playlist_item_count_changed(&mut self, count: usize) {
        self.playlist_count = count;
        self.change_thumbbar_buttons();
    }

    /// Mirrors `WinTaskbarWidget::onVideoFullscreenChanged(bool fs)`.
    pub fn on_video_fullscreen_changed(&mut self, fs: bool) {
        if !fs {
            self.change_thumbbar_buttons();
        }
    }

    /// Mirrors `WinTaskbarWidget::changeThumbbarButtons()`.
    pub fn change_thumbbar_buttons(&mut self) {
        if !self.taskbar_list_initialized || self.window_hwnd == 0 {
            return;
        }

        let dw_mask = THB_BITMAP | THB_FLAGS;
        let play_pause_bitmap = match self.playing_state {
            PlayingState::Playing => 1,
            PlayingState::Started
            | PlayingState::Paused
            | PlayingState::Stopping
            | PlayingState::Stopped => 2,
        };

        self.buttons[0] = ThumbButton {
            dw_mask,
            i_id: 0,
            i_bitmap: 0,
            dw_flags: if self.has_prev { THBF_ENABLED } else { THBF_DISABLED },
        };
        self.buttons[1] = ThumbButton {
            dw_mask,
            i_id: 1,
            i_bitmap: play_pause_bitmap,
            dw_flags: THBF_ENABLED,
        };
        self.buttons[2] = ThumbButton {
            dw_mask,
            i_id: 2,
            i_bitmap: 3,
            dw_flags: if self.has_next { THBF_ENABLED } else { THBF_DISABLED },
        };

        if !self.has_video_output {
            self.thumbnail_clip_cleared = true;
        }
    }

    /// Mirrors `WinTaskbarWidget::nativeEventFilter(...)`.
    pub fn native_event_filter(&mut self, msg: &WinMsg) -> bool {
        if msg.hwnd != self.window_hwnd {
            return false;
        }

        if self.taskbar_wmsg != 0 && msg.message == self.taskbar_wmsg {
            let _ = self.create_taskbar_buttons();
        }

        if msg.message == WM_COMMAND && hiword(msg.w_param) == THBN_CLICKED {
            match loword(msg.w_param) {
                0 => self.emitted_commands.push(TaskbarButtonCommand::Prev),
                1 => self.emitted_commands.push(TaskbarButtonCommand::TogglePlayPause),
                2 => self.emitted_commands.push(TaskbarButtonCommand::Next),
                _ => {}
            }
        }

        false
    }
}

/// Compositor backend type referenced by `MainCtxWin32::createWindowWithoutRedirectionSurface`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum CompositorType {
    DirectCompositionCompositor,
    #[default]
    Other,
}

/// Window creation state for `MainCtxWin32::createWindowWithoutRedirectionSurfaceImpl`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct RedirectionSurfaceWindow {
    pub has_handle: bool,
    pub ex_style: u32,
    pub created_without_redirection: bool,
}

/// Pure-Rust representation of `MainCtxWin32`.
#[derive(Debug, Clone)]
pub struct MainCtxWin32 {
    pub disable_volume_keys: bool,
    pub compositor_type: CompositorType,
    pub is_windows_8_or_greater: bool,
    pub use_client_side_decoration: bool,
}

impl MainCtxWin32 {
    pub fn new(
        disable_volume_keys: bool,
        compositor_type: CompositorType,
        is_windows_8_or_greater: bool,
        use_client_side_decoration: bool,
    ) -> Self {
        Self {
            disable_volume_keys,
            compositor_type,
            is_windows_8_or_greater,
            use_client_side_decoration,
        }
    }

    /// Mirrors `MainCtxWin32::reloadPrefs()`. Returns `true` when `disableVolumeKeysChanged` fires.
    pub fn reload_prefs(&mut self, inherited_disable_volume_keys: bool) -> bool {
        if inherited_disable_volume_keys != self.disable_volume_keys {
            self.disable_volume_keys = inherited_disable_volume_keys;
            true
        } else {
            false
        }
    }

    pub const fn get_disable_volume_keys(&self) -> bool {
        self.disable_volume_keys
    }

    pub const fn platform_handles_shadows_with_csd(&self) -> bool {
        self.is_windows_8_or_greater
    }

    pub const fn platform_handles_resize_with_csd(&self) -> bool {
        self.is_windows_8_or_greater
    }

    /// Mirrors `MainCtxWin32::createWindowWithoutRedirectionSurfaceImpl(QWindow*)`.
    ///
    /// Note on `env_disable_redirection_surface`: in Qt,
    /// `!qEnvironmentVariableIsEmpty(name) && !qEnvironmentVariableIntValue(name)` is `true`
    /// only when the environment variable is non-empty and parses as `0` (meaning a redirection
    /// surface is explicitly wanted).
    pub fn create_window_without_redirection_surface_impl(
        window: &mut RedirectionSurfaceWindow,
        env_disable_redirection_surface: Option<&str>,
    ) -> VlcResult<bool> {
        if window.has_handle {
            let already_has_no_redirection_bitmap =
                (window.ex_style & WS_EX_NOREDIRECTIONBITMAP) != 0;
            if !already_has_no_redirection_bitmap {
                return Err(VlcError::InvalidArg(
                    "window handle already created without WS_EX_NOREDIRECTIONBITMAP".into(),
                ));
            }
            return Ok(true);
        }

        let redirection_surface_is_explicitly_wanted = match env_disable_redirection_surface {
            Some(val) if !val.is_empty() => val.trim().parse::<i32>().unwrap_or(0) == 0,
            _ => false,
        };

        if redirection_surface_is_explicitly_wanted {
            return Ok(false);
        }

        window.has_handle = true;
        window.ex_style |= WS_EX_NOREDIRECTIONBITMAP;
        window.created_without_redirection = true;
        Ok(true)
    }

    /// Mirrors `MainCtxWin32::createWindowWithoutRedirectionSurface(QWindow*)`.
    pub fn create_window_without_redirection_surface(
        &self,
        window: &mut RedirectionSurfaceWindow,
        env_disable_redirection_surface: Option<&str>,
    ) -> VlcResult<bool> {
        if self.compositor_type != CompositorType::DirectCompositionCompositor {
            return Ok(false);
        }
        Self::create_window_without_redirection_surface_impl(window, env_disable_redirection_surface)
    }
}

/// Z-order neighbor metadata used by `InterfaceWindowHandlerWin32::toggle_window_visibility`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ZOrderWindow {
    pub hwnd: u64,
    pub visible: bool,
    pub ex_style: u32,
}

/// High-level visibility actions emitted by `InterfaceWindowHandlerWin32::toggle_window_visibility`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum WindowVisibilityAction {
    SetInterfaceShown,
    SetInterfaceMinimized,
    SetInterfaceHidden,
    RequestActivate,
}

/// Actions dispatched by `InterfaceWindowHandlerWin32::native_event_filter` for `WM_APPCOMMAND`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AppCommandAction {
    TogglePlayPause,
    Play,
    Pause,
    Prev,
    Next,
    Stop,
    ToggleRecord,
    VolumeDown,
    VolumeUp,
    ToggleMuted,
    Faster,
    Slower,
    MediaInfoDialog,
    SimpleOpenDialog,
}

/// Pure-Rust representation of `InterfaceWindowHandlerWin32`.
#[derive(Debug, Clone)]
pub struct InterfaceWindowHandlerWin32 {
    pub window_hwnd: u64,
    pub is_window_tiled: bool,
    pub disable_volume_keys: bool,
    pub csd_event_handler: Option<CSDWin32EventHandler>,
    pub fallback_csd_updated_count: u32,
}

impl InterfaceWindowHandlerWin32 {
    pub fn new(
        window_hwnd: u64,
        main_ctx: &MainCtxWin32,
        csd_event_handler: Option<CSDWin32EventHandler>,
    ) -> Self {
        Self {
            window_hwnd,
            is_window_tiled: false,
            disable_volume_keys: main_ctx.get_disable_volume_keys(),
            csd_event_handler,
            fallback_csd_updated_count: 0,
        }
    }

    /// Mirrors `InterfaceWindowHandlerWin32::toggleWindowVisibility(bool _requestActivate)`.
    ///
    /// `windows_above` represents `GetNextWindow(winId, GW_HWNDPREV)` ordered from immediately
    /// above the target window upward.
    pub fn toggle_window_visibility(
        &self,
        visibility: WindowVisibility,
        request_activate: bool,
        windows_above: &[ZOrderWindow],
    ) -> Vec<WindowVisibilityAction> {
        let mut actions = Vec::new();
        match visibility {
            WindowVisibility::Hidden => {
                actions.push(WindowVisibilityAction::SetInterfaceShown);
                if request_activate {
                    actions.push(WindowVisibilityAction::RequestActivate);
                }
            }
            WindowVisibility::Minimized => {
                actions.push(WindowVisibilityAction::SetInterfaceMinimized);
                if request_activate {
                    actions.push(WindowVisibilityAction::RequestActivate);
                }
            }
            _ => {
                if self.window_hwnd == 0 {
                    return actions;
                }
                let blocking = windows_above
                    .iter()
                    .find(|w| w.visible && (w.ex_style & WS_EX_NOACTIVATE) == 0);
                match blocking {
                    None => actions.push(WindowVisibilityAction::SetInterfaceHidden),
                    Some(w) if (w.ex_style & WS_EX_TOPMOST) != 0 => {
                        actions.push(WindowVisibilityAction::SetInterfaceHidden);
                    }
                    Some(_) => {
                        if request_activate {
                            actions.push(WindowVisibilityAction::RequestActivate);
                        }
                    }
                }
            }
        }
        actions
    }

    /// Mirrors the `QEvent::Resize` Aero-Snap / tiled placement detection in
    /// `InterfaceWindowHandlerWin32::eventFilter`.
    pub fn detect_window_tiled(
        &mut self,
        window_placement_show_cmd: i32,
        normal_position: Rect,
        monitor_rect: Rect,
        work_rect: Rect,
        mut window_rect: Rect,
    ) -> bool {
        self.is_window_tiled = false;
        if self.window_hwnd == 0 || window_placement_show_cmd != SW_SHOWNORMAL {
            return false;
        }

        window_rect.offset(
            monitor_rect.left - work_rect.left,
            monitor_rect.top - work_rect.top,
        );
        self.is_window_tiled = normal_position != window_rect;
        self.is_window_tiled
    }

    /// Mirrors `InterfaceWindowHandlerWin32::nativeEventFilter(...)` for `WM_APPCOMMAND`.
    ///
    /// Returns `(handled, result, action)`.
    pub fn native_event_filter(&self, msg: &WinMsg) -> (bool, isize, Option<AppCommandAction>) {
        if msg.message != WM_APPCOMMAND {
            return (false, 0, None);
        }

        let cmd = get_appcommand_lparam(msg.l_param);
        if self.disable_volume_keys
            && matches!(
                cmd,
                APPCOMMAND_VOLUME_DOWN | APPCOMMAND_VOLUME_UP | APPCOMMAND_VOLUME_MUTE
            )
        {
            return (false, 0, None);
        }

        let action = match cmd {
            APPCOMMAND_MEDIA_PLAY_PAUSE => Some(AppCommandAction::TogglePlayPause),
            APPCOMMAND_MEDIA_PLAY => Some(AppCommandAction::Play),
            APPCOMMAND_MEDIA_PAUSE => Some(AppCommandAction::Pause),
            APPCOMMAND_MEDIA_CHANNEL_DOWN | APPCOMMAND_MEDIA_PREVIOUSTRACK => {
                Some(AppCommandAction::Prev)
            }
            APPCOMMAND_MEDIA_CHANNEL_UP | APPCOMMAND_MEDIA_NEXTTRACK => {
                Some(AppCommandAction::Next)
            }
            APPCOMMAND_MEDIA_STOP => Some(AppCommandAction::Stop),
            APPCOMMAND_MEDIA_RECORD => Some(AppCommandAction::ToggleRecord),
            APPCOMMAND_VOLUME_DOWN => Some(AppCommandAction::VolumeDown),
            APPCOMMAND_VOLUME_UP => Some(AppCommandAction::VolumeUp),
            APPCOMMAND_VOLUME_MUTE => Some(AppCommandAction::ToggleMuted),
            APPCOMMAND_MEDIA_FAST_FORWARD => Some(AppCommandAction::Faster),
            APPCOMMAND_MEDIA_REWIND => Some(AppCommandAction::Slower),
            APPCOMMAND_HELP => Some(AppCommandAction::MediaInfoDialog),
            APPCOMMAND_OPEN => Some(AppCommandAction::SimpleOpenDialog),
            _ => None,
        };

        let handled = action.is_some();
        let result = if handled { 1 } else { 0 };
        (handled, result, action)
    }

    /// Mirrors `InterfaceWindowHandlerWin32::updateCSDWindowSettings()`.
    pub fn update_csd_window_settings(&mut self, use_client_side_decoration: bool) {
        if let Some(handler) = &mut self.csd_event_handler {
            handler.set_use_client_side_decoration(use_client_side_decoration);
        } else {
            self.fallback_csd_updated_count = self.fallback_csd_updated_count.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lparam_decoders_handle_appcommand_and_signed_coords() {
        let lparam = (((FAPPCOMMAND_MOUSE | (APPCOMMAND_MEDIA_PLAY_PAUSE as u16)) as usize) << 16)
            | 0x0004usize;
        assert_eq!(
            get_appcommand_lparam(lparam as isize),
            APPCOMMAND_MEDIA_PLAY_PAUSE
        );
        assert_eq!(get_device_lparam(lparam as isize), FAPPCOMMAND_MOUSE);
        assert_eq!(get_keystate_lparam(lparam as isize), 0x0004);

        let coord_lparam = (((-25i16 as u16) as u32) << 16) | ((-12i16 as u16) as u32);
        assert_eq!(get_x_lparam(coord_lparam as isize), -12);
        assert_eq!(get_y_lparam(coord_lparam as isize), -25);
    }

    #[test]
    fn csd_event_handler_handles_nccalcsize_nchittest_and_button_clicks() {
        let buttons = CSDButtonModel::new(vec![
            CSDButton::new(CSDButtonType::Minimize, Rect::new(880, 0, 920, 32)),
            CSDButton::new(CSDButtonType::MaximizeRestore, Rect::new(920, 0, 960, 32)),
            CSDButton::new(CSDButtonType::Close, Rect::new(960, 0, 1000, 32)),
        ]);
        let mut handler = CSDWin32EventHandler::new(true, true, 0x1001, 1000, 1.0, 1.0, buttons);
        let metrics = WinSystemMetrics::default();

        let mut rect = Rect::new(0, 0, 1000, 600);
        let calc_msg = WinMsg {
            hwnd: 0x1001,
            message: WM_NCCALCSIZE,
            w_param: 1,
            l_param: 0,
        };
        let (handled, res) =
            handler.native_event_filter(&calc_msg, Some(&mut rect), Point::default(), &metrics);
        assert!(handled);
        assert_eq!(res, 0);
        assert_eq!(rect, Rect::new(8, 0, 992, 592));

        // Top-right CSD close button hit-test + press/release cycle
        let close_lparam = ((10i32 as isize) << 16) | 970isize;
        let hit_msg = WinMsg {
            hwnd: 0x1001,
            message: WM_NCHITTEST,
            w_param: 0,
            l_param: close_lparam,
        };
        assert_eq!(
            handler.native_event_filter(&hit_msg, None, Point::default(), &metrics),
            (true, HTCLOSE)
        );

        let down_msg = WinMsg {
            hwnd: 0x1001,
            message: WM_NCLBUTTONDOWN,
            w_param: HTCLOSE as usize,
            l_param: close_lparam,
        };
        assert_eq!(
            handler.native_event_filter(&down_msg, None, Point::default(), &metrics),
            (true, 0)
        );
        assert!(handler.button_model.buttons[2].external_pressed);

        let up_msg = WinMsg {
            hwnd: 0x1001,
            message: WM_NCLBUTTONUP,
            w_param: HTCLOSE as usize,
            l_param: close_lparam,
        };
        assert_eq!(
            handler.native_event_filter(&up_msg, None, Point::default(), &metrics),
            (true, 0)
        );
        assert!(!handler.button_model.buttons[2].external_pressed);
        assert_eq!(handler.button_model.buttons[2].external_release_count, 1);
    }

    #[test]
    fn taskbar_widget_creates_updates_and_dispatches_thumbbar_commands() {
        let mut tb = WinTaskbarWidget::new(0x2002, 0xC123);
        tb.has_prev = true;
        tb.playlist_count = 3;
        tb.playing_state = PlayingState::Playing;

        tb.native_event_filter(&WinMsg {
            hwnd: 0x2002,
            message: 0xC123,
            w_param: 0,
            l_param: 0,
        });
        assert!(tb.taskbar_list_initialized);
        assert_eq!(tb.buttons[0].dw_flags, THBF_ENABLED);
        assert_eq!(tb.buttons[1].i_bitmap, 1);
        assert_eq!(tb.buttons[2].dw_flags, THBF_DISABLED);
        assert!(tb.thumbnail_clip_cleared);

        tb.native_event_filter(&WinMsg {
            hwnd: 0x2002,
            message: WM_COMMAND,
            w_param: ((THBN_CLICKED as usize) << 16) | 1usize,
            l_param: 0,
        });
        assert_eq!(tb.emitted_commands, vec![TaskbarButtonCommand::TogglePlayPause]);
    }

    #[test]
    fn mainctx_redirection_surface_respects_compositor_and_env_override() {
        let mut win = RedirectionSurfaceWindow::default();
        let mut ctx = MainCtxWin32::new(false, CompositorType::Other, true, true);
        assert!(!ctx
            .create_window_without_redirection_surface(&mut win, None)
            .unwrap());

        ctx.compositor_type = CompositorType::DirectCompositionCompositor;
        assert!(!ctx
            .create_window_without_redirection_surface(&mut win, Some("0"))
            .unwrap());
        assert!(!win.has_handle);

        assert!(ctx
            .create_window_without_redirection_surface(&mut win, None)
            .unwrap());
        assert!(win.has_handle);
        assert_ne!(win.ex_style & WS_EX_NOREDIRECTIONBITMAP, 0);
        assert!(ctx.reload_prefs(true));
        assert!(ctx.get_disable_volume_keys());
    }

    #[test]
    fn interface_window_handler_zorder_tiling_and_appcommands() {
        let ctx = MainCtxWin32::new(true, CompositorType::DirectCompositionCompositor, true, true);
        let mut handler = InterfaceWindowHandlerWin32::new(0x3003, &ctx, None);

        let z_above = [
            ZOrderWindow {
                hwnd: 1,
                visible: false,
                ex_style: 0,
            },
            ZOrderWindow {
                hwnd: 2,
                visible: true,
                ex_style: WS_EX_NOACTIVATE,
            },
            ZOrderWindow {
                hwnd: 3,
                visible: true,
                ex_style: 0,
            },
        ];
        assert_eq!(
            handler.toggle_window_visibility(WindowVisibility::Windowed, true, &z_above),
            vec![WindowVisibilityAction::RequestActivate]
        );

        let tiled = handler.detect_window_tiled(
            SW_SHOWNORMAL,
            Rect::new(100, 100, 900, 700),
            Rect::new(0, 0, 1920, 1080),
            Rect::new(0, 40, 1920, 1080),
            Rect::new(0, 40, 960, 1080),
        );
        assert!(tiled);

        let vol_msg = WinMsg {
            hwnd: 0x3003,
            message: WM_APPCOMMAND,
            w_param: 0,
            l_param: ((APPCOMMAND_VOLUME_UP as usize) << 16) as isize,
        };
        assert_eq!(handler.native_event_filter(&vol_msg), (false, 0, None));

        let next_msg = WinMsg {
            hwnd: 0x3003,
            message: WM_APPCOMMAND,
            w_param: 0,
            l_param: ((APPCOMMAND_MEDIA_NEXTTRACK as usize) << 16) as isize,
        };
        assert_eq!(
            handler.native_event_filter(&next_msg),
            (true, 1, Some(AppCommandAction::Next))
        );
    }
}
