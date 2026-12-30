//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/csdmenu.cpp`
//! (with companion interface types from `csdmenu.hpp` and `csdmenu_module.h`).
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2024 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prelude::*;

/// Platform backend identifier (`qt_csd_menu_platform`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtCsdMenuPlatform {
    #[default]
    Unknown,
    Wayland,
    X11,
    Windows,
}

impl QtCsdMenuPlatform {
    /// Detects the CSD menu platform from a Qt platform plugin name
    /// (matching `CSDMenuPrivate::CSDMenuPrivate` in `csdmenu.cpp`).
    pub fn from_qt_platform_name(platform: &str) -> Self {
        if platform == "windows" || platform == "direct2d" {
            Self::Windows
        } else if platform.starts_with("wayland") {
            Self::Wayland
        } else if platform == "xcb" {
            Self::X11
        } else {
            Self::Unknown
        }
    }
}

/// Bitflag constants for `qt_csd_menu_window_state`.
pub const QT_CSD_WINDOW_FULLSCREEN: u32 = 1 << 0;
pub const QT_CSD_WINDOW_MAXIMIZED: u32 = 1 << 1;
pub const QT_CSD_WINDOW_MINIMIZED: u32 = 1 << 2;
pub const QT_CSD_WINDOW_FIXED_SIZE: u32 = 1 << 3;

/// Window state bitmask passed to native CSD menu modules (`qt_csd_menu_window_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtCsdMenuWindowState(pub u32);

impl QtCsdMenuWindowState {
    pub const NONE: Self = Self(0);
    pub const FULLSCREEN: Self = Self(QT_CSD_WINDOW_FULLSCREEN);
    pub const MAXIMIZED: Self = Self(QT_CSD_WINDOW_MAXIMIZED);
    pub const MINIMIZED: Self = Self(QT_CSD_WINDOW_MINIMIZED);
    pub const FIXED_SIZE: Self = Self(QT_CSD_WINDOW_FIXED_SIZE);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) == flag
    }

    pub const fn from_window_flags(
        maximized: bool,
        fullscreen: bool,
        minimized: bool,
        fixed_size: bool,
    ) -> Self {
        let mut bits = 0u32;
        if fullscreen {
            bits |= QT_CSD_WINDOW_FULLSCREEN;
        }
        if maximized {
            bits |= QT_CSD_WINDOW_MAXIMIZED;
        }
        if minimized {
            bits |= QT_CSD_WINDOW_MINIMIZED;
        }
        if fixed_size {
            bits |= QT_CSD_WINDOW_FIXED_SIZE;
        }
        Self(bits)
    }
}

/// 2D integer point (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// 2D integer size (`QSize`), where negative dimensions denote an invalid size.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Default for Size {
    fn default() -> Self {
        Self {
            width: -1,
            height: -1,
        }
    }
}

impl Size {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Mirrors `QSize::isValid()`: both dimensions must be non-negative.
    pub const fn is_valid(self) -> bool {
        self.width >= 0 && self.height >= 0
    }
}

/// Window visibility state (`QWindow::Visibility`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowVisibility {
    Hidden,
    AutomaticVisibility,
    #[default]
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
}

/// Window state flags (`Qt::WindowStates` + `Qt::MSWindowsFixedSizeDialogHint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowFlags {
    pub maximized: bool,
    pub fullscreen: bool,
    pub minimized: bool,
    pub fixed_size_dialog_hint: bool,
}

/// Native platform handles captured during module initialization (`qt_csd_menu_info::data`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CsdMenuInfoPlatformData {
    None,
    X11 {
        connection_id: usize,
        root_window: u32,
    },
    Wayland {
        display_id: usize,
        toplevel_id: usize,
    },
    Windows {
        hwnd: usize,
    },
}

/// Native platform handles captured per popup event (`qt_csd_menu_event::data`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CsdMenuEventPlatformData {
    None,
    Wayland { seat_id: usize, serial: u32 },
    X11 { window: u32 },
    Win32 { hwnd: usize },
}

/// Callback invoked by native CSD menu modules when visibility changes (`notifyMenuVisibleCallback`).
pub type NotifyMenuVisibleFn = Arc<dyn Fn(bool) + Send + Sync>;

/// Initialization payload passed to `"qtcsdmenu"` modules (`qt_csd_menu_info`).
#[derive(Clone)]
pub struct QtCsdMenuInfo {
    pub platform: QtCsdMenuPlatform,
    pub data: CsdMenuInfoPlatformData,
    pub is_rtl: bool,
    pub notify_menu_visible: NotifyMenuVisibleFn,
}

/// Popup event payload passed to `"qtcsdmenu"` modules (`qt_csd_menu_event`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QtCsdMenuEvent {
    pub platform: QtCsdMenuPlatform,
    pub data: CsdMenuEventPlatformData,
    pub x: i32,
    pub y: i32,
    pub window_state: QtCsdMenuWindowState,
}

/// Native window descriptor queried by `CSDMenu`.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowDescriptor {
    pub win_id: usize,
    pub flags: WindowFlags,
    pub minimum_size: Size,
    pub maximum_size: Size,
    pub device_pixel_ratio: f64,
    pub native_device_pixel_ratio: Option<f64>,
    pub x11_root_window: u32,
    pub x11_connection_id: usize,
    pub wayland_display_id: usize,
    pub wayland_toplevel_id: usize,
    pub wayland_last_input_seat_id: usize,
    pub wayland_last_input_serial: u32,
}

impl Default for WindowDescriptor {
    fn default() -> Self {
        Self {
            win_id: 0,
            flags: WindowFlags::default(),
            minimum_size: Size::default(),
            maximum_size: Size::default(),
            device_pixel_ratio: 1.0,
            native_device_pixel_ratio: None,
            x11_root_window: 0,
            x11_connection_id: 0,
            wayland_display_id: 0,
            wayland_toplevel_id: 0,
            wayland_last_input_seat_id: 0,
            wayland_last_input_serial: 0,
        }
    }
}

/// Mirrors `isWindowFixedSize(const QWindow *window)` in `csdmenu.cpp`.
pub fn is_window_fixed_size(window: &WindowDescriptor) -> bool {
    if window.flags.fixed_size_dialog_hint {
        return true;
    }
    window.minimum_size.is_valid()
        && window.maximum_size.is_valid()
        && window.minimum_size == window.maximum_size
}

/// Action kinds present in the Qt fallback system menu (`CSDMenuPrivate::fallbackMenu`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FallbackMenuActionKind {
    Restore,
    Minimize,
    Maximized,
    AlwaysOnTop,
    Close,
}

/// Individual action entry constructed by `CSDMenuPrivate::fallbackMenu`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FallbackMenuAction {
    pub kind: FallbackMenuActionKind,
    pub label: &'static str,
    pub enabled: bool,
    pub checkable: bool,
    pub checked: bool,
}

/// Captured fallback menu invocation (`VLCMenu::popup`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FallbackMenuSpec {
    pub pos: Point,
    pub actions: Vec<FallbackMenuAction>,
}

/// Abstraction for the main Qt interface window (`QWindow`).
pub trait CsdWindowBackend {
    fn descriptor(&self) -> WindowDescriptor;
    fn close(&mut self);
}

/// Abstraction for `MainCtx` operations invoked by `CSDMenuPrivate`.
pub trait MainCtxBackend {
    fn id(&self) -> usize;
    fn main_window(&self) -> Option<&dyn CsdWindowBackend>;
    fn main_window_mut(&mut self) -> Option<&mut dyn CsdWindowBackend>;
    fn interface_visibility(&self) -> WindowVisibility;
    fn request_interface_normal(&mut self);
    fn request_interface_minimized(&mut self);
    fn request_interface_maximized(&mut self);
    fn is_interface_always_on_top(&self) -> bool;
    fn set_interface_always_on_top(&mut self, always_on_top: bool);
    fn show_fallback_menu(&mut self, spec: &FallbackMenuSpec);
}

/// Loaded `"qtcsdmenu"` plugin instance (`qt_csd_menu_t` + `module_t`).
pub trait QtCsdMenuModule {
    fn popup(&mut self, event: &QtCsdMenuEvent) -> bool;
}

/// Loader callback corresponding to `csdMenuInfoOpen` + `vlc_module_load(..., "qtcsdmenu", ...)`.
pub trait QtCsdMenuModuleLoader {
    fn open(&mut self, info: &QtCsdMenuInfo) -> Option<Box<dyn QtCsdMenuModule>>;
}

/// Module initialization state machine (`CSDMenuPrivate::m_systemMenuState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SystemMenuState {
    #[default]
    NeedInitialisation,
    Unavailable,
    Available,
}

/// Pure-Rust port of `CSDMenu` / `CSDMenuPrivate` from `modules/gui/qt/util/csdmenu.cpp`.
pub struct CsdMenu {
    platform: QtCsdMenuPlatform,
    is_rtl: bool,
    system_menu_state: SystemMenuState,
    module: Option<Box<dyn QtCsdMenuModule>>,
    loader: Option<Box<dyn QtCsdMenuModuleLoader>>,
    ctx: Option<Box<dyn MainCtxBackend>>,
    menu_visible: Arc<AtomicBool>,
    on_ctx_changed: Option<Box<dyn FnMut(Option<usize>)>>,
    on_menu_visible_changed: Arc<dyn Fn(bool) + Send + Sync>,
    last_fallback_menu: Option<FallbackMenuSpec>,
}

impl CsdMenu {
    /// Constructs a `CsdMenu` for the given Qt platform plugin name
    /// (e.g., `"windows"`, `"direct2d"`, `"wayland"`, `"xcb"`).
    pub fn new(qt_platform_name: &str) -> Self {
        Self {
            platform: QtCsdMenuPlatform::from_qt_platform_name(qt_platform_name),
            is_rtl: false,
            system_menu_state: SystemMenuState::NeedInitialisation,
            module: None,
            loader: None,
            ctx: None,
            menu_visible: Arc::new(AtomicBool::new(false)),
            on_ctx_changed: None,
            on_menu_visible_changed: Arc::new(|_| {}),
            last_fallback_menu: None,
        }
    }

    pub fn platform(&self) -> QtCsdMenuPlatform {
        self.platform
    }

    pub fn is_rtl(&self) -> bool {
        self.is_rtl
    }

    pub fn set_rtl(&mut self, is_rtl: bool) {
        self.is_rtl = is_rtl;
    }

    pub fn set_module_loader(&mut self, loader: Option<Box<dyn QtCsdMenuModuleLoader>>) {
        self.unload_module();
        self.loader = loader;
    }

    pub fn set_on_ctx_changed(&mut self, callback: Option<Box<dyn FnMut(Option<usize>)>>) {
        self.on_ctx_changed = callback;
    }

    pub fn set_on_menu_visible_changed(&mut self, callback: Arc<dyn Fn(bool) + Send + Sync>) {
        self.on_menu_visible_changed = callback;
    }

    pub fn system_menu_state(&self) -> SystemMenuState {
        self.system_menu_state
    }

    /// Mirrors `CSDMenu::getCtx() const`.
    pub fn ctx(&self) -> Option<&dyn MainCtxBackend> {
        self.ctx.as_deref()
    }

    /// Mutable access to the bound `MainCtxBackend`.
    pub fn ctx_mut(&mut self) -> Option<&mut (dyn MainCtxBackend + 'static)> {
        self.ctx.as_deref_mut()
    }

    /// Mirrors `CSDMenu::setCtx(MainCtx* ctx)`.
    pub fn set_ctx(&mut self, ctx: Option<Box<dyn MainCtxBackend>>) {
        let old_id = self.ctx.as_ref().map(|c| c.id());
        let new_id = ctx.as_ref().map(|c| c.id());
        if old_id == new_id && self.ctx.is_some() == ctx.is_some() {
            return;
        }
        self.ctx = ctx;
        if let Some(cb) = self.on_ctx_changed.as_mut() {
            cb(new_id);
        }
    }

    /// Mirrors `CSDMenu::getMenuVisible() const`.
    pub fn menu_visible(&self) -> bool {
        self.menu_visible.load(Ordering::SeqCst)
    }

    /// Mirrors `CSDMenuPrivate::notifyMenuVisible(void* data, bool visible)`.
    pub fn notify_menu_visible(&self, visible: bool) {
        self.menu_visible.store(visible, Ordering::SeqCst);
        (self.on_menu_visible_changed)(visible);
    }

    /// Returns the most recently built fallback menu specification (useful for inspection/tests).
    pub fn last_fallback_menu(&self) -> Option<&FallbackMenuSpec> {
        self.last_fallback_menu.as_ref()
    }

    /// Mirrors `CSDMenuPrivate::loadModule()`.
    pub fn load_module(&mut self) -> VlcResult<()> {
        let window = self
            .ctx
            .as_ref()
            .and_then(|c| c.main_window())
            .ok_or(VlcError::NoObj)?
            .descriptor();

        let (info_platform, info_data) = match self.platform {
            QtCsdMenuPlatform::Windows => {
                (QtCsdMenuPlatform::Windows, CsdMenuInfoPlatformData::None)
            }
            QtCsdMenuPlatform::X11 => (
                QtCsdMenuPlatform::X11,
                CsdMenuInfoPlatformData::X11 {
                    connection_id: window.x11_connection_id,
                    root_window: window.x11_root_window,
                },
            ),
            QtCsdMenuPlatform::Wayland => (
                QtCsdMenuPlatform::Wayland,
                CsdMenuInfoPlatformData::Wayland {
                    display_id: window.wayland_display_id,
                    toplevel_id: window.wayland_toplevel_id,
                },
            ),
            QtCsdMenuPlatform::Unknown => {
                (QtCsdMenuPlatform::Unknown, CsdMenuInfoPlatformData::None)
            }
        };

        let visible_flag = Arc::clone(&self.menu_visible);
        let visible_cb = Arc::clone(&self.on_menu_visible_changed);
        let notify: NotifyMenuVisibleFn = Arc::new(move |visible| {
            visible_flag.store(visible, Ordering::SeqCst);
            (visible_cb)(visible);
        });

        let info = QtCsdMenuInfo {
            platform: info_platform,
            data: info_data,
            is_rtl: self.is_rtl,
            notify_menu_visible: notify,
        };

        self.system_menu_state = SystemMenuState::Unavailable;
        self.module = None;

        if let Some(loader) = self.loader.as_mut() {
            if let Some(loaded) = loader.open(&info) {
                self.module = Some(loaded);
                self.system_menu_state = SystemMenuState::Available;
            }
        }

        Ok(())
    }

    /// Mirrors `CSDMenuPrivate::unloadModule()`.
    pub fn unload_module(&mut self) {
        self.module = None;
        self.system_menu_state = SystemMenuState::NeedInitialisation;
    }

    /// Builds the fallback menu actions matching `CSDMenuPrivate::fallbackMenu`.
    pub fn build_fallback_menu(&self, pos: Point) -> VlcResult<FallbackMenuSpec> {
        let ctx = self.ctx.as_ref().ok_or(VlcError::NoObj)?;
        let visibility = ctx.interface_visibility();
        let always_on_top = ctx.is_interface_always_on_top();

        Ok(FallbackMenuSpec {
            pos,
            actions: vec![
                FallbackMenuAction {
                    kind: FallbackMenuActionKind::Restore,
                    label: "Restore",
                    enabled: visibility != WindowVisibility::Windowed,
                    checkable: false,
                    checked: false,
                },
                FallbackMenuAction {
                    kind: FallbackMenuActionKind::Minimize,
                    label: "Minimize",
                    enabled: true,
                    checkable: false,
                    checked: false,
                },
                FallbackMenuAction {
                    kind: FallbackMenuActionKind::Maximized,
                    label: "Maximized",
                    enabled: visibility != WindowVisibility::Maximized,
                    checkable: false,
                    checked: false,
                },
                FallbackMenuAction {
                    kind: FallbackMenuActionKind::AlwaysOnTop,
                    label: "Always on top",
                    enabled: true,
                    checkable: true,
                    checked: always_on_top,
                },
                FallbackMenuAction {
                    kind: FallbackMenuActionKind::Close,
                    label: "Close",
                    enabled: true,
                    checkable: false,
                    checked: false,
                },
            ],
        })
    }

    /// Executes a fallback menu action against the bound `MainCtxBackend`.
    pub fn trigger_fallback_action(
        &mut self,
        kind: FallbackMenuActionKind,
        checked: bool,
    ) -> VlcResult<()> {
        let ctx = self.ctx.as_mut().ok_or(VlcError::NoObj)?;
        match kind {
            FallbackMenuActionKind::Restore => ctx.request_interface_normal(),
            FallbackMenuActionKind::Minimize => ctx.request_interface_minimized(),
            FallbackMenuActionKind::Maximized => ctx.request_interface_maximized(),
            FallbackMenuActionKind::AlwaysOnTop => ctx.set_interface_always_on_top(checked),
            FallbackMenuActionKind::Close => {
                if let Some(window) = ctx.main_window_mut() {
                    window.close();
                }
            }
        }
        Ok(())
    }

    /// Mirrors `CSDMenuPrivate::fallbackMenu(QPoint pos)`.
    pub fn fallback_menu(&mut self, pos: Point) -> VlcResult<()> {
        let spec = self.build_fallback_menu(pos)?;
        self.notify_menu_visible(true);
        if let Some(ctx) = self.ctx.as_mut() {
            ctx.show_fallback_menu(&spec);
        }
        self.last_fallback_menu = Some(spec);
        self.notify_menu_visible(false);
        Ok(())
    }

    /// Mirrors `CSDMenu::popup(const QPoint &pos)`.
    pub fn popup(&mut self, pos: Point) -> VlcResult<()> {
        if self.ctx.is_none() {
            return Err(VlcError::NoObj);
        }

        if self.system_menu_state == SystemMenuState::NeedInitialisation {
            self.load_module()?;
        }

        if self.system_menu_state == SystemMenuState::Available {
            if let Some(module) = self.module.as_mut() {
                let window = self
                    .ctx
                    .as_ref()
                    .and_then(|c| c.main_window())
                    .ok_or(VlcError::NoObj)?
                    .descriptor();

                let qt_dpr = if window.device_pixel_ratio > 0.0 {
                    window.device_pixel_ratio
                } else {
                    1.0
                };
                let native_dpr = match window.native_device_pixel_ratio {
                    Some(dpr) if dpr > 0.0 => dpr,
                    _ => qt_dpr,
                };

                let scaled_x = ((pos.x as f64) * qt_dpr / native_dpr) as i32;
                let scaled_y = ((pos.y as f64) * qt_dpr / native_dpr) as i32;

                let window_state = QtCsdMenuWindowState::from_window_flags(
                    window.flags.maximized,
                    window.flags.fullscreen,
                    window.flags.minimized,
                    is_window_fixed_size(&window),
                );

                let (event_platform, event_data) = match self.platform {
                    QtCsdMenuPlatform::Windows => (
                        QtCsdMenuPlatform::Windows,
                        CsdMenuEventPlatformData::Win32 {
                            hwnd: window.win_id,
                        },
                    ),
                    QtCsdMenuPlatform::X11 => (
                        QtCsdMenuPlatform::X11,
                        CsdMenuEventPlatformData::X11 {
                            window: window.win_id as u32,
                        },
                    ),
                    QtCsdMenuPlatform::Wayland => (
                        QtCsdMenuPlatform::Wayland,
                        CsdMenuEventPlatformData::Wayland {
                            seat_id: window.wayland_last_input_seat_id,
                            serial: window.wayland_last_input_serial,
                        },
                    ),
                    QtCsdMenuPlatform::Unknown => {
                        (QtCsdMenuPlatform::Unknown, CsdMenuEventPlatformData::None)
                    }
                };

                let event = QtCsdMenuEvent {
                    platform: event_platform,
                    data: event_data,
                    x: scaled_x,
                    y: scaled_y,
                    window_state,
                };

                if module.popup(&event) {
                    return Ok(());
                }
            }
        }

        self.fallback_menu(pos)
    }
}

impl Drop for CsdMenu {
    fn drop(&mut self) {
        self.unload_module();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct MockWindow {
        desc: WindowDescriptor,
        closed: bool,
    }

    impl CsdWindowBackend for MockWindow {
        fn descriptor(&self) -> WindowDescriptor {
            self.desc.clone()
        }

        fn close(&mut self) {
            self.closed = true;
        }
    }

    struct MockCtx {
        id: usize,
        window: Option<MockWindow>,
        visibility: WindowVisibility,
        always_on_top: bool,
        closed_flag: Arc<AtomicBool>,
        shown_menus: Arc<Mutex<Vec<FallbackMenuSpec>>>,
    }

    impl MockCtx {
        fn new(
            id: usize,
            window: Option<MockWindow>,
            closed_flag: Arc<AtomicBool>,
            shown_menus: Arc<Mutex<Vec<FallbackMenuSpec>>>,
        ) -> Self {
            Self {
                id,
                window,
                visibility: WindowVisibility::Windowed,
                always_on_top: false,
                closed_flag,
                shown_menus,
            }
        }
    }

    impl MainCtxBackend for MockCtx {
        fn id(&self) -> usize {
            self.id
        }

        fn main_window(&self) -> Option<&dyn CsdWindowBackend> {
            self.window.as_ref().map(|w| w as &dyn CsdWindowBackend)
        }

        fn main_window_mut(&mut self) -> Option<&mut dyn CsdWindowBackend> {
            self.window.as_mut().map(|w| w as &mut dyn CsdWindowBackend)
        }

        fn interface_visibility(&self) -> WindowVisibility {
            self.visibility
        }

        fn request_interface_normal(&mut self) {
            self.visibility = WindowVisibility::Windowed;
        }

        fn request_interface_minimized(&mut self) {
            self.visibility = WindowVisibility::Minimized;
        }

        fn request_interface_maximized(&mut self) {
            self.visibility = WindowVisibility::Maximized;
        }

        fn is_interface_always_on_top(&self) -> bool {
            self.always_on_top
        }

        fn set_interface_always_on_top(&mut self, always_on_top: bool) {
            self.always_on_top = always_on_top;
        }

        fn show_fallback_menu(&mut self, spec: &FallbackMenuSpec) {
            self.shown_menus.lock().unwrap().push(spec.clone());
            if let Some(w) = &self.window {
                self.closed_flag.store(w.closed, Ordering::SeqCst);
            }
        }
    }

    struct RecordingModule {
        accept: bool,
        events: Arc<Mutex<Vec<QtCsdMenuEvent>>>,
        notify: NotifyMenuVisibleFn,
    }

    impl QtCsdMenuModule for RecordingModule {
        fn popup(&mut self, event: &QtCsdMenuEvent) -> bool {
            self.events.lock().unwrap().push(event.clone());
            if self.accept {
                (self.notify)(true);
            }
            self.accept
        }
    }

    struct RecordingLoader {
        accept: bool,
        should_load: bool,
        events: Arc<Mutex<Vec<QtCsdMenuEvent>>>,
        opened_infos: Arc<Mutex<Vec<QtCsdMenuPlatform>>>,
    }

    impl QtCsdMenuModuleLoader for RecordingLoader {
        fn open(&mut self, info: &QtCsdMenuInfo) -> Option<Box<dyn QtCsdMenuModule>> {
            self.opened_infos.lock().unwrap().push(info.platform);
            if !self.should_load {
                return None;
            }
            Some(Box::new(RecordingModule {
                accept: self.accept,
                events: Arc::clone(&self.events),
                notify: Arc::clone(&info.notify_menu_visible),
            }))
        }
    }

    #[test]
    fn platform_detection_and_fixed_size_logic() {
        assert_eq!(
            QtCsdMenuPlatform::from_qt_platform_name("windows"),
            QtCsdMenuPlatform::Windows
        );
        assert_eq!(
            QtCsdMenuPlatform::from_qt_platform_name("direct2d"),
            QtCsdMenuPlatform::Windows
        );
        assert_eq!(
            QtCsdMenuPlatform::from_qt_platform_name("wayland-egl"),
            QtCsdMenuPlatform::Wayland
        );
        assert_eq!(
            QtCsdMenuPlatform::from_qt_platform_name("xcb"),
            QtCsdMenuPlatform::X11
        );
        assert_eq!(
            QtCsdMenuPlatform::from_qt_platform_name("cocoa"),
            QtCsdMenuPlatform::Unknown
        );

        let mut win = WindowDescriptor::default();
        assert!(!is_window_fixed_size(&win));

        win.minimum_size = Size::new(640, 480);
        win.maximum_size = Size::new(640, 480);
        assert!(is_window_fixed_size(&win));

        win.maximum_size = Size::new(800, 600);
        assert!(!is_window_fixed_size(&win));

        win.flags.fixed_size_dialog_hint = true;
        assert!(is_window_fixed_size(&win));
    }

    #[test]
    fn native_module_popup_scales_dpr_and_tracks_visibility() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let opened = Arc::new(Mutex::new(Vec::new()));
        let visible_transitions = Arc::new(Mutex::new(Vec::new()));
        let vt_clone = Arc::clone(&visible_transitions);

        let mut menu = CsdMenu::new("wayland");
        menu.set_rtl(true);
        menu.set_on_menu_visible_changed(Arc::new(move |v| {
            vt_clone.lock().unwrap().push(v);
        }));
        menu.set_module_loader(Some(Box::new(RecordingLoader {
            accept: true,
            should_load: true,
            events: Arc::clone(&events),
            opened_infos: Arc::clone(&opened),
        })));

        let mut desc = WindowDescriptor::default();
        desc.device_pixel_ratio = 2.0;
        desc.native_device_pixel_ratio = Some(1.0);
        desc.flags.maximized = true;
        desc.minimum_size = Size::new(400, 300);
        desc.maximum_size = Size::new(400, 300);
        desc.wayland_last_input_seat_id = 42;
        desc.wayland_last_input_serial = 99;

        let ctx_changes = Arc::new(Mutex::new(Vec::new()));
        let cc_clone = Arc::clone(&ctx_changes);
        menu.set_on_ctx_changed(Some(Box::new(move |id| {
            cc_clone.lock().unwrap().push(id);
        })));
        menu.set_ctx(Some(Box::new(MockCtx::new(
            7,
            Some(MockWindow {
                desc,
                closed: false,
            }),
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(Vec::new())),
        ))));
        assert_eq!(*ctx_changes.lock().unwrap(), vec![Some(7)]);

        menu.popup(Point::new(100, 50)).unwrap();

        assert_eq!(menu.system_menu_state(), SystemMenuState::Available);
        assert!(menu.menu_visible());
        assert_eq!(*visible_transitions.lock().unwrap(), vec![true]);
        assert_eq!(*opened.lock().unwrap(), vec![QtCsdMenuPlatform::Wayland]);

        let recorded = events.lock().unwrap();
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].x, 200);
        assert_eq!(recorded[0].y, 100);
        assert!(recorded[0].window_state.contains(QT_CSD_WINDOW_MAXIMIZED));
        assert!(recorded[0].window_state.contains(QT_CSD_WINDOW_FIXED_SIZE));
        assert_eq!(
            recorded[0].data,
            CsdMenuEventPlatformData::Wayland {
                seat_id: 42,
                serial: 99,
            }
        );

        menu.unload_module();
        assert_eq!(
            menu.system_menu_state(),
            SystemMenuState::NeedInitialisation
        );
    }

    #[test]
    fn fallback_menu_runs_when_module_unavailable_or_declines() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let opened = Arc::new(Mutex::new(Vec::new()));

        let mut menu = CsdMenu::new("xcb");
        menu.set_module_loader(Some(Box::new(RecordingLoader {
            accept: false,
            should_load: false,
            events,
            opened_infos: opened,
        })));

        let shown_menus = Arc::new(Mutex::new(Vec::new()));
        let mut ctx = MockCtx::new(
            1,
            Some(MockWindow {
                desc: WindowDescriptor::default(),
                closed: false,
            }),
            Arc::new(AtomicBool::new(false)),
            Arc::clone(&shown_menus),
        );
        ctx.visibility = WindowVisibility::Maximized;
        ctx.always_on_top = true;
        menu.set_ctx(Some(Box::new(ctx)));

        menu.popup(Point::new(25, 40)).unwrap();
        assert_eq!(menu.system_menu_state(), SystemMenuState::Unavailable);
        assert!(!menu.menu_visible());
        assert_eq!(shown_menus.lock().unwrap().len(), 1);

        let spec = menu.last_fallback_menu().expect("fallback menu recorded");
        assert_eq!(spec.pos, Point::new(25, 40));
        assert_eq!(spec.actions.len(), 5);
        assert!(spec.actions[0].enabled); // Restore enabled when Maximized
        assert!(!spec.actions[2].enabled); // Maximized disabled when already Maximized
        assert!(spec.actions[3].checkable && spec.actions[3].checked);

        menu.trigger_fallback_action(FallbackMenuActionKind::Restore, false)
            .unwrap();
        menu.trigger_fallback_action(FallbackMenuActionKind::AlwaysOnTop, false)
            .unwrap();
        menu.trigger_fallback_action(FallbackMenuActionKind::Close, false)
            .unwrap();

        let bound_ctx = menu.ctx().unwrap();
        assert_eq!(bound_ctx.interface_visibility(), WindowVisibility::Windowed);
        assert!(!bound_ctx.is_interface_always_on_top());

        let bound_ctx_mut = menu.ctx_mut().unwrap();
        bound_ctx_mut.request_interface_minimized();
        assert_eq!(
            menu.ctx().unwrap().interface_visibility(),
            WindowVisibility::Minimized
        );
    }
}
