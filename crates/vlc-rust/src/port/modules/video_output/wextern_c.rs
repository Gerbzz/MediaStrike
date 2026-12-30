//! Pure-Rust port of `videolan/vlc` `modules/video_output/wextern.c`
//! ("Dummy video window provider where the size is handled externally").
//!
//! Upstream copyright & license:
//! - Copyright © 2019 VideoLabs, VideoLAN and VideoLAN Authors
//! - GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Inherited variable name for the host opaque context (`"vout-cb-opaque"`).
pub const VAR_VOUT_CB_OPAQUE: &str = "vout-cb-opaque";

/// Inherited variable name for the host window callback setter (`"vout-cb-window-cb"`).
pub const VAR_VOUT_CB_WINDOW_CB: &str = "vout-cb-window-cb";

/// Module subcategory (`SUBCAT_VIDEO_VOUT`).
pub const SUBCAT_VIDEO_VOUT: &str = "video/vout";

/// Module descriptor metadata mirroring `vlc_module_begin () ... vlc_module_end ()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

/// Static module descriptor for `wextern`.
pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    shortname: "Callback window",
    description: "External callback window",
    subcategory: SUBCAT_VIDEO_VOUT,
    capability: "vout window",
    score: 0,
};

/// Window handle type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    /// Dummy window (`VLC_WINDOW_TYPE_DUMMY` — not an actual window).
    #[default]
    Dummy,
    Xid,
    Hwnd,
    NsObject,
    AndroidNative,
    Wayland,
    Dcomp,
    Kms,
    Mmal,
}

/// Mouse button identifiers passed to external mouse press/release callbacks
/// (`libvlc_video_output_mouse_button_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum LibvlcVideoOutputMouseButton {
    Left = 0,
    Middle = 1,
    Right = 2,
}

impl LibvlcVideoOutputMouseButton {
    /// Converts a raw LibVLC mouse button integer into a typed enum value.
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Left),
            1 => Some(Self::Middle),
            2 => Some(Self::Right),
            _ => None,
        }
    }

    /// Returns the numeric `libvlc_video_output_mouse_button_t` value.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for LibvlcVideoOutputMouseButton {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown libvlc_video_output_mouse_button_t: {value}"))
        })
    }
}

/// Window mouse event types (`enum vlc_window_mouse_event_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowMouseEventType {
    Moved,
    Pressed,
    Released,
    DoubleClick,
}

/// Window mouse event (`vlc_window_mouse_event_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcWindowMouseEvent {
    pub event_type: VlcWindowMouseEventType,
    pub x: i32,
    pub y: i32,
    pub button_mask: i32,
}

/// Desired window configuration (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Window capability metadata (`wnd->info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowInfo {
    pub has_double_click: bool,
}

/// Events reported by a `vlc_window_t` back to its owner (`vlc_window_callbacks`).
pub trait VlcWindowOwnerCallbacks: Send + Sync {
    /// Corresponds to `vlc_window_callbacks::resized`.
    fn resized(&self, width: u32, height: u32);

    /// Corresponds to `vlc_window_callbacks::mouse_event`.
    fn mouse_event(&self, event: &VlcWindowMouseEvent);
}

/// Recorded window owner event for testing and inspection.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RecordedWindowEvent {
    Resized { width: u32, height: u32 },
    Mouse(VlcWindowMouseEvent),
}

/// Thread-safe default `VlcWindowOwnerCallbacks` implementation that records events.
#[derive(Debug, Default)]
pub struct RecordingWindowOwner {
    events: Mutex<Vec<RecordedWindowEvent>>,
}

impl RecordingWindowOwner {
    /// Creates an empty recording owner.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a snapshot of all recorded window events.
    pub fn events(&self) -> Vec<RecordedWindowEvent> {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Clears recorded events.
    pub fn clear(&self) {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }
}

impl VlcWindowOwnerCallbacks for RecordingWindowOwner {
    fn resized(&self, width: u32, height: u32) {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(RecordedWindowEvent::Resized { width, height });
    }

    fn mouse_event(&self, event: &VlcWindowMouseEvent) {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(RecordedWindowEvent::Mouse(*event));
    }
}

/// Thread-safe reporter handle passed to external window hosts as `report_opaque`.
#[derive(Clone)]
pub struct WindowReporter {
    owner: Arc<dyn VlcWindowOwnerCallbacks>,
}

impl fmt::Debug for WindowReporter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowReporter").finish_non_exhaustive()
    }
}

impl WindowReporter {
    /// Creates a reporter targeting `owner`.
    pub fn new(owner: Arc<dyn VlcWindowOwnerCallbacks>) -> Self {
        Self { owner }
    }

    /// Reports a resize event (`vlc_window_ReportSize`).
    pub fn report_size(&self, width: u32, height: u32) {
        self.owner.resized(width, height);
    }

    /// Sends a mouse event (`vlc_window_SendMouseEvent`).
    pub fn send_mouse_event(&self, mouse: &VlcWindowMouseEvent) {
        self.owner.mouse_event(mouse);
    }

    /// Reports pointer movement (`vlc_window_ReportMouseMoved`).
    pub fn report_mouse_moved(&self, x: i32, y: i32) {
        let mouse = VlcWindowMouseEvent {
            event_type: VlcWindowMouseEventType::Moved,
            x,
            y,
            button_mask: 0,
        };
        self.send_mouse_event(&mouse);
    }

    /// Reports mouse button press (`vlc_window_ReportMousePressed`).
    pub fn report_mouse_pressed(&self, button: LibvlcVideoOutputMouseButton) {
        let mouse = VlcWindowMouseEvent {
            event_type: VlcWindowMouseEventType::Pressed,
            x: 0,
            y: 0,
            button_mask: button.as_raw(),
        };
        self.send_mouse_event(&mouse);
    }

    /// Reports mouse button release (`vlc_window_ReportMouseReleased`).
    pub fn report_mouse_released(&self, button: LibvlcVideoOutputMouseButton) {
        let mouse = VlcWindowMouseEvent {
            event_type: VlcWindowMouseEventType::Released,
            x: 0,
            y: 0,
            button_mask: button.as_raw(),
        };
        self.send_mouse_event(&mouse);
    }
}

/// External host callbacks bound by `Enable` and cleared by `Disable`,
/// corresponding to `(WindowResize, WindowMouseMoved, WindowMousePress, WindowMouseRelease, wnd)`.
#[derive(Debug, Clone)]
pub struct ExternalWindowCallbacks {
    reporter: WindowReporter,
}

impl ExternalWindowCallbacks {
    /// Creates an external callback bundle bound to `reporter`.
    pub fn new(reporter: WindowReporter) -> Self {
        Self { reporter }
    }

    /// Invokes `WindowResize(opaque, width, height)`.
    pub fn resize(&self, width: u32, height: u32) {
        self.reporter.report_size(width, height);
    }

    /// Invokes `WindowMouseMoved(opaque, x, y)`.
    pub fn mouse_moved(&self, x: i32, y: i32) {
        self.reporter.report_mouse_moved(x, y);
    }

    /// Invokes `WindowMousePress(opaque, button)`.
    pub fn mouse_press(&self, button: LibvlcVideoOutputMouseButton) {
        self.reporter.report_mouse_pressed(button);
    }

    /// Invokes `WindowMouseRelease(opaque, button)`.
    pub fn mouse_release(&self, button: LibvlcVideoOutputMouseButton) {
        self.reporter.report_mouse_released(button);
    }
}

/// Host-supplied opaque state (`void *opaque` in `wextern_t`).
pub type WexternOpaque = Arc<dyn Any + Send + Sync>;

/// Callback invoked when the external window is enabled (`Some(callbacks)`) or
/// disabled (`None`), mirroring `libvlc_video_output_set_window_cb`.
pub type LibvlcVideoOutputSetWindowCb =
    Arc<dyn Fn(Option<&WexternOpaque>, Option<ExternalWindowCallbacks>) + Send + Sync>;

/// Private module state (`wextern_t`).
#[derive(Clone, Default)]
pub struct WexternSys {
    pub opaque: Option<WexternOpaque>,
    pub set_window_cb: Option<LibvlcVideoOutputSetWindowCb>,
}

impl fmt::Debug for WexternSys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WexternSys")
            .field("has_opaque", &self.opaque.is_some())
            .field("has_set_window_cb", &self.set_window_cb.is_some())
            .finish()
    }
}

/// Window operation table (`struct vlc_window_operations`).
#[derive(Copy, Clone)]
pub struct VlcWindowOperations {
    pub enable: fn(&mut VlcWindow, &VlcWindowCfg) -> VlcResult<()>,
    pub disable: fn(&mut VlcWindow),
    /// Intentionally `None`: don't let the core resize us on zoom/crop/ar changes;
    /// the display module should do the `ReportSize` for us.
    pub resize: Option<fn(&mut VlcWindow, u32, u32)>,
}

impl fmt::Debug for VlcWindowOperations {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcWindowOperations")
            .field("has_resize", &self.resize.is_some())
            .finish()
    }
}

impl PartialEq for VlcWindowOperations {
    fn eq(&self, other: &Self) -> bool {
        self.resize.is_some() == other.resize.is_some()
    }
}

/// Static operations table (`ops`) attached by [`open`].
pub const WINDOW_OPS: VlcWindowOperations = VlcWindowOperations {
    enable,
    disable,
    // .resize: don't let the core resize us on zoom/crop/ar changes
    //          the display module should do the ReportSize for us
    resize: None,
};

/// Pure-Rust representation of `vlc_window_t` for the `wextern` provider.
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub info: VlcWindowInfo,
    pub ops: Option<VlcWindowOperations>,
    pub sys: Option<WexternSys>,
    owner: Arc<dyn VlcWindowOwnerCallbacks>,
    inherited_opaque: Option<WexternOpaque>,
    inherited_set_window_cb: Option<LibvlcVideoOutputSetWindowCb>,
    vars: HashMap<String, VlcValue>,
}

impl fmt::Debug for VlcWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcWindow")
            .field("window_type", &self.window_type)
            .field("info", &self.info)
            .field("ops", &self.ops)
            .field("sys", &self.sys)
            .field("vars", &self.vars)
            .finish()
    }
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self::new(Arc::new(RecordingWindowOwner::new()))
    }
}

impl VlcWindow {
    /// Creates a new `VlcWindow` reporting events to `owner`.
    pub fn new(owner: Arc<dyn VlcWindowOwnerCallbacks>) -> Self {
        Self {
            window_type: VlcWindowType::Dummy,
            info: VlcWindowInfo::default(),
            ops: None,
            sys: None,
            owner,
            inherited_opaque: None,
            inherited_set_window_cb: None,
            vars: HashMap::new(),
        }
    }

    /// Configures the `"vout-cb-opaque"` host context inherited by [`open`].
    pub fn set_inherited_opaque(&mut self, opaque: Option<WexternOpaque>) {
        self.inherited_opaque = opaque;
    }

    /// Configures the `"vout-cb-window-cb"` callback inherited by [`open`].
    pub fn set_inherited_window_cb(&mut self, cb: Option<LibvlcVideoOutputSetWindowCb>) {
        self.inherited_set_window_cb = cb;
    }

    /// Stores a typed VLC variable on the window object.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Reads a typed VLC variable from the window object.
    pub fn get_var(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    /// Returns a [`WindowReporter`] bound to this window's owner callbacks.
    pub fn reporter(&self) -> WindowReporter {
        WindowReporter::new(Arc::clone(&self.owner))
    }
}

/// Forwards a resize report from the external window (`WindowResize`).
pub fn window_resize(window: &VlcWindow, width: u32, height: u32) {
    window.reporter().report_size(width, height);
}

/// Forwards a mouse move report from the external window (`WindowMouseMoved`).
pub fn window_mouse_moved(window: &VlcWindow, x: i32, y: i32) {
    window.reporter().report_mouse_moved(x, y);
}

/// Forwards a mouse button press report from the external window (`WindowMousePress`).
pub fn window_mouse_press(window: &VlcWindow, button: LibvlcVideoOutputMouseButton) {
    window.reporter().report_mouse_pressed(button);
}

/// Forwards a mouse button release report from the external window (`WindowMouseRelease`).
pub fn window_mouse_release(window: &VlcWindow, button: LibvlcVideoOutputMouseButton) {
    window.reporter().report_mouse_released(button);
}

/// Enables the external callback window (`Enable`).
pub fn enable(wnd: &mut VlcWindow, _wcfg: &VlcWindowCfg) -> VlcResult<()> {
    let reporter = wnd.reporter();
    let Some(sys) = wnd.sys.as_ref() else {
        return Err(VlcError::Generic("wextern window is not opened".to_string()));
    };

    if let Some(set_window_cb) = sys.set_window_cb.as_ref() {
        // bypass the size handling as the window doesn't handle the size
        let callbacks = ExternalWindowCallbacks::new(reporter);
        set_window_cb(sys.opaque.as_ref(), Some(callbacks));
    }

    Ok(())
}

/// Disables the external callback window (`Disable`).
pub fn disable(wnd: &mut VlcWindow) {
    if let Some(sys) = wnd.sys.as_ref() {
        if let Some(set_window_cb) = sys.set_window_cb.as_ref() {
            set_window_cb(sys.opaque.as_ref(), None);
        }
    }
}

/// Opens and initializes the `wextern` dummy window provider (`Open`).
pub fn open(wnd: &mut VlcWindow) -> VlcResult<()> {
    let sys = WexternSys {
        opaque: wnd.inherited_opaque.clone(),
        set_window_cb: wnd.inherited_set_window_cb.clone(),
    };

    wnd.sys = Some(sys);
    wnd.window_type = VlcWindowType::Dummy;
    wnd.ops = Some(WINDOW_OPS);
    wnd.info.has_double_click = false;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_and_ops_match_upstream() {
        assert_eq!(MODULE_DESCRIPTOR.shortname, "Callback window");
        assert_eq!(MODULE_DESCRIPTOR.description, "External callback window");
        assert_eq!(MODULE_DESCRIPTOR.capability, "vout window");
        assert_eq!(MODULE_DESCRIPTOR.score, 0);
        assert_eq!(VAR_VOUT_CB_OPAQUE, "vout-cb-opaque");
        assert_eq!(VAR_VOUT_CB_WINDOW_CB, "vout-cb-window-cb");
        assert!(WINDOW_OPS.resize.is_none());
    }

    #[test]
    fn open_initializes_dummy_window_without_double_click() {
        let mut wnd = VlcWindow::default();
        wnd.info.has_double_click = true;

        open(&mut wnd).expect("open should succeed");

        assert_eq!(wnd.window_type, VlcWindowType::Dummy);
        assert!(!wnd.info.has_double_click);
        assert_eq!(wnd.ops, Some(WINDOW_OPS));
        assert!(wnd.sys.is_some());
    }

    #[test]
    fn enable_and_disable_manage_external_callbacks_and_forward_events() {
        let owner = Arc::new(RecordingWindowOwner::new());
        let mut wnd = VlcWindow::new(owner.clone());

        let registered: Arc<Mutex<Option<(u64, ExternalWindowCallbacks)>>> =
            Arc::new(Mutex::new(None));
        let disable_count = Arc::new(Mutex::new(0usize));

        let registered_cb = Arc::clone(&registered);
        let disable_count_cb = Arc::clone(&disable_count);
        let set_window_cb: LibvlcVideoOutputSetWindowCb = Arc::new(move |opaque, cbs| {
            let tag = opaque
                .and_then(|o| o.downcast_ref::<u64>())
                .copied()
                .unwrap_or(0);
            match cbs {
                Some(callbacks) => {
                    *registered_cb.lock().unwrap() = Some((tag, callbacks));
                }
                None => {
                    *registered_cb.lock().unwrap() = None;
                    *disable_count_cb.lock().unwrap() += 1;
                }
            }
        });

        wnd.set_inherited_opaque(Some(Arc::new(0xDEAD_BEEFu64)));
        wnd.set_inherited_window_cb(Some(set_window_cb));
        open(&mut wnd).expect("open should succeed");

        let cfg = VlcWindowCfg {
            is_fullscreen: false,
            is_decorated: false,
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
        };
        enable(&mut wnd, &cfg).expect("enable should succeed");

        let (tag, cbs) = registered
            .lock()
            .unwrap()
            .clone()
            .expect("enable should register callbacks");
        assert_eq!(tag, 0xDEAD_BEEF);

        cbs.resize(1920, 1080);
        cbs.mouse_moved(120, 240);
        cbs.mouse_press(LibvlcVideoOutputMouseButton::Left);
        cbs.mouse_release(LibvlcVideoOutputMouseButton::Right);

        assert_eq!(
            owner.events(),
            vec![
                RecordedWindowEvent::Resized {
                    width: 1920,
                    height: 1080
                },
                RecordedWindowEvent::Mouse(VlcWindowMouseEvent {
                    event_type: VlcWindowMouseEventType::Moved,
                    x: 120,
                    y: 240,
                    button_mask: 0,
                }),
                RecordedWindowEvent::Mouse(VlcWindowMouseEvent {
                    event_type: VlcWindowMouseEventType::Pressed,
                    x: 0,
                    y: 0,
                    button_mask: 0,
                }),
                RecordedWindowEvent::Mouse(VlcWindowMouseEvent {
                    event_type: VlcWindowMouseEventType::Released,
                    x: 0,
                    y: 0,
                    button_mask: 2,
                }),
            ]
        );

        disable(&mut wnd);
        assert!(registered.lock().unwrap().is_none());
        assert_eq!(*disable_count.lock().unwrap(), 1);
    }

    #[test]
    fn enable_and_disable_without_callback_are_noops() {
        let mut wnd = VlcWindow::default();
        open(&mut wnd).expect("open should succeed");
        enable(&mut wnd, &VlcWindowCfg::default()).expect("enable without callback should succeed");
        disable(&mut wnd);
    }

    #[test]
    fn mouse_button_conversions_and_direct_helpers_work() {
        assert_eq!(
            LibvlcVideoOutputMouseButton::try_from(0),
            Ok(LibvlcVideoOutputMouseButton::Left)
        );
        assert_eq!(
            LibvlcVideoOutputMouseButton::try_from(1),
            Ok(LibvlcVideoOutputMouseButton::Middle)
        );
        assert_eq!(
            LibvlcVideoOutputMouseButton::try_from(2),
            Ok(LibvlcVideoOutputMouseButton::Right)
        );
        assert!(LibvlcVideoOutputMouseButton::try_from(99).is_err());

        let owner = Arc::new(RecordingWindowOwner::new());
        let wnd = VlcWindow::new(owner.clone());
        window_resize(&wnd, 800, 600);
        window_mouse_moved(&wnd, -5, 42);
        window_mouse_press(&wnd, LibvlcVideoOutputMouseButton::Middle);
        window_mouse_release(&wnd, LibvlcVideoOutputMouseButton::Middle);

        assert_eq!(owner.events().len(), 4);
    }
}
