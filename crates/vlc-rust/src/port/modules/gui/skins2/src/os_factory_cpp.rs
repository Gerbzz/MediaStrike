//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/os_factory.cpp`
//! (and the `OSFactory` interface from `modules/gui/skins2/src/os_factory.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/os_factory.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::path::Path;

use crate::prelude::*;

/// Target OS backend corresponding to the compile-time `#ifdef` selection in
/// `os_factory.cpp` (`X11_SKINS`, `WIN32_SKINS`, `OS2_SKINS`, `MACOSX_SKINS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SkinsBackend {
    X11,
    Win32,
    Os2,
    MacOsX,
}

impl SkinsBackend {
    /// Selects the default skins2 OS backend for the current compilation target.
    pub const fn for_target_os() -> Self {
        if cfg!(target_os = "windows") {
            Self::Win32
        } else if cfg!(target_os = "macos") {
            Self::MacOsX
        } else {
            Self::X11
        }
    }

    /// Returns the canonical directory separator for this backend.
    pub const fn default_dir_separator(self) -> &'static str {
        match self {
            Self::Win32 | Self::Os2 => "\\",
            Self::X11 | Self::MacOsX => "/",
        }
    }
}

/// Cursor shapes exposed by `OSFactory::CursorType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CursorType {
    #[default]
    DefaultArrow,
    ResizeNs,
    ResizeWe,
    ResizeNwse,
    ResizeNesw,
    NoCursor,
}

/// Window role categories exposed by `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Rectangular geometry matching `SkinsRect` in `utils/position.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinsRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl SkinsRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width(self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    pub const fn height(self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }

    pub const fn is_empty(self) -> bool {
        self.width() <= 0 || self.height() <= 0
    }
}

/// Display monitor geometry returned by `OSFactory::getMonitorInfo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MonitorInfo {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl MonitorInfo {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn to_rect(self) -> SkinsRect {
        SkinsRect::new(
            self.x,
            self.y,
            self.x.saturating_add(self.width),
            self.y.saturating_add(self.height),
        )
    }
}

/// 2D screen coordinate returned by `OSFactory::getMousePos`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ScreenPoint {
    pub x: i32,
    pub y: i32,
}

/// Descriptor for an off-screen graphics buffer (`OSGraphics`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct GraphicsSurfaceSpec {
    pub width: i32,
    pub height: i32,
}

/// Window creation parameters passed to `OSFactory::createOSWindow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WindowCreateSpec {
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub parent_id: Option<u64>,
    pub window_type: WindowType,
}

/// Handle for a created OS window (`OSWindow`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OsWindowHandle {
    pub id: u64,
    pub spec: WindowCreateSpec,
}

/// Singleton event-loop state (`OSLoop`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OsLoopState {
    pub running: bool,
}

/// Abstract OS factory interface (`OSFactory` in `os_factory.hpp`).
pub trait OsFactory {
    /// Returns the backend flavor implemented by this factory.
    fn backend(&self) -> SkinsBackend;

    /// Initialization hook overloaded by concrete factories.
    /// Returning `false` causes `OsFactorySingleton` to discard the factory.
    fn init(&mut self) -> bool {
        true
    }

    /// Instantiates a graphics surface descriptor of size `(width, height)`.
    fn create_os_graphics(&mut self, width: i32, height: i32) -> VlcResult<GraphicsSurfaceSpec>;

    /// Gets or creates the singleton `OSLoop` state.
    fn get_os_loop(&mut self) -> VlcResult<&mut OsLoopState>;

    /// Destroys the `OSLoop` instance.
    fn destroy_os_loop(&mut self);

    /// Minimizes all skin windows.
    fn minimize(&mut self);

    /// Restores minimized skin windows.
    fn restore(&mut self);

    /// Adds the application icon to the system tray.
    fn add_in_tray(&mut self);

    /// Removes the application icon from the system tray.
    fn remove_from_tray(&mut self);

    /// Shows the application in the taskbar.
    fn add_in_task_bar(&mut self);

    /// Hides the application from the taskbar.
    fn remove_from_task_bar(&mut self);

    /// Creates a native window handle with the given parameters.
    fn create_os_window(&mut self, spec: WindowCreateSpec) -> VlcResult<OsWindowHandle>;

    /// Returns the platform directory separator.
    fn dir_separator(&self) -> &str;

    /// Returns the configured skin resource search paths.
    fn resource_path(&self) -> &[String];

    /// Returns primary screen width in pixels.
    fn screen_width(&self) -> i32;

    /// Returns primary screen height in pixels.
    fn screen_height(&self) -> i32;

    /// Queries monitor geometry containing `window_id`.
    fn monitor_info_for_window(&self, window_id: u64) -> Option<MonitorInfo>;

    /// Queries monitor geometry by 0-based monitor index.
    fn monitor_info_by_index(&self, num: usize) -> Option<MonitorInfo>;

    /// Returns the usable work area (screen area excluding taskbars).
    fn work_area(&self, window_type: WindowType) -> SkinsRect;

    /// Returns the current mouse cursor position in screen coordinates.
    fn mouse_pos(&self) -> ScreenPoint;

    /// Updates the active mouse cursor shape.
    fn change_cursor(&mut self, cursor: CursorType);

    /// Recursively deletes a directory.
    fn rm_dir(&mut self, path: &Path) -> VlcResult<()>;
}

/// Concrete `OsFactory` implementation parameterized by `SkinsBackend`.
#[derive(Debug, Clone)]
pub struct PlatformOsFactory {
    backend: SkinsBackend,
    init_succeeds: bool,
    initialized: bool,
    os_loop: Option<OsLoopState>,
    minimized: bool,
    in_tray: bool,
    in_task_bar: bool,
    cursor: CursorType,
    dir_separator: String,
    resource_paths: Vec<String>,
    monitors: Vec<MonitorInfo>,
    mouse: ScreenPoint,
    next_window_id: u64,
    windows: Vec<OsWindowHandle>,
}

impl PlatformOsFactory {
    /// Constructs a factory for the requested `SkinsBackend` with a default
    /// 1920x1080 primary monitor and platform directory separator.
    pub fn new(backend: SkinsBackend) -> Self {
        Self {
            backend,
            init_succeeds: true,
            initialized: false,
            os_loop: None,
            minimized: false,
            in_tray: false,
            in_task_bar: true,
            cursor: CursorType::DefaultArrow,
            dir_separator: backend.default_dir_separator().to_string(),
            resource_paths: Vec::new(),
            monitors: vec![MonitorInfo::new(0, 0, 1920, 1080)],
            mouse: ScreenPoint::default(),
            next_window_id: 1,
            windows: Vec::new(),
        }
    }

    /// Configures whether `init()` succeeds or fails (for deterministic error testing).
    pub fn with_init_succeeds(mut self, succeeds: bool) -> Self {
        self.init_succeeds = succeeds;
        self
    }

    pub fn with_resource_paths(mut self, paths: Vec<String>) -> Self {
        self.resource_paths = paths;
        self
    }

    pub fn with_monitors(mut self, monitors: Vec<MonitorInfo>) -> Self {
        self.monitors = monitors;
        self
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn is_minimized(&self) -> bool {
        self.minimized
    }

    pub fn is_in_tray(&self) -> bool {
        self.in_tray
    }

    pub fn is_in_task_bar(&self) -> bool {
        self.in_task_bar
    }

    pub fn cursor(&self) -> CursorType {
        self.cursor
    }
}

impl OsFactory for PlatformOsFactory {
    fn backend(&self) -> SkinsBackend {
        self.backend
    }

    fn init(&mut self) -> bool {
        if self.init_succeeds {
            self.initialized = true;
            true
        } else {
            self.initialized = false;
            false
        }
    }

    fn create_os_graphics(&mut self, width: i32, height: i32) -> VlcResult<GraphicsSurfaceSpec> {
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "graphics dimensions must be positive, got {width}x{height}"
            )));
        }
        Ok(GraphicsSurfaceSpec { width, height })
    }

    fn get_os_loop(&mut self) -> VlcResult<&mut OsLoopState> {
        if self.os_loop.is_none() {
            self.os_loop = Some(OsLoopState { running: true });
        }
        self.os_loop
            .as_mut()
            .ok_or_else(|| VlcError::Generic("failed to initialize OSLoop".to_string()))
    }

    fn destroy_os_loop(&mut self) {
        self.os_loop = None;
    }

    fn minimize(&mut self) {
        self.minimized = true;
    }

    fn restore(&mut self) {
        self.minimized = false;
    }

    fn add_in_tray(&mut self) {
        self.in_tray = true;
    }

    fn remove_from_tray(&mut self) {
        self.in_tray = false;
    }

    fn add_in_task_bar(&mut self) {
        self.in_task_bar = true;
    }

    fn remove_from_task_bar(&mut self) {
        self.in_task_bar = false;
    }

    fn create_os_window(&mut self, spec: WindowCreateSpec) -> VlcResult<OsWindowHandle> {
        if let Some(parent_id) = spec.parent_id {
            if !self.windows.iter().any(|w| w.id == parent_id) {
                return Err(VlcError::NotFound(format!(
                    "parent window {parent_id} not registered"
                )));
            }
        }
        let id = self.next_window_id;
        self.next_window_id = self.next_window_id.saturating_add(1);
        let handle = OsWindowHandle { id, spec };
        self.windows.push(handle);
        Ok(handle)
    }

    fn dir_separator(&self) -> &str {
        &self.dir_separator
    }

    fn resource_path(&self) -> &[String] {
        &self.resource_paths
    }

    fn screen_width(&self) -> i32 {
        self.monitors.first().map_or(0, |m| m.width)
    }

    fn screen_height(&self) -> i32 {
        self.monitors.first().map_or(0, |m| m.height)
    }

    fn monitor_info_for_window(&self, window_id: u64) -> Option<MonitorInfo> {
        if self.windows.iter().any(|w| w.id == window_id) {
            self.monitors.first().copied()
        } else {
            None
        }
    }

    fn monitor_info_by_index(&self, num: usize) -> Option<MonitorInfo> {
        self.monitors.get(num).copied()
    }

    fn work_area(&self, _window_type: WindowType) -> SkinsRect {
        self.monitors
            .first()
            .copied()
            .map(MonitorInfo::to_rect)
            .unwrap_or_default()
    }

    fn mouse_pos(&self) -> ScreenPoint {
        self.mouse
    }

    fn change_cursor(&mut self, cursor: CursorType) {
        self.cursor = cursor;
    }

    fn rm_dir(&mut self, path: &Path) -> VlcResult<()> {
        if path.as_os_str().is_empty() {
            return Err(VlcError::InvalidArg("empty directory path".to_string()));
        }
        std::fs::remove_dir_all(path).map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                VlcError::NotFound(format!("{}: {err}", path.display()))
            } else {
                VlcError::Io(format!("{}: {err}", path.display()))
            }
        })
    }
}

/// Rust equivalent of the `intf_sys_t` fields owned by skins2 (`p_osFactory`,
/// `b_error`, and initialization timestamp).
#[derive(Default)]
pub struct SkinsIntfSys {
    pub os_factory: Option<Box<dyn OsFactory>>,
    pub b_error: bool,
    pub init_tick: VlcTick,
}

impl SkinsIntfSys {
    pub fn new() -> Self {
        Self {
            os_factory: None,
            b_error: false,
            init_tick: VLC_TICK_INVALID,
        }
    }
}

/// Singleton lifecycle manager porting `OSFactory::instance(intf_thread_t *)`
/// and `OSFactory::destroy(intf_thread_t *)` from `os_factory.cpp`.
pub struct OsFactorySingleton;

impl OsFactorySingleton {
    /// Port of `OSFactory *OSFactory::instance( intf_thread_t *pIntf )`.
    ///
    /// Lazily instantiates the factory using `builder` when `intf.os_factory`
    /// is `None`, calls `init()`, caches the instance on success, or drops it
    /// immediately and returns `None` when initialization fails.
    pub fn instance_with<F>(
        intf: &mut SkinsIntfSys,
        builder: F,
    ) -> Option<&mut (dyn OsFactory + 'static)>
    where
        F: FnOnce() -> Box<dyn OsFactory>,
    {
        if intf.os_factory.is_none() {
            let mut factory = builder();
            if factory.init() {
                intf.os_factory = Some(factory);
                intf.b_error = false;
            } else {
                // Initialization failed: drop immediately without storing.
                drop(factory);
                intf.b_error = true;
                return None;
            }
        }
        intf.os_factory.as_deref_mut()
    }

    /// Error-reporting variant of `instance_with` returning `VlcResult`.
    pub fn try_instance_with<F>(
        intf: &mut SkinsIntfSys,
        builder: F,
    ) -> VlcResult<&mut (dyn OsFactory + 'static)>
    where
        F: FnOnce() -> VlcResult<Box<dyn OsFactory>>,
    {
        if intf.os_factory.is_none() {
            let mut factory = match builder() {
                Ok(factory) => factory,
                Err(err) => {
                    intf.b_error = true;
                    return Err(err);
                }
            };
            if factory.init() {
                intf.os_factory = Some(factory);
                intf.b_error = false;
            } else {
                drop(factory);
                intf.b_error = true;
                return Err(VlcError::Generic(
                    "OSFactory initialization failed".to_string(),
                ));
            }
        }
        intf.os_factory.as_deref_mut().ok_or(VlcError::NoObj)
    }

    /// Instantiates (or returns the cached) `PlatformOsFactory` for `backend`.
    pub fn instance_for_backend(
        intf: &mut SkinsIntfSys,
        backend: SkinsBackend,
    ) -> Option<&mut (dyn OsFactory + 'static)> {
        Self::instance_with(intf, || Box::new(PlatformOsFactory::new(backend)))
    }

    /// Instantiates (or returns the cached) `PlatformOsFactory` for the host OS.
    pub fn instance(intf: &mut SkinsIntfSys) -> Option<&mut (dyn OsFactory + 'static)> {
        Self::instance_for_backend(intf, SkinsBackend::for_target_os())
    }

    /// Port of `void OSFactory::destroy( intf_thread_t *pIntf )`.
    ///
    /// Drops the cached `OsFactory` (if present) and resets `os_factory` to `None`.
    pub fn destroy(intf: &mut SkinsIntfSys) {
        intf.os_factory = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    struct ProbeFactory {
        init_ok: bool,
        dropped: Rc<Cell<bool>>,
        inner: PlatformOsFactory,
    }

    impl Drop for ProbeFactory {
        fn drop(&mut self) {
            self.dropped.set(true);
        }
    }

    impl OsFactory for ProbeFactory {
        fn backend(&self) -> SkinsBackend {
            self.inner.backend()
        }

        fn init(&mut self) -> bool {
            self.init_ok && self.inner.init()
        }

        fn create_os_graphics(&mut self, width: i32, height: i32) -> VlcResult<GraphicsSurfaceSpec> {
            self.inner.create_os_graphics(width, height)
        }

        fn get_os_loop(&mut self) -> VlcResult<&mut OsLoopState> {
            self.inner.get_os_loop()
        }

        fn destroy_os_loop(&mut self) {
            self.inner.destroy_os_loop();
        }

        fn minimize(&mut self) {
            self.inner.minimize();
        }

        fn restore(&mut self) {
            self.inner.restore();
        }

        fn add_in_tray(&mut self) {
            self.inner.add_in_tray();
        }

        fn remove_from_tray(&mut self) {
            self.inner.remove_from_tray();
        }

        fn add_in_task_bar(&mut self) {
            self.inner.add_in_task_bar();
        }

        fn remove_from_task_bar(&mut self) {
            self.inner.remove_from_task_bar();
        }

        fn create_os_window(&mut self, spec: WindowCreateSpec) -> VlcResult<OsWindowHandle> {
            self.inner.create_os_window(spec)
        }

        fn dir_separator(&self) -> &str {
            self.inner.dir_separator()
        }

        fn resource_path(&self) -> &[String] {
            self.inner.resource_path()
        }

        fn screen_width(&self) -> i32 {
            self.inner.screen_width()
        }

        fn screen_height(&self) -> i32 {
            self.inner.screen_height()
        }

        fn monitor_info_for_window(&self, window_id: u64) -> Option<MonitorInfo> {
            self.inner.monitor_info_for_window(window_id)
        }

        fn monitor_info_by_index(&self, num: usize) -> Option<MonitorInfo> {
            self.inner.monitor_info_by_index(num)
        }

        fn work_area(&self, window_type: WindowType) -> SkinsRect {
            self.inner.work_area(window_type)
        }

        fn mouse_pos(&self) -> ScreenPoint {
            self.inner.mouse_pos()
        }

        fn change_cursor(&mut self, cursor: CursorType) {
            self.inner.change_cursor(cursor);
        }

        fn rm_dir(&mut self, path: &Path) -> VlcResult<()> {
            self.inner.rm_dir(path)
        }
    }

    #[test]
    fn instance_caches_singleton_and_skips_recreation() {
        let mut intf = SkinsIntfSys::new();
        let builds = Cell::new(0usize);

        let first = OsFactorySingleton::instance_with(&mut intf, || {
            builds.set(builds.get() + 1);
            Box::new(PlatformOsFactory::new(SkinsBackend::X11))
        });
        assert!(first.is_some());
        assert_eq!(first.unwrap().backend(), SkinsBackend::X11);
        assert_eq!(builds.get(), 1);
        assert!(!intf.b_error);

        let second = OsFactorySingleton::instance_with(&mut intf, || {
            builds.set(builds.get() + 1);
            Box::new(PlatformOsFactory::new(SkinsBackend::Win32))
        });
        assert!(second.is_some());
        assert_eq!(second.unwrap().backend(), SkinsBackend::X11);
        assert_eq!(builds.get(), 1);
    }

    #[test]
    fn failed_init_drops_factory_and_leaves_slot_empty() {
        let mut intf = SkinsIntfSys::new();
        let dropped = Rc::new(Cell::new(false));
        let dropped_clone = Rc::clone(&dropped);

        let res = OsFactorySingleton::instance_with(&mut intf, || {
            Box::new(ProbeFactory {
                init_ok: false,
                dropped: dropped_clone,
                inner: PlatformOsFactory::new(SkinsBackend::MacOsX),
            })
        });

        assert!(res.is_none());
        assert!(dropped.get());
        assert!(intf.os_factory.is_none());
        assert!(intf.b_error);
    }

    #[test]
    fn destroy_drops_instance_and_allows_reinitialization() {
        let mut intf = SkinsIntfSys::new();
        let dropped = Rc::new(Cell::new(false));
        let dropped_clone = Rc::clone(&dropped);

        let created = OsFactorySingleton::instance_with(&mut intf, || {
            Box::new(ProbeFactory {
                init_ok: true,
                dropped: dropped_clone,
                inner: PlatformOsFactory::new(SkinsBackend::Win32),
            })
        });
        assert!(created.is_some());
        assert!(!dropped.get());

        OsFactorySingleton::destroy(&mut intf);
        assert!(dropped.get());
        assert!(intf.os_factory.is_none());

        // Idempotent second destroy and clean recreation
        OsFactorySingleton::destroy(&mut intf);
        let recreated = OsFactorySingleton::instance_for_backend(&mut intf, SkinsBackend::Os2);
        assert_eq!(recreated.unwrap().backend(), SkinsBackend::Os2);
    }

    #[test]
    fn platform_factory_geometry_window_and_validation() {
        let mut factory = PlatformOsFactory::new(SkinsBackend::Win32).with_monitors(vec![
            MonitorInfo::new(0, 0, 1920, 1080),
            MonitorInfo::new(1920, 0, 1280, 720),
        ]);
        assert!(factory.init());
        assert_eq!(factory.dir_separator(), "\\");
        assert_eq!(SkinsBackend::X11.default_dir_separator(), "/");
        assert_eq!(factory.screen_width(), 1920);
        assert_eq!(factory.screen_height(), 1080);
        assert_eq!(
            factory.monitor_info_by_index(1),
            Some(MonitorInfo::new(1920, 0, 1280, 720))
        );
        assert!(factory.monitor_info_by_index(2).is_none());
        assert_eq!(
            factory.work_area(WindowType::TopWindow),
            SkinsRect::new(0, 0, 1920, 1080)
        );

        assert!(factory.create_os_graphics(0, 100).is_err());
        assert_eq!(
            factory.create_os_graphics(640, 480).unwrap(),
            GraphicsSurfaceSpec {
                width: 640,
                height: 480,
            }
        );

        let win = factory
            .create_os_window(WindowCreateSpec {
                drag_drop: true,
                play_on_drop: false,
                parent_id: None,
                window_type: WindowType::TopWindow,
            })
            .unwrap();
        assert!(factory.monitor_info_for_window(win.id).is_some());
        assert!(factory.rm_dir(Path::new("")).is_err());
    }

    #[test]
    fn try_instance_with_handles_builder_and_init_errors_and_caches_success() {
        let mut intf = SkinsIntfSys::new();

        let err = OsFactorySingleton::try_instance_with(&mut intf, || Err(VlcError::NoMem));
        assert!(matches!(err, Err(VlcError::NoMem)));
        assert!(intf.b_error);
        assert!(intf.os_factory.is_none());

        let err = OsFactorySingleton::try_instance_with(&mut intf, || {
            Ok(Box::new(
                PlatformOsFactory::new(SkinsBackend::X11).with_init_succeeds(false),
            ))
        });
        assert!(matches!(err, Err(VlcError::Generic(_))));
        assert!(intf.b_error);
        assert!(intf.os_factory.is_none());

        let ok = OsFactorySingleton::try_instance_with(&mut intf, || {
            Ok(Box::new(PlatformOsFactory::new(SkinsBackend::MacOsX)))
        })
        .expect("factory should initialize");
        assert_eq!(ok.backend(), SkinsBackend::MacOsX);
        assert!(!intf.b_error);

        let cached = OsFactorySingleton::instance(&mut intf).expect("cached factory");
        assert_eq!(cached.backend(), SkinsBackend::MacOsX);
    }
}
