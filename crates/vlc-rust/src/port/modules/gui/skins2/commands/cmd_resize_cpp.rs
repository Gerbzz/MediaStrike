//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_resize.cpp`
//! (with command interface contracts from `modules/gui/skins2/commands/cmd_resize.hpp`
//! and `modules/gui/skins2/commands/cmd_generic.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (as published by the Free Software Foundation)

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::prelude::*;

/// Command type identifier returned by [`CmdResize::get_type`].
pub const CMD_TYPE_RESIZE: &str = "resize";

/// Command type identifier returned by [`CmdResizeVout::get_type`].
pub const CMD_TYPE_RESIZE_VOUT: &str = "resize vout";

/// Command type identifier returned by [`CmdSetFullscreen::get_type`].
pub const CMD_TYPE_TOGGLE_FULLSCREEN: &str = "toggle fullscreen";

/// Opaque handle identifying a VLC video output window (`vlc_window_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcWindowId(pub usize);

impl VlcWindowId {
    /// Sentinel representing a null `vlc_window_t *`.
    pub const NULL: Self = Self(0);

    /// Creates a window handle from a non-zero identifier.
    pub const fn new(id: usize) -> Self {
        Self(id)
    }

    /// Returns `true` if this handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Base command interface corresponding to skins2 `CmdGeneric`.
pub trait CmdGeneric {
    /// Executes the command's side effect.
    fn execute(&mut self);

    /// Returns the human-readable command type string (`CmdGeneric::getType`).
    fn get_type(&self) -> &'static str {
        ""
    }

    /// Checks whether this command may be removed during queue reduction (`CmdGeneric::checkRemove`).
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Target skin layout interface corresponding to `GenericLayout`.
pub trait SkinsLayout {
    /// Resizes the layout to `(width, height)`.
    fn resize(&mut self, width: i32, height: i32);

    /// Returns the current layout width.
    fn width(&self) -> i32;

    /// Returns the current layout height.
    fn height(&self) -> i32;
}

/// Window manager interface corresponding to `WindowManager::resize`.
pub trait WindowManager {
    /// Resizes `layout` to `(width, height)` and updates any anchored windows.
    fn resize(&self, layout: &mut dyn SkinsLayout, width: i32, height: i32);
}

/// Video output manager interface corresponding to `VoutManager`.
pub trait VoutManager {
    /// Updates the size of the specified vout window (`VoutManager::setSizeWnd`).
    fn set_size_wnd(&mut self, wnd: VlcWindowId, width: i32, height: i32);

    /// Updates the fullscreen state of the specified vout window (`VoutManager::setFullscreenWnd`).
    fn set_fullscreen_wnd(&mut self, wnd: VlcWindowId, fullscreen: bool);
}

/// Command to resize a skin layout via a [`WindowManager`].
///
/// Mirrors C++ `CmdResize`.
pub struct CmdResize {
    window_manager: Rc<dyn WindowManager>,
    layout: Rc<RefCell<dyn SkinsLayout>>,
    width: i32,
    height: i32,
}

impl CmdResize {
    /// Constructs a new `CmdResize` targeting `layout` with dimensions `(width, height)`.
    pub fn new(
        window_manager: Rc<dyn WindowManager>,
        layout: Rc<RefCell<dyn SkinsLayout>>,
        width: i32,
        height: i32,
    ) -> Self {
        Self {
            window_manager,
            layout,
            width,
            height,
        }
    }

    /// Returns the target width requested by this command.
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the target height requested by this command.
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Validates dimensions and executes the layout resize.
    pub fn try_execute(&mut self) -> VlcResult<()> {
        if self.width < 0 || self.height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid layout resize dimensions: {}x{}",
                self.width, self.height
            )));
        }
        self.execute();
        Ok(())
    }
}

impl CmdGeneric for CmdResize {
    fn execute(&mut self) {
        let mut layout = self.layout.borrow_mut();
        self.window_manager.resize(&mut *layout, self.width, self.height);
    }

    fn get_type(&self) -> &'static str {
        CMD_TYPE_RESIZE
    }
}

impl fmt::Debug for CmdResize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CmdResize")
            .field("type", &self.get_type())
            .field("width", &self.width)
            .field("height", &self.height)
            .finish()
    }
}

/// Command to resize a video output window via [`VoutManager::set_size_wnd`].
///
/// Mirrors C++ `CmdResizeVout`.
pub struct CmdResizeVout {
    vout_manager: Rc<RefCell<dyn VoutManager>>,
    wnd: VlcWindowId,
    width: i32,
    height: i32,
}

impl CmdResizeVout {
    /// Constructs a new `CmdResizeVout` for `wnd` with dimensions `(width, height)`.
    pub fn new(
        vout_manager: Rc<RefCell<dyn VoutManager>>,
        wnd: VlcWindowId,
        width: i32,
        height: i32,
    ) -> Self {
        Self {
            vout_manager,
            wnd,
            width,
            height,
        }
    }

    /// Returns the target vout window identifier.
    pub const fn wnd(&self) -> VlcWindowId {
        self.wnd
    }

    /// Returns the target width requested by this command.
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the target height requested by this command.
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Validates the window handle and dimensions, then executes the vout resize.
    pub fn try_execute(&mut self) -> VlcResult<()> {
        if self.wnd.is_null() {
            return Err(VlcError::NoObj);
        }
        if self.width < 0 || self.height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid vout resize dimensions: {}x{}",
                self.width, self.height
            )));
        }
        self.execute();
        Ok(())
    }
}

impl CmdGeneric for CmdResizeVout {
    fn execute(&mut self) {
        self.vout_manager
            .borrow_mut()
            .set_size_wnd(self.wnd, self.width, self.height);
    }

    fn get_type(&self) -> &'static str {
        CMD_TYPE_RESIZE_VOUT
    }
}

impl fmt::Debug for CmdResizeVout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CmdResizeVout")
            .field("type", &self.get_type())
            .field("wnd", &self.wnd)
            .field("width", &self.width)
            .field("height", &self.height)
            .finish()
    }
}

/// Command to toggle or set fullscreen state on a video output window via
/// [`VoutManager::set_fullscreen_wnd`].
///
/// Mirrors C++ `CmdSetFullscreen`.
pub struct CmdSetFullscreen {
    vout_manager: Rc<RefCell<dyn VoutManager>>,
    wnd: VlcWindowId,
    fullscreen: bool,
}

impl CmdSetFullscreen {
    /// Constructs a new `CmdSetFullscreen` for `wnd` with target state `fullscreen`.
    pub fn new(
        vout_manager: Rc<RefCell<dyn VoutManager>>,
        wnd: VlcWindowId,
        fullscreen: bool,
    ) -> Self {
        Self {
            vout_manager,
            wnd,
            fullscreen,
        }
    }

    /// Returns the target vout window identifier.
    pub const fn wnd(&self) -> VlcWindowId {
        self.wnd
    }

    /// Returns the requested fullscreen state.
    pub const fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// Validates the window handle, then executes the fullscreen state update.
    pub fn try_execute(&mut self) -> VlcResult<()> {
        if self.wnd.is_null() {
            return Err(VlcError::NoObj);
        }
        self.execute();
        Ok(())
    }
}

impl CmdGeneric for CmdSetFullscreen {
    fn execute(&mut self) {
        self.vout_manager
            .borrow_mut()
            .set_fullscreen_wnd(self.wnd, self.fullscreen);
    }

    fn get_type(&self) -> &'static str {
        CMD_TYPE_TOGGLE_FULLSCREEN
    }
}

impl fmt::Debug for CmdSetFullscreen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CmdSetFullscreen")
            .field("type", &self.get_type())
            .field("wnd", &self.wnd)
            .field("fullscreen", &self.fullscreen)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockLayout {
        width: i32,
        height: i32,
        resize_calls: usize,
    }

    impl SkinsLayout for MockLayout {
        fn resize(&mut self, width: i32, height: i32) {
            self.width = width;
            self.height = height;
            self.resize_calls += 1;
        }

        fn width(&self) -> i32 {
            self.width
        }

        fn height(&self) -> i32 {
            self.height
        }
    }

    struct MockWindowManager;

    impl WindowManager for MockWindowManager {
        fn resize(&self, layout: &mut dyn SkinsLayout, width: i32, height: i32) {
            layout.resize(width, height);
        }
    }

    #[derive(Default)]
    struct MockVoutManager {
        size_events: Vec<(VlcWindowId, i32, i32)>,
        fullscreen_events: Vec<(VlcWindowId, bool)>,
    }

    impl VoutManager for MockVoutManager {
        fn set_size_wnd(&mut self, wnd: VlcWindowId, width: i32, height: i32) {
            self.size_events.push((wnd, width, height));
        }

        fn set_fullscreen_wnd(&mut self, wnd: VlcWindowId, fullscreen: bool) {
            self.fullscreen_events.push((wnd, fullscreen));
        }
    }

    #[test]
    fn cmd_resize_updates_layout_and_reports_type() {
        let wm: Rc<dyn WindowManager> = Rc::new(MockWindowManager);
        let layout = Rc::new(RefCell::new(MockLayout::default()));

        let mut cmd = CmdResize::new(wm, layout.clone(), 1280, 720);
        assert_eq!(cmd.get_type(), "resize");
        assert_eq!(cmd.width(), 1280);
        assert_eq!(cmd.height(), 720);
        assert!(cmd.try_execute().is_ok());

        let borrowed = layout.borrow();
        assert_eq!(borrowed.width(), 1280);
        assert_eq!(borrowed.height(), 720);
        assert_eq!(borrowed.resize_calls, 1);
    }

    #[test]
    fn cmd_resize_vout_and_fullscreen_dispatch_to_vout_manager() {
        let vout = Rc::new(RefCell::new(MockVoutManager::default()));
        let wnd = VlcWindowId::new(42);

        let resize_cmd = CmdResizeVout::new(vout.clone(), wnd, 800, 600);
        let fs_cmd = CmdSetFullscreen::new(vout.clone(), wnd, true);

        assert_eq!(resize_cmd.get_type(), "resize vout");
        assert_eq!(fs_cmd.get_type(), "toggle fullscreen");
        assert!(fs_cmd.is_fullscreen());

        let mut queue: Vec<Box<dyn CmdGeneric>> = vec![Box::new(resize_cmd), Box::new(fs_cmd)];
        for cmd in &mut queue {
            cmd.execute();
        }

        let borrowed = vout.borrow();
        assert_eq!(borrowed.size_events, vec![(wnd, 800, 600)]);
        assert_eq!(borrowed.fullscreen_events, vec![(wnd, true)]);
    }

    #[test]
    fn try_execute_rejects_null_window_and_negative_dimensions() {
        let wm: Rc<dyn WindowManager> = Rc::new(MockWindowManager);
        let layout = Rc::new(RefCell::new(MockLayout::default()));
        let mut bad_layout_cmd = CmdResize::new(wm, layout, -1, 480);
        assert!(matches!(
            bad_layout_cmd.try_execute(),
            Err(VlcError::InvalidArg(_))
        ));

        let vout = Rc::new(RefCell::new(MockVoutManager::default()));
        let mut null_vout_cmd = CmdResizeVout::new(vout.clone(), VlcWindowId::NULL, 640, 480);
        assert_eq!(null_vout_cmd.try_execute(), Err(VlcError::NoObj));

        let mut neg_vout_cmd = CmdResizeVout::new(vout.clone(), VlcWindowId::new(7), 640, -10);
        assert!(matches!(
            neg_vout_cmd.try_execute(),
            Err(VlcError::InvalidArg(_))
        ));

        let mut null_fs_cmd = CmdSetFullscreen::new(vout, VlcWindowId::NULL, false);
        assert_eq!(null_fs_cmd.try_execute(), Err(VlcError::NoObj));
    }
}
