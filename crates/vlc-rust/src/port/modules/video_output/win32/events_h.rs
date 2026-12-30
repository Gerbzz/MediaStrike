//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/events.h`.
//!
//! Windows video output HWND manager header definitions and safe state model.
//!
//! Upstream provenance:
//! - Source: `modules/video_output/win32/events.h` (and matching behavior from
//!   `modules/video_output/win32/events.c`)
//! - Copyright (C) 2001-2009 VLC authors and VideoLAN
//! - Authors: Gildas Bazin <gbazin@videolan.org>,
//!   Damien Fouilleul <damienf@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::prelude::*;

/// Monotonic synthetic HWND allocator for safe, non-FFI window handles.
static NEXT_SYNTHETIC_HWND: AtomicUsize = AtomicUsize::new(0x1000);

/// Maximum length of a Win32 window class name buffer (`WCHAR class_video[256]`).
pub const EVENT_THREAD_CLASS_NAME_MAX: usize = 256;

/// Win32 window title suffix used for the video child HWND.
pub const VOUT_WINDOW_TITLE_SUFFIX: &str = " (VLC Video Output)";

/// Win32 `SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE` flag mask used by `EventThreadUpdateSize`.
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const EVENT_THREAD_UPDATE_SIZE_FLAGS: u32 = SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE;

/// Opaque, safe representation of a Win32 `HWND`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct Hwnd(pub usize);

impl Hwnd {
    /// Null window handle (`NULL`).
    pub const NULL: Self = Self(0);

    /// Wraps a raw numeric handle value.
    pub const fn from_raw(raw: usize) -> Self {
        Self(raw)
    }

    /// Returns the underlying raw numeric handle value.
    pub const fn as_raw(self) -> usize {
        self.0
    }

    /// Returns `true` when this handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` when this handle is non-null.
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

impl fmt::Debug for Hwnd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Hwnd(0x{:x})", self.0)
    }
}

impl fmt::Display for Hwnd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:x}", self.0)
    }
}

/// Win32 `RECT` representation for parent client bounds.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Win32Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Win32Rect {
    /// Creates a new rectangle from edge coordinates.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self { left, top, right, bottom }
    }

    /// Creates a rectangle anchored at `(0, 0)` with the given dimensions.
    pub const fn from_size(width: u32, height: u32) -> Self {
        let w = if width > i32::MAX as u32 { i32::MAX } else { width as i32 };
        let h = if height > i32::MAX as u32 { i32::MAX } else { height as i32 };
        Self { left: 0, top: 0, right: w, bottom: h }
    }

    /// Computes `RECTWidth(rect)` clamped to non-negative values.
    pub const fn width(self) -> u32 {
        let diff = self.right as i64 - self.left as i64;
        if diff <= 0 { 0 } else { diff as u32 }
    }

    /// Computes `RECTHeight(rect)` clamped to non-negative values.
    pub const fn height(self) -> u32 {
        let diff = self.bottom as i64 - self.top as i64;
        if diff <= 0 { 0 } else { diff as u32 }
    }
}

/// Window backend type mirroring `enum vlc_window_type` from `vlc_window.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    /// Win32 `HWND` window handle (`VLC_WINDOW_TYPE_HWND`).
    #[default]
    Hwnd,
    /// X11 window ID (`VLC_WINDOW_TYPE_XID`).
    Xid,
    /// Wayland surface (`VLC_WINDOW_TYPE_WAYLAND`).
    Wayland,
    /// macOS `NSView` (`VLC_WINDOW_TYPE_NSOBJECT`).
    NsObject,
    /// Android native window (`VLC_WINDOW_TYPE_ANDROID_NATIVE`).
    AndroidNative,
    /// Dummy headless window (`VLC_WINDOW_TYPE_DUMMY`).
    Dummy,
}

/// Parent window descriptor mirroring `vlc_window_t` fields required by `events.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub hwnd: Hwnd,
    pub client_rect: Win32Rect,
    pub clip_children: bool,
    pub close_reported: bool,
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self {
            window_type: VlcWindowType::Hwnd,
            hwnd: Hwnd::NULL,
            client_rect: Win32Rect::default(),
            clip_children: true,
            close_reported: false,
        }
    }
}

impl VlcWindow {
    /// Constructs a Win32 parent window wrapper with an explicit `HWND` and client size.
    pub fn new_hwnd(hwnd: Hwnd, width: u32, height: u32) -> Self {
        Self {
            window_type: VlcWindowType::Hwnd,
            hwnd,
            client_rect: Win32Rect::from_size(width, height),
            clip_children: true,
            close_reported: false,
        }
    }

    /// Updates the parent window's client rectangle.
    pub fn set_client_rect(&mut self, rect: Win32Rect) {
        self.client_rect = rect;
    }

    /// Records a close request from `WM_CLOSE` (`vlc_window_ReportClose`).
    pub fn report_close(&mut self) {
        self.close_reported = true;
    }
}

/// Display placement parameters mirroring `struct vout_display_placement`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VoutDisplayPlacement {
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
    pub is_display_filled: bool,
}

impl Default for VoutDisplayPlacement {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            sar: VlcRational::new(1, 1),
            is_display_filled: true,
        }
    }
}

impl VoutDisplayPlacement {
    /// Creates a new display placement with explicit dimensions and 1:1 SAR.
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            sar: VlcRational::new(1, 1),
            is_display_filled: true,
        }
    }
}

/// Display owner callback descriptor mirroring `vout_display_owner_t`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VoutDisplayOwner {
    pub sys_name: String,
    pub supports_viewpoint_events: bool,
}

impl VoutDisplayOwner {
    /// Creates a new display owner descriptor.
    pub fn new(sys_name: impl Into<String>, supports_viewpoint_events: bool) -> Self {
        Self {
            sys_name: sys_name.into(),
            supports_viewpoint_events,
        }
    }
}

/// Lightweight VLC object context mirroring `vlc_object_t *` for diagnostics.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcObjectRef {
    pub object_name: String,
}

impl VlcObjectRef {
    /// Creates a named VLC object reference.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
        }
    }
}

/// Subset of Win32 window messages handled by `VideoEventProc`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowMessage {
    /// `WM_NULL` (used as a wake-up sentinel during shutdown).
    WmNull,
    /// `WM_CREATE`
    WmCreate,
    /// `WM_CLOSE`
    WmClose,
    /// `WM_DESTROY`
    WmDestroy,
    /// `WM_GESTURE`
    WmGesture { handled: bool },
    /// `WM_ERASEBKGND`
    WmEraseBkgnd,
    /// `WM_PAINT`
    WmPaint,
    /// Unhandled Win32 message identifier.
    Other(u32),
}

/// Result of dispatching a Win32 message through `VideoEventProc`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowEventOutcome {
    /// Message was handled directly with the given `LRESULT` value.
    Handled(isize),
    /// `PostQuitMessage(0)` was triggered (`WM_DESTROY`).
    QuitPosted,
    /// Delegated to `DefWindowProc`.
    DefWindowProc,
}

/// Windows video output HWND manager (`struct event_thread_t`).
#[derive(Debug)]
pub struct EventThread {
    obj: VlcObjectRef,
    ready: bool,
    error: bool,
    done: AtomicBool,
    sensors_hooked: bool,
    gestures_enabled: bool,
    init_width: u32,
    init_height: u32,
    current_width: u32,
    current_height: u32,
    parent_window: VlcWindow,
    class_video: String,
    hparent: Hwnd,
    hvideownd: Hwnd,
    quit_posted: bool,
    last_swp_flags: u32,
    paint_validated_count: u64,
}

impl EventThread {
    /// Creates and initializes a Win32 video output event thread manager.
    ///
    /// Mirrors `EventThreadCreate(vlc_object_t *, vlc_window_t *,
    /// const struct vout_display_placement *, const vout_display_owner_t *)`.
    pub fn create(
        obj: &VlcObjectRef,
        parent_window: &VlcWindow,
        display: &VoutDisplayPlacement,
        owner: Option<&VoutDisplayOwner>,
    ) -> VlcResult<Self> {
        if parent_window.window_type != VlcWindowType::Hwnd {
            return Err(VlcError::InvalidArg(
                "EventThreadCreate requires VLC_WINDOW_TYPE_HWND".to_string(),
            ));
        }
        if parent_window.hwnd.is_null() {
            return Err(VlcError::InvalidArg(
                "EventThreadCreate requires a non-null parent HWND".to_string(),
            ));
        }

        let video_hwnd = Hwnd::from_raw(NEXT_SYNTHETIC_HWND.fetch_add(1, Ordering::Relaxed));
        let mut class_video = format!("VLC video output {}", video_hwnd);
        if class_video.len() >= EVENT_THREAD_CLASS_NAME_MAX {
            class_video.truncate(EVENT_THREAD_CLASS_NAME_MAX - 1);
        }

        let has_owner = owner.is_some();
        let initial_width = if parent_window.client_rect.width() > 0 {
            parent_window.client_rect.width()
        } else {
            display.width
        };
        let initial_height = if parent_window.client_rect.height() > 0 {
            parent_window.client_rect.height()
        } else {
            display.height
        };

        Ok(Self {
            obj: obj.clone(),
            ready: true,
            error: false,
            done: AtomicBool::new(false),
            sensors_hooked: has_owner,
            gestures_enabled: true,
            init_width: display.width,
            init_height: display.height,
            current_width: initial_width,
            current_height: initial_height,
            parent_window: parent_window.clone(),
            class_video,
            hparent: parent_window.hwnd,
            hvideownd: video_hwnd,
            quit_posted: false,
            last_swp_flags: 0,
            paint_validated_count: 0,
        })
    }

    /// Destroys the event thread manager and releases associated state.
    ///
    /// Mirrors `EventThreadDestroy(struct event_thread_t *)`.
    pub fn destroy(mut self) {
        self.done.store(true, Ordering::Release);
        self.sensors_hooked = false;
        self.gestures_enabled = false;
        self.hvideownd = Hwnd::NULL;
    }

    /// Returns the managed video child `HWND` (`EventThreadVideoHWND`).
    pub const fn video_hwnd(&self) -> Hwnd {
        self.hvideownd
    }

    /// Returns the parent `HWND`.
    pub const fn parent_hwnd(&self) -> Hwnd {
        self.hparent
    }

    /// Returns the registered window class name.
    pub fn class_name(&self) -> &str {
        &self.class_video
    }

    /// Returns the owning VLC object descriptor.
    pub fn object(&self) -> &VlcObjectRef {
        &self.obj
    }

    /// Returns a reference to the parent `VlcWindow` state.
    pub fn parent_window(&self) -> &VlcWindow {
        &self.parent_window
    }

    /// Returns a mutable reference to the parent `VlcWindow` state.
    pub fn parent_window_mut(&mut self) -> &mut VlcWindow {
        &mut self.parent_window
    }

    /// Synchronizes the video window dimensions to the parent window's client rect.
    ///
    /// Mirrors `EventThreadUpdateSize(struct event_thread_t *)`.
    pub fn update_size(&mut self) {
        let rect = self.parent_window.client_rect;
        self.current_width = rect.width();
        self.current_height = rect.height();
        self.last_swp_flags = EVENT_THREAD_UPDATE_SIZE_FLAGS;
    }

    /// Returns the initial `(width, height)` captured from `VoutDisplayPlacement`.
    pub const fn initial_size(&self) -> (u32, u32) {
        (self.init_width, self.init_height)
    }

    /// Returns the current `(width, height)` of the video window.
    pub const fn current_size(&self) -> (u32, u32) {
        (self.current_width, self.current_height)
    }

    /// Returns `true` when initialization completed without error.
    pub const fn is_ready(&self) -> bool {
        self.ready && !self.error
    }

    /// Returns `true` when shutdown has been requested.
    pub fn is_done(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }

    /// Returns `true` if Windows sensor hooks were attached via `owner`.
    pub const fn has_sensors_hook(&self) -> bool {
        self.sensors_hooked
    }

    /// Returns `true` if `WM_DESTROY` posted a quit message.
    pub const fn is_quit_posted(&self) -> bool {
        self.quit_posted
    }

    /// Returns the last `SetWindowPos` flags applied by `update_size`.
    pub const fn last_swp_flags(&self) -> u32 {
        self.last_swp_flags
    }

    /// Returns the number of `WM_PAINT` messages validated.
    pub const fn paint_validated_count(&self) -> u64 {
        self.paint_validated_count
    }

    /// Processes a Win32 message according to `VideoEventProc` semantics.
    pub fn handle_message(&mut self, msg: WindowMessage) -> WindowEventOutcome {
        match msg {
            WindowMessage::WmCreate => WindowEventOutcome::Handled(0),
            WindowMessage::WmClose => {
                self.parent_window.report_close();
                WindowEventOutcome::Handled(0)
            }
            WindowMessage::WmDestroy => {
                self.quit_posted = true;
                self.done.store(true, Ordering::Release);
                WindowEventOutcome::QuitPosted
            }
            WindowMessage::WmGesture { handled } => {
                if self.gestures_enabled && handled {
                    WindowEventOutcome::Handled(0)
                } else {
                    WindowEventOutcome::DefWindowProc
                }
            }
            WindowMessage::WmEraseBkgnd => WindowEventOutcome::Handled(1),
            WindowMessage::WmPaint => {
                self.paint_validated_count = self.paint_validated_count.saturating_add(1);
                WindowEventOutcome::DefWindowProc
            }
            WindowMessage::WmNull | WindowMessage::Other(_) => WindowEventOutcome::DefWindowProc,
        }
    }
}

/// C-ABI-compatible alias for `EventThread` (`struct event_thread_t`).
#[allow(non_camel_case_types)]
pub type event_thread_t = EventThread;

/// Creates a Win32 video output event thread manager (`EventThreadCreate`).
#[allow(non_snake_case)]
pub fn EventThreadCreate(
    obj: &VlcObjectRef,
    parent_window: &VlcWindow,
    display: &VoutDisplayPlacement,
    owner: Option<&VoutDisplayOwner>,
) -> Option<EventThread> {
    EventThread::create(obj, parent_window, display, owner).ok()
}

/// Destroys a Win32 video output event thread manager (`EventThreadDestroy`).
///
/// Passing `None` is a safe no-op, matching `if (p_event == NULL) return;`.
#[allow(non_snake_case)]
pub fn EventThreadDestroy(event_thread: Option<EventThread>) {
    if let Some(et) = event_thread {
        et.destroy();
    }
}

/// Returns the managed video child `HWND` (`EventThreadVideoHWND`).
#[allow(non_snake_case)]
pub const fn EventThreadVideoHWND(event_thread: &EventThread) -> Hwnd {
    event_thread.video_hwnd()
}

/// Synchronizes the video child window size with its parent client area (`EventThreadUpdateSize`).
#[allow(non_snake_case)]
pub fn EventThreadUpdateSize(event_thread: &mut EventThread) {
    event_thread.update_size();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_validates_parent_window_type_and_hwnd() {
        let obj = VlcObjectRef::new("vout_win32_test");
        let display = VoutDisplayPlacement::new(1280, 720);
        let owner = VoutDisplayOwner::new("direct3d11", true);

        let mut non_hwnd = VlcWindow::new_hwnd(Hwnd::from_raw(0x42), 1280, 720);
        non_hwnd.window_type = VlcWindowType::Xid;
        assert!(EventThreadCreate(&obj, &non_hwnd, &display, Some(&owner)).is_none());
        assert!(matches!(
            EventThread::create(&obj, &non_hwnd, &display, Some(&owner)),
            Err(VlcError::InvalidArg(_))
        ));

        let null_hwnd = VlcWindow::new_hwnd(Hwnd::NULL, 1280, 720);
        assert!(EventThreadCreate(&obj, &null_hwnd, &display, None).is_none());

        let valid_parent = VlcWindow::new_hwnd(Hwnd::from_raw(0xABCD), 1280, 720);
        let et = EventThreadCreate(&obj, &valid_parent, &display, Some(&owner))
            .expect("valid HWND parent should create EventThread");

        assert!(et.is_ready());
        assert!(!et.is_done());
        assert!(et.has_sensors_hook());
        assert_eq!(et.parent_hwnd(), Hwnd::from_raw(0xABCD));
        assert!(EventThreadVideoHWND(&et).is_valid());
        assert_ne!(EventThreadVideoHWND(&et), et.parent_hwnd());
        assert_eq!(et.initial_size(), (1280, 720));
        assert!(et.class_name().starts_with("VLC video output "));
    }

    #[test]
    fn update_size_tracks_parent_client_rect_and_clamps_negative() {
        let obj = VlcObjectRef::new("vout_win32_resize");
        let parent = VlcWindow::new_hwnd(Hwnd::from_raw(0x100), 640, 480);
        let display = VoutDisplayPlacement::new(640, 480);
        let mut et = EventThreadCreate(&obj, &parent, &display, None).expect("EventThread");

        et.parent_window_mut()
            .set_client_rect(Win32Rect::new(10, 20, 1930, 1100));
        EventThreadUpdateSize(&mut et);
        assert_eq!(et.current_size(), (1920, 1080));
        assert_eq!(et.last_swp_flags(), EVENT_THREAD_UPDATE_SIZE_FLAGS);

        et.parent_window_mut()
            .set_client_rect(Win32Rect::new(100, 100, 50, 20));
        EventThreadUpdateSize(&mut et);
        assert_eq!(et.current_size(), (0, 0));
    }

    #[test]
    fn message_dispatch_mirrors_video_event_proc() {
        let obj = VlcObjectRef::new("vout_win32_msg");
        let parent = VlcWindow::new_hwnd(Hwnd::from_raw(0x200), 800, 600);
        let display = VoutDisplayPlacement::new(800, 600);
        let mut et = EventThreadCreate(&obj, &parent, &display, None).expect("EventThread");

        assert_eq!(
            et.handle_message(WindowMessage::WmEraseBkgnd),
            WindowEventOutcome::Handled(1)
        );
        assert_eq!(
            et.handle_message(WindowMessage::WmPaint),
            WindowEventOutcome::DefWindowProc
        );
        assert_eq!(et.paint_validated_count(), 1);

        assert_eq!(
            et.handle_message(WindowMessage::WmGesture { handled: true }),
            WindowEventOutcome::Handled(0)
        );
        assert_eq!(
            et.handle_message(WindowMessage::WmGesture { handled: false }),
            WindowEventOutcome::DefWindowProc
        );

        assert!(!et.parent_window().close_reported);
        assert_eq!(
            et.handle_message(WindowMessage::WmClose),
            WindowEventOutcome::Handled(0)
        );
        assert!(et.parent_window().close_reported);

        assert_eq!(
            et.handle_message(WindowMessage::WmDestroy),
            WindowEventOutcome::QuitPosted
        );
        assert!(et.is_quit_posted());
        assert!(et.is_done());
    }

    #[test]
    fn destroy_accepts_none_and_releases_some() {
        EventThreadDestroy(None);

        let obj = VlcObjectRef::new("vout_win32_destroy");
        let parent = VlcWindow::new_hwnd(Hwnd::from_raw(0x300), 320, 240);
        let display = VoutDisplayPlacement::new(320, 240);
        let et = EventThreadCreate(&obj, &parent, &display, None);
        assert!(et.is_some());
        EventThreadDestroy(et);
    }
}
