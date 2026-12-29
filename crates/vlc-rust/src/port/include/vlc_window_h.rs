//! Pure-Rust port of `videolan/vlc` `include/vlc_window.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc_window.h` (`VLC_VOUT_WINDOW_H`)
//! - Copyright (C) 2008 Rémi Denis-Courmont
//! - Copyright (C) 2009 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Window management provides a partial abstraction for windowing systems and
//! rendering targets (i.e. "windows"). See [`VlcWindow`].

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Window handle type (`enum vlc_window_type`).
///
/// Specifies the window system protocol that the window was created with.
/// Determines which variants of [`VlcWindowHandle`] and [`VlcWindowDisplay`]
/// are active for the given window, as well as protocol-dependent semantics
/// for window state ([`VlcWindowState`]) and window size.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    /// Dummy window (not an actual window).
    #[default]
    Dummy = 0,
    /// X11 window.
    Xid = 1,
    /// Win32 or OS/2 window.
    Hwnd = 2,
    /// macOS/iOS view.
    NsObject = 3,
    /// Android native window.
    AndroidNative = 4,
    /// Wayland surface.
    Wayland = 5,
    /// Win32 DirectComposition.
    Dcomp = 6,
    /// DRM KMS CRTC.
    Kms = 7,
    /// MMAL window.
    Mmal = 8,
}

pub const VLC_WINDOW_TYPE_DUMMY: u32 = VlcWindowType::Dummy as u32;
pub const VLC_WINDOW_TYPE_XID: u32 = VlcWindowType::Xid as u32;
pub const VLC_WINDOW_TYPE_HWND: u32 = VlcWindowType::Hwnd as u32;
pub const VLC_WINDOW_TYPE_NSOBJECT: u32 = VlcWindowType::NsObject as u32;
pub const VLC_WINDOW_TYPE_ANDROID_NATIVE: u32 = VlcWindowType::AndroidNative as u32;
pub const VLC_WINDOW_TYPE_WAYLAND: u32 = VlcWindowType::Wayland as u32;
pub const VLC_WINDOW_TYPE_DCOMP: u32 = VlcWindowType::Dcomp as u32;
pub const VLC_WINDOW_TYPE_KMS: u32 = VlcWindowType::Kms as u32;
pub const VLC_WINDOW_TYPE_MMAL: u32 = VlcWindowType::Mmal as u32;

impl VlcWindowType {
    /// Converts a raw `u32` discriminant to [`VlcWindowType`].
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Dummy),
            1 => Some(Self::Xid),
            2 => Some(Self::Hwnd),
            3 => Some(Self::NsObject),
            4 => Some(Self::AndroidNative),
            5 => Some(Self::Wayland),
            6 => Some(Self::Dcomp),
            7 => Some(Self::Kms),
            8 => Some(Self::Mmal),
            _ => None,
        }
    }
}

/// Window states (`enum vlc_window_state`).
///
/// Currently handles different window stacking orders.
/// See also [`VlcWindow::set_state`].
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowState {
    /// Normal stacking.
    #[default]
    Normal = 0,
    /// Stacking above (a.k.a. always on top).
    Above = 1,
    /// Stacking below (a.k.a. wallpaper mode).
    Below = 2,
}

pub const VLC_WINDOW_STATE_NORMAL: u32 = VlcWindowState::Normal as u32;
pub const VLC_WINDOW_STATE_ABOVE: u32 = VlcWindowState::Above as u32;
pub const VLC_WINDOW_STATE_BELOW: u32 = VlcWindowState::Below as u32;

impl VlcWindowState {
    /// Converts a raw `u32` discriminant to [`VlcWindowState`].
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Normal),
            1 => Some(Self::Above),
            2 => Some(Self::Below),
            _ => None,
        }
    }
}

/// Window mouse event types (`enum vlc_window_mouse_event_type`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowMouseEventType {
    /// Pointer position change.
    Moved = 0,
    /// Pointer button press or single click.
    Pressed = 1,
    /// Pointer button release.
    Released = 2,
    /// Double click.
    DoubleClick = 3,
}

pub const VLC_WINDOW_MOUSE_MOVED: u32 = VlcWindowMouseEventType::Moved as u32;
pub const VLC_WINDOW_MOUSE_PRESSED: u32 = VlcWindowMouseEventType::Pressed as u32;
pub const VLC_WINDOW_MOUSE_RELEASED: u32 = VlcWindowMouseEventType::Released as u32;
pub const VLC_WINDOW_MOUSE_DOUBLE_CLICK: u32 = VlcWindowMouseEventType::DoubleClick as u32;

impl VlcWindowMouseEventType {
    /// Converts a raw `u32` discriminant to [`VlcWindowMouseEventType`].
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Moved),
            1 => Some(Self::Pressed),
            2 => Some(Self::Released),
            3 => Some(Self::DoubleClick),
            _ => None,
        }
    }
}

/// Window mouse event (`vlc_window_mouse_event_t`).
///
/// Describes a pointer input event on a window.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcWindowMouseEvent {
    /// Event type.
    pub event_type: VlcWindowMouseEventType,
    /// Pointer abscissa relative to the window in pixels (set when `Moved`).
    pub x: i32,
    /// Pointer ordinate relative to the window in pixels (set when `Moved`).
    pub y: i32,
    /// Pressed/released button mask (set when not `Moved`).
    pub button_mask: i32,
}

pub type VlcWindowMouseEventT = VlcWindowMouseEvent;

impl VlcWindowMouseEvent {
    /// Creates a pointer movement event.
    pub const fn moved(x: i32, y: i32) -> Self {
        Self {
            event_type: VlcWindowMouseEventType::Moved,
            x,
            y,
            button_mask: 0,
        }
    }

    /// Creates a mouse button press event.
    pub const fn pressed(button: i32) -> Self {
        Self {
            event_type: VlcWindowMouseEventType::Pressed,
            x: 0,
            y: 0,
            button_mask: button,
        }
    }

    /// Creates a mouse button release event.
    pub const fn released(button: i32) -> Self {
        Self {
            event_type: VlcWindowMouseEventType::Released,
            x: 0,
            y: 0,
            button_mask: button,
        }
    }

    /// Creates a mouse double-click event.
    pub const fn double_click(button: i32) -> Self {
        Self {
            event_type: VlcWindowMouseEventType::DoubleClick,
            x: 0,
            y: 0,
            button_mask: button,
        }
    }
}

/// Window desired configuration (`vlc_window_cfg_t`).
///
/// Describes the intended initial configuration of a [`VlcWindow`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcWindowCfg {
    /// Whether the window should be in full screen mode or not.
    pub is_fullscreen: bool,
    /// Whether the window should have decorations or not.
    pub is_decorated: bool,
    /// Window horizontal position hint (used on macOS / Windows).
    pub x: i32,
    /// Window vertical position hint (used on macOS / Windows).
    pub y: i32,
    /// Intended pixel width of the window.
    pub width: u32,
    /// Intended pixel height of the window.
    pub height: u32,
}

pub type VlcWindowCfgT = VlcWindowCfg;

impl VlcWindowCfg {
    /// Creates a windowed configuration with the given pixel dimensions.
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            is_fullscreen: false,
            is_decorated: true,
            x: 0,
            y: 0,
            width,
            height,
        }
    }
}

/// Opaque ICC color profile payload (`vlc_icc_profile_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcIccProfile {
    /// Raw ICC profile bytes.
    pub data: Vec<u8>,
}

pub type VlcIccProfileT = VlcIccProfile;

impl VlcIccProfile {
    /// Creates a new ICC profile wrapper from raw bytes.
    pub fn new(data: Vec<u8>) -> Self {
        Self { data }
    }
}

/// Platform window handle (`vlc_window_t::handle` union).
///
/// Must be populated by the window implementation upon successful
/// [`VlcWindow::enable`], matching [`VlcWindowContext::window_type`].
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowHandle {
    /// No native handle (e.g. `VlcWindowType::Dummy`).
    #[default]
    None,
    /// Win32 / OS/2 window handle (`HWND`).
    Hwnd(usize),
    /// X11 window ID (`Window` / `uint32_t`).
    Xid(u32),
    /// macOS / iOS view object (`NSView*` / `UIView*`).
    NsObject(usize),
    /// Android `AWindow_ID`.
    AndroidId(i32),
    /// Wayland `wl_surface` client handle.
    WaylandSurface(usize),
    /// Win32 DirectComposition visual handle.
    DcompVisual(usize),
    /// DRM KMS CRTC identifier.
    Crtc(u32),
    /// MMAL display ID.
    DisplayId(i32),
}

impl VlcWindowHandle {
    /// Returns the [`VlcWindowType`] corresponding to this handle variant.
    pub const fn window_type(&self) -> VlcWindowType {
        match self {
            Self::None => VlcWindowType::Dummy,
            Self::Hwnd(_) => VlcWindowType::Hwnd,
            Self::Xid(_) => VlcWindowType::Xid,
            Self::NsObject(_) => VlcWindowType::NsObject,
            Self::AndroidId(_) => VlcWindowType::AndroidNative,
            Self::WaylandSurface(_) => VlcWindowType::Wayland,
            Self::DcompVisual(_) => VlcWindowType::Dcomp,
            Self::Crtc(_) => VlcWindowType::Kms,
            Self::DisplayId(_) => VlcWindowType::Mmal,
        }
    }

    /// Returns `true` if this handle variant matches `window_type`.
    pub const fn matches_type(&self, window_type: VlcWindowType) -> bool {
        matches!(
            (self, window_type),
            (Self::None, VlcWindowType::Dummy)
                | (Self::Hwnd(_), VlcWindowType::Hwnd)
                | (Self::Xid(_), VlcWindowType::Xid)
                | (Self::NsObject(_), VlcWindowType::NsObject)
                | (Self::AndroidId(_), VlcWindowType::AndroidNative)
                | (Self::WaylandSurface(_), VlcWindowType::Wayland)
                | (Self::DcompVisual(_), VlcWindowType::Dcomp)
                | (Self::Crtc(_), VlcWindowType::Kms)
                | (Self::DisplayId(_), VlcWindowType::Mmal)
        )
    }
}

/// Platform display server connection (`vlc_window_t::display` union).
///
/// Must be populated by the window implementation upon activation when the
/// windowing protocol uses a display server handle.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowDisplay {
    /// No display server handle.
    #[default]
    None,
    /// X11 display string (`None` = use default).
    X11(Option<String>),
    /// Wayland `wl_display` client handle.
    WaylandDisplay(usize),
    /// DirectComposition device handle.
    DcompDevice(usize),
    /// KMS DRM device file descriptor.
    DrmFd(i32),
    /// Android native window handle.
    ANativeWindow(usize),
}

impl VlcWindowDisplay {
    /// Returns `true` if this display variant is valid for `window_type`.
    pub const fn matches_type(&self, window_type: VlcWindowType) -> bool {
        match (self, window_type) {
            (Self::X11(_), VlcWindowType::Xid)
            | (Self::WaylandDisplay(_), VlcWindowType::Wayland)
            | (Self::DcompDevice(_), VlcWindowType::Dcomp)
            | (Self::DrmFd(_), VlcWindowType::Kms)
            | (Self::ANativeWindow(_), VlcWindowType::AndroidNative) => true,
            (
                Self::None,
                VlcWindowType::Dummy
                | VlcWindowType::Hwnd
                | VlcWindowType::NsObject
                | VlcWindowType::Mmal,
            ) => true,
            _ => false,
        }
    }
}

/// Window capabilities metadata (`vlc_window_t::info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowInfo {
    /// Whether double click events are sent by the backend, or need to be emulated.
    pub has_double_click: bool,
}

/// Window state and platform handles shared safely with callbacks and operations.
///
/// Separating this context from [`VlcWindowOwner`] and [`VlcWindowOperations`]
/// enforces the C non-reentrancy guarantee at compile time: event callbacks
/// receive `&VlcWindowContext` and cannot recursively invoke mutating window
/// control methods.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcWindowContext {
    /// Module name requested when creating the window, if any.
    pub module: Option<String>,
    /// Window handle protocol type.
    pub window_type: VlcWindowType,
    /// Native window handle.
    pub handle: VlcWindowHandle,
    /// Native display server connection.
    pub display: VlcWindowDisplay,
    /// Backend capability flags.
    pub info: VlcWindowInfo,
    /// Initial desired window configuration.
    pub cfg: VlcWindowCfg,
    /// Whether the window is currently enabled.
    pub enabled: bool,
    /// Current stacking order state.
    pub state: VlcWindowState,
    /// Current reported pixel width.
    pub current_width: u32,
    /// Current reported pixel height.
    pub current_height: u32,
    /// Whether the window is currently fullscreen.
    pub is_fullscreen: bool,
    /// Current fullscreen output identifier, if specified.
    pub fullscreen_output: Option<String>,
    /// Current window title, if set.
    pub title: Option<String>,
    /// Whether screensaver inhibition is currently active.
    pub inhibited: bool,
}

impl VlcWindowContext {
    fn new(module: Option<&str>, cfg: VlcWindowCfg) -> Self {
        Self {
            module: module.map(str::to_owned),
            window_type: VlcWindowType::Dummy,
            handle: VlcWindowHandle::None,
            display: VlcWindowDisplay::None,
            info: VlcWindowInfo::default(),
            cfg,
            enabled: false,
            state: VlcWindowState::Normal,
            current_width: cfg.width,
            current_height: cfg.height,
            is_fullscreen: cfg.is_fullscreen,
            fullscreen_output: None,
            title: None,
            inhibited: false,
        }
    }
}

/// Callback prototype for window resize acknowledgement (`vlc_window_ack_cb`).
///
/// Called synchronously after the consumer has processed the size change and
/// before any rendering operations using the new size.
pub type VlcWindowAckCb = Box<dyn FnOnce(&VlcWindowContext, u32, u32) + Send>;

/// Window event callbacks (`struct vlc_window_callbacks`).
///
/// Implementations must not recursively invoke mutating methods on the owning
/// [`VlcWindow`].
pub trait VlcWindowCallbacks: Send {
    /// Callback for window size changes.
    fn resized(
        &mut self,
        _wnd: &VlcWindowContext,
        _width: u32,
        _height: u32,
        _ack: Option<VlcWindowAckCb>,
    ) {
    }

    /// Callback for an external request to close the window.
    ///
    /// Do not disable the window synchronously from inside this callback.
    fn closed(&mut self, _wnd: &VlcWindowContext) {}

    /// Callback for window state changes (`VlcWindowState`).
    fn state_changed(&mut self, _wnd: &VlcWindowContext, _state: VlcWindowState) {}

    /// Callback invoked when the window becomes windowed.
    fn windowed(&mut self, _wnd: &VlcWindowContext) {}

    /// Callback invoked when the window becomes fullscreen (or switches outputs).
    fn fullscreened(&mut self, _wnd: &VlcWindowContext, _id: Option<&str>) {}

    /// Callback for pointer input events.
    fn mouse_event(&mut self, _wnd: &VlcWindowContext, _mouse: &VlcWindowMouseEvent) {}

    /// Callback for keyboard key press / repeat events (`key` is a VLC key code).
    fn keyboard_event(&mut self, _wnd: &VlcWindowContext, _key: u32) {}

    /// Callback for fullscreen output enumeration (`desc = None` means removed).
    fn output_event(&mut self, _wnd: &VlcWindowContext, _id: &str, _desc: Option<&str>) {}

    /// Callback for ICC profile updates (`profile = None` means no profile).
    fn icc_event(&mut self, _wnd: &VlcWindowContext, _profile: Option<VlcIccProfile>) {}
}

/// Default no-op [`VlcWindowCallbacks`] implementation.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopWindowCallbacks;

impl VlcWindowCallbacks for NoopWindowCallbacks {}

/// Closure-table implementation of [`VlcWindowCallbacks`], mirroring C's
/// `struct vlc_window_callbacks` with optional per-event function pointers.
#[derive(Default)]
pub struct VlcWindowCallbackTable {
    pub resized:
        Option<Box<dyn FnMut(&VlcWindowContext, u32, u32, Option<VlcWindowAckCb>) + Send>>,
    pub closed: Option<Box<dyn FnMut(&VlcWindowContext) + Send>>,
    pub state_changed: Option<Box<dyn FnMut(&VlcWindowContext, VlcWindowState) + Send>>,
    pub windowed: Option<Box<dyn FnMut(&VlcWindowContext) + Send>>,
    pub fullscreened: Option<Box<dyn FnMut(&VlcWindowContext, Option<&str>) + Send>>,
    pub mouse_event: Option<Box<dyn FnMut(&VlcWindowContext, &VlcWindowMouseEvent) + Send>>,
    pub keyboard_event: Option<Box<dyn FnMut(&VlcWindowContext, u32) + Send>>,
    pub output_event: Option<Box<dyn FnMut(&VlcWindowContext, &str, Option<&str>) + Send>>,
    pub icc_event: Option<Box<dyn FnMut(&VlcWindowContext, Option<VlcIccProfile>) + Send>>,
}

impl fmt::Debug for VlcWindowCallbackTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcWindowCallbackTable")
            .field("resized", &self.resized.is_some())
            .field("closed", &self.closed.is_some())
            .field("state_changed", &self.state_changed.is_some())
            .field("windowed", &self.windowed.is_some())
            .field("fullscreened", &self.fullscreened.is_some())
            .field("mouse_event", &self.mouse_event.is_some())
            .field("keyboard_event", &self.keyboard_event.is_some())
            .field("output_event", &self.output_event.is_some())
            .field("icc_event", &self.icc_event.is_some())
            .finish()
    }
}

impl VlcWindowCallbacks for VlcWindowCallbackTable {
    fn resized(
        &mut self,
        wnd: &VlcWindowContext,
        width: u32,
        height: u32,
        ack: Option<VlcWindowAckCb>,
    ) {
        if let Some(cb) = self.resized.as_mut() {
            cb(wnd, width, height, ack);
        }
    }

    fn closed(&mut self, wnd: &VlcWindowContext) {
        if let Some(cb) = self.closed.as_mut() {
            cb(wnd);
        }
    }

    fn state_changed(&mut self, wnd: &VlcWindowContext, state: VlcWindowState) {
        if let Some(cb) = self.state_changed.as_mut() {
            cb(wnd, state);
        }
    }

    fn windowed(&mut self, wnd: &VlcWindowContext) {
        if let Some(cb) = self.windowed.as_mut() {
            cb(wnd);
        }
    }

    fn fullscreened(&mut self, wnd: &VlcWindowContext, id: Option<&str>) {
        if let Some(cb) = self.fullscreened.as_mut() {
            cb(wnd, id);
        }
    }

    fn mouse_event(&mut self, wnd: &VlcWindowContext, mouse: &VlcWindowMouseEvent) {
        if let Some(cb) = self.mouse_event.as_mut() {
            cb(wnd, mouse);
        }
    }

    fn keyboard_event(&mut self, wnd: &VlcWindowContext, key: u32) {
        if let Some(cb) = self.keyboard_event.as_mut() {
            cb(wnd, key);
        }
    }

    fn output_event(&mut self, wnd: &VlcWindowContext, id: &str, desc: Option<&str>) {
        if let Some(cb) = self.output_event.as_mut() {
            cb(wnd, id, desc);
        }
    }

    fn icc_event(&mut self, wnd: &VlcWindowContext, profile: Option<VlcIccProfile>) {
        if let Some(cb) = self.icc_event.as_mut() {
            cb(wnd, profile);
        }
    }
}

/// Window callbacks owner (`vlc_window_owner_t`).
pub struct VlcWindowOwner {
    /// Event callback receiver (replaces `cbs` + `sys` opaque pointer in C).
    pub cbs: Box<dyn VlcWindowCallbacks>,
}

pub type VlcWindowOwnerT = VlcWindowOwner;

impl VlcWindowOwner {
    /// Wraps a [`VlcWindowCallbacks`] implementation as a window owner.
    pub fn new<C: VlcWindowCallbacks + 'static>(callbacks: C) -> Self {
        Self {
            cbs: Box::new(callbacks),
        }
    }
}

impl Default for VlcWindowOwner {
    fn default() -> Self {
        Self::new(NoopWindowCallbacks)
    }
}

impl fmt::Debug for VlcWindowOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcWindowOwner").finish_non_exhaustive()
    }
}

/// Window implementation operations (`struct vlc_window_operations`).
pub trait VlcWindowOperations: Send {
    /// Enables the window using `cfg`, populating `ctx.window_type`, `ctx.handle`,
    /// `ctx.display`, and `ctx.info`.
    fn enable(&mut self, _ctx: &mut VlcWindowContext, _cfg: &VlcWindowCfg) -> VlcResult<()> {
        Ok(())
    }

    /// Disables the window.
    fn disable(&mut self, _ctx: &mut VlcWindowContext) {}

    /// Requests a resize of the usable window area in pixels.
    fn resize(&mut self, _ctx: &mut VlcWindowContext, _width: u32, _height: u32) {}

    /// Destroys the window and releases all backend resources.
    fn destroy(&mut self, _ctx: &mut VlcWindowContext) {}

    /// Requests a new stacking state (`VlcWindowState`).
    fn set_state(&mut self, _ctx: &mut VlcWindowContext, _state: VlcWindowState) {}

    /// Requests windowed mode.
    fn unset_fullscreen(&mut self, _ctx: &mut VlcWindowContext) {}

    /// Requests fullscreen mode on output `id` (`None` for default).
    fn set_fullscreen(&mut self, _ctx: &mut VlcWindowContext, _id: Option<&str>) {}

    /// Requests a new window title.
    fn set_title(&mut self, _ctx: &mut VlcWindowContext, _title: &str) {}

    /// Inhibits or deinhibits the screensaver.
    fn set_inhibition(&mut self, _ctx: &mut VlcWindowContext, _enabled: bool) {}
}

/// Built-in dummy window implementation (`VLC_WINDOW_TYPE_DUMMY`).
#[derive(Debug, Default, Copy, Clone)]
pub struct DummyWindowOperations;

impl VlcWindowOperations for DummyWindowOperations {
    fn enable(&mut self, ctx: &mut VlcWindowContext, cfg: &VlcWindowCfg) -> VlcResult<()> {
        ctx.window_type = VlcWindowType::Dummy;
        ctx.handle = VlcWindowHandle::None;
        ctx.display = VlcWindowDisplay::None;
        ctx.info.has_double_click = false;
        ctx.current_width = cfg.width;
        ctx.current_height = cfg.height;
        ctx.is_fullscreen = cfg.is_fullscreen;
        Ok(())
    }

    fn disable(&mut self, ctx: &mut VlcWindowContext) {
        ctx.handle = VlcWindowHandle::None;
        ctx.display = VlcWindowDisplay::None;
    }

    fn resize(&mut self, ctx: &mut VlcWindowContext, width: u32, height: u32) {
        ctx.current_width = width;
        ctx.current_height = height;
    }

    fn set_state(&mut self, ctx: &mut VlcWindowContext, state: VlcWindowState) {
        ctx.state = state;
    }

    fn unset_fullscreen(&mut self, ctx: &mut VlcWindowContext) {
        ctx.is_fullscreen = false;
        ctx.fullscreen_output = None;
    }

    fn set_fullscreen(&mut self, ctx: &mut VlcWindowContext, id: Option<&str>) {
        ctx.is_fullscreen = true;
        ctx.fullscreen_output = id.map(str::to_owned);
    }

    fn set_title(&mut self, ctx: &mut VlcWindowContext, title: &str) {
        ctx.title = Some(title.to_owned());
    }
}

/// Window object (`vlc_window_t`).
///
/// Abstract interface to a windowing system / render target. Initially created
/// in the disabled state; call [`VlcWindow::enable`] before using its handle.
pub struct VlcWindow {
    ctx: VlcWindowContext,
    ops: Box<dyn VlcWindowOperations>,
    owner: VlcWindowOwner,
    destroyed: bool,
}

pub type VlcWindowT = VlcWindow;

impl fmt::Debug for VlcWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcWindow")
            .field("ctx", &self.ctx)
            .field("destroyed", &self.destroyed)
            .finish_non_exhaustive()
    }
}

impl VlcWindow {
    /// Creates a new window (`vlc_window_New`) using a built-in module.
    ///
    /// Pass `module = None` or `Some("dummy")` for the built-in dummy window.
    /// Custom backends should use [`VlcWindow::with_ops`].
    pub fn new(
        module: Option<&str>,
        owner: VlcWindowOwner,
        cfg: Option<&VlcWindowCfg>,
    ) -> VlcResult<Self> {
        match module {
            None | Some("dummy") => Self::with_ops(module, owner, cfg, Box::new(DummyWindowOperations)),
            Some(name) => Err(VlcError::NotFound(format!("window module '{name}' not found"))),
        }
    }

    /// Creates a new window backed by an explicit [`VlcWindowOperations`] implementation.
    pub fn with_ops(
        module: Option<&str>,
        owner: VlcWindowOwner,
        cfg: Option<&VlcWindowCfg>,
        ops: Box<dyn VlcWindowOperations>,
    ) -> VlcResult<Self> {
        let cfg = cfg.copied().unwrap_or_default();
        Ok(Self {
            ctx: VlcWindowContext::new(module, cfg),
            ops,
            owner,
            destroyed: false,
        })
    }

    /// Returns a read-only view of the window state and handles.
    pub fn context(&self) -> &VlcWindowContext {
        &self.ctx
    }

    /// Returns the window handle type (`VlcWindowType`).
    pub fn window_type(&self) -> VlcWindowType {
        self.ctx.window_type
    }

    /// Returns the native window handle.
    pub fn handle(&self) -> &VlcWindowHandle {
        &self.ctx.handle
    }

    /// Returns the display server handle.
    pub fn display(&self) -> &VlcWindowDisplay {
        &self.ctx.display
    }

    /// Returns capability metadata for this window.
    pub fn info(&self) -> VlcWindowInfo {
        self.ctx.info
    }

    /// Returns `true` if the window is currently enabled.
    pub fn is_enabled(&self) -> bool {
        self.ctx.enabled
    }

    /// Replaces the event callbacks owner.
    pub fn set_owner(&mut self, owner: VlcWindowOwner) {
        self.owner = owner;
    }

    /// Deletes the window (`vlc_window_Delete`), releasing all backend resources.
    pub fn delete(mut self) {
        self.destroy_inner();
    }

    fn destroy_inner(&mut self) {
        if !self.destroyed {
            if self.ctx.enabled {
                self.ops.disable(&mut self.ctx);
                self.ctx.enabled = false;
            }
            self.ops.destroy(&mut self.ctx);
            self.destroyed = true;
        }
    }

    /// Inhibits or deinhibits the screensaver (`vlc_window_SetInhibition`).
    pub fn set_inhibition(&mut self, enabled: bool) {
        self.ctx.inhibited = enabled;
        self.ops.set_inhibition(&mut self.ctx, enabled);
    }

    /// Requests a new window stacking state (`vlc_window_SetState`).
    pub fn set_state(&mut self, state: VlcWindowState) {
        self.ops.set_state(&mut self.ctx, state);
    }

    /// Requests a new useful-area window size in pixels (`vlc_window_SetSize`).
    pub fn set_size(&mut self, width: u32, height: u32) {
        self.ops.resize(&mut self.ctx, width, height);
    }

    /// Requests fullscreen mode (`vlc_window_SetFullScreen`).
    pub fn set_fullscreen(&mut self, id: Option<&str>) {
        self.ops.set_fullscreen(&mut self.ctx, id);
    }

    /// Requests windowed mode (`vlc_window_UnsetFullScreen`).
    pub fn unset_fullscreen(&mut self) {
        self.ops.unset_fullscreen(&mut self.ctx);
    }

    /// Requests a new window title (`vlc_window_SetTitle`).
    pub fn set_title(&mut self, title: &str) {
        self.ops.set_title(&mut self.ctx, title);
    }

    /// Enables the window (`vlc_window_Enable`).
    ///
    /// A window starts disabled; once enabled, its handle remains valid until
    /// [`VlcWindow::disable`] is called.
    pub fn enable(&mut self) -> VlcResult<()> {
        if self.ctx.enabled {
            return Ok(());
        }
        let cfg = self.ctx.cfg;
        self.ops.enable(&mut self.ctx, &cfg)?;
        self.ctx.enabled = true;
        Ok(())
    }

    /// Disables the window (`vlc_window_Disable`).
    ///
    /// The window may be re-enabled later by calling [`VlcWindow::enable`].
    pub fn disable(&mut self) {
        if !self.ctx.enabled {
            return;
        }
        self.ops.disable(&mut self.ctx);
        self.ctx.enabled = false;
    }

    /// Reports the current window size (`vlc_window_ReportSize`).
    pub fn report_size(&mut self, width: u32, height: u32) {
        self.report_size_with_ack(width, height, None);
    }

    /// Reports the current window size with an optional acknowledgement callback.
    pub fn report_size_with_ack(
        &mut self,
        width: u32,
        height: u32,
        ack: Option<VlcWindowAckCb>,
    ) {
        self.ctx.current_width = width;
        self.ctx.current_height = height;
        self.owner.cbs.resized(&self.ctx, width, height, ack);
    }

    /// Reports an external request to close the window (`vlc_window_ReportClose`).
    pub fn report_close(&mut self) {
        self.owner.cbs.closed(&self.ctx);
    }

    /// Reports a change in the window stacking state (`vlc_window_ReportState`).
    pub fn report_state(&mut self, state: VlcWindowState) {
        self.ctx.state = state;
        self.owner.cbs.state_changed(&self.ctx, state);
    }

    /// Reports that the window is in windowed mode (`vlc_window_ReportWindowed`).
    pub fn report_windowed(&mut self) {
        self.ctx.is_fullscreen = false;
        self.ctx.fullscreen_output = None;
        self.owner.cbs.windowed(&self.ctx);
    }

    /// Reports that the window is in fullscreen mode (`vlc_window_ReportFullscreen`).
    pub fn report_fullscreen(&mut self, id: Option<&str>) {
        self.ctx.is_fullscreen = true;
        self.ctx.fullscreen_output = id.map(str::to_owned);
        self.owner.cbs.fullscreened(&self.ctx, id);
    }

    /// Reports a mouse event (`vlc_window_SendMouseEvent`).
    pub fn send_mouse_event(&mut self, mouse: &VlcWindowMouseEvent) {
        self.owner.cbs.mouse_event(&self.ctx, mouse);
    }

    /// Reports pointer movement in window pixel coordinates (`vlc_window_ReportMouseMoved`).
    pub fn report_mouse_moved(&mut self, x: i32, y: i32) {
        let mouse = VlcWindowMouseEvent::moved(x, y);
        self.send_mouse_event(&mouse);
    }

    /// Reports a mouse button press (`vlc_window_ReportMousePressed`).
    pub fn report_mouse_pressed(&mut self, button: i32) {
        let mouse = VlcWindowMouseEvent::pressed(button);
        self.send_mouse_event(&mouse);
    }

    /// Reports a mouse button release (`vlc_window_ReportMouseReleased`).
    pub fn report_mouse_released(&mut self, button: i32) {
        let mouse = VlcWindowMouseEvent::released(button);
        self.send_mouse_event(&mouse);
    }

    /// Reports a mouse double-click (`vlc_window_ReportMouseDoubleClick`).
    pub fn report_mouse_double_click(&mut self, button: i32) {
        let mouse = VlcWindowMouseEvent::double_click(button);
        self.send_mouse_event(&mouse);
    }

    /// Reports a keyboard key press (`vlc_window_ReportKeyPress`).
    pub fn report_key_press(&mut self, key: u32) {
        self.owner.cbs.keyboard_event(&self.ctx, key);
    }

    /// Reports addition, update, or removal (`name = None`) of a fullscreen output
    /// (`vlc_window_ReportOutputDevice`).
    pub fn report_output_device(&mut self, id: &str, name: Option<&str>) {
        self.owner.cbs.output_event(&self.ctx, id, name);
    }

    /// Reports a change to the active ICC profile (`vlc_window_ReportICCProfile`).
    ///
    /// Ownership of `profile` transfers to the callback callee (or is dropped
    /// cleanly if no `icc_event` handler is registered).
    pub fn report_icc_profile(&mut self, profile: Option<VlcIccProfile>) {
        self.owner.cbs.icc_event(&self.ctx, profile);
    }
}

impl Drop for VlcWindow {
    fn drop(&mut self) {
        self.destroy_inner();
    }
}

// ---------------------------------------------------------------------------
// C-API-named free-function wrappers matching `include/vlc_window.h`
// ---------------------------------------------------------------------------

/// Free-function wrapper for [`VlcWindow::new`] (`vlc_window_New`).
pub fn vlc_window_new(
    module: Option<&str>,
    owner: VlcWindowOwner,
    cfg: Option<&VlcWindowCfg>,
) -> VlcResult<VlcWindow> {
    VlcWindow::new(module, owner, cfg)
}

/// Free-function wrapper for [`VlcWindow::delete`] (`vlc_window_Delete`).
pub fn vlc_window_delete(window: VlcWindow) {
    window.delete();
}

/// Free-function wrapper for [`VlcWindow::set_inhibition`] (`vlc_window_SetInhibition`).
pub fn vlc_window_set_inhibition(window: &mut VlcWindow, enabled: bool) {
    window.set_inhibition(enabled);
}

/// Free-function wrapper for [`VlcWindow::set_state`] (`vlc_window_SetState`).
pub fn vlc_window_set_state(window: &mut VlcWindow, state: VlcWindowState) {
    window.set_state(state);
}

/// Free-function wrapper for [`VlcWindow::set_size`] (`vlc_window_SetSize`).
pub fn vlc_window_set_size(window: &mut VlcWindow, width: u32, height: u32) {
    window.set_size(width, height);
}

/// Free-function wrapper for [`VlcWindow::set_fullscreen`] (`vlc_window_SetFullScreen`).
pub fn vlc_window_set_fullscreen(window: &mut VlcWindow, id: Option<&str>) {
    window.set_fullscreen(id);
}

/// Free-function wrapper for [`VlcWindow::unset_fullscreen`] (`vlc_window_UnsetFullScreen`).
pub fn vlc_window_unset_fullscreen(window: &mut VlcWindow) {
    window.unset_fullscreen();
}

/// Free-function wrapper for [`VlcWindow::set_title`] (`vlc_window_SetTitle`).
pub fn vlc_window_set_title(window: &mut VlcWindow, title: &str) {
    window.set_title(title);
}

/// Free-function wrapper for [`VlcWindow::enable`] (`vlc_window_Enable`).
pub fn vlc_window_enable(window: &mut VlcWindow) -> VlcResult<()> {
    window.enable()
}

/// Free-function wrapper for [`VlcWindow::disable`] (`vlc_window_Disable`).
pub fn vlc_window_disable(window: &mut VlcWindow) {
    window.disable();
}

/// Free-function wrapper for [`VlcWindow::report_size`] (`vlc_window_ReportSize`).
pub fn vlc_window_report_size(window: &mut VlcWindow, width: u32, height: u32) {
    window.report_size(width, height);
}

/// Free-function wrapper for [`VlcWindow::report_close`] (`vlc_window_ReportClose`).
pub fn vlc_window_report_close(window: &mut VlcWindow) {
    window.report_close();
}

/// Free-function wrapper for [`VlcWindow::report_state`] (`vlc_window_ReportState`).
pub fn vlc_window_report_state(window: &mut VlcWindow, state: VlcWindowState) {
    window.report_state(state);
}

/// Free-function wrapper for [`VlcWindow::report_windowed`] (`vlc_window_ReportWindowed`).
pub fn vlc_window_report_windowed(window: &mut VlcWindow) {
    window.report_windowed();
}

/// Free-function wrapper for [`VlcWindow::report_fullscreen`] (`vlc_window_ReportFullscreen`).
pub fn vlc_window_report_fullscreen(window: &mut VlcWindow, id: Option<&str>) {
    window.report_fullscreen(id);
}

/// Free-function wrapper for [`VlcWindow::send_mouse_event`] (`vlc_window_SendMouseEvent`).
pub fn vlc_window_send_mouse_event(window: &mut VlcWindow, mouse: &VlcWindowMouseEvent) {
    window.send_mouse_event(mouse);
}

/// Free-function wrapper for [`VlcWindow::report_mouse_moved`] (`vlc_window_ReportMouseMoved`).
pub fn vlc_window_report_mouse_moved(window: &mut VlcWindow, x: i32, y: i32) {
    window.report_mouse_moved(x, y);
}

/// Free-function wrapper for [`VlcWindow::report_mouse_pressed`] (`vlc_window_ReportMousePressed`).
pub fn vlc_window_report_mouse_pressed(window: &mut VlcWindow, button: i32) {
    window.report_mouse_pressed(button);
}

/// Free-function wrapper for [`VlcWindow::report_mouse_released`] (`vlc_window_ReportMouseReleased`).
pub fn vlc_window_report_mouse_released(window: &mut VlcWindow, button: i32) {
    window.report_mouse_released(button);
}

/// Free-function wrapper for [`VlcWindow::report_mouse_double_click`] (`vlc_window_ReportMouseDoubleClick`).
pub fn vlc_window_report_mouse_double_click(window: &mut VlcWindow, button: i32) {
    window.report_mouse_double_click(button);
}

/// Free-function wrapper for [`VlcWindow::report_key_press`] (`vlc_window_ReportKeyPress`).
pub fn vlc_window_report_key_press(window: &mut VlcWindow, key: u32) {
    window.report_key_press(key);
}

/// Free-function wrapper for [`VlcWindow::report_output_device`] (`vlc_window_ReportOutputDevice`).
pub fn vlc_window_report_output_device(window: &mut VlcWindow, id: &str, name: Option<&str>) {
    window.report_output_device(id, name);
}

/// Free-function wrapper for [`VlcWindow::report_icc_profile`] (`vlc_window_ReportICCProfile`).
pub fn vlc_window_report_icc_profile(window: &mut VlcWindow, profile: Option<VlcIccProfile>) {
    window.report_icc_profile(profile);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    #[test]
    fn constants_and_handle_display_matching() {
        assert_eq!(VLC_WINDOW_TYPE_DUMMY, 0);
        assert_eq!(VLC_WINDOW_TYPE_XID, 1);
        assert_eq!(VLC_WINDOW_TYPE_HWND, 2);
        assert_eq!(VLC_WINDOW_TYPE_NSOBJECT, 3);
        assert_eq!(VLC_WINDOW_TYPE_ANDROID_NATIVE, 4);
        assert_eq!(VLC_WINDOW_TYPE_WAYLAND, 5);
        assert_eq!(VLC_WINDOW_TYPE_DCOMP, 6);
        assert_eq!(VLC_WINDOW_TYPE_KMS, 7);
        assert_eq!(VLC_WINDOW_TYPE_MMAL, 8);
        assert_eq!(VlcWindowType::from_raw(5), Some(VlcWindowType::Wayland));
        assert_eq!(VlcWindowType::from_raw(99), None);

        assert_eq!(VLC_WINDOW_STATE_NORMAL, 0);
        assert_eq!(VLC_WINDOW_STATE_ABOVE, 1);
        assert_eq!(VLC_WINDOW_STATE_BELOW, 2);
        assert_eq!(VlcWindowState::from_raw(1), Some(VlcWindowState::Above));
        assert_eq!(VlcWindowState::from_raw(3), None);

        assert_eq!(VLC_WINDOW_MOUSE_MOVED, 0);
        assert_eq!(VLC_WINDOW_MOUSE_PRESSED, 1);
        assert_eq!(VLC_WINDOW_MOUSE_RELEASED, 2);
        assert_eq!(VLC_WINDOW_MOUSE_DOUBLE_CLICK, 3);
        assert_eq!(
            VlcWindowMouseEventType::from_raw(3),
            Some(VlcWindowMouseEventType::DoubleClick)
        );
        assert_eq!(VlcWindowMouseEventType::from_raw(4), None);

        let xid = VlcWindowHandle::Xid(0x0020_0042);
        assert_eq!(xid.window_type(), VlcWindowType::Xid);
        assert!(xid.matches_type(VlcWindowType::Xid));
        assert!(!xid.matches_type(VlcWindowType::Hwnd));

        let x11_disp = VlcWindowDisplay::X11(Some(":0".to_string()));
        assert!(x11_disp.matches_type(VlcWindowType::Xid));
        assert!(!x11_disp.matches_type(VlcWindowType::Wayland));
    }

    #[test]
    fn window_lifecycle_enable_disable_destroy() {
        struct CountingOps {
            enables: Arc<AtomicUsize>,
            disables: Arc<AtomicUsize>,
            destroys: Arc<AtomicUsize>,
            fail_enable: bool,
        }

        impl VlcWindowOperations for CountingOps {
            fn enable(&mut self, ctx: &mut VlcWindowContext, _cfg: &VlcWindowCfg) -> VlcResult<()> {
                if self.fail_enable {
                    return Err(VlcError::Generic("enable failed".to_string()));
                }
                self.enables.fetch_add(1, Ordering::SeqCst);
                ctx.window_type = VlcWindowType::Hwnd;
                ctx.handle = VlcWindowHandle::Hwnd(0x1234);
                ctx.info.has_double_click = true;
                Ok(())
            }

            fn disable(&mut self, ctx: &mut VlcWindowContext) {
                self.disables.fetch_add(1, Ordering::SeqCst);
                ctx.handle = VlcWindowHandle::None;
            }

            fn destroy(&mut self, _ctx: &mut VlcWindowContext) {
                self.destroys.fetch_add(1, Ordering::SeqCst);
            }
        }

        let enables = Arc::new(AtomicUsize::new(0));
        let disables = Arc::new(AtomicUsize::new(0));
        let destroys = Arc::new(AtomicUsize::new(0));

        let cfg = VlcWindowCfg::new(1280, 720);
        let mut wnd = VlcWindow::with_ops(
            Some("win32"),
            VlcWindowOwner::default(),
            Some(&cfg),
            Box::new(CountingOps {
                enables: Arc::clone(&enables),
                disables: Arc::clone(&disables),
                destroys: Arc::clone(&destroys),
                fail_enable: false,
            }),
        )
        .expect("window creation");

        assert!(!wnd.is_enabled());
        assert_eq!(wnd.context().current_width, 1280);
        assert_eq!(wnd.context().current_height, 720);

        vlc_window_enable(&mut wnd).expect("enable");
        assert!(wnd.is_enabled());
        assert_eq!(wnd.window_type(), VlcWindowType::Hwnd);
        assert_eq!(wnd.handle(), &VlcWindowHandle::Hwnd(0x1234));
        assert!(wnd.info().has_double_click);

        // Idempotent enable while already enabled
        vlc_window_enable(&mut wnd).expect("idempotent enable");
        assert_eq!(enables.load(Ordering::SeqCst), 1);

        vlc_window_disable(&mut wnd);
        assert!(!wnd.is_enabled());
        assert_eq!(disables.load(Ordering::SeqCst), 1);

        // Re-enable before delete; delete should auto-disable and destroy exactly once
        vlc_window_enable(&mut wnd).expect("re-enable");
        assert_eq!(enables.load(Ordering::SeqCst), 2);
        vlc_window_delete(wnd);
        assert_eq!(disables.load(Ordering::SeqCst), 2);
        assert_eq!(destroys.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn dummy_window_controls_and_unknown_module_error() {
        let err = vlc_window_new(Some("nonexistent-backend"), VlcWindowOwner::default(), None)
            .expect_err("unknown module must fail");
        assert!(matches!(err, VlcError::NotFound(_)));

        let cfg = VlcWindowCfg::new(800, 600);
        let mut wnd = vlc_window_new(None, VlcWindowOwner::default(), Some(&cfg))
            .expect("dummy window creation");
        vlc_window_enable(&mut wnd).expect("dummy enable");
        assert_eq!(wnd.window_type(), VlcWindowType::Dummy);

        vlc_window_set_size(&mut wnd, 1920, 1080);
        assert_eq!(wnd.context().current_width, 1920);
        assert_eq!(wnd.context().current_height, 1080);

        vlc_window_set_state(&mut wnd, VlcWindowState::Above);
        assert_eq!(wnd.context().state, VlcWindowState::Above);

        vlc_window_set_fullscreen(&mut wnd, Some("HDMI-1"));
        assert!(wnd.context().is_fullscreen);
        assert_eq!(wnd.context().fullscreen_output.as_deref(), Some("HDMI-1"));

        vlc_window_unset_fullscreen(&mut wnd);
        assert!(!wnd.context().is_fullscreen);
        assert_eq!(wnd.context().fullscreen_output, None);

        vlc_window_set_title(&mut wnd, "MediaStrike Player");
        assert_eq!(wnd.context().title.as_deref(), Some("MediaStrike Player"));

        vlc_window_set_inhibition(&mut wnd, true);
        assert!(wnd.context().inhibited);
        vlc_window_set_inhibition(&mut wnd, false);
        assert!(!wnd.context().inhibited);
    }

    #[test]
    fn event_reporting_and_ack_callback() {
        #[derive(Debug, PartialEq)]
        enum Event {
            Resized(u32, u32, bool),
            Closed,
            State(VlcWindowState),
            Windowed,
            Fullscreen(Option<String>),
            Mouse(VlcWindowMouseEvent),
            Key(u32),
            Output(String, Option<String>),
            Icc(Option<Vec<u8>>),
        }

        struct Recorder(Arc<Mutex<Vec<Event>>>);

        impl VlcWindowCallbacks for Recorder {
            fn resized(
                &mut self,
                wnd: &VlcWindowContext,
                width: u32,
                height: u32,
                ack: Option<VlcWindowAckCb>,
            ) {
                let has_ack = ack.is_some();
                if let Some(cb) = ack {
                    cb(wnd, width, height);
                }
                self.0.lock().unwrap().push(Event::Resized(width, height, has_ack));
            }

            fn closed(&mut self, _wnd: &VlcWindowContext) {
                self.0.lock().unwrap().push(Event::Closed);
            }

            fn state_changed(&mut self, _wnd: &VlcWindowContext, state: VlcWindowState) {
                self.0.lock().unwrap().push(Event::State(state));
            }

            fn windowed(&mut self, _wnd: &VlcWindowContext) {
                self.0.lock().unwrap().push(Event::Windowed);
            }

            fn fullscreened(&mut self, _wnd: &VlcWindowContext, id: Option<&str>) {
                self.0
                    .lock()
                    .unwrap()
                    .push(Event::Fullscreen(id.map(str::to_owned)));
            }

            fn mouse_event(&mut self, _wnd: &VlcWindowContext, mouse: &VlcWindowMouseEvent) {
                self.0.lock().unwrap().push(Event::Mouse(*mouse));
            }

            fn keyboard_event(&mut self, _wnd: &VlcWindowContext, key: u32) {
                self.0.lock().unwrap().push(Event::Key(key));
            }

            fn output_event(&mut self, _wnd: &VlcWindowContext, id: &str, desc: Option<&str>) {
                self.0
                    .lock()
                    .unwrap()
                    .push(Event::Output(id.to_owned(), desc.map(str::to_owned)));
            }

            fn icc_event(&mut self, _wnd: &VlcWindowContext, profile: Option<VlcIccProfile>) {
                self.0
                    .lock()
                    .unwrap()
                    .push(Event::Icc(profile.map(|p| p.data)));
            }
        }

        let events = Arc::new(Mutex::new(Vec::new()));
        let mut wnd = vlc_window_new(
            Some("dummy"),
            VlcWindowOwner::new(Recorder(Arc::clone(&events))),
            None,
        )
        .expect("window");

        let acked = Arc::new(AtomicBool::new(false));
        let acked_clone = Arc::clone(&acked);
        wnd.report_size_with_ack(
            1024,
            768,
            Some(Box::new(move |ctx, w, h| {
                assert_eq!((ctx.current_width, ctx.current_height), (w, h));
                acked_clone.store(true, Ordering::SeqCst);
            })),
        );
        assert!(acked.load(Ordering::SeqCst));

        vlc_window_report_size(&mut wnd, 640, 480);
        vlc_window_report_close(&mut wnd);
        vlc_window_report_state(&mut wnd, VlcWindowState::Below);
        vlc_window_report_fullscreen(&mut wnd, Some("DP-1"));
        assert!(wnd.context().is_fullscreen);
        vlc_window_report_windowed(&mut wnd);
        assert!(!wnd.context().is_fullscreen);
        vlc_window_report_mouse_moved(&mut wnd, 12, 34);
        vlc_window_report_mouse_pressed(&mut wnd, 1);
        vlc_window_report_mouse_released(&mut wnd, 1);
        vlc_window_report_mouse_double_click(&mut wnd, 1);
        vlc_window_report_key_press(&mut wnd, b' ' as u32);
        vlc_window_report_output_device(&mut wnd, "DP-1", Some("Primary Display"));
        vlc_window_report_output_device(&mut wnd, "DP-1", None);
        vlc_window_report_icc_profile(&mut wnd, Some(VlcIccProfile::new(vec![1, 2, 3, 4])));
        vlc_window_report_icc_profile(&mut wnd, None);

        let recorded = events.lock().unwrap();
        assert_eq!(
            *recorded,
            vec![
                Event::Resized(1024, 768, true),
                Event::Resized(640, 480, false),
                Event::Closed,
                Event::State(VlcWindowState::Below),
                Event::Fullscreen(Some("DP-1".to_string())),
                Event::Windowed,
                Event::Mouse(VlcWindowMouseEvent::moved(12, 34)),
                Event::Mouse(VlcWindowMouseEvent::pressed(1)),
                Event::Mouse(VlcWindowMouseEvent::released(1)),
                Event::Mouse(VlcWindowMouseEvent::double_click(1)),
                Event::Key(b' ' as u32),
                Event::Output("DP-1".to_string(), Some("Primary Display".to_string())),
                Event::Output("DP-1".to_string(), None),
                Event::Icc(Some(vec![1, 2, 3, 4])),
                Event::Icc(None),
            ]
        );
    }

    #[test]
    fn callback_table_partial_handlers() {
        let closed = Arc::new(AtomicBool::new(false));
        let closed_flag = Arc::clone(&closed);

        let mut table = VlcWindowCallbackTable::default();
        table.closed = Some(Box::new(move |_ctx| {
            closed_flag.store(true, Ordering::SeqCst);
        }));

        let mut wnd = vlc_window_new(None, VlcWindowOwner::new(table), None).expect("window");
        // Unregistered icc_event drops profile cleanly; registered closed fires.
        vlc_window_report_icc_profile(&mut wnd, Some(VlcIccProfile::new(vec![9, 8, 7])));
        vlc_window_report_close(&mut wnd);
        assert!(closed.load(Ordering::SeqCst));
    }
}
