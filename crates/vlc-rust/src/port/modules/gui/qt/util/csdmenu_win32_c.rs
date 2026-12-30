//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/csdmenu_win32.c`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/util/csdmenu_win32.c` (and companion headers
//!   `csdmenu_win32.h` / `csdmenu_module.h`)
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (upstream VLC)
//!
//! This module implements the Win32 client-side decoration (CSD) system menu
//! controller: validating platform initialization (`QtWin32CSDMenuOpen`),
//! configuring system menu item states (`SC_MOVE`, `SC_SIZE`, `SC_RESTORE`,
//! `SC_MINIMIZE`, `SC_MAXIMIZE`, `SC_CLOSE`) from window state flags, selecting
//! LTR/RTL popup alignment (`TPM_LEFTALIGN` / `TPM_RIGHTALIGN`), dispatching
//! menu visibility notifications, and forwarding `TrackPopupMenu` return
//! commands as `WM_SYSCOMMAND` messages.

use std::sync::Arc;

use crate::prelude::*;

// Win32 system command constants (`winuser.h`).
pub const SC_SIZE: u32 = 0xF000;
pub const SC_MOVE: u32 = 0xF010;
pub const SC_MINIMIZE: u32 = 0xF020;
pub const SC_MAXIMIZE: u32 = 0xF030;
pub const SC_CLOSE: u32 = 0xF060;
pub const SC_RESTORE: u32 = 0xF120;

// Win32 menu item state/flag constants (`winuser.h`).
pub const MF_BYCOMMAND: u32 = 0x0000_0000;
pub const MFS_ENABLED: u32 = 0x0000_0000;
pub const MFS_DISABLED: u32 = 0x0000_0003;

// Win32 `TrackPopupMenu` alignment and return flags (`winuser.h`).
pub const TPM_LEFTALIGN: u32 = 0x0000;
pub const TPM_RIGHTALIGN: u32 = 0x0008;
pub const TPM_RETURNCMD: u32 = 0x0100;

// Win32 window message constant (`winuser.h`).
pub const WM_SYSCOMMAND: u32 = 0x0112;

/// Window state bitflags (`qt_csd_menu_window_state`).
pub const QT_CSD_WINDOW_FULLSCREEN: u32 = 1 << 0;
pub const QT_CSD_WINDOW_MAXIMIZED: u32 = 1 << 1;
pub const QT_CSD_WINDOW_MINIMIZED: u32 = 1 << 2;
pub const QT_CSD_WINDOW_FIXED_SIZE: u32 = 1 << 3;

/// Target windowing platform (`qt_csd_menu_platform`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtCsdMenuPlatform {
    #[default]
    Unknown,
    Wayland,
    X11,
    Windows,
}

/// Bitmask wrapper for `qt_csd_menu_window_state`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtCsdWindowState(pub u32);

impl QtCsdWindowState {
    pub const EMPTY: Self = Self(0);

    pub const fn new(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) != 0
    }

    pub const fn is_max_or_fullscreen(self) -> bool {
        (self.0 & (QT_CSD_WINDOW_FULLSCREEN | QT_CSD_WINDOW_MAXIMIZED)) != 0
    }

    pub const fn is_fixed_size(self) -> bool {
        (self.0 & QT_CSD_WINDOW_FIXED_SIZE) != 0
    }
}

/// Callback invoked before showing (`true`) and after hiding (`false`) the menu
/// (`notifyMenuVisibleCallback`).
pub type NotifyMenuVisibleCallback = Arc<dyn Fn(bool) + Send + Sync>;

/// Platform-specific window handle payload (`qt_csd_menu_info::data` /
/// `qt_csd_menu_event::data`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtCsdPlatformHandle {
    #[default]
    None,
    X11 {
        connection: usize,
        window: u32,
    },
    Wayland {
        display_or_seat: usize,
        toplevel_or_serial: usize,
    },
    Windows {
        hwnd: u64,
    },
}

/// Initialization parameters passed to `qt_win32_csd_menu_open`
/// (`qt_csd_menu_info`).
#[derive(Clone, Default)]
pub struct QtCsdMenuInfo {
    pub platform: QtCsdMenuPlatform,
    pub handle: QtCsdPlatformHandle,
    pub is_rtl: bool,
    pub notify_menu_visible: Option<NotifyMenuVisibleCallback>,
}

impl std::fmt::Debug for QtCsdMenuInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QtCsdMenuInfo")
            .field("platform", &self.platform)
            .field("handle", &self.handle)
            .field("is_rtl", &self.is_rtl)
            .field("has_notify_callback", &self.notify_menu_visible.is_some())
            .finish()
    }
}

/// Event describing a CSD menu popup request (`qt_csd_menu_event`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct QtCsdMenuEvent {
    pub platform: QtCsdMenuPlatform,
    pub handle: QtCsdPlatformHandle,
    pub x: i32,
    pub y: i32,
    pub window_state: QtCsdWindowState,
}

impl QtCsdMenuEvent {
    /// Creates a Windows popup event at `(x, y)` for `hwnd`.
    pub const fn windows(hwnd: u64, x: i32, y: i32, window_state: QtCsdWindowState) -> Self {
        Self {
            platform: QtCsdMenuPlatform::Windows,
            handle: QtCsdPlatformHandle::Windows { hwnd },
            x,
            y,
            window_state,
        }
    }

    /// Extracts the Win32 `HWND` handle if this event targets Windows.
    pub const fn win32_hwnd(&self) -> Option<u64> {
        match self.handle {
            QtCsdPlatformHandle::Windows { hwnd } => Some(hwnd),
            _ => None,
        }
    }
}

/// Single `EnableMenuItem` command and state flag computed for the Win32 system menu.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SystemMenuItemFlag {
    pub command: u32,
    pub flags: u32,
}

/// Computes the 6 Win32 system menu item states (`SC_MOVE`, `SC_SIZE`,
/// `SC_RESTORE`, `SC_MINIMIZE`, `SC_MAXIMIZE`, `SC_CLOSE`) for `window_state`.
pub const fn compute_system_menu_item_flags(
    window_state: QtCsdWindowState,
) -> [SystemMenuItemFlag; 6] {
    let max_or_full = window_state.is_max_or_fullscreen();
    let fixed_size = window_state.is_fixed_size();

    let move_state = if !max_or_full { MFS_ENABLED } else { MFS_DISABLED };
    let size_state = if !max_or_full && !fixed_size {
        MFS_ENABLED
    } else {
        MFS_DISABLED
    };
    let restore_state = if max_or_full && !fixed_size {
        MFS_ENABLED
    } else {
        MFS_DISABLED
    };
    let maximize_state = if !max_or_full && !fixed_size {
        MFS_ENABLED
    } else {
        MFS_DISABLED
    };

    [
        SystemMenuItemFlag {
            command: SC_MOVE,
            flags: MF_BYCOMMAND | move_state,
        },
        SystemMenuItemFlag {
            command: SC_SIZE,
            flags: MF_BYCOMMAND | size_state,
        },
        SystemMenuItemFlag {
            command: SC_RESTORE,
            flags: MF_BYCOMMAND | restore_state,
        },
        SystemMenuItemFlag {
            command: SC_MINIMIZE,
            flags: MF_BYCOMMAND | MFS_ENABLED,
        },
        SystemMenuItemFlag {
            command: SC_MAXIMIZE,
            flags: MF_BYCOMMAND | maximize_state,
        },
        SystemMenuItemFlag {
            command: SC_CLOSE,
            flags: MF_BYCOMMAND | MFS_ENABLED,
        },
    ]
}

/// Safe abstraction over Win32 user32 system-menu operations used by `Popup`.
pub trait Win32SystemMenuHost {
    /// Mirrors `GetSystemMenu(hwnd, revert)`.
    fn get_system_menu(&mut self, hwnd: u64, revert: bool) -> Option<u64>;

    /// Mirrors `EnableMenuItem(hmenu, id_enable_item, enable)`.
    fn enable_menu_item(&mut self, hmenu: u64, id_enable_item: u32, enable: u32) -> bool;

    /// Mirrors `TrackPopupMenu(hmenu, flags, x, y, 0, hwnd, NULL)`.
    fn track_popup_menu(
        &mut self,
        hmenu: u64,
        flags: u32,
        x: i32,
        y: i32,
        hwnd: u64,
    ) -> i32;

    /// Mirrors `PostMessageW(hwnd, msg, wparam, lparam)`.
    fn post_message_w(&mut self, hwnd: u64, msg: u32, wparam: usize, lparam: isize) -> bool;
}

/// Private state for the Win32 CSD menu (`qt_csd_menu_priv_t`).
#[derive(Clone)]
pub struct QtCsdMenuPriv {
    pub is_rtl: bool,
    pub notify_menu_visible: Option<NotifyMenuVisibleCallback>,
}

impl std::fmt::Debug for QtCsdMenuPriv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QtCsdMenuPriv")
            .field("is_rtl", &self.is_rtl)
            .field("has_notify_callback", &self.notify_menu_visible.is_some())
            .finish()
    }
}

/// Open Win32 CSD menu instance (`qt_csd_menu_t` + `qt_csd_menu_priv_t`).
#[derive(Debug, Clone)]
pub struct QtWin32CsdMenu {
    priv_data: QtCsdMenuPriv,
}

impl QtWin32CsdMenu {
    /// Returns whether the menu uses right-to-left (`TPM_RIGHTALIGN`) layout.
    pub const fn is_rtl(&self) -> bool {
        self.priv_data.is_rtl
    }

    /// Returns the alignment flag (`TPM_RIGHTALIGN` or `TPM_LEFTALIGN`).
    pub const fn alignment_flag(&self) -> u32 {
        if self.priv_data.is_rtl {
            TPM_RIGHTALIGN
        } else {
            TPM_LEFTALIGN
        }
    }

    /// Displays the Win32 system menu at `(event.x, event.y)` and forwards the
    /// chosen command via `WM_SYSCOMMAND` (`Popup`).
    ///
    /// Returns `Err(VlcError::InvalidArg(_))` if `event.platform != QtCsdMenuPlatform::Windows`
    /// or if the event does not carry a `Windows` handle.
    pub fn popup_checked(
        &self,
        host: &mut dyn Win32SystemMenuHost,
        event: &QtCsdMenuEvent,
    ) -> VlcResult<bool> {
        if event.platform != QtCsdMenuPlatform::Windows {
            return Err(VlcError::InvalidArg(
                "CSD popup event platform must be Windows".to_string(),
            ));
        }

        let hwnd = event.win32_hwnd().ok_or_else(|| {
            VlcError::InvalidArg("CSD popup event missing Windows HWND handle".to_string())
        })?;

        let Some(hmenu) = host.get_system_menu(hwnd, false) else {
            return Ok(false);
        };

        // Tweak the menu items according to the current window status.
        for item in compute_system_menu_item_flags(event.window_state) {
            host.enable_menu_item(hmenu, item.command, item.flags);
        }

        let alignment = self.alignment_flag();

        // Show menu.
        if let Some(cb) = &self.priv_data.notify_menu_visible {
            cb(true);
        }

        let action = host.track_popup_menu(
            hmenu,
            TPM_RETURNCMD | alignment,
            event.x,
            event.y,
            hwnd,
        );

        // Unlike native system menu which sends WM_SYSCOMMAND, TrackPopupMenu
        // sends WM_COMMAND; imitate native system menu by sending the action
        // manually as WM_SYSCOMMAND.
        let wparam = if action >= 0 { action as usize } else { 0 };
        host.post_message_w(hwnd, WM_SYSCOMMAND, wparam, 0);

        if let Some(cb) = &self.priv_data.notify_menu_visible {
            cb(false);
        }

        Ok(true)
    }

    /// Convenience wrapper mirroring the C `bool (*popup)(...)` callback signature.
    pub fn popup(&self, host: &mut dyn Win32SystemMenuHost, event: &QtCsdMenuEvent) -> bool {
        self.popup_checked(host, event).unwrap_or(false)
    }
}

/// Opens and initializes a Win32 CSD menu controller (`QtWin32CSDMenuOpen`).
pub fn qt_win32_csd_menu_open(info: &QtCsdMenuInfo) -> VlcResult<QtWin32CsdMenu> {
    if info.platform != QtCsdMenuPlatform::Windows {
        return Err(VlcError::Generic(
            "QtWin32CSDMenuOpen requires QT_CSD_PLATFORM_WINDOWS".to_string(),
        ));
    }

    let priv_data = QtCsdMenuPriv {
        is_rtl: info.is_rtl,
        notify_menu_visible: info.notify_menu_visible.clone(),
    };

    Ok(QtWin32CsdMenu { priv_data })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MockWin32Host {
        system_menu: Option<u64>,
        enabled_items: Vec<(u64, u32, u32)>,
        tracked_calls: Vec<(u64, u32, i32, i32, u64)>,
        posted_messages: Vec<(u64, u32, usize, isize)>,
        next_action: i32,
    }

    impl Win32SystemMenuHost for MockWin32Host {
        fn get_system_menu(&mut self, _hwnd: u64, _revert: bool) -> Option<u64> {
            self.system_menu
        }

        fn enable_menu_item(&mut self, hmenu: u64, id_enable_item: u32, enable: u32) -> bool {
            self.enabled_items.push((hmenu, id_enable_item, enable));
            true
        }

        fn track_popup_menu(
            &mut self,
            hmenu: u64,
            flags: u32,
            x: i32,
            y: i32,
            hwnd: u64,
        ) -> i32 {
            self.tracked_calls.push((hmenu, flags, x, y, hwnd));
            self.next_action
        }

        fn post_message_w(&mut self, hwnd: u64, msg: u32, wparam: usize, lparam: isize) -> bool {
            self.posted_messages.push((hwnd, msg, wparam, lparam));
            true
        }
    }

    #[test]
    fn open_rejects_non_windows_platform() {
        for platform in [
            QtCsdMenuPlatform::Unknown,
            QtCsdMenuPlatform::Wayland,
            QtCsdMenuPlatform::X11,
        ] {
            let info = QtCsdMenuInfo {
                platform,
                ..Default::default()
            };
            assert!(matches!(qt_win32_csd_menu_open(&info), Err(VlcError::Generic(_))));
        }

        let ok_info = QtCsdMenuInfo {
            platform: QtCsdMenuPlatform::Windows,
            is_rtl: true,
            ..Default::default()
        };
        let menu = qt_win32_csd_menu_open(&ok_info).expect("Windows platform must succeed");
        assert!(menu.is_rtl());
    }

    #[test]
    fn popup_returns_false_when_system_menu_unavailable() {
        let visible_log = Arc::new(Mutex::new(Vec::new()));
        let log_clone = Arc::clone(&visible_log);

        let info = QtCsdMenuInfo {
            platform: QtCsdMenuPlatform::Windows,
            notify_menu_visible: Some(Arc::new(move |vis| {
                log_clone.lock().unwrap().push(vis);
            })),
            ..Default::default()
        };
        let menu = qt_win32_csd_menu_open(&info).unwrap();

        let mut host = MockWin32Host {
            system_menu: None,
            ..Default::default()
        };
        let event = QtCsdMenuEvent::windows(0x1234, 100, 200, QtCsdWindowState::EMPTY);

        assert!(!menu.popup(&mut host, &event));
        assert!(host.enabled_items.is_empty());
        assert!(host.tracked_calls.is_empty());
        assert!(host.posted_messages.is_empty());
        assert!(visible_log.lock().unwrap().is_empty());
    }

    #[test]
    fn popup_normal_window_ltr_updates_items_and_forwards_syscommand() {
        let visible_log = Arc::new(Mutex::new(Vec::new()));
        let log_clone = Arc::clone(&visible_log);

        let info = QtCsdMenuInfo {
            platform: QtCsdMenuPlatform::Windows,
            is_rtl: false,
            notify_menu_visible: Some(Arc::new(move |vis| {
                log_clone.lock().unwrap().push(vis);
            })),
            ..Default::default()
        };
        let menu = qt_win32_csd_menu_open(&info).unwrap();

        let mut host = MockWin32Host {
            system_menu: Some(0xABCD),
            next_action: SC_CLOSE as i32,
            ..Default::default()
        };
        let event = QtCsdMenuEvent::windows(0x5555, 42, 84, QtCsdWindowState::EMPTY);

        assert!(menu.popup(&mut host, &event));
        assert_eq!(
            host.enabled_items,
            vec![
                (0xABCD, SC_MOVE, MF_BYCOMMAND | MFS_ENABLED),
                (0xABCD, SC_SIZE, MF_BYCOMMAND | MFS_ENABLED),
                (0xABCD, SC_RESTORE, MF_BYCOMMAND | MFS_DISABLED),
                (0xABCD, SC_MINIMIZE, MF_BYCOMMAND | MFS_ENABLED),
                (0xABCD, SC_MAXIMIZE, MF_BYCOMMAND | MFS_ENABLED),
                (0xABCD, SC_CLOSE, MF_BYCOMMAND | MFS_ENABLED),
            ]
        );
        assert_eq!(
            host.tracked_calls,
            vec![(0xABCD, TPM_RETURNCMD | TPM_LEFTALIGN, 42, 84, 0x5555)]
        );
        assert_eq!(
            host.posted_messages,
            vec![(0x5555, WM_SYSCOMMAND, SC_CLOSE as usize, 0)]
        );
        assert_eq!(*visible_log.lock().unwrap(), vec![true, false]);
    }

    #[test]
    fn compute_item_flags_for_maximized_fullscreen_and_fixed_size() {
        let max_resizable = compute_system_menu_item_flags(QtCsdWindowState::new(
            QT_CSD_WINDOW_MAXIMIZED,
        ));
        assert_eq!(max_resizable[0].flags, MF_BYCOMMAND | MFS_DISABLED); // SC_MOVE
        assert_eq!(max_resizable[1].flags, MF_BYCOMMAND | MFS_DISABLED); // SC_SIZE
        assert_eq!(max_resizable[2].flags, MF_BYCOMMAND | MFS_ENABLED); // SC_RESTORE
        assert_eq!(max_resizable[3].flags, MF_BYCOMMAND | MFS_ENABLED); // SC_MINIMIZE
        assert_eq!(max_resizable[4].flags, MF_BYCOMMAND | MFS_DISABLED); // SC_MAXIMIZE
        assert_eq!(max_resizable[5].flags, MF_BYCOMMAND | MFS_ENABLED); // SC_CLOSE

        let fixed_normal = compute_system_menu_item_flags(QtCsdWindowState::new(
            QT_CSD_WINDOW_FIXED_SIZE,
        ));
        assert_eq!(fixed_normal[0].flags, MF_BYCOMMAND | MFS_ENABLED); // SC_MOVE
        assert_eq!(fixed_normal[1].flags, MF_BYCOMMAND | MFS_DISABLED); // SC_SIZE
        assert_eq!(fixed_normal[2].flags, MF_BYCOMMAND | MFS_DISABLED); // SC_RESTORE
        assert_eq!(fixed_normal[4].flags, MF_BYCOMMAND | MFS_DISABLED); // SC_MAXIMIZE

        let fixed_fullscreen = compute_system_menu_item_flags(QtCsdWindowState::new(
            QT_CSD_WINDOW_FULLSCREEN | QT_CSD_WINDOW_FIXED_SIZE,
        ));
        assert_eq!(fixed_fullscreen[0].flags, MF_BYCOMMAND | MFS_DISABLED); // SC_MOVE
        assert_eq!(fixed_fullscreen[1].flags, MF_BYCOMMAND | MFS_DISABLED); // SC_SIZE
        assert_eq!(fixed_fullscreen[2].flags, MF_BYCOMMAND | MFS_DISABLED); // SC_RESTORE
        assert_eq!(fixed_fullscreen[3].flags, MF_BYCOMMAND | MFS_ENABLED); // SC_MINIMIZE
        assert_eq!(fixed_fullscreen[4].flags, MF_BYCOMMAND | MFS_DISABLED); // SC_MAXIMIZE
        assert_eq!(fixed_fullscreen[5].flags, MF_BYCOMMAND | MFS_ENABLED); // SC_CLOSE
    }

    #[test]
    fn popup_rtl_uses_right_align_and_rejects_non_windows_event() {
        let info = QtCsdMenuInfo {
            platform: QtCsdMenuPlatform::Windows,
            is_rtl: true,
            ..Default::default()
        };
        let menu = qt_win32_csd_menu_open(&info).unwrap();
        let mut host = MockWin32Host {
            system_menu: Some(1),
            next_action: 0,
            ..Default::default()
        };

        let rtl_event = QtCsdMenuEvent::windows(99, 10, 20, QtCsdWindowState::EMPTY);
        assert!(menu.popup(&mut host, &rtl_event));
        assert_eq!(
            host.tracked_calls[0].1,
            TPM_RETURNCMD | TPM_RIGHTALIGN
        );

        let bad_event = QtCsdMenuEvent {
            platform: QtCsdMenuPlatform::X11,
            handle: QtCsdPlatformHandle::X11 {
                connection: 0,
                window: 7,
            },
            x: 0,
            y: 0,
            window_state: QtCsdWindowState::EMPTY,
        };
        assert!(matches!(
            menu.popup_checked(&mut host, &bad_event),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
