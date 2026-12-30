//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/vout_manager.cpp`
//! (and its interface contract from `modules/gui/skins2/src/vout_manager.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/vout_manager.cpp`
//! - Copyright (C) 2009 the VideoLAN team
//! - Authors: Erwan Tulou <brezhoneg1 at yahoo.fr>
//! - License: GPL-2.0-or-later (compatible with VLC / MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later)

use std::collections::HashMap;

use crate::prelude::{VlcError, VlcResult};

/// Opaque handle representing a core VLC window (`vlc_window_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VlcWindowHandle(pub u64);

/// Identifier for a managed [`VoutWindow`] instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VoutWindowId(pub u64);

/// Identifier for a registered [`CtrlVideo`] theme control.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct CtrlVideoId(pub u64);

/// Cursor state matching `OSFactory::CursorType_t` (`kDefaultArrow`, `kNoCursor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CursorKind {
    #[default]
    DefaultArrow,
    NoCursor,
}

/// Rectangular monitor or window bounds in screen coordinates.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl MonitorRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }
}

/// Model of a theme video control (`CtrlVideo`) that can host a [`VoutWindow`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CtrlVideo {
    pub id: CtrlVideoId,
    pub useable: bool,
    pub used: bool,
    pub width: i32,
    pub height: i32,
    pub attached_vout: Option<VoutWindowId>,
    pub last_requested_width: Option<i32>,
    pub last_requested_height: Option<i32>,
}

impl CtrlVideo {
    pub fn new(id: CtrlVideoId, width: i32, height: i32) -> Self {
        Self {
            id,
            useable: true,
            used: false,
            width,
            height,
            attached_vout: None,
            last_requested_width: None,
            last_requested_height: None,
        }
    }

    pub fn is_useable(&self) -> bool {
        self.useable
    }

    pub fn is_used(&self) -> bool {
        self.used
    }

    pub fn attach_vout_window(
        &mut self,
        vout_window: VoutWindowId,
        width: Option<i32>,
        height: Option<i32>,
    ) {
        self.attached_vout = Some(vout_window);
        self.used = true;
        self.last_requested_width = width;
        self.last_requested_height = height;
        if let (Some(w), Some(h)) = (width, height)
            && w >= 0
            && h >= 0
        {
            self.width = w;
            self.height = h;
        }
    }

    pub fn detach_vout_window(&mut self) {
        self.attached_vout = None;
        self.used = false;
    }

    pub fn resize_control(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }
}

/// Dedicated skin window wrapping an underlying `vlc_window_t` (`VoutWindow`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutWindow {
    pub id: VoutWindowId,
    pub wnd: VlcWindowHandle,
    pub original_width: i32,
    pub original_height: i32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub ctrl_video: Option<CtrlVideoId>,
    pub monitor: MonitorRect,
}

impl VoutWindow {
    pub fn new(
        id: VoutWindowId,
        wnd: VlcWindowHandle,
        width: i32,
        height: i32,
        monitor: MonitorRect,
    ) -> Self {
        Self {
            id,
            wnd,
            original_width: width,
            original_height: height,
            x: 0,
            y: 0,
            width,
            height,
            ctrl_video: None,
            monitor,
        }
    }

    pub fn set_original_width(&mut self, width: i32) {
        self.original_width = width;
    }

    pub fn set_original_height(&mut self, height: i32) {
        self.original_height = height;
    }

    pub fn set_ctrl_video(&mut self, ctrl_video: Option<CtrlVideoId>) {
        self.ctrl_video = ctrl_video;
    }

    pub fn get_ctrl_video(&self) -> Option<CtrlVideoId> {
        self.ctrl_video
    }

    pub fn move_to(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }

    pub fn get_monitor_info(&self) -> MonitorRect {
        self.monitor
    }
}

/// Top-level fullscreen host window (`VoutMainWindow` in `vout_manager.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutMainWindow {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub visible: bool,
}

impl Default for VoutMainWindow {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl VoutMainWindow {
    /// Mirrors `VoutMainWindow(intf_thread_t *, int left = 0, int top = 0)`
    /// which initializes at `(-50, -50)` with size `(10, 10)` hidden.
    pub fn new(_left: i32, _top: i32) -> Self {
        Self {
            x: -50,
            y: -50,
            width: 10,
            height: 10,
            visible: false,
        }
    }

    pub fn move_to(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }

    pub fn show(&mut self) {
        self.visible = true;
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }
}

/// Fullscreen controller overlay window (`FscWindow`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FscWindow {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl FscWindow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn move_to(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.x = x;
        self.y = y;
        self.width = width;
        self.height = height;
    }
}

/// Saved association between a `vlc_window_t`, its `VoutWindow`, and an attached `CtrlVideo`
/// (`SavedWnd` in `vout_manager.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SavedWnd {
    pub wnd: VlcWindowHandle,
    pub vout_window: VoutWindowId,
    pub ctrl_video: Option<CtrlVideoId>,
    pub height: i32,
    pub width: i32,
}

impl SavedWnd {
    pub fn new(
        wnd: VlcWindowHandle,
        vout_window: VoutWindowId,
        ctrl_video: Option<CtrlVideoId>,
        height: i32,
        width: i32,
    ) -> Self {
        Self {
            wnd,
            vout_window,
            ctrl_video,
            height,
            width,
        }
    }
}

/// Simulated skins2 OS / VLC core environment (`OSFactory`, `VlcProc`, config variables).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SkinPlatformEnv {
    pub screen_width: i32,
    pub screen_height: i32,
    pub monitors: Vec<MonitorRect>,
    pub qt_fullscreen_screennumber: Option<i32>,
    pub fullscreen: bool,
    pub fullscreen_observed: bool,
    pub cursor: CursorKind,
    pub debug_logs: Vec<String>,
}

impl Default for SkinPlatformEnv {
    fn default() -> Self {
        Self::new(1920, 1080)
    }
}

impl SkinPlatformEnv {
    pub fn new(screen_width: i32, screen_height: i32) -> Self {
        let primary = MonitorRect::new(0, 0, screen_width, screen_height);
        Self {
            screen_width,
            screen_height,
            monitors: vec![primary],
            qt_fullscreen_screennumber: None,
            fullscreen: false,
            fullscreen_observed: false,
            cursor: CursorKind::DefaultArrow,
            debug_logs: Vec::new(),
        }
    }

    pub fn get_screen_width(&self) -> i32 {
        self.screen_width
    }

    pub fn get_screen_height(&self) -> i32 {
        self.screen_height
    }

    /// Mirrors `OSFactory::getMonitorInfo(numScr, &x, &y, &w, &h)`.
    pub fn get_monitor_info(&self, screen_index: i32) -> VlcResult<MonitorRect> {
        if screen_index < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative screen index {screen_index}"
            )));
        }
        self.monitors
            .get(screen_index as usize)
            .copied()
            .ok_or_else(|| VlcError::NotFound(format!("monitor {screen_index}")))
    }

    pub fn change_cursor(&mut self, cursor: CursorKind) {
        self.cursor = cursor;
    }

    pub fn log_dbg(&mut self, msg: impl Into<String>) {
        self.debug_logs.push(msg.into());
    }
}

/// Interface state holder equivalent to `intf_thread_t::p_sys` holding `p_voutManager`.
#[derive(Debug, Default)]
pub struct IntfSys {
    pub vout_manager: Option<VoutManager>,
}

impl IntfSys {
    pub fn new() -> Self {
        Self { vout_manager: None }
    }
}

/// Pure-Rust port of VLC skins2 `VoutManager`.
///
/// Manages video output windows (`VoutWindow`), fullscreen host window (`VoutMainWindow`),
/// fullscreen controller (`FscWindow`), theme video controls (`CtrlVideo`), and theme/layout
/// save-restore transitions.
#[derive(Debug)]
pub struct VoutManager {
    env: SkinPlatformEnv,
    ctrl_videos: HashMap<CtrlVideoId, CtrlVideo>,
    ctrl_video_vec: Vec<CtrlVideoId>,
    ctrl_video_vec_backup: Vec<CtrlVideoId>,
    vout_windows: HashMap<VoutWindowId, VoutWindow>,
    saved_wnd_vec: Vec<SavedWnd>,
    vout_main_window: Option<VoutMainWindow>,
    fsc_window: Option<FscWindow>,
    next_vout_window_id: u64,
    next_ctrl_video_id: u64,
}

impl Drop for VoutManager {
    fn drop(&mut self) {
        // Mirrors `VoutManager::~VoutManager()`:
        // unregister fullscreen observer and drop `m_pVoutMainWindow`.
        self.env.fullscreen_observed = false;
        self.vout_main_window = None;
    }
}

impl VoutManager {
    /// Mirrors `VoutManager *VoutManager::instance(intf_thread_t *pIntf)`.
    pub fn instance<'a>(sys: &'a mut IntfSys, env: SkinPlatformEnv) -> &'a mut Self {
        if sys.vout_manager.is_none() {
            sys.vout_manager = Some(Self::new(env));
        }
        sys.vout_manager
            .as_mut()
            .expect("vout_manager initialized above")
    }

    /// Mirrors `void VoutManager::destroy(intf_thread_t *pIntf)`.
    pub fn destroy(sys: &mut IntfSys) {
        sys.vout_manager = None;
    }

    /// Mirrors `VoutManager::VoutManager(intf_thread_t *pIntf)`.
    pub fn new(mut env: SkinPlatformEnv) -> Self {
        let mut main_window = VoutMainWindow::new(0, 0);
        let width = env.get_screen_width();
        let height = env.get_screen_height();

        main_window.move_to(0, 0);
        main_window.resize(width, height);

        env.fullscreen_observed = true;

        Self {
            env,
            ctrl_videos: HashMap::new(),
            ctrl_video_vec: Vec::new(),
            ctrl_video_vec_backup: Vec::new(),
            vout_windows: HashMap::new(),
            saved_wnd_vec: Vec::new(),
            vout_main_window: Some(main_window),
            fsc_window: None,
            next_vout_window_id: 1,
            next_ctrl_video_id: 1,
        }
    }

    /// Returns an immutable reference to the platform environment.
    pub fn env(&self) -> &SkinPlatformEnv {
        &self.env
    }

    /// Returns a mutable reference to the platform environment.
    pub fn env_mut(&mut self) -> &mut SkinPlatformEnv {
        &mut self.env
    }

    /// Registers a newly constructed [`CtrlVideo`] into `m_pCtrlVideoVec` and returns its ID.
    pub fn register_ctrl_video(&mut self, width: i32, height: i32) -> CtrlVideoId {
        let id = CtrlVideoId(self.next_ctrl_video_id);
        self.next_ctrl_video_id += 1;
        self.ctrl_videos.insert(id, CtrlVideo::new(id, width, height));
        self.ctrl_video_vec.push(id);
        id
    }

    /// Registers an existing [`CtrlVideo`] value, returning its ID.
    pub fn register_existing_ctrl_video(&mut self, mut ctrl: CtrlVideo) -> CtrlVideoId {
        if ctrl.id.0 == 0 {
            ctrl.id = CtrlVideoId(self.next_ctrl_video_id);
            self.next_ctrl_video_id += 1;
        } else if ctrl.id.0 >= self.next_ctrl_video_id {
            self.next_ctrl_video_id = ctrl.id.0 + 1;
        }
        let id = ctrl.id;
        self.ctrl_videos.insert(id, ctrl);
        self.ctrl_video_vec.push(id);
        id
    }

    /// Returns a reference to a registered [`CtrlVideo`].
    pub fn ctrl_video(&self, id: CtrlVideoId) -> Option<&CtrlVideo> {
        self.ctrl_videos.get(&id)
    }

    /// Returns a mutable reference to a registered [`CtrlVideo`].
    pub fn ctrl_video_mut(&mut self, id: CtrlVideoId) -> Option<&mut CtrlVideo> {
        self.ctrl_videos.get_mut(&id)
    }

    /// Registers the fullscreen controller window (`registerFSC`).
    pub fn register_fsc(&mut self, fsc: FscWindow) {
        self.fsc_window = Some(fsc);
    }

    /// Returns the registered fullscreen controller window (`getFscWindow`).
    pub fn get_fsc_window(&self) -> Option<&FscWindow> {
        self.fsc_window.as_ref()
    }

    /// Returns the `VoutMainWindow` (`getVoutMainWindow`).
    pub fn get_vout_main_window(&self) -> Option<&VoutMainWindow> {
        self.vout_main_window.as_ref()
    }

    /// Returns a reference to a managed `VoutWindow`.
    pub fn vout_window(&self, id: VoutWindowId) -> Option<&VoutWindow> {
        self.vout_windows.get(&id)
    }

    /// Returns all currently saved vout window entries.
    pub fn saved_windows(&self) -> &[SavedWnd] {
        &self.saved_wnd_vec
    }

    /// Tests if any vout is currently running (`hasVout`).
    pub fn has_vout(&self) -> bool {
        !self.saved_wnd_vec.is_empty()
    }

    /// Saves width/height to be consistent across themes and detaches video controls
    /// (`saveVoutConfig`).
    pub fn save_vout_config(&mut self) {
        for saved in &mut self.saved_wnd_vec {
            if let Some(ctrl_id) = saved.ctrl_video
                && let Some(ctrl) = self.ctrl_videos.get_mut(&ctrl_id)
            {
                ctrl.detach_vout_window();
                saved.width = ctrl.width;
                saved.height = ctrl.height;
                saved.ctrl_video = None;
                if let Some(vout_win) = self.vout_windows.get_mut(&saved.vout_window) {
                    vout_win.set_ctrl_video(None);
                }
            }
        }

        // Create a backup copy and reset original for new theme.
        self.ctrl_video_vec_backup = self.ctrl_video_vec.clone();
        self.ctrl_video_vec.clear();
    }

    /// Restores video controls and reattaches vouts after theme loading (`restoreVoutConfig`).
    pub fn restore_vout_config(&mut self, success: bool) {
        if !success {
            // Loading new theme failed, restoring previous theme.
            self.ctrl_video_vec = self.ctrl_video_vec_backup.clone();
        }

        // Reattach vout(s) to Video Controls.
        for idx in 0..self.saved_wnd_vec.len() {
            if let Some(ctrl_id) = self.get_best_ctrl_video() {
                let vout_window_id = self.saved_wnd_vec[idx].vout_window;
                if let Some(ctrl) = self.ctrl_videos.get_mut(&ctrl_id) {
                    ctrl.attach_vout_window(vout_window_id, None, None);
                }
                if let Some(vout_win) = self.vout_windows.get_mut(&vout_window_id) {
                    vout_win.set_ctrl_video(Some(ctrl_id));
                }
                self.saved_wnd_vec[idx].ctrl_video = Some(ctrl_id);
            }
        }
    }

    /// Detaches a vout from `ctrl_id` while keeping its dimensions memorized (`discardVout`).
    pub fn discard_vout(&mut self, ctrl_id: CtrlVideoId) {
        for saved in &mut self.saved_wnd_vec {
            if saved.ctrl_video == Some(ctrl_id) {
                if let Some(ctrl) = self.ctrl_videos.get_mut(&ctrl_id) {
                    ctrl.detach_vout_window();
                    saved.width = ctrl.width;
                    saved.height = ctrl.height;
                }
                if let Some(vout_win) = self.vout_windows.get_mut(&saved.vout_window) {
                    vout_win.set_ctrl_video(None);
                }
                saved.ctrl_video = None;
                break;
            }
        }
    }

    /// Reattaches the first unassigned vout to `ctrl_id` (`requestVout`).
    pub fn request_vout(&mut self, ctrl_id: CtrlVideoId) {
        for saved in &mut self.saved_wnd_vec {
            if saved.ctrl_video.is_none() {
                if let Some(ctrl) = self.ctrl_videos.get_mut(&ctrl_id) {
                    ctrl.attach_vout_window(
                        saved.vout_window,
                        Some(saved.width),
                        Some(saved.height),
                    );
                }
                if let Some(vout_win) = self.vout_windows.get_mut(&saved.vout_window) {
                    vout_win.set_ctrl_video(Some(ctrl_id));
                }
                saved.ctrl_video = Some(ctrl_id);
                break;
            }
        }
    }

    /// Looks up the first visible/useable and unused video control (`getBestCtrlVideo`).
    pub fn get_best_ctrl_video(&self) -> Option<CtrlVideoId> {
        for &id in &self.ctrl_video_vec {
            if let Some(ctrl) = self.ctrl_videos.get(&id)
                && ctrl.is_useable()
                && !ctrl.is_used()
            {
                return Some(id);
            }
        }
        None
    }

    /// Accepts a vout window request from the window provider (`acceptWnd`).
    pub fn accept_wnd(
        &mut self,
        wnd: VlcWindowHandle,
        width: i32,
        height: i32,
        monitor: Option<MonitorRect>,
    ) -> VoutWindowId {
        let vout_window_id = VoutWindowId(self.next_vout_window_id);
        self.next_vout_window_id += 1;

        let default_monitor = self
            .env
            .monitors
            .first()
            .copied()
            .unwrap_or_else(|| MonitorRect::new(0, 0, self.env.screen_width, self.env.screen_height));
        let mut vout_window = VoutWindow::new(
            vout_window_id,
            wnd,
            width,
            height,
            monitor.unwrap_or(default_monitor),
        );

        let ctrl_video = self.get_best_ctrl_video();
        if let Some(ctrl_id) = ctrl_video {
            if let Some(ctrl) = self.ctrl_videos.get_mut(&ctrl_id) {
                ctrl.attach_vout_window(vout_window_id, None, None);
            }
            vout_window.set_ctrl_video(Some(ctrl_id));
        } else {
            vout_window.set_ctrl_video(None);
        }

        self.vout_windows.insert(vout_window_id, vout_window);
        self.saved_wnd_vec
            .push(SavedWnd::new(wnd, vout_window_id, ctrl_video, -1, -1));

        self.env.log_dbg(format!(
            "New vout : Ctrl = {:?}, w x h = {}x{}",
            ctrl_video, width, height
        ));

        vout_window_id
    }

    /// Releases a vout window (`releaseWnd`).
    pub fn release_wnd(&mut self, wnd: VlcWindowHandle) {
        if let Some(pos) = self.saved_wnd_vec.iter().position(|s| s.wnd == wnd) {
            let saved = self.saved_wnd_vec.remove(pos);
            self.env.log_dbg(format!(
                "vout released vout={:?}, VideoCtrl={:?}",
                wnd, saved.ctrl_video
            ));

            if let Some(ctrl_id) = saved.ctrl_video
                && let Some(ctrl) = self.ctrl_videos.get_mut(&ctrl_id)
            {
                ctrl.detach_vout_window();
            }

            self.vout_windows.remove(&saved.vout_window);
        }

        // Force fullscreen to false so that user regains control.
        self.set_fullscreen_var(false);
    }

    /// Updates vout window size from the vout thread (`setSizeWnd`).
    pub fn set_size_wnd(&mut self, wnd: VlcWindowHandle, width: i32, height: i32) {
        self.env.log_dbg(format!(
            "setSize ({width}x{height}) received from vout thread"
        ));

        let Some(vout_window_id) = self
            .saved_wnd_vec
            .iter()
            .find(|s| s.wnd == wnd)
            .map(|s| s.vout_window)
        else {
            return;
        };

        let ctrl_id = if let Some(vout_win) = self.vout_windows.get_mut(&vout_window_id) {
            vout_win.set_original_width(width);
            vout_win.set_original_height(height);
            vout_win.get_ctrl_video()
        } else {
            None
        };

        if let Some(ctrl_id) = ctrl_id
            && let Some(ctrl) = self.ctrl_videos.get_mut(&ctrl_id)
        {
            ctrl.resize_control(width, height);
        }
    }

    /// Updates fullscreen state from the vout thread (`setFullscreenWnd`).
    pub fn set_fullscreen_wnd(&mut self, wnd: VlcWindowHandle, fullscreen: bool) {
        self.env.log_dbg(format!(
            "setFullscreen ({}) received from vout thread",
            i32::from(fullscreen)
        ));

        // Reconfigure the fullscreen window (multiple screens).
        if fullscreen
            && let Some(vout_window_id) = self
                .saved_wnd_vec
                .iter()
                .find(|s| s.wnd == wnd)
                .map(|s| s.vout_window)
        {
            self.configure_fullscreen(vout_window_id);
        }

        // Set fullscreen.
        self.set_fullscreen_var(fullscreen);
    }

    /// Updates cursor visibility from the vout thread (`hideMouseWnd`).
    pub fn hide_mouse_wnd(&mut self, _wnd: VlcWindowHandle, hide: bool) {
        self.env.log_dbg(format!(
            "hide mouse ({}) received from vout thread",
            i32::from(hide)
        ));
        if hide {
            self.env.change_cursor(CursorKind::NoCursor);
        } else {
            self.env.change_cursor(CursorKind::DefaultArrow);
        }
    }

    /// Observer callback invoked when the fullscreen variable changes (`onUpdate`).
    pub fn on_update_fullscreen(&mut self) {
        if let Some(main_win) = self.vout_main_window.as_mut() {
            if self.env.fullscreen {
                main_win.show();
            } else {
                main_win.hide();
            }
        }
    }

    /// Updates `VlcProc` fullscreen variable and notifies the registered observer if active.
    pub fn set_fullscreen_var(&mut self, fullscreen: bool) {
        let changed = self.env.fullscreen != fullscreen;
        self.env.fullscreen = fullscreen;
        if changed && self.env.fullscreen_observed {
            self.on_update_fullscreen();
        }
    }

    /// Reconfigures `VoutMainWindow`, `FscWindow`, and `VoutWindow` for fullscreen
    /// across multiple monitors (`configureFullscreen`).
    pub fn configure_fullscreen(&mut self, vout_window_id: VoutWindowId) {
        let num_scr = self.env.qt_fullscreen_screennumber.unwrap_or(-1);

        let rect = if num_scr >= 0 {
            // Select screen requested by user (fall back to window monitor if out of range).
            match self.env.get_monitor_info(num_scr) {
                Ok(mon) => mon,
                Err(_) => self
                    .vout_windows
                    .get(&vout_window_id)
                    .map(VoutWindow::get_monitor_info)
                    .unwrap_or_default(),
            }
        } else {
            // Select screen where display is already occurring.
            self.vout_windows
                .get(&vout_window_id)
                .map(VoutWindow::get_monitor_info)
                .unwrap_or_default()
        };

        // Move and resize fullscreen main window.
        if let Some(main_win) = self.vout_main_window.as_mut() {
            main_win.move_to(rect.x, rect.y);
            main_win.resize(rect.width, rect.height);
        }

        // Ensure the fs controller is also moved.
        if let Some(fsc) = self.fsc_window.as_mut() {
            fsc.move_to(rect.x, rect.y, rect.width, rect.height);
        }

        // Place voutWindow within fullscreen.
        if let Some(vout_win) = self.vout_windows.get_mut(&vout_window_id) {
            vout_win.move_to(rect.x, rect.y);
            vout_win.resize(rect.width, rect.height);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn singleton_lifecycle_and_fullscreen_observer() {
        let mut sys = IntfSys::new();
        let env = SkinPlatformEnv::new(2560, 1440);
        {
            let mgr = VoutManager::instance(&mut sys, env);
            assert!(mgr.env().fullscreen_observed);
            let main_win = mgr.get_vout_main_window().expect("main window present");
            assert_eq!(main_win.x, 0);
            assert_eq!(main_win.y, 0);
            assert_eq!(main_win.width, 2560);
            assert_eq!(main_win.height, 1440);
            assert!(!main_win.is_visible());

            mgr.set_fullscreen_var(true);
            assert!(mgr.get_vout_main_window().unwrap().is_visible());
            mgr.set_fullscreen_var(false);
            assert!(!mgr.get_vout_main_window().unwrap().is_visible());
        }
        VoutManager::destroy(&mut sys);
        assert!(sys.vout_manager.is_none());
    }

    #[test]
    fn accept_resize_and_release_wnd() {
        let mut mgr = VoutManager::new(SkinPlatformEnv::new(1920, 1080));
        let ctrl_unusable = mgr.register_ctrl_video(320, 240);
        mgr.ctrl_video_mut(ctrl_unusable).unwrap().useable = false;
        let ctrl_usable = mgr.register_ctrl_video(640, 480);

        let wnd = VlcWindowHandle(42);
        let vout_id = mgr.accept_wnd(wnd, 800, 600, None);
        assert!(mgr.has_vout());
        assert_eq!(
            mgr.vout_window(vout_id).unwrap().get_ctrl_video(),
            Some(ctrl_usable)
        );
        assert!(mgr.ctrl_video(ctrl_usable).unwrap().is_used());
        assert!(!mgr.ctrl_video(ctrl_unusable).unwrap().is_used());

        mgr.set_size_wnd(wnd, 1280, 720);
        let vout_win = mgr.vout_window(vout_id).unwrap();
        assert_eq!(vout_win.original_width, 1280);
        assert_eq!(vout_win.original_height, 720);
        let ctrl = mgr.ctrl_video(ctrl_usable).unwrap();
        assert_eq!((ctrl.width, ctrl.height), (1280, 720));

        mgr.set_fullscreen_var(true);
        mgr.release_wnd(wnd);
        assert!(!mgr.has_vout());
        assert!(!mgr.ctrl_video(ctrl_usable).unwrap().is_used());
        assert!(!mgr.env().fullscreen);
    }

    #[test]
    fn save_and_restore_vout_config_across_theme_changes() {
        let mut mgr = VoutManager::new(SkinPlatformEnv::new(1920, 1080));
        let ctrl_old = mgr.register_ctrl_video(640, 360);
        let wnd = VlcWindowHandle(7);
        let vout_id = mgr.accept_wnd(wnd, 640, 360, None);

        mgr.save_vout_config();
        assert!(!mgr.ctrl_video(ctrl_old).unwrap().is_used());
        assert_eq!(mgr.saved_windows()[0].width, 640);
        assert_eq!(mgr.saved_windows()[0].height, 360);
        assert_eq!(mgr.saved_windows()[0].ctrl_video, None);

        // Failed theme load restores previous theme controls and reattaches vout.
        mgr.restore_vout_config(false);
        assert_eq!(mgr.saved_windows()[0].ctrl_video, Some(ctrl_old));
        assert_eq!(mgr.ctrl_video(ctrl_old).unwrap().attached_vout, Some(vout_id));

        // Successful theme load attaches to newly registered control.
        mgr.save_vout_config();
        let ctrl_new = mgr.register_ctrl_video(1024, 576);
        mgr.restore_vout_config(true);
        assert_eq!(mgr.saved_windows()[0].ctrl_video, Some(ctrl_new));
        assert!(mgr.ctrl_video(ctrl_new).unwrap().is_used());
    }

    #[test]
    fn discard_and_request_vout_preserves_dimensions() {
        let mut mgr = VoutManager::new(SkinPlatformEnv::new(1920, 1080));
        let ctrl1 = mgr.register_ctrl_video(500, 300);
        let ctrl2 = mgr.register_ctrl_video(200, 100);
        let wnd = VlcWindowHandle(99);
        let vout_id = mgr.accept_wnd(wnd, 500, 300, None);

        mgr.discard_vout(ctrl1);
        assert!(!mgr.ctrl_video(ctrl1).unwrap().is_used());
        assert_eq!(mgr.saved_windows()[0].ctrl_video, None);
        assert_eq!(mgr.saved_windows()[0].width, 500);
        assert_eq!(mgr.saved_windows()[0].height, 300);

        mgr.request_vout(ctrl2);
        let c2 = mgr.ctrl_video(ctrl2).unwrap();
        assert_eq!(c2.attached_vout, Some(vout_id));
        assert_eq!(c2.last_requested_width, Some(500));
        assert_eq!(c2.last_requested_height, Some(300));
        assert_eq!((c2.width, c2.height), (500, 300));
    }

    #[test]
    fn fullscreen_multi_monitor_and_mouse_cursor() {
        let mut env = SkinPlatformEnv::new(1920, 1080);
        let mon0 = MonitorRect::new(0, 0, 1920, 1080);
        let mon1 = MonitorRect::new(1920, 0, 2560, 1440);
        env.monitors = vec![mon0, mon1];

        let mut mgr = VoutManager::new(env);
        mgr.register_fsc(FscWindow::new());

        let wnd = VlcWindowHandle(11);
        let vout_id = mgr.accept_wnd(wnd, 800, 600, Some(mon0));

        // First test fallback to window's current monitor (mon0).
        mgr.set_fullscreen_wnd(wnd, true);
        assert!(mgr.env().fullscreen);
        assert_eq!(mgr.get_vout_main_window().unwrap().width, 1920);
        assert_eq!(mgr.get_fsc_window().unwrap().width, 1920);
        assert_eq!(mgr.vout_window(vout_id).unwrap().height, 1080);

        // Now set qt-fullscreen-screennumber = 1 -> moves to mon1.
        mgr.env_mut().qt_fullscreen_screennumber = Some(1);
        mgr.set_fullscreen_wnd(wnd, true);
        let main_win = mgr.get_vout_main_window().unwrap();
        assert_eq!((main_win.x, main_win.y, main_win.width, main_win.height), (1920, 0, 2560, 1440));
        let fsc = mgr.get_fsc_window().unwrap();
        assert_eq!((fsc.x, fsc.y, fsc.width, fsc.height), (1920, 0, 2560, 1440));
        let vw = mgr.vout_window(vout_id).unwrap();
        assert_eq!((vw.x, vw.y, vw.width, vw.height), (1920, 0, 2560, 1440));

        mgr.hide_mouse_wnd(wnd, true);
        assert_eq!(mgr.env().cursor, CursorKind::NoCursor);
        mgr.hide_mouse_wnd(wnd, false);
        assert_eq!(mgr.env().cursor, CursorKind::DefaultArrow);
    }
}
