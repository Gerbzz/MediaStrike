//! Pure-Rust port of `videolan/vlc` `src/video_output/window.c`
//! (generic video window management and screensaver inhibition).
//!
//! Upstream source: `src/video_output/window.c` (with interface definitions
//! from `include/vlc_window.h` and `include/vlc_inhibit.h`).
//!
//! Copyright (C) 2009 Laurent Aimar
//! Copyright (C) 2009-2021 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::sync::Mutex;

use crate::prelude::*;

/// Screensaver inhibition flag: no inhibition (`VLC_INHIBIT_NONE`).
pub const VLC_INHIBIT_NONE: u32 = 0;
/// Screensaver inhibition flag: processor is in use (`VLC_INHIBIT_SUSPEND`).
pub const VLC_INHIBIT_SUSPEND: u32 = 0x1;
/// Screensaver inhibition flag: display is in use (`VLC_INHIBIT_DISPLAY`).
pub const VLC_INHIBIT_DISPLAY: u32 = 0x2;
/// Screensaver inhibition flags for audio playback (`VLC_INHIBIT_AUDIO`).
pub const VLC_INHIBIT_AUDIO: u32 = VLC_INHIBIT_SUSPEND;
/// Screensaver inhibition flags for video playback (`VLC_INHIBIT_VIDEO`).
pub const VLC_INHIBIT_VIDEO: u32 = VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY;

/// Window handle type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    /// Dummy window (not an actual window).
    #[default]
    Dummy,
    /// X11 window.
    Xid,
    /// Win32 or OS/2 window.
    Hwnd,
    /// macOS/iOS view.
    NsObject,
    /// Android native window.
    AndroidNative,
    /// Wayland surface.
    Wayland,
    /// Win32 DirectComposition.
    Dcomp,
    /// DRM KMS CRTC.
    Kms,
    /// MMAL window.
    Mmal,
}

/// Window stacking states (`enum vlc_window_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowState {
    /// Normal stacking.
    #[default]
    Normal,
    /// Stacking above (always on top).
    Above,
    /// Stacking below (wallpaper mode).
    Below,
}

/// Window mouse event types (`enum vlc_window_mouse_event_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowMouseEventType {
    /// Pointer position change.
    Moved,
    /// Pointer button press or single click.
    Pressed,
    /// Pointer button release.
    Released,
    /// Double click.
    DoubleClick,
}

/// Pointer input event on a window (`vlc_window_mouse_event_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcWindowMouseEvent {
    /// Event type.
    pub event_type: VlcWindowMouseEventType,
    /// Pointer abscissa relative to the window in pixels (set for `Moved`).
    pub x: i32,
    /// Pointer ordinate relative to the window in pixels (set for `Moved`).
    pub y: i32,
    /// Pressed/released button mask (set when not `Moved`).
    pub button_mask: i32,
}

/// Desired window configuration (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcWindowCfg {
    /// Whether the window should be in full screen mode.
    pub is_fullscreen: bool,
    /// Whether the window should have decorations.
    pub is_decorated: bool,
    /// Window horizontal position hint.
    pub x: i32,
    /// Window vertical position hint.
    pub y: i32,
    /// Intended pixel width of the window.
    pub width: u32,
    /// Intended pixel height of the window.
    pub height: u32,
}

impl Default for VlcWindowCfg {
    fn default() -> Self {
        Self {
            is_fullscreen: false,
            is_decorated: true,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        }
    }
}

/// Window capability metadata (`vlc_window_t::info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowInfo {
    /// Whether double click events are sent by the backend or need emulation.
    pub has_double_click: bool,
}

/// Native window handle (`vlc_window_t::handle` union).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum VlcWindowHandle {
    /// Uninitialized / dummy handle.
    #[default]
    None,
    /// Win32 HWND handle.
    Hwnd(usize),
    /// X11 window ID.
    Xid(u32),
    /// macOS/iOS NSView/UIView pointer value.
    NsObject(usize),
    /// Android `AWindow_ID`.
    AndroidId(i32),
    /// Wayland `wl_surface` handle.
    WaylandSurface(usize),
    /// Win32 DirectComposition visual.
    DcompVisual(usize),
    /// KMS CRTC identifier.
    KmsCrtc(u32),
    /// MMAL display ID.
    MmalDisplayId(i32),
}

/// Display server connection (`vlc_window_t::display` union).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum VlcWindowDisplay {
    /// No display server handle.
    #[default]
    None,
    /// X11 display string (`None` = use default).
    X11(Option<String>),
    /// Wayland `wl_display` handle.
    WaylandDisplay(usize),
    /// DirectComposition device handle.
    DcompDevice(usize),
    /// KMS DRM device file descriptor.
    DrmFd(i32),
    /// Android native window handle.
    ANativeWindow(usize),
}

/// Screensaver inhibitor backend (`vlc_inhibit_t`).
pub trait VlcInhibitor: Send {
    /// Updates active screensaver inhibition flags (`VLC_INHIBIT_*`).
    fn set_inhibit(&mut self, flags: u32);

    /// Releases inhibitor resources (`vlc_inhibit_Destroy`).
    fn destroy(&mut self) {}
}

/// Window owner event callbacks (`struct vlc_window_callbacks`).
pub trait VlcWindowCallbacks {
    /// Invoked when the windowing system changes the window size.
    fn resized(&mut self, _width: u32, _height: u32) {}

    /// Invoked upon an external request to close the window.
    fn closed(&mut self) {}

    /// Invoked when the window stacking state changes.
    fn state_changed(&mut self, _state: VlcWindowState) {}

    /// Invoked when the window becomes windowed.
    fn windowed(&mut self) {}

    /// Invoked when the window enters fullscreen or switches fullscreen output.
    fn fullscreened(&mut self, _id: Option<&str>) {}

    /// Invoked upon a pointer input event on the window.
    fn mouse_event(&mut self, _mouse: &VlcWindowMouseEvent) {}

    /// Invoked upon a keyboard key press or repeat event on the window.
    fn keyboard_event(&mut self, _key: u32) {}

    /// Invoked when a fullscreen output becomes available, updates, or is removed.
    fn output_event(&mut self, _id: &str, _desc: Option<&str>) {}

    /// Invoked when the window ICC color profile changes.
    fn icc_event(&mut self, _profile: Option<Vec<u8>>) {}
}

/// Window implementation operations (`struct vlc_window_operations`).
pub trait VlcWindowOps {
    /// Enables the window with the requested configuration.
    fn enable(&mut self, _cfg: &VlcWindowCfg) -> VlcResult<()> {
        Ok(())
    }

    /// Disables the window.
    fn disable(&mut self) {}

    /// Requests a resize of the usable window area.
    fn resize(&mut self, _width: u32, _height: u32) {}

    /// Destroys the window and releases backend resources.
    fn destroy(&mut self) {}

    /// Requests a new stacking state (`VlcWindowState`).
    fn set_state(&mut self, _state: VlcWindowState) {}

    /// Requests exiting fullscreen mode into windowed mode.
    fn unset_fullscreen(&mut self) {}

    /// Requests entering fullscreen mode on the optional output `id`.
    fn set_fullscreen(&mut self, _id: Option<&str>) {}

    /// Requests a new window title.
    fn set_title(&mut self, _title: &str) {}
}

/// Window state exposed to a module activator during `vlc_window_New`.
#[derive(Debug, Default)]
pub struct VlcWindowInitContext {
    /// Window handle protocol type.
    pub window_type: VlcWindowType,
    /// Native window handle populated by the module.
    pub handle: VlcWindowHandle,
    /// Display server handle populated by the module.
    pub display: VlcWindowDisplay,
    /// Window capability metadata.
    pub info: VlcWindowInfo,
    /// Object-scoped resource labels cleared if activation fails.
    objres: Vec<String>,
}

impl VlcWindowInitContext {
    /// Registers an object-scoped resource tag (for `vlc_objres_clear` tracking).
    pub fn add_objres(&mut self, resource: impl Into<String>) {
        self.objres.push(resource.into());
    }

    /// Clears all tracked object-scoped resources (`vlc_objres_clear`).
    pub fn clear_objres(&mut self) {
        self.objres.clear();
    }

    /// Returns currently tracked object-scoped resources.
    pub fn objres(&self) -> &[String] {
        &self.objres
    }
}

/// Screensaver inhibition state protected by `window_t::lock`.
struct InhibitState {
    inhibit: Option<Box<dyn VlcInhibitor>>,
    active: bool,
    fullscreen: bool,
    last_flags: u32,
}

impl InhibitState {
    fn update_unlocked(&mut self, inhibit_windowed: bool) {
        let mut flags = VLC_INHIBIT_NONE;
        if self.active && (inhibit_windowed || self.fullscreen) {
            flags = VLC_INHIBIT_VIDEO;
        }
        self.last_flags = flags;
        if let Some(inh) = self.inhibit.as_mut() {
            inh.set_inhibit(flags);
        }
    }
}

/// Generic VLC video window (`window_t` + `vlc_window_t`).
pub struct VlcWindow {
    window_type: VlcWindowType,
    handle: VlcWindowHandle,
    display: VlcWindowDisplay,
    info: VlcWindowInfo,
    module_name: Option<String>,
    cfg: VlcWindowCfg,
    inhibit_windowed: bool,
    inhibit_state: Mutex<InhibitState>,
    ops: Box<dyn VlcWindowOps>,
    owner: Box<dyn VlcWindowCallbacks>,
    objres: Vec<String>,
    destroyed: bool,
}

/// Activates a window module (`vlc_window_start` in `window.c`).
///
/// If activation fails, any object resources registered on `ctx` are cleared
/// via `ctx.clear_objres()` before returning the error.
pub fn vlc_window_start<F>(
    ctx: &mut VlcWindowInitContext,
    forced: bool,
    activate: F,
) -> VlcResult<Box<dyn VlcWindowOps>>
where
    F: FnOnce(&mut VlcWindowInitContext) -> VlcResult<Box<dyn VlcWindowOps>>,
{
    let _ = forced;
    match activate(ctx) {
        Ok(ops) => Ok(ops),
        Err(err) => {
            ctx.clear_objres();
            Err(err)
        }
    }
}

impl VlcWindow {
    /// Creates a new window (`vlc_window_New`).
    ///
    /// - `module`: optional module name (`None` for default)
    /// - `owner`: owner callback implementation
    /// - `cfg`: optional initial configuration
    /// - `disable_screensaver`: value of VLC's `"disable-screensaver"` integer variable
    ///   (`<= 0`: disabled, `1`: inhibit when windowed and fullscreen, `> 1`: fullscreen only)
    /// - `activate`: module activation callback returning `VlcWindowOps`
    /// - `create_inhibitor`: factory invoked when `disable_screensaver > 0`
    pub fn new<FA, FI>(
        module: Option<&str>,
        owner: Box<dyn VlcWindowCallbacks>,
        cfg: Option<&VlcWindowCfg>,
        disable_screensaver: i64,
        activate: FA,
        create_inhibitor: FI,
    ) -> VlcResult<Self>
    where
        FA: FnOnce(&mut VlcWindowInitContext) -> VlcResult<Box<dyn VlcWindowOps>>,
        FI: FnOnce() -> Option<Box<dyn VlcInhibitor>>,
    {
        let mut init_ctx = VlcWindowInitContext::default();
        let ops = vlc_window_start(&mut init_ctx, false, activate)?;

        let inhibit_windowed = disable_screensaver == 1;
        let inhibitor = if disable_screensaver > 0 {
            create_inhibitor()
        } else {
            None
        };

        let mut window = Self {
            window_type: init_ctx.window_type,
            handle: init_ctx.handle,
            display: init_ctx.display,
            info: init_ctx.info,
            module_name: module.map(ToOwned::to_owned),
            cfg: VlcWindowCfg::default(),
            inhibit_windowed,
            inhibit_state: Mutex::new(InhibitState {
                inhibit: inhibitor,
                active: false,
                fullscreen: false,
                last_flags: VLC_INHIBIT_NONE,
            }),
            ops,
            owner,
            objres: init_ctx.objres,
            destroyed: false,
        };

        // Apply initial configuration
        if let Some(initial) = cfg {
            if initial.is_fullscreen {
                window.set_fullscreen(None);
            }
            if initial.width != 0 && initial.height != 0 {
                window.set_size(initial.width, initial.height);
            }

            // This will be applied when the window is enabled.
            window.cfg.is_decorated = initial.is_decorated;
            window.cfg.x = initial.x;
            window.cfg.y = initial.y;
        }

        Ok(window)
    }

    /// Enables the window (`vlc_window_Enable`) and activates screensaver inhibition.
    pub fn enable(&mut self) -> VlcResult<()> {
        self.ops.enable(&self.cfg)?;
        self.set_inhibition(true);
        Ok(())
    }

    /// Disables the window (`vlc_window_Disable`) and clears screensaver inhibition.
    pub fn disable(&mut self) {
        self.set_inhibition(false);
        self.ops.disable();
    }

    /// Requests a new window size (`vlc_window_SetSize`).
    pub fn set_size(&mut self, width: u32, height: u32) {
        self.cfg.width = width;
        self.cfg.height = height;
        self.ops.resize(width, height);
    }

    /// Requests a new window stacking state (`vlc_window_SetState`).
    pub fn set_state(&mut self, state: VlcWindowState) {
        self.ops.set_state(state);
    }

    /// Requests a new window title (`vlc_window_SetTitle`).
    pub fn set_title(&mut self, title: &str) {
        self.ops.set_title(title);
    }

    /// Requests exiting fullscreen mode (`vlc_window_UnsetFullScreen`).
    pub fn unset_fullscreen(&mut self) {
        self.cfg.is_fullscreen = false;
        self.ops.unset_fullscreen();
    }

    /// Requests entering fullscreen mode (`vlc_window_SetFullScreen`).
    pub fn set_fullscreen(&mut self, id: Option<&str>) {
        self.cfg.is_fullscreen = true;
        self.ops.set_fullscreen(id);
    }

    /// Inhibits or deinhibits the screensaver (`vlc_window_SetInhibition`).
    pub fn set_inhibition(&mut self, enabled: bool) {
        let mut state = self
            .inhibit_state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.active = enabled;
        state.update_unlocked(self.inhibit_windowed);
    }

    /// Reports that the window is now windowed (`vlc_window_ReportWindowed`).
    pub fn report_windowed(&mut self) {
        if !self.inhibit_windowed {
            let mut state = self
                .inhibit_state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.fullscreen = false;
            state.update_unlocked(self.inhibit_windowed);
        }
        self.owner.windowed();
    }

    /// Reports that the window is now fullscreen (`vlc_window_ReportFullscreen`).
    pub fn report_fullscreen(&mut self, id: Option<&str>) {
        if !self.inhibit_windowed {
            let mut state = self
                .inhibit_state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.fullscreen = true;
            state.update_unlocked(self.inhibit_windowed);
        }
        self.owner.fullscreened(id);
    }

    /// Reports the current window size (`vlc_window_ReportSize`).
    pub fn report_size(&mut self, width: u32, height: u32) {
        self.owner.resized(width, height);
    }

    /// Reports a request to close the window (`vlc_window_ReportClose`).
    pub fn report_close(&mut self) {
        self.owner.closed();
    }

    /// Reports a window stacking state change (`vlc_window_ReportState`).
    pub fn report_state(&mut self, state: VlcWindowState) {
        self.owner.state_changed(state);
    }

    /// Sends a mouse event to the window owner (`vlc_window_SendMouseEvent`).
    pub fn send_mouse_event(&mut self, mouse: &VlcWindowMouseEvent) {
        self.owner.mouse_event(mouse);
    }

    /// Reports pointer movement (`vlc_window_ReportMouseMoved`).
    pub fn report_mouse_moved(&mut self, x: i32, y: i32) {
        let mouse = VlcWindowMouseEvent {
            event_type: VlcWindowMouseEventType::Moved,
            x,
            y,
            button_mask: 0,
        };
        self.send_mouse_event(&mouse);
    }

    /// Reports a mouse button press (`vlc_window_ReportMousePressed`).
    pub fn report_mouse_pressed(&mut self, button: i32) {
        let mouse = VlcWindowMouseEvent {
            event_type: VlcWindowMouseEventType::Pressed,
            x: 0,
            y: 0,
            button_mask: button,
        };
        self.send_mouse_event(&mouse);
    }

    /// Reports a mouse button release (`vlc_window_ReportMouseReleased`).
    pub fn report_mouse_released(&mut self, button: i32) {
        let mouse = VlcWindowMouseEvent {
            event_type: VlcWindowMouseEventType::Released,
            x: 0,
            y: 0,
            button_mask: button,
        };
        self.send_mouse_event(&mouse);
    }

    /// Reports a mouse double-click (`vlc_window_ReportMouseDoubleClick`).
    pub fn report_mouse_double_click(&mut self, button: i32) {
        let mouse = VlcWindowMouseEvent {
            event_type: VlcWindowMouseEventType::DoubleClick,
            x: 0,
            y: 0,
            button_mask: button,
        };
        self.send_mouse_event(&mouse);
    }

    /// Reports a keyboard key press (`vlc_window_ReportKeyPress`).
    pub fn report_key_press(&mut self, key: u32) {
        self.owner.keyboard_event(key);
    }

    /// Reports a fullscreen output device change (`vlc_window_ReportOutputDevice`).
    pub fn report_output_device(&mut self, id: &str, name: Option<&str>) {
        self.owner.output_event(id, name);
    }

    /// Reports a change to the active ICC profile (`vlc_window_ReportICCProfile`).
    pub fn report_icc_profile(&mut self, profile: Option<Vec<u8>>) {
        self.owner.icc_event(profile);
    }

    /// Deletes the window (`vlc_window_Delete`).
    ///
    /// Mirrors upstream C behavior: if a screensaver inhibitor is present,
    /// the window must already be inactive (`!active`, i.e. disabled) before
    /// deletion.
    pub fn delete(mut self) {
        self.cleanup_internal(true);
    }

    fn cleanup_internal(&mut self, enforce_inactive_assert: bool) {
        if self.destroyed {
            return;
        }
        self.destroyed = true;

        let taken_inhibit = {
            let mut state = self
                .inhibit_state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if state.inhibit.is_some() && enforce_inactive_assert {
                assert!(
                    !state.active,
                    "vlc_window_Delete called while window inhibition is still active"
                );
            }
            state.inhibit.take()
        };

        if let Some(mut inh) = taken_inhibit {
            inh.destroy();
        }

        self.ops.destroy();
        self.objres.clear();
    }

    /// Returns the window handle type.
    pub fn window_type(&self) -> VlcWindowType {
        self.window_type
    }

    /// Returns the native window handle.
    pub fn handle(&self) -> &VlcWindowHandle {
        &self.handle
    }

    /// Returns the display server handle.
    pub fn display(&self) -> &VlcWindowDisplay {
        &self.display
    }

    /// Returns the window capability metadata.
    pub fn info(&self) -> &VlcWindowInfo {
        &self.info
    }

    /// Returns the requested module name, if any.
    pub fn module_name(&self) -> Option<&str> {
        self.module_name.as_deref()
    }

    /// Returns the current window configuration.
    pub fn cfg(&self) -> &VlcWindowCfg {
        &self.cfg
    }

    /// Returns whether windowed screensaver inhibition is enabled (`disable-screensaver == 1`).
    pub fn inhibit_windowed(&self) -> bool {
        self.inhibit_windowed
    }

    /// Returns the last inhibition flags applied (`VLC_INHIBIT_*`).
    pub fn current_inhibit_flags(&self) -> u32 {
        self.inhibit_state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .last_flags
    }

    /// Returns a reference to the owner callbacks object.
    pub fn owner(&self) -> &dyn VlcWindowCallbacks {
        self.owner.as_ref()
    }

    /// Returns a mutable reference to the owner callbacks object.
    pub fn owner_mut(&mut self) -> &mut dyn VlcWindowCallbacks {
        self.owner.as_mut()
    }
}

impl Drop for VlcWindow {
    fn drop(&mut self) {
        self.cleanup_internal(false);
    }
}

/// Free-function wrapper matching `vlc_window_New`.
pub fn vlc_window_new<FA, FI>(
    module: Option<&str>,
    owner: Box<dyn VlcWindowCallbacks>,
    cfg: Option<&VlcWindowCfg>,
    disable_screensaver: i64,
    activate: FA,
    create_inhibitor: FI,
) -> VlcResult<VlcWindow>
where
    FA: FnOnce(&mut VlcWindowInitContext) -> VlcResult<Box<dyn VlcWindowOps>>,
    FI: FnOnce() -> Option<Box<dyn VlcInhibitor>>,
{
    VlcWindow::new(
        module,
        owner,
        cfg,
        disable_screensaver,
        activate,
        create_inhibitor,
    )
}

/// Free-function wrapper matching `vlc_window_Enable`.
pub fn vlc_window_enable(window: &mut VlcWindow) -> VlcResult<()> {
    window.enable()
}

/// Free-function wrapper matching `vlc_window_Disable`.
pub fn vlc_window_disable(window: &mut VlcWindow) {
    window.disable();
}

/// Free-function wrapper matching `vlc_window_SetSize`.
pub fn vlc_window_set_size(window: &mut VlcWindow, width: u32, height: u32) {
    window.set_size(width, height);
}

/// Free-function wrapper matching `vlc_window_Delete`.
pub fn vlc_window_delete(window: VlcWindow) {
    window.delete();
}

/// Free-function wrapper matching `vlc_window_SetInhibition`.
pub fn vlc_window_set_inhibition(window: &mut VlcWindow, enabled: bool) {
    window.set_inhibition(enabled);
}

/// Free-function wrapper matching `vlc_window_ReportWindowed`.
pub fn vlc_window_report_windowed(window: &mut VlcWindow) {
    window.report_windowed();
}

/// Free-function wrapper matching `vlc_window_ReportFullscreen`.
pub fn vlc_window_report_fullscreen(window: &mut VlcWindow, id: Option<&str>) {
    window.report_fullscreen(id);
}

/// Free-function wrapper matching `vlc_window_UnsetFullScreen`.
pub fn vlc_window_unset_fullscreen(window: &mut VlcWindow) {
    window.unset_fullscreen();
}

/// Free-function wrapper matching `vlc_window_SetFullScreen`.
pub fn vlc_window_set_fullscreen(window: &mut VlcWindow, id: Option<&str>) {
    window.set_fullscreen(id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[derive(Default)]
    struct TestState {
        enable_calls: usize,
        disable_calls: usize,
        destroy_ops_calls: usize,
        destroy_inh_calls: usize,
        enable_should_fail: bool,
        sizes: Vec<(u32, u32)>,
        fullscreen_ops: Vec<Option<String>>,
        unset_fullscreen_calls: usize,
        states: Vec<VlcWindowState>,
        titles: Vec<String>,
        inhibit_history: Vec<u32>,
        windowed_events: usize,
        fullscreen_events: Vec<Option<String>>,
        resized_events: Vec<(u32, u32)>,
        closed_events: usize,
        state_events: Vec<VlcWindowState>,
        mouse_events: Vec<VlcWindowMouseEvent>,
        key_events: Vec<u32>,
        output_events: Vec<(String, Option<String>)>,
        icc_events: Vec<Option<Vec<u8>>>,
    }

    struct MockOps {
        state: Arc<Mutex<TestState>>,
    }

    impl VlcWindowOps for MockOps {
        fn enable(&mut self, _cfg: &VlcWindowCfg) -> VlcResult<()> {
            let mut st = self.state.lock().unwrap();
            st.enable_calls += 1;
            if st.enable_should_fail {
                Err(VlcError::Generic("enable failed".into()))
            } else {
                Ok(())
            }
        }

        fn disable(&mut self) {
            self.state.lock().unwrap().disable_calls += 1;
        }

        fn resize(&mut self, width: u32, height: u32) {
            self.state.lock().unwrap().sizes.push((width, height));
        }

        fn destroy(&mut self) {
            self.state.lock().unwrap().destroy_ops_calls += 1;
        }

        fn set_state(&mut self, state: VlcWindowState) {
            self.state.lock().unwrap().states.push(state);
        }

        fn unset_fullscreen(&mut self) {
            self.state.lock().unwrap().unset_fullscreen_calls += 1;
        }

        fn set_fullscreen(&mut self, id: Option<&str>) {
            self.state
                .lock()
                .unwrap()
                .fullscreen_ops
                .push(id.map(ToOwned::to_owned));
        }

        fn set_title(&mut self, title: &str) {
            self.state.lock().unwrap().titles.push(title.to_owned());
        }
    }

    struct MockInhibitor {
        state: Arc<Mutex<TestState>>,
    }

    impl VlcInhibitor for MockInhibitor {
        fn set_inhibit(&mut self, flags: u32) {
            self.state.lock().unwrap().inhibit_history.push(flags);
        }

        fn destroy(&mut self) {
            self.state.lock().unwrap().destroy_inh_calls += 1;
        }
    }

    struct MockCallbacks {
        state: Arc<Mutex<TestState>>,
    }

    impl VlcWindowCallbacks for MockCallbacks {
        fn resized(&mut self, width: u32, height: u32) {
            self.state
                .lock()
                .unwrap()
                .resized_events
                .push((width, height));
        }

        fn closed(&mut self) {
            self.state.lock().unwrap().closed_events += 1;
        }

        fn state_changed(&mut self, state: VlcWindowState) {
            self.state.lock().unwrap().state_events.push(state);
        }

        fn windowed(&mut self) {
            self.state.lock().unwrap().windowed_events += 1;
        }

        fn fullscreened(&mut self, id: Option<&str>) {
            self.state
                .lock()
                .unwrap()
                .fullscreen_events
                .push(id.map(ToOwned::to_owned));
        }

        fn mouse_event(&mut self, mouse: &VlcWindowMouseEvent) {
            self.state.lock().unwrap().mouse_events.push(*mouse);
        }

        fn keyboard_event(&mut self, key: u32) {
            self.state.lock().unwrap().key_events.push(key);
        }

        fn output_event(&mut self, id: &str, desc: Option<&str>) {
            self.state
                .lock()
                .unwrap()
                .output_events
                .push((id.to_owned(), desc.map(ToOwned::to_owned)));
        }

        fn icc_event(&mut self, profile: Option<Vec<u8>>) {
            self.state.lock().unwrap().icc_events.push(profile);
        }
    }

    #[test]
    fn new_applies_initial_config_and_clears_objres_on_failure() {
        let mut ctx = VlcWindowInitContext::default();
        ctx.add_objres("temp_surface");
        let res = vlc_window_start(&mut ctx, false, |_c| {
            Err(VlcError::Unsupported("no backend".into()))
        });
        assert!(res.is_err());
        assert!(ctx.objres().is_empty());

        let state = Arc::new(Mutex::new(TestState::default()));
        let cfg = VlcWindowCfg {
            is_fullscreen: true,
            is_decorated: false,
            x: 120,
            y: 80,
            width: 1920,
            height: 1080,
        };

        let wnd = vlc_window_new(
            Some("xdg_shell"),
            Box::new(MockCallbacks {
                state: Arc::clone(&state),
            }),
            Some(&cfg),
            0,
            |init| {
                init.window_type = VlcWindowType::Wayland;
                init.handle = VlcWindowHandle::WaylandSurface(0x1234);
                init.info.has_double_click = true;
                Ok(Box::new(MockOps {
                    state: Arc::clone(&state),
                }))
            },
            || None,
        )
        .expect("window creation should succeed");

        assert_eq!(wnd.window_type(), VlcWindowType::Wayland);
        assert_eq!(wnd.handle(), &VlcWindowHandle::WaylandSurface(0x1234));
        assert!(wnd.info().has_double_click);
        assert_eq!(wnd.module_name(), Some("xdg_shell"));
        assert_eq!(wnd.cfg(), &cfg);

        {
            let st = state.lock().unwrap();
            assert_eq!(st.fullscreen_ops, vec![None]);
            assert_eq!(st.sizes, vec![(1920, 1080)]);
        }

        vlc_window_delete(wnd);
        assert_eq!(state.lock().unwrap().destroy_ops_calls, 1);
    }

    #[test]
    fn windowed_inhibition_mode_inhibits_whenever_enabled() {
        let state = Arc::new(Mutex::new(TestState::default()));
        let mut wnd = VlcWindow::new(
            None,
            Box::new(MockCallbacks {
                state: Arc::clone(&state),
            }),
            None,
            1, // disable-screensaver == 1 => inhibit in windowed and fullscreen
            |_| {
                Ok(Box::new(MockOps {
                    state: Arc::clone(&state),
                }))
            },
            || {
                Some(Box::new(MockInhibitor {
                    state: Arc::clone(&state),
                }))
            },
        )
        .unwrap();

        assert!(wnd.inhibit_windowed());
        assert_eq!(wnd.current_inhibit_flags(), VLC_INHIBIT_NONE);

        wnd.enable().unwrap();
        assert_eq!(wnd.current_inhibit_flags(), VLC_INHIBIT_VIDEO);

        wnd.report_windowed();
        assert_eq!(wnd.current_inhibit_flags(), VLC_INHIBIT_VIDEO);

        wnd.disable();
        assert_eq!(wnd.current_inhibit_flags(), VLC_INHIBIT_NONE);

        wnd.delete();
        let st = state.lock().unwrap();
        assert_eq!(st.enable_calls, 1);
        assert_eq!(st.disable_calls, 1);
        assert_eq!(
            st.inhibit_history,
            vec![VLC_INHIBIT_VIDEO, VLC_INHIBIT_NONE]
        );
        assert_eq!(st.destroy_inh_calls, 1);
        assert_eq!(st.destroy_ops_calls, 1);
    }

    #[test]
    fn fullscreen_only_inhibition_follows_active_and_fullscreen_transitions() {
        let state = Arc::new(Mutex::new(TestState::default()));
        let mut wnd = VlcWindow::new(
            None,
            Box::new(MockCallbacks {
                state: Arc::clone(&state),
            }),
            None,
            2, // disable-screensaver > 1 => inhibit fullscreen only
            |_| {
                Ok(Box::new(MockOps {
                    state: Arc::clone(&state),
                }))
            },
            || {
                Some(Box::new(MockInhibitor {
                    state: Arc::clone(&state),
                }))
            },
        )
        .unwrap();

        assert!(!wnd.inhibit_windowed());

        // Fullscreen while inactive must still yield VLC_INHIBIT_NONE.
        vlc_window_report_fullscreen(&mut wnd, Some("DP-1"));
        assert_eq!(wnd.current_inhibit_flags(), VLC_INHIBIT_NONE);

        // Enabling while already fullscreen turns inhibition on.
        vlc_window_enable(&mut wnd).unwrap();
        assert_eq!(wnd.current_inhibit_flags(), VLC_INHIBIT_VIDEO);

        // Returning to windowed drops inhibition back to NONE.
        vlc_window_report_windowed(&mut wnd);
        assert_eq!(wnd.current_inhibit_flags(), VLC_INHIBIT_NONE);

        // Re-entering fullscreen while active restores VIDEO inhibition.
        vlc_window_report_fullscreen(&mut wnd, Some("HDMI-A-1"));
        assert_eq!(wnd.current_inhibit_flags(), VLC_INHIBIT_VIDEO);

        vlc_window_disable(&mut wnd);
        assert_eq!(wnd.current_inhibit_flags(), VLC_INHIBIT_NONE);
        vlc_window_delete(wnd);

        let st = state.lock().unwrap();
        assert_eq!(
            st.fullscreen_events,
            vec![Some("DP-1".to_owned()), Some("HDMI-A-1".to_owned())]
        );
        assert_eq!(st.windowed_events, 1);
    }

    #[test]
    fn enable_failure_does_not_activate_inhibition() {
        let state = Arc::new(Mutex::new(TestState {
            enable_should_fail: true,
            ..Default::default()
        }));

        let mut wnd = VlcWindow::new(
            None,
            Box::new(MockCallbacks {
                state: Arc::clone(&state),
            }),
            None,
            1,
            |_| {
                Ok(Box::new(MockOps {
                    state: Arc::clone(&state),
                }))
            },
            || {
                Some(Box::new(MockInhibitor {
                    state: Arc::clone(&state),
                }))
            },
        )
        .unwrap();

        assert!(wnd.enable().is_err());
        assert_eq!(wnd.current_inhibit_flags(), VLC_INHIBIT_NONE);
        assert!(state.lock().unwrap().inhibit_history.is_empty());

        // Safe to delete directly because active remained false.
        wnd.delete();
        let st = state.lock().unwrap();
        assert_eq!(st.enable_calls, 1);
        assert_eq!(st.destroy_inh_calls, 1);
    }

    #[test]
    fn control_and_event_reporting_dispatch_cleanly() {
        let state = Arc::new(Mutex::new(TestState::default()));
        let mut wnd = VlcWindow::new(
            None,
            Box::new(MockCallbacks {
                state: Arc::clone(&state),
            }),
            None,
            0,
            |_| {
                Ok(Box::new(MockOps {
                    state: Arc::clone(&state),
                }))
            },
            || None,
        )
        .unwrap();

        wnd.set_size(1280, 720);
        wnd.set_state(VlcWindowState::Above);
        wnd.set_title("MediaStrike Player");
        vlc_window_set_fullscreen(&mut wnd, Some("eDP-1"));
        assert!(wnd.cfg().is_fullscreen);
        vlc_window_unset_fullscreen(&mut wnd);
        assert!(!wnd.cfg().is_fullscreen);

        wnd.report_size(1280, 720);
        wnd.report_state(VlcWindowState::Above);
        wnd.report_mouse_moved(42, 99);
        wnd.report_mouse_pressed(1);
        wnd.report_mouse_released(1);
        wnd.report_mouse_double_click(1);
        wnd.report_key_press(b'f' as u32);
        wnd.report_output_device("eDP-1", Some("Built-in Display"));
        wnd.report_icc_profile(Some(vec![1, 2, 3, 4]));
        wnd.report_close();

        wnd.delete();

        let st = state.lock().unwrap();
        assert_eq!(st.sizes, vec![(1280, 720)]);
        assert_eq!(st.states, vec![VlcWindowState::Above]);
        assert_eq!(st.titles, vec!["MediaStrike Player".to_owned()]);
        assert_eq!(st.fullscreen_ops, vec![Some("eDP-1".to_owned())]);
        assert_eq!(st.unset_fullscreen_calls, 1);
        assert_eq!(st.resized_events, vec![(1280, 720)]);
        assert_eq!(st.state_events, vec![VlcWindowState::Above]);
        assert_eq!(st.mouse_events.len(), 4);
        assert_eq!(st.mouse_events[0].x, 42);
        assert_eq!(st.mouse_events[0].y, 99);
        assert_eq!(
            st.mouse_events[3].event_type,
            VlcWindowMouseEventType::DoubleClick
        );
        assert_eq!(st.key_events, vec![b'f' as u32]);
        assert_eq!(
            st.output_events,
            vec![("eDP-1".to_owned(), Some("Built-in Display".to_owned()))]
        );
        assert_eq!(st.icc_events, vec![Some(vec![1, 2, 3, 4])]);
        assert_eq!(st.closed_events, 1);
    }
}
