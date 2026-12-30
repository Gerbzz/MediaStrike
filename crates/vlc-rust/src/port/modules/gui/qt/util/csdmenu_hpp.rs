//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/csdmenu.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/csdmenu.hpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (GNU General Public License, version 2 or later)
//!
//! Declares `CsdMenu` (upstream `CSDMenu`) and its PIMPL state `CsdMenuPrivate`
//! (upstream `CSDMenuPrivate`), exposing Qt-style properties (`ctx`, `menuVisible`),
//! change signals (`ctx_changed`, `menu_visible_changed`), and the `popup` invocation
//! for Client-Side Decoration (CSD) window system menus.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prelude::*;

/// 2D integer screen/window coordinate corresponding to Qt `QPoint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CsdPoint {
    pub x: i32,
    pub y: i32,
}

impl CsdPoint {
    /// Constructs a new `CsdPoint`.
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Converts to a `VlcValue::Coords`.
    pub const fn to_vlc_value(self) -> VlcValue {
        VlcValue::Coords {
            x: self.x,
            y: self.y,
        }
    }

    /// Scales logical window coordinates by `qt_dpr / native_dpr` for native system menu dispatch.
    pub fn scale_for_native_dpr(self, qt_dpr: f64, native_dpr: f64) -> Self {
        if !qt_dpr.is_finite() || !native_dpr.is_finite() || native_dpr <= 0.0 {
            return self;
        }
        let scale = qt_dpr / native_dpr;
        Self {
            x: ((self.x as f64) * scale).round() as i32,
            y: ((self.y as f64) * scale).round() as i32,
        }
    }
}

impl TryFrom<VlcValue> for CsdPoint {
    type Error = VlcError;

    fn try_from(value: VlcValue) -> VlcResult<Self> {
        match value {
            VlcValue::Coords { x, y } => Ok(Self { x, y }),
            _ => Err(VlcError::BadVar),
        }
    }
}

/// Platform backend identifier corresponding to `qt_csd_menu_platform`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CsdMenuPlatform {
    #[default]
    Unknown,
    Windows,
    Wayland,
    X11,
}

impl CsdMenuPlatform {
    /// Resolves platform enum from a Qt QPA platform name (matching `CSDMenuPrivate` ctor).
    pub fn from_platform_name(name: &str) -> Self {
        if name == "windows" || name == "direct2d" {
            Self::Windows
        } else if name.starts_with("wayland") {
            Self::Wayland
        } else if name == "xcb" {
            Self::X11
        } else {
            Self::Unknown
        }
    }
}

/// Window visibility states referenced by the fallback CSD menu.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CsdWindowVisibility {
    #[default]
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
}

/// Bitflag representation of `qt_csd_menu_window_state`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CsdWindowStateFlags(pub u32);

impl CsdWindowStateFlags {
    pub const NONE: Self = Self(0);
    pub const MAXIMIZED: Self = Self(1 << 0);
    pub const FULLSCREEN: Self = Self(1 << 1);
    pub const MINIMIZED: Self = Self(1 << 2);
    pub const FIXED_SIZE: Self = Self(1 << 3);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Actions exposed by the fallback CSD menu when no native system menu module handles `popup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CsdFallbackAction {
    Restore,
    Minimize,
    Maximize,
    ToggleAlwaysOnTop(bool),
    Close,
}

/// Descriptor of an entry in the fallback CSD menu.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CsdFallbackMenuItem {
    pub label: &'static str,
    pub action: CsdFallbackAction,
    pub enabled: bool,
    pub checkable: bool,
    pub checked: bool,
}

/// Pure-Rust representation of the forward-declared `MainCtx` context (`Q_MOC_INCLUDE("maininterface/mainctx.hpp")`).
///
/// Tracks window visibility, DPR scaling parameters, always-on-top state, and fixed-size status
/// needed by `CsdMenu` without coupling to external GUI headers.
#[derive(Debug)]
pub struct MainCtx {
    pub visibility: CsdWindowVisibility,
    pub fixed_size: bool,
    pub always_on_top: AtomicBool,
    pub qt_dpr: f64,
    pub native_dpr: f64,
    pub has_main_window: bool,
    pub is_rtl: bool,
}

impl Default for MainCtx {
    fn default() -> Self {
        Self {
            visibility: CsdWindowVisibility::Windowed,
            fixed_size: false,
            always_on_top: AtomicBool::new(false),
            qt_dpr: 1.0,
            native_dpr: 1.0,
            has_main_window: true,
            is_rtl: false,
        }
    }
}

impl MainCtx {
    /// Creates a new `MainCtx` with standard desktop defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether the main window is marked always-on-top.
    pub fn is_interface_always_on_top(&self) -> bool {
        self.always_on_top.load(Ordering::Relaxed)
    }

    /// Updates the always-on-top flag.
    pub fn set_interface_always_on_top(&self, on_top: bool) {
        self.always_on_top.store(on_top, Ordering::Relaxed);
    }

    /// Computes `CsdWindowStateFlags` for the current window state.
    pub fn window_state_flags(&self) -> CsdWindowStateFlags {
        let mut flags = CsdWindowStateFlags::NONE;
        match self.visibility {
            CsdWindowVisibility::Maximized => flags = flags.union(CsdWindowStateFlags::MAXIMIZED),
            CsdWindowVisibility::FullScreen => flags = flags.union(CsdWindowStateFlags::FULLSCREEN),
            CsdWindowVisibility::Minimized => flags = flags.union(CsdWindowStateFlags::MINIMIZED),
            CsdWindowVisibility::Windowed => {}
        }
        if self.fixed_size {
            flags = flags.union(CsdWindowStateFlags::FIXED_SIZE);
        }
        flags
    }

    /// Builds the fallback CSD menu items matching `CSDMenuPrivate::fallbackMenu`.
    pub fn build_fallback_menu_items(&self) -> Vec<CsdFallbackMenuItem> {
        let always_on_top = self.is_interface_always_on_top();
        vec![
            CsdFallbackMenuItem {
                label: "Restore",
                action: CsdFallbackAction::Restore,
                enabled: self.visibility != CsdWindowVisibility::Windowed,
                checkable: false,
                checked: false,
            },
            CsdFallbackMenuItem {
                label: "Minimize",
                action: CsdFallbackAction::Minimize,
                enabled: true,
                checkable: false,
                checked: false,
            },
            CsdFallbackMenuItem {
                label: "Maximized",
                action: CsdFallbackAction::Maximize,
                enabled: self.visibility != CsdWindowVisibility::Maximized,
                checkable: false,
                checked: false,
            },
            CsdFallbackMenuItem {
                label: "Always on top",
                action: CsdFallbackAction::ToggleAlwaysOnTop(!always_on_top),
                enabled: true,
                checkable: true,
                checked: always_on_top,
            },
            CsdFallbackMenuItem {
                label: "Close",
                action: CsdFallbackAction::Close,
                enabled: true,
                checkable: false,
                checked: false,
            },
        ]
    }
}

/// Initialization state of the native `qtcsdmenu` module inside `CsdMenuPrivate`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SystemMenuState {
    #[default]
    NeedInitialisation,
    Unavailable,
    Available,
}

/// Event payload passed to a native system menu provider during `popup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CsdMenuPopupEvent {
    pub platform: CsdMenuPlatform,
    pub position: CsdPoint,
    pub window_state: CsdWindowStateFlags,
}

/// Outcome of calling `CsdMenu::popup`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CsdPopupOutcome {
    /// Handled by the native `qtcsdmenu` backend at scaled coordinates.
    NativeSystemMenu(CsdMenuPopupEvent),
    /// Handled by the Qt/VLC fallback menu at logical coordinates.
    FallbackMenu {
        position: CsdPoint,
        items: Vec<CsdFallbackMenuItem>,
    },
}

/// Callback interface for an optional platform-native system menu module (`qtcsdmenu`).
pub trait CsdSystemMenuBackend: Send {
    /// Attempts to show the native system menu; returns `Ok(true)` if handled, `Ok(false)` to fall back.
    fn popup(&mut self, event: &CsdMenuPopupEvent) -> VlcResult<bool>;
}

/// Private implementation struct corresponding to `class CSDMenuPrivate`.
pub struct CsdMenuPrivate {
    system_menu_state: SystemMenuState,
    platform: CsdMenuPlatform,
    ctx: Option<Arc<MainCtx>>,
    menu_visible: bool,
    backend: Option<Box<dyn CsdSystemMenuBackend>>,
}

impl fmt::Debug for CsdMenuPrivate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CsdMenuPrivate")
            .field("system_menu_state", &self.system_menu_state)
            .field("platform", &self.platform)
            .field("has_ctx", &self.ctx.is_some())
            .field("menu_visible", &self.menu_visible)
            .field("has_backend", &self.backend.is_some())
            .finish()
    }
}

impl CsdMenuPrivate {
    /// Creates a new `CsdMenuPrivate` initialized for the given platform name.
    pub fn new(platform_name: &str) -> Self {
        Self {
            system_menu_state: SystemMenuState::NeedInitialisation,
            platform: CsdMenuPlatform::from_platform_name(platform_name),
            ctx: None,
            menu_visible: false,
            backend: None,
        }
    }

    /// Loads or probes the system menu backend, transitioning `system_menu_state`.
    pub fn load_module(&mut self) {
        self.system_menu_state = if self.backend.is_some() {
            SystemMenuState::Available
        } else {
            SystemMenuState::Unavailable
        };
    }

    /// Unloads the system menu module and resets state to `NeedInitialisation`.
    pub fn unload_module(&mut self) {
        self.backend = None;
        self.system_menu_state = SystemMenuState::NeedInitialisation;
    }

    /// Returns the active platform classification.
    pub const fn platform(&self) -> CsdMenuPlatform {
        self.platform
    }

    /// Returns the current module initialization state.
    pub const fn system_menu_state(&self) -> SystemMenuState {
        self.system_menu_state
    }
}

type CtxChangedCallback = Box<dyn FnMut(Option<&Arc<MainCtx>>) + Send>;
type MenuVisibleChangedCallback = Box<dyn FnMut(bool) + Send>;

/// Client-Side Decoration (CSD) window menu controller (`class CSDMenu : public QObject`).
///
/// Mirrors the public QML-invokable interface, properties (`ctx`, `menuVisible`), signals
/// (`ctx_changed`, `menu_visible_changed`), and `d_ptr` PIMPL encapsulation from
/// `modules/gui/qt/util/csdmenu.hpp`.
pub struct CsdMenu {
    d_ptr: Box<CsdMenuPrivate>,
    ctx_changed_listeners: Vec<CtxChangedCallback>,
    menu_visible_changed_listeners: Vec<MenuVisibleChangedCallback>,
}

impl fmt::Debug for CsdMenu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CsdMenu")
            .field("d_ptr", &self.d_ptr)
            .field("ctx_changed_listeners", &self.ctx_changed_listeners.len())
            .field(
                "menu_visible_changed_listeners",
                &self.menu_visible_changed_listeners.len(),
            )
            .finish()
    }
}

impl Default for CsdMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl CsdMenu {
    /// Constructs a `CsdMenu` (`explicit CSDMenu(QObject* parent = nullptr)`).
    pub fn new() -> Self {
        Self::with_platform("")
    }

    /// Constructs a `CsdMenu` configured for a specific Qt platform string (e.g., `"windows"`, `"wayland"`, `"xcb"`).
    pub fn with_platform(platform_name: &str) -> Self {
        Self {
            d_ptr: Box::new(CsdMenuPrivate::new(platform_name)),
            ctx_changed_listeners: Vec::new(),
            menu_visible_changed_listeners: Vec::new(),
        }
    }

    /// Installs an optional native `qtcsdmenu` backend and resets initialization state.
    pub fn set_system_menu_backend(&mut self, backend: Option<Box<dyn CsdSystemMenuBackend>>) {
        self.d_ptr.backend = backend;
        self.d_ptr.system_menu_state = SystemMenuState::NeedInitialisation;
    }

    /// Connects a listener to the `ctxChanged(MainCtx*)` signal.
    pub fn connect_ctx_changed<F>(&mut self, listener: F)
    where
        F: FnMut(Option<&Arc<MainCtx>>) + Send + 'static,
    {
        self.ctx_changed_listeners.push(Box::new(listener));
    }

    /// Connects a listener to the `menuVisibleChanged(bool)` signal.
    pub fn connect_menu_visible_changed<F>(&mut self, listener: F)
    where
        F: FnMut(bool) + Send + 'static,
    {
        self.menu_visible_changed_listeners.push(Box::new(listener));
    }

    /// Updates `menuVisible` and notifies connected `menuVisibleChanged` listeners.
    pub fn notify_menu_visible(&mut self, visible: bool) {
        self.d_ptr.menu_visible = visible;
        for listener in &mut self.menu_visible_changed_listeners {
            listener(visible);
        }
    }

    /// Property getter: `MainCtx* getCtx() const`.
    pub fn get_ctx(&self) -> Option<&Arc<MainCtx>> {
        self.d_ptr.ctx.as_ref()
    }

    /// Property setter: `void setCtx(MainCtx* ctx)`.
    ///
    /// Emits `ctx_changed` only if the `MainCtx` pointer identity actually changes.
    pub fn set_ctx(&mut self, ctx: Option<Arc<MainCtx>>) {
        let unchanged = match (&self.d_ptr.ctx, &ctx) {
            (Some(current), Some(next)) => Arc::ptr_eq(current, next),
            (None, None) => true,
            _ => false,
        };
        if unchanged {
            return;
        }
        self.d_ptr.ctx = ctx;
        let current = self.d_ptr.ctx.as_ref();
        for listener in &mut self.ctx_changed_listeners {
            listener(current);
        }
    }

    /// Property getter: `bool getMenuVisible() const`.
    pub fn get_menu_visible(&self) -> bool {
        self.d_ptr.menu_visible
    }

    /// Invokes `Q_INVOKABLE void popup(const QPoint &windowpos)`.
    ///
    /// Requires a bound `MainCtx` with an active main window. Lazily initializes the native
    /// system menu module on first call, scales coordinates by `qt_dpr / native_dpr`, and
    /// falls back to the standard window menu actions when unavailable or declined.
    pub fn popup(&mut self, windowpos: CsdPoint) -> VlcResult<CsdPopupOutcome> {
        let ctx = self.d_ptr.ctx.clone().ok_or(VlcError::NoObj)?;
        if !ctx.has_main_window {
            return Err(VlcError::NoObj);
        }

        if self.d_ptr.system_menu_state == SystemMenuState::NeedInitialisation {
            self.d_ptr.load_module();
        }

        if self.d_ptr.system_menu_state == SystemMenuState::Available {
            let scaled_pos = windowpos.scale_for_native_dpr(ctx.qt_dpr, ctx.native_dpr);
            let event = CsdMenuPopupEvent {
                platform: self.d_ptr.platform,
                position: scaled_pos,
                window_state: ctx.window_state_flags(),
            };
            if let Some(backend) = self.d_ptr.backend.as_mut() {
                if backend.popup(&event)? {
                    return Ok(CsdPopupOutcome::NativeSystemMenu(event));
                }
            }
        }

        self.notify_menu_visible(true);
        let items = ctx.build_fallback_menu_items();
        Ok(CsdPopupOutcome::FallbackMenu {
            position: windowpos,
            items,
        })
    }

    /// Read-only access to the underlying `d_ptr` PIMPL state.
    pub fn d_func(&self) -> &CsdMenuPrivate {
        &self.d_ptr
    }
}

impl Drop for CsdMenu {
    /// Destructor (`~CSDMenu()`), unloading any active system menu module.
    fn drop(&mut self) {
        self.d_ptr.unload_module();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct MockBackend {
        accept: bool,
        calls: Arc<AtomicUsize>,
    }

    impl CsdSystemMenuBackend for MockBackend {
        fn popup(&mut self, _event: &CsdMenuPopupEvent) -> VlcResult<bool> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            Ok(self.accept)
        }
    }

    #[test]
    fn ctx_property_and_signal_deduplication() {
        let mut menu = CsdMenu::new();
        let signal_count = Arc::new(AtomicUsize::new(0));
        let signal_count_clone = Arc::clone(&signal_count);
        menu.connect_ctx_changed(move |_| {
            signal_count_clone.fetch_add(1, Ordering::Relaxed);
        });

        assert!(menu.get_ctx().is_none());
        // Setting None again must not emit ctxChanged
        menu.set_ctx(None);
        assert_eq!(signal_count.load(Ordering::Relaxed), 0);

        let ctx = Arc::new(MainCtx::new());
        menu.set_ctx(Some(Arc::clone(&ctx)));
        assert_eq!(signal_count.load(Ordering::Relaxed), 1);
        assert!(menu.get_ctx().is_some());

        // Setting the identical Arc must not re-emit ctxChanged
        menu.set_ctx(Some(Arc::clone(&ctx)));
        assert_eq!(signal_count.load(Ordering::Relaxed), 1);

        // Changing to a new MainCtx emits ctxChanged
        menu.set_ctx(Some(Arc::new(MainCtx::new())));
        assert_eq!(signal_count.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn popup_requires_ctx_and_falls_back_with_visibility_signal() {
        let mut menu = CsdMenu::with_platform("xcb");
        assert_eq!(menu.d_func().platform(), CsdMenuPlatform::X11);
        assert_eq!(
            menu.popup(CsdPoint::new(10, 20)),
            Err(VlcError::NoObj)
        );

        let vis_events = Arc::new(std::sync::Mutex::new(Vec::new()));
        let vis_events_clone = Arc::clone(&vis_events);
        menu.connect_menu_visible_changed(move |visible| {
            vis_events_clone.lock().unwrap().push(visible);
        });

        let mut ctx = MainCtx::new();
        ctx.visibility = CsdWindowVisibility::Maximized;
        ctx.set_interface_always_on_top(true);
        menu.set_ctx(Some(Arc::new(ctx)));

        let outcome = menu.popup(CsdPoint::new(42, 84)).unwrap();
        assert!(menu.get_menu_visible());
        assert_eq!(menu.d_func().system_menu_state(), SystemMenuState::Unavailable);
        assert_eq!(*vis_events.lock().unwrap(), vec![true]);

        match outcome {
            CsdPopupOutcome::FallbackMenu { position, items } => {
                assert_eq!(position, CsdPoint::new(42, 84));
                assert_eq!(items.len(), 5);
                assert!(items[0].enabled); // Restore enabled when Maximized
                assert!(!items[2].enabled); // Maximized disabled when Maximized
                assert!(items[3].checkable && items[3].checked); // Always on top
            }
            other => panic!("expected fallback menu, got {other:?}"),
        }
    }

    #[test]
    fn popup_uses_native_backend_and_scales_dpr() {
        let mut menu = CsdMenu::with_platform("wayland-egl");
        assert_eq!(menu.d_func().platform(), CsdMenuPlatform::Wayland);

        let calls = Arc::new(AtomicUsize::new(0));
        menu.set_system_menu_backend(Some(Box::new(MockBackend {
            accept: true,
            calls: Arc::clone(&calls),
        })));

        let mut ctx = MainCtx::new();
        ctx.qt_dpr = 2.0;
        ctx.native_dpr = 1.0;
        ctx.fixed_size = true;
        ctx.visibility = CsdWindowVisibility::FullScreen;
        menu.set_ctx(Some(Arc::new(ctx)));

        let outcome = menu.popup(CsdPoint::new(15, 25)).unwrap();
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert_eq!(menu.d_func().system_menu_state(), SystemMenuState::Available);
        assert_eq!(
            outcome,
            CsdPopupOutcome::NativeSystemMenu(CsdMenuPopupEvent {
                platform: CsdMenuPlatform::Wayland,
                position: CsdPoint::new(30, 50),
                window_state: CsdWindowStateFlags::FULLSCREEN.union(CsdWindowStateFlags::FIXED_SIZE),
            })
        );
    }

    #[test]
    fn point_vlc_value_roundtrip_and_platform_detection() {
        let pt = CsdPoint::new(128, -64);
        let val = pt.to_vlc_value();
        assert_eq!(CsdPoint::try_from(val), Ok(pt));
        assert_eq!(CsdPoint::try_from(VlcValue::Bool(true)), Err(VlcError::BadVar));

        assert_eq!(
            CsdMenuPlatform::from_platform_name("windows"),
            CsdMenuPlatform::Windows
        );
        assert_eq!(
            CsdMenuPlatform::from_platform_name("direct2d"),
            CsdMenuPlatform::Windows
        );
        assert_eq!(
            CsdMenuPlatform::from_platform_name("cocoa"),
            CsdMenuPlatform::Unknown
        );
    }
}
