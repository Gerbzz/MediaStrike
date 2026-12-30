//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/csdmenu_module.h`.
//!
//! Upstream provenance: VideoLAN VLC (`modules/gui/qt/util/csdmenu_module.h`),
//! licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Defines the platform-independent Client-Side Decoration (CSD) window menu
//! module interface used by the Qt GUI to display native system window menus on
//! Wayland, X11, and Windows.

use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Not};
use std::sync::Arc;

use crate::prelude::*;

/// Windowing platform identifier (`qt_csd_menu_platform`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum QtCsdMenuPlatform {
    /// `QT_CSD_PLATFORM_UNKNOWN`
    #[default]
    Unknown = 0,
    /// `QT_CSD_PLATFORM_WAYLAND`
    Wayland = 1,
    /// `QT_CSD_PLATFORM_X11`
    X11 = 2,
    /// `QT_CSD_PLATFORM_WINDOWS`
    Windows = 3,
}

pub const QT_CSD_PLATFORM_UNKNOWN: QtCsdMenuPlatform = QtCsdMenuPlatform::Unknown;
pub const QT_CSD_PLATFORM_WAYLAND: QtCsdMenuPlatform = QtCsdMenuPlatform::Wayland;
pub const QT_CSD_PLATFORM_X11: QtCsdMenuPlatform = QtCsdMenuPlatform::X11;
pub const QT_CSD_PLATFORM_WINDOWS: QtCsdMenuPlatform = QtCsdMenuPlatform::Windows;

impl QtCsdMenuPlatform {
    /// Returns the human-readable platform name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Wayland => "wayland",
            Self::X11 => "x11",
            Self::Windows => "windows",
        }
    }
}

impl TryFrom<u32> for QtCsdMenuPlatform {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Unknown),
            1 => Ok(Self::Wayland),
            2 => Ok(Self::X11),
            3 => Ok(Self::Windows),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown qt_csd_menu_platform value: {value}"
            ))),
        }
    }
}

impl fmt::Display for QtCsdMenuPlatform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Raw bit constants matching `qt_csd_menu_window_state`.
pub const QT_CSD_WINDOW_FULLSCREEN: u32 = 1 << 0;
pub const QT_CSD_WINDOW_MAXIMIZED: u32 = 1 << 1;
pub const QT_CSD_WINDOW_MINIMIZED: u32 = 1 << 2;
pub const QT_CSD_WINDOW_FIXED_SIZE: u32 = 1 << 3;

/// Bitmask of window state flags (`qt_csd_menu_window_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(transparent)]
pub struct QtCsdMenuWindowState(pub u32);

impl QtCsdMenuWindowState {
    pub const NONE: Self = Self(0);
    pub const FULLSCREEN: Self = Self(QT_CSD_WINDOW_FULLSCREEN);
    pub const MAXIMIZED: Self = Self(QT_CSD_WINDOW_MAXIMIZED);
    pub const MINIMIZED: Self = Self(QT_CSD_WINDOW_MINIMIZED);
    pub const FIXED_SIZE: Self = Self(QT_CSD_WINDOW_FIXED_SIZE);

    const ALL_MASK: u32 = QT_CSD_WINDOW_FULLSCREEN
        | QT_CSD_WINDOW_MAXIMIZED
        | QT_CSD_WINDOW_MINIMIZED
        | QT_CSD_WINDOW_FIXED_SIZE;

    /// Creates a window state keeping only defined `qt_csd_menu_window_state` bits.
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & Self::ALL_MASK)
    }

    /// Returns the raw bitmask value.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if no state flags are set.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    pub const fn is_fullscreen(self) -> bool {
        self.contains(Self::FULLSCREEN)
    }

    pub const fn is_maximized(self) -> bool {
        self.contains(Self::MAXIMIZED)
    }

    pub const fn is_minimized(self) -> bool {
        self.contains(Self::MINIMIZED)
    }

    pub const fn is_fixed_size(self) -> bool {
        self.contains(Self::FIXED_SIZE)
    }
}

impl BitOr for QtCsdMenuWindowState {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for QtCsdMenuWindowState {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for QtCsdMenuWindowState {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for QtCsdMenuWindowState {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl Not for QtCsdMenuWindowState {
    type Output = Self;

    fn not(self) -> Self::Output {
        Self::from_bits_truncate(!self.0)
    }
}

/// Callback invoked when the CSD menu becomes visible or hidden
/// (`notifyMenuVisibleCallback`).
///
/// In safe Rust, captured user state replaces the C `(void* userData, bool visible)` pair.
pub type NotifyMenuVisibleCallback = Arc<dyn Fn(bool) + Send + Sync>;

/// Platform-dependent window information inside `qt_csd_menu_info`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtCsdMenuPlatformInfo {
    #[default]
    Unknown,
    X11 {
        /// Opaque `xcb_connection_t*` handle (`0` when unset).
        connection: usize,
        /// X11 root window identifier (`uint32_t`).
        root_window: u32,
    },
    Wayland {
        /// Opaque `wl_display*` handle (`0` when unset).
        display: usize,
        /// Opaque `xdg_toplevel*` handle (`0` when unset).
        toplevel: usize,
    },
    Windows {
        /// Opaque Win32 `HWND` handle (`0` when unset).
        hwnd: usize,
    },
}

impl QtCsdMenuPlatformInfo {
    /// Returns the matching [`QtCsdMenuPlatform`] discriminant.
    pub const fn platform(&self) -> QtCsdMenuPlatform {
        match self {
            Self::Unknown => QtCsdMenuPlatform::Unknown,
            Self::X11 { .. } => QtCsdMenuPlatform::X11,
            Self::Wayland { .. } => QtCsdMenuPlatform::Wayland,
            Self::Windows { .. } => QtCsdMenuPlatform::Windows,
        }
    }
}

/// Window information passed when opening a CSD menu module (`qt_csd_menu_info`).
#[derive(Clone, Default)]
pub struct QtCsdMenuInfo {
    pub data: QtCsdMenuPlatformInfo,
    /// Whether the UI layout is right-to-left (`isRtl`).
    pub is_rtl: bool,
    /// Optional visibility notification callback (`notifyMenuVisible`).
    pub notify_menu_visible: Option<NotifyMenuVisibleCallback>,
}

impl QtCsdMenuInfo {
    /// Constructs a new `QtCsdMenuInfo` with the given platform info.
    pub fn new(data: QtCsdMenuPlatformInfo, is_rtl: bool) -> Self {
        Self {
            data,
            is_rtl,
            notify_menu_visible: None,
        }
    }

    /// Constructs an X11 window info record.
    pub fn x11(connection: usize, root_window: u32, is_rtl: bool) -> Self {
        Self::new(
            QtCsdMenuPlatformInfo::X11 {
                connection,
                root_window,
            },
            is_rtl,
        )
    }

    /// Constructs a Wayland window info record.
    pub fn wayland(display: usize, toplevel: usize, is_rtl: bool) -> Self {
        Self::new(
            QtCsdMenuPlatformInfo::Wayland { display, toplevel },
            is_rtl,
        )
    }

    /// Constructs a Windows (`HWND`) info record.
    pub fn windows(hwnd: usize, is_rtl: bool) -> Self {
        Self::new(QtCsdMenuPlatformInfo::Windows { hwnd }, is_rtl)
    }

    /// Attaches a menu visibility callback.
    pub fn with_notify_callback(mut self, callback: NotifyMenuVisibleCallback) -> Self {
        self.notify_menu_visible = Some(callback);
        self
    }

    /// Returns the windowing platform tag.
    pub const fn platform(&self) -> QtCsdMenuPlatform {
        self.data.platform()
    }

    /// Invokes `notify_menu_visible` if registered.
    pub fn notify(&self, visible: bool) {
        if let Some(cb) = &self.notify_menu_visible {
            cb(visible);
        }
    }
}

impl fmt::Debug for QtCsdMenuInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QtCsdMenuInfo")
            .field("platform", &self.platform())
            .field("data", &self.data)
            .field("is_rtl", &self.is_rtl)
            .field("has_notify_callback", &self.notify_menu_visible.is_some())
            .finish()
    }
}

/// Platform-dependent event payload inside `qt_csd_menu_event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtCsdMenuEventPlatformData {
    #[default]
    Unknown,
    Wayland {
        /// Opaque `wl_seat*` handle (`0` when unset).
        seat: usize,
        /// Wayland input event serial (`uint32_t`).
        serial: u32,
    },
    X11 {
        /// X11 window ID (`uint32_t`).
        window: u32,
    },
    Win32 {
        /// Opaque Win32 `HWND` handle (`0` when unset).
        hwnd: usize,
    },
}

impl QtCsdMenuEventPlatformData {
    /// Returns the matching [`QtCsdMenuPlatform`] discriminant.
    pub const fn platform(&self) -> QtCsdMenuPlatform {
        match self {
            Self::Unknown => QtCsdMenuPlatform::Unknown,
            Self::Wayland { .. } => QtCsdMenuPlatform::Wayland,
            Self::X11 { .. } => QtCsdMenuPlatform::X11,
            Self::Win32 { .. } => QtCsdMenuPlatform::Windows,
        }
    }
}

/// Popup trigger event passed to `qt_csd_menu_t::popup` (`qt_csd_menu_event`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtCsdMenuEvent {
    pub data: QtCsdMenuEventPlatformData,
    pub x: i32,
    pub y: i32,
    pub window_state: QtCsdMenuWindowState,
}

impl QtCsdMenuEvent {
    /// Constructs an event for a Wayland popup trigger.
    pub const fn wayland(
        seat: usize,
        serial: u32,
        x: i32,
        y: i32,
        window_state: QtCsdMenuWindowState,
    ) -> Self {
        Self {
            data: QtCsdMenuEventPlatformData::Wayland { seat, serial },
            x,
            y,
            window_state,
        }
    }

    /// Constructs an event for an X11 popup trigger.
    pub const fn x11(
        window: u32,
        x: i32,
        y: i32,
        window_state: QtCsdMenuWindowState,
    ) -> Self {
        Self {
            data: QtCsdMenuEventPlatformData::X11 { window },
            x,
            y,
            window_state,
        }
    }

    /// Constructs an event for a Win32 popup trigger.
    pub const fn win32(
        hwnd: usize,
        x: i32,
        y: i32,
        window_state: QtCsdMenuWindowState,
    ) -> Self {
        Self {
            data: QtCsdMenuEventPlatformData::Win32 { hwnd },
            x,
            y,
            window_state,
        }
    }

    /// Returns the windowing platform tag for this event.
    pub const fn platform(&self) -> QtCsdMenuPlatform {
        self.data.platform()
    }
}

/// Backend contract implemented by a Qt CSD menu plugin (`qt_csd_menu_open` + `popup`).
pub trait QtCsdMenuBackend: Send {
    /// Initializes the CSD menu module for the given window `info` (`qt_csd_menu_open`).
    fn open(&mut self, info: &QtCsdMenuInfo) -> VlcResult<()>;

    /// Displays the CSD menu for `event` (`qt_csd_menu_t::popup`).
    /// Returns `true` if the menu was opened.
    fn popup(&mut self, event: &QtCsdMenuEvent) -> bool;
}

/// Function signature mirroring `qt_csd_menu_open`.
pub type QtCsdMenuOpenFn = fn(&mut QtCsdMenu, &QtCsdMenuInfo) -> VlcResult<()>;

/// Function signature mirroring `qt_csd_menu_t::popup`.
pub type QtCsdMenuPopupFn = fn(&mut QtCsdMenu, &QtCsdMenuEvent) -> bool;

/// VLC Qt CSD menu module instance (`qt_csd_menu_t`).
pub struct QtCsdMenu {
    /// Object metadata corresponding to the `vlc_object_t` base header.
    pub object_meta: VlcMeta,
    /// Window metadata supplied during `open`.
    pub info: Option<QtCsdMenuInfo>,
    /// Whether `open` has succeeded.
    pub is_open: bool,
    /// Most recent popup event handled by this menu instance.
    pub last_event: Option<QtCsdMenuEvent>,
    backend: Option<Box<dyn QtCsdMenuBackend>>,
    popup_fn: Option<QtCsdMenuPopupFn>,
}

impl Default for QtCsdMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl QtCsdMenu {
    /// Creates an uninitialized `QtCsdMenu` instance.
    pub fn new() -> Self {
        Self {
            object_meta: VlcMeta::new(),
            info: None,
            is_open: false,
            last_event: None,
            backend: None,
            popup_fn: None,
        }
    }

    /// Creates a `QtCsdMenu` backed by a trait-object backend implementation.
    pub fn with_backend(backend: Box<dyn QtCsdMenuBackend>) -> Self {
        let mut menu = Self::new();
        menu.backend = Some(backend);
        menu
    }

    /// Creates a `QtCsdMenu` using a function-pointer `popup` callback.
    pub fn with_popup_fn(popup_fn: QtCsdMenuPopupFn) -> Self {
        let mut menu = Self::new();
        menu.popup_fn = Some(popup_fn);
        menu
    }

    /// Opens the CSD menu with `info` (`qt_csd_menu_open` entry flow).
    pub fn open(&mut self, info: QtCsdMenuInfo) -> VlcResult<()> {
        if info.platform() == QtCsdMenuPlatform::Unknown {
            return Err(VlcError::Unsupported(
                "cannot open qt_csd_menu for unknown platform".to_string(),
            ));
        }

        if let Some(backend) = self.backend.as_mut() {
            backend.open(&info)?;
        } else if self.popup_fn.is_none() {
            return Err(VlcError::NoObj);
        }

        self.object_meta
            .set("csd.platform", info.platform().as_str());
        self.object_meta
            .set("csd.rtl", if info.is_rtl { "true" } else { "false" });
        self.info = Some(info);
        self.is_open = true;
        Ok(())
    }

    /// Invokes the `popup` callback after validating that the menu is open
    /// and that the event platform matches the opened window platform.
    pub fn try_popup(&mut self, event: &QtCsdMenuEvent) -> VlcResult<bool> {
        let info = self.info.as_ref().ok_or(VlcError::NoObj)?;
        if !self.is_open {
            return Err(VlcError::NoObj);
        }
        if event.platform() != info.platform() {
            return Err(VlcError::InvalidArg(format!(
                "csd menu platform mismatch: opened as {}, got event for {}",
                info.platform(),
                event.platform()
            )));
        }

        let shown = if let Some(backend) = self.backend.as_mut() {
            backend.popup(event)
        } else if let Some(popup_fn) = self.popup_fn {
            popup_fn(self, event)
        } else {
            return Err(VlcError::NoObj);
        };

        self.last_event = Some(*event);
        if shown {
            if let Some(info) = self.info.as_ref() {
                info.notify(true);
            }
        }
        Ok(shown)
    }

    /// C-style `popup` convenience wrapper returning `bool` (`false` on error).
    pub fn popup(&mut self, event: &QtCsdMenuEvent) -> bool {
        self.try_popup(event).unwrap_or(false)
    }

    /// Marks the menu hidden and notifies any registered visibility callback.
    pub fn dismiss(&self) {
        if let Some(info) = self.info.as_ref() {
            info.notify(false);
        }
    }
}

impl fmt::Debug for QtCsdMenu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QtCsdMenu")
            .field("object_meta", &self.object_meta)
            .field("info", &self.info)
            .field("is_open", &self.is_open)
            .field("last_event", &self.last_event)
            .field("has_backend", &self.backend.is_some())
            .field("has_popup_fn", &self.popup_fn.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    struct MockBackend {
        opened_platform: QtCsdMenuPlatform,
        popup_calls: usize,
        allow_popup: bool,
    }

    impl QtCsdMenuBackend for MockBackend {
        fn open(&mut self, info: &QtCsdMenuInfo) -> VlcResult<()> {
            self.opened_platform = info.platform();
            Ok(())
        }

        fn popup(&mut self, _event: &QtCsdMenuEvent) -> bool {
            self.popup_calls += 1;
            self.allow_popup
        }
    }

    #[test]
    fn platform_enum_and_window_state_bitflags() {
        assert_eq!(QtCsdMenuPlatform::try_from(0), Ok(QT_CSD_PLATFORM_UNKNOWN));
        assert_eq!(QtCsdMenuPlatform::try_from(1), Ok(QT_CSD_PLATFORM_WAYLAND));
        assert_eq!(QtCsdMenuPlatform::try_from(2), Ok(QT_CSD_PLATFORM_X11));
        assert_eq!(QtCsdMenuPlatform::try_from(3), Ok(QT_CSD_PLATFORM_WINDOWS));
        assert!(QtCsdMenuPlatform::try_from(99).is_err());

        let mut state = QtCsdMenuWindowState::FULLSCREEN | QtCsdMenuWindowState::FIXED_SIZE;
        assert_eq!(
            state.bits(),
            QT_CSD_WINDOW_FULLSCREEN | QT_CSD_WINDOW_FIXED_SIZE
        );
        assert!(state.is_fullscreen());
        assert!(state.is_fixed_size());
        assert!(!state.is_maximized());
        assert!(!state.is_minimized());

        state.insert(QtCsdMenuWindowState::MAXIMIZED);
        assert!(state.is_maximized());
        state.remove(QtCsdMenuWindowState::FULLSCREEN);
        assert!(!state.is_fullscreen());
        assert_eq!(
            QtCsdMenuWindowState::from_bits_truncate(0xFFFF_FFFF).bits(),
            QT_CSD_WINDOW_FULLSCREEN
                | QT_CSD_WINDOW_MAXIMIZED
                | QT_CSD_WINDOW_MINIMIZED
                | QT_CSD_WINDOW_FIXED_SIZE
        );
    }

    #[test]
    fn menu_open_popup_and_visibility_callback_flow() {
        let visible_flag = Arc::new(AtomicBool::new(false));
        let callback_count = Arc::new(AtomicUsize::new(0));
        let vf = Arc::clone(&visible_flag);
        let cc = Arc::clone(&callback_count);

        let info = QtCsdMenuInfo::wayland(0x1000, 0x2000, true).with_notify_callback(Arc::new(
            move |visible| {
                vf.store(visible, Ordering::SeqCst);
                cc.fetch_add(1, Ordering::SeqCst);
            },
        ));

        let backend = MockBackend {
            opened_platform: QtCsdMenuPlatform::Unknown,
            popup_calls: 0,
            allow_popup: true,
        };
        let mut menu = QtCsdMenu::with_backend(Box::new(backend));
        assert!(menu.open(info).is_ok());
        assert!(menu.is_open);
        assert_eq!(menu.object_meta.get("csd.platform"), Some("wayland"));
        assert_eq!(menu.object_meta.get("csd.rtl"), Some("true"));

        let event = QtCsdMenuEvent::wayland(
            0x3000,
            42,
            120,
            64,
            QtCsdMenuWindowState::MAXIMIZED,
        );
        assert!(menu.popup(&event));
        assert!(visible_flag.load(Ordering::SeqCst));
        assert_eq!(callback_count.load(Ordering::SeqCst), 1);
        assert_eq!(menu.last_event, Some(event));

        menu.dismiss();
        assert!(!visible_flag.load(Ordering::SeqCst));
        assert_eq!(callback_count.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn rejects_unknown_platform_and_mismatched_events() {
        let mut menu = QtCsdMenu::with_popup_fn(|_, _| true);
        let bad_info = QtCsdMenuInfo::default();
        assert!(matches!(menu.open(bad_info), Err(VlcError::Unsupported(_))));

        let x11_info = QtCsdMenuInfo::x11(0xDEAD_BEEF, 77, false);
        assert!(menu.open(x11_info).is_ok());

        let win_event = QtCsdMenuEvent::win32(0xCAFE, 10, 20, QtCsdMenuWindowState::NONE);
        assert!(matches!(
            menu.try_popup(&win_event),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(!menu.popup(&win_event));

        let x11_event = QtCsdMenuEvent::x11(77, 10, 20, QtCsdMenuWindowState::MINIMIZED);
        assert_eq!(menu.try_popup(&x11_event), Ok(true));
    }
}
