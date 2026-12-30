//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_resize.hpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/skins2/commands/cmd_resize.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (VLC project provenance: LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Defines the skins2 resize and fullscreen commands:
//! - [`CmdResize`] (`"resize"`)
//! - [`CmdResizeVout`] (`"resize vout"`)
//! - [`CmdSetFullscreen`] (`"toggle fullscreen"`)

use crate::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Command type identifier returned by [`CmdResize::get_type`].
pub const CMD_TYPE_RESIZE: &str = "resize";

/// Command type identifier returned by [`CmdResizeVout::get_type`].
pub const CMD_TYPE_RESIZE_VOUT: &str = "resize vout";

/// Command type identifier returned by [`CmdSetFullscreen::get_type`].
pub const CMD_TYPE_TOGGLE_FULLSCREEN: &str = "toggle fullscreen";

/// Opaque identifier for a skins2 interface instance (`intf_thread_t`).
pub type IntfId = u64;

/// Opaque identifier for a skin layout (`GenericLayout`).
pub type LayoutId = u64;

/// Opaque identifier for a VLC video output window (`struct vlc_window`).
pub type WindowId = u64;

/// Minimal representation of a skins2 `GenericLayout` target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericLayout {
    pub id: LayoutId,
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub min_height: i32,
    /// Optional upper bound (`<= 0` means unbounded).
    pub max_width: i32,
    /// Optional upper bound (`<= 0` means unbounded).
    pub max_height: i32,
}

impl Default for GenericLayout {
    fn default() -> Self {
        Self {
            id: 0,
            width: 0,
            height: 0,
            min_width: 0,
            min_height: 0,
            max_width: 0,
            max_height: 0,
        }
    }
}

impl GenericLayout {
    /// Creates a new layout with the given initial dimensions.
    pub fn new(id: LayoutId, width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "layout dimensions must be non-negative, got {width}x{height}"
            )));
        }
        Ok(Self {
            id,
            width,
            height,
            ..Self::default()
        })
    }

    /// Configures optional min/max resize constraints (`max <= 0` disables the upper clamp).
    pub fn with_bounds(
        mut self,
        min_width: i32,
        min_height: i32,
        max_width: i32,
        max_height: i32,
    ) -> VlcResult<Self> {
        if min_width < 0 || min_height < 0 {
            return Err(VlcError::InvalidArg(
                "minimum layout dimensions must be non-negative".to_string(),
            ));
        }
        if max_width > 0 && max_width < min_width {
            return Err(VlcError::InvalidArg(
                "max_width cannot be smaller than min_width".to_string(),
            ));
        }
        if max_height > 0 && max_height < min_height {
            return Err(VlcError::InvalidArg(
                "max_height cannot be smaller than min_height".to_string(),
            ));
        }
        self.min_width = min_width;
        self.min_height = min_height;
        self.max_width = max_width;
        self.max_height = max_height;
        Ok(self)
    }

    /// Resizes the layout, clamping to configured min/max bounds.
    pub fn resize(&mut self, width: i32, height: i32) -> VlcResult<()> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "resize dimensions must be non-negative, got {width}x{height}"
            )));
        }
        let mut clamped_w = width.max(self.min_width);
        let mut clamped_h = height.max(self.min_height);
        if self.max_width > 0 {
            clamped_w = clamped_w.min(self.max_width);
        }
        if self.max_height > 0 {
            clamped_h = clamped_h.min(self.max_height);
        }
        self.width = clamped_w;
        self.height = clamped_h;
        Ok(())
    }
}

/// Representation of a VLC window (`struct vlc_window`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcWindow {
    pub id: WindowId,
    pub width: i32,
    pub height: i32,
    pub fullscreen: bool,
}

impl VlcWindow {
    /// Creates a new `VlcWindow` with initial dimensions.
    pub fn new(id: WindowId, width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "window dimensions must be non-negative, got {width}x{height}"
            )));
        }
        Ok(Self {
            id,
            width,
            height,
            fullscreen: false,
        })
    }
}

/// Forward-declared video control reference (`CtrlVideo`) associated with a `VlcWindow`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CtrlVideo {
    pub id: u64,
    pub window_id: Option<WindowId>,
    pub width: i32,
    pub height: i32,
}

/// Skins2 window manager (`WindowManager`) responsible for applying layout resizes.
#[derive(Debug, Default)]
pub struct WindowManager {
    resize_count: AtomicUsize,
}

impl WindowManager {
    /// Creates a new `WindowManager`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resizes `layout` to `(width, height)`.
    ///
    /// Mirrors `WindowManager::resize(GenericLayout&, int, int)` called on `const WindowManager&`.
    pub fn resize(&self, layout: &mut GenericLayout, width: i32, height: i32) -> VlcResult<()> {
        layout.resize(width, height)?;
        self.resize_count.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    /// Returns the total number of successful layout resizes dispatched through this manager.
    pub fn resize_count(&self) -> usize {
        self.resize_count.load(Ordering::Relaxed)
    }
}

/// Skins2 video output manager (`VoutManager`) controlling vout window size and fullscreen state.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VoutManager {
    pub size_updates: usize,
    pub fullscreen_updates: usize,
}

impl VoutManager {
    /// Creates a new `VoutManager`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Updates the size of the given `VlcWindow` (`setSizeWnd`).
    pub fn set_size_wnd(&mut self, wnd: &mut VlcWindow, width: i32, height: i32) -> VlcResult<()> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "vout window dimensions must be non-negative, got {width}x{height}"
            )));
        }
        wnd.width = width;
        wnd.height = height;
        self.size_updates += 1;
        Ok(())
    }

    /// Sets the fullscreen state of the given `VlcWindow` (`setFullscreenWnd`).
    pub fn set_fullscreen_wnd(&mut self, wnd: &mut VlcWindow, fullscreen: bool) -> VlcResult<()> {
        wnd.fullscreen = fullscreen;
        self.fullscreen_updates += 1;
        Ok(())
    }
}

/// Skins2 interface thread context (`intf_thread_t`) owning the `VoutManager`.
#[derive(Debug, Default)]
pub struct IntfThread {
    pub id: IntfId,
    pub vout_manager: Mutex<VoutManager>,
}

impl IntfThread {
    /// Creates a new `IntfThread` with the given identifier.
    pub fn new(id: IntfId) -> Self {
        Self {
            id,
            vout_manager: Mutex::new(VoutManager::new()),
        }
    }
}

/// Base command trait mirroring `CmdGeneric` from `cmd_generic.hpp`.
pub trait CmdGeneric: Send + Sync {
    /// Executes the command's action.
    fn execute(&mut self) -> VlcResult<()>;

    /// Returns the command type string.
    fn get_type(&self) -> &str;

    /// Returns whether this command may be removed during command-queue reduction.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }

    /// Returns the associated interface thread identifier.
    fn intf_id(&self) -> IntfId;
}

/// Command to resize a layout (`CmdResize`).
#[derive(Debug, Clone)]
pub struct CmdResize {
    intf: Arc<IntfThread>,
    window_manager: Arc<WindowManager>,
    layout: Arc<Mutex<GenericLayout>>,
    width: i32,
    height: i32,
}

impl CmdResize {
    /// Creates a command to resize `layout` to `(width, height)` via `window_manager`.
    pub fn new(
        intf: Arc<IntfThread>,
        window_manager: Arc<WindowManager>,
        layout: Arc<Mutex<GenericLayout>>,
        width: i32,
        height: i32,
    ) -> Self {
        Self {
            intf,
            window_manager,
            layout,
            width,
            height,
        }
    }

    /// Target width requested by this command.
    pub fn width(&self) -> i32 {
        self.width
    }

    /// Target height requested by this command.
    pub fn height(&self) -> i32 {
        self.height
    }

    /// Returns a handle to the target layout.
    pub fn layout(&self) -> &Arc<Mutex<GenericLayout>> {
        &self.layout
    }

    /// Returns a handle to the associated window manager.
    pub fn window_manager(&self) -> &Arc<WindowManager> {
        &self.window_manager
    }
}

impl CmdGeneric for CmdResize {
    fn execute(&mut self) -> VlcResult<()> {
        let mut layout = self
            .layout
            .lock()
            .map_err(|_| VlcError::Generic("layout lock poisoned".to_string()))?;
        self.window_manager
            .resize(&mut layout, self.width, self.height)
    }

    fn get_type(&self) -> &str {
        CMD_TYPE_RESIZE
    }

    fn intf_id(&self) -> IntfId {
        self.intf.id
    }
}

/// Command to resize the video output window (`CmdResizeVout`).
#[derive(Debug, Clone)]
pub struct CmdResizeVout {
    intf: Arc<IntfThread>,
    wnd: Arc<Mutex<VlcWindow>>,
    width: i32,
    height: i32,
}

impl CmdResizeVout {
    /// Creates a command to resize `wnd` to `(width, height)`.
    pub fn new(
        intf: Arc<IntfThread>,
        wnd: Arc<Mutex<VlcWindow>>,
        width: i32,
        height: i32,
    ) -> Self {
        Self {
            intf,
            wnd,
            width,
            height,
        }
    }

    /// Target width requested by this command.
    pub fn width(&self) -> i32 {
        self.width
    }

    /// Target height requested by this command.
    pub fn height(&self) -> i32 {
        self.height
    }

    /// Returns a handle to the target video output window.
    pub fn window(&self) -> &Arc<Mutex<VlcWindow>> {
        &self.wnd
    }
}

impl CmdGeneric for CmdResizeVout {
    fn execute(&mut self) -> VlcResult<()> {
        let mut vout_mgr = self
            .intf
            .vout_manager
            .lock()
            .map_err(|_| VlcError::Generic("vout manager lock poisoned".to_string()))?;
        let mut wnd = self
            .wnd
            .lock()
            .map_err(|_| VlcError::Generic("vlc_window lock poisoned".to_string()))?;
        vout_mgr.set_size_wnd(&mut wnd, self.width, self.height)
    }

    fn get_type(&self) -> &str {
        CMD_TYPE_RESIZE_VOUT
    }

    fn intf_id(&self) -> IntfId {
        self.intf.id
    }
}

/// Command to toggle fullscreen on a video output window (`CmdSetFullscreen`).
#[derive(Debug, Clone)]
pub struct CmdSetFullscreen {
    intf: Arc<IntfThread>,
    wnd: Arc<Mutex<VlcWindow>>,
    fullscreen: bool,
}

impl CmdSetFullscreen {
    /// Creates a command to set the fullscreen state of `wnd`.
    pub fn new(
        intf: Arc<IntfThread>,
        wnd: Arc<Mutex<VlcWindow>>,
        fullscreen: bool,
    ) -> Self {
        Self {
            intf,
            wnd,
            fullscreen,
        }
    }

    /// Target fullscreen state requested by this command.
    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// Returns a handle to the target video output window.
    pub fn window(&self) -> &Arc<Mutex<VlcWindow>> {
        &self.wnd
    }
}

impl CmdGeneric for CmdSetFullscreen {
    fn execute(&mut self) -> VlcResult<()> {
        let mut vout_mgr = self
            .intf
            .vout_manager
            .lock()
            .map_err(|_| VlcError::Generic("vout manager lock poisoned".to_string()))?;
        let mut wnd = self
            .wnd
            .lock()
            .map_err(|_| VlcError::Generic("vlc_window lock poisoned".to_string()))?;
        vout_mgr.set_fullscreen_wnd(&mut wnd, self.fullscreen)
    }

    fn get_type(&self) -> &str {
        CMD_TYPE_TOGGLE_FULLSCREEN
    }

    fn intf_id(&self) -> IntfId {
        self.intf.id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmd_resize_updates_layout_and_respects_bounds() {
        let intf = Arc::new(IntfThread::new(1));
        let wm = Arc::new(WindowManager::new());
        let layout = Arc::new(Mutex::new(
            GenericLayout::new(10, 320, 240)
                .unwrap()
                .with_bounds(100, 80, 1920, 1080)
                .unwrap(),
        ));

        let mut cmd = CmdResize::new(Arc::clone(&intf), Arc::clone(&wm), Arc::clone(&layout), 800, 600);
        assert_eq!(cmd.get_type(), "resize");
        assert_eq!(cmd.intf_id(), 1);
        assert_eq!(cmd.width(), 800);
        assert_eq!(cmd.height(), 600);
        cmd.execute().unwrap();

        {
            let guard = layout.lock().unwrap();
            assert_eq!((guard.width, guard.height), (800, 600));
        }
        assert_eq!(wm.resize_count(), 1);

        // Verify min/max clamping
        let mut clamp_cmd = CmdResize::new(Arc::clone(&intf), Arc::clone(&wm), Arc::clone(&layout), 20, 4000);
        clamp_cmd.execute().unwrap();
        {
            let guard = layout.lock().unwrap();
            assert_eq!((guard.width, guard.height), (100, 1080));
        }

        // Verify invalid negative dimensions fail cleanly
        let mut invalid_cmd = CmdResize::new(intf, Arc::clone(&wm), Arc::clone(&layout), -1, 200);
        assert!(matches!(invalid_cmd.execute(), Err(VlcError::InvalidArg(_))));
        assert_eq!(wm.resize_count(), 2);
    }

    #[test]
    fn cmd_resize_vout_updates_window_size() {
        let intf = Arc::new(IntfThread::new(42));
        let wnd = Arc::new(Mutex::new(VlcWindow::new(7, 640, 480).unwrap()));

        let mut cmd = CmdResizeVout::new(Arc::clone(&intf), Arc::clone(&wnd), 1280, 720);
        assert_eq!(cmd.get_type(), "resize vout");
        assert_eq!(cmd.intf_id(), 42);
        cmd.execute().unwrap();

        {
            let w = wnd.lock().unwrap();
            assert_eq!(w.width, 1280);
            assert_eq!(w.height, 720);
            assert!(!w.fullscreen);
        }
        assert_eq!(intf.vout_manager.lock().unwrap().size_updates, 1);

        let mut invalid = CmdResizeVout::new(intf, wnd, 640, -10);
        assert!(matches!(invalid.execute(), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn cmd_set_fullscreen_toggles_window_fullscreen() {
        let intf = Arc::new(IntfThread::new(9));
        let wnd = Arc::new(Mutex::new(VlcWindow::new(3, 800, 600).unwrap()));

        let mut enter_fs = CmdSetFullscreen::new(Arc::clone(&intf), Arc::clone(&wnd), true);
        assert_eq!(enter_fs.get_type(), "toggle fullscreen");
        assert!(enter_fs.is_fullscreen());
        enter_fs.execute().unwrap();
        assert!(wnd.lock().unwrap().fullscreen);

        let mut exit_fs = CmdSetFullscreen::new(Arc::clone(&intf), Arc::clone(&wnd), false);
        assert!(!exit_fs.is_fullscreen());
        exit_fs.execute().unwrap();
        assert!(!wnd.lock().unwrap().fullscreen);
        assert_eq!(intf.vout_manager.lock().unwrap().fullscreen_updates, 2);
    }

    #[test]
    fn polymorphic_cmd_generic_queue_dispatch() {
        let intf = Arc::new(IntfThread::new(5));
        let wm = Arc::new(WindowManager::new());
        let layout = Arc::new(Mutex::new(GenericLayout::new(1, 100, 100).unwrap()));
        let wnd = Arc::new(Mutex::new(VlcWindow::new(2, 100, 100).unwrap()));

        let mut queue: Vec<Box<dyn CmdGeneric>> = vec![
            Box::new(CmdResize::new(
                Arc::clone(&intf),
                Arc::clone(&wm),
                Arc::clone(&layout),
                500,
                300,
            )),
            Box::new(CmdResizeVout::new(
                Arc::clone(&intf),
                Arc::clone(&wnd),
                1024,
                768,
            )),
            Box::new(CmdSetFullscreen::new(
                Arc::clone(&intf),
                Arc::clone(&wnd),
                true,
            )),
        ];

        assert!(queue[0].check_remove(queue[1].as_ref()));
        for cmd in &mut queue {
            cmd.execute().unwrap();
        }

        let layout_guard = layout.lock().unwrap();
        assert_eq!((layout_guard.width, layout_guard.height), (500, 300));
        let wnd_guard = wnd.lock().unwrap();
        assert_eq!((wnd_guard.width, wnd_guard.height, wnd_guard.fullscreen), (1024, 768, true));
    }
}
