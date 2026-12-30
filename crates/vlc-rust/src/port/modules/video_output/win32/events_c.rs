//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/events.c`
//! (Windows video output events handler).
//!
//! Upstream provenance:
//! - Source: `modules/video_output/win32/events.c` (and companion `events.h`)
//! - Copyright (C) 2001-2009 VLC authors and VideoLAN
//! - Authors: Gildas Bazin, Martell Malone, Damien Fouilleul
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later
//!
//! This module preserves the window-class registration, dedicated Win32-style
//! message-pump thread (`vlc-vout-hwnd`), synchronous thread-ready/error
//! handshake, `VideoEventProc` message dispatch (`WM_CREATE`, `WM_CLOSE`,
//! `WM_DESTROY`, `WM_GESTURE`, `WM_ERASEBKGND`, `WM_PAINT`), gesture and sensor
//! lifecycle hooks, size updates (`EventThreadUpdateSize`), and clean shutdown
//! (`EventThreadDestroy`) in 100% safe, self-contained Rust.

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

/// Default title prefix matching VLC's `VOUT_TITLE`.
pub const VOUT_TITLE: &str = "VLC";

/// Maximum length of the generated window class name (`WCHAR class_video[256]`).
pub const CLASS_VIDEO_MAX_LEN: usize = 256;

/// Win32 message constants used by `VideoEventProc` and `EventThreadDestroy`.
pub const WM_NULL: u32 = 0x0000;
pub const WM_CREATE: u32 = 0x0001;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_GESTURE: u32 = 0x0119;

/// Win32 window class style flags.
pub const CS_DBLCLKS: u32 = 0x0008;
pub const CS_OWNDC: u32 = 0x0020;

/// Win32 window style flags.
pub const WS_CLIPCHILDREN: u32 = 0x0200_0000;
pub const WS_DISABLED: u32 = 0x0800_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_CHILD: u32 = 0x4000_0000;

/// Win32 extended window style flags.
pub const WS_EX_NOPARENTNOTIFY: u32 = 0x0000_0004;
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;

/// `ShowWindow` command used when revealing the child video window.
pub const SW_SHOWNOACTIVATE: i32 = 4;

/// `SetWindowPos` flags used by `EventThreadUpdateSize`.
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;

/// `CreateWindowEx` default coordinate sentinel (`(int)0x80000000`).
pub const CW_USEDEFAULT: i32 = i32::MIN;

/// Stock brush identifier matching `GetStockObject(BLACK_BRUSH)`.
pub const BLACK_BRUSH: i32 = 4;

/// Opaque Win32 window handle (`HWND`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hwnd(pub usize);

impl Hwnd {
    pub const NULL: Self = Self(0);

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

impl fmt::Display for Hwnd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HWND(0x{:x})", self.0)
    }
}

/// Opaque module instance handle (`HINSTANCE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct HInstance(pub usize);

/// Win32 `RECT` rectangle with `RECTWidth` / `RECTHeight` helpers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self { left, top, right, bottom }
    }

    /// Equivalent to `RECTWidth(r)` in `common.h`.
    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    /// Equivalent to `RECTHeight(r)` in `common.h`.
    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }
}

/// Window handle type (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    Hwnd,
    Xid,
    WaylandSurface,
    NsObject,
    AndroidNativeWindow,
    Other,
}

/// Representation of `vlc_window_t` sufficient for Win32 event handling.
#[derive(Debug)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub handle: Hwnd,
    close_reported: AtomicBool,
}

impl VlcWindow {
    pub fn new_hwnd(handle: Hwnd) -> Self {
        Self {
            window_type: VlcWindowType::Hwnd,
            handle,
            close_reported: AtomicBool::new(false),
        }
    }

    pub fn new_other(window_type: VlcWindowType) -> Self {
        Self {
            window_type,
            handle: Hwnd::NULL,
            close_reported: AtomicBool::new(false),
        }
    }

    /// Equivalent to `vlc_window_ReportClose(parent_window)`.
    pub fn report_close(&self) {
        self.close_reported.store(true, Ordering::Release);
    }

    pub fn is_close_reported(&self) -> bool {
        self.close_reported.load(Ordering::Acquire)
    }
}

/// Placement dimensions (`struct vout_display_placement`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlacement {
    pub width: u32,
    pub height: u32,
}

/// Display owner callbacks/context (`vout_display_owner_t`) for sensor/gesture setup.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayOwner {
    pub projection_enabled: bool,
    pub owner_tag: String,
}

/// Window class registration parameters (`WNDCLASS`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WndClassConfig {
    pub style: u32,
    pub class_name: String,
    pub h_instance: HInstance,
    pub background_brush: i32,
}

/// Parameters passed to `CreateWindowEx`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CreateWindowParams {
    pub ex_style: u32,
    pub class_name: String,
    pub window_name: String,
    pub style: u32,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub parent: Hwnd,
    pub h_instance: HInstance,
}

/// A queued Win32 message (`MSG`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Win32Message {
    pub hwnd: Hwnd,
    pub message: u32,
    pub w_param: usize,
    pub l_param: isize,
}

/// Opaque gesture state (`struct win32_gesture_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Win32GestureSys {
    pub hwnd: Hwnd,
    pub is_projected: bool,
    pub decoded_count: usize,
}

/// Opaque Windows sensor hook handle (`void *p_sensors`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Win32SensorsHandle {
    pub hwnd: Hwnd,
    pub owner_tag: String,
    pub active: bool,
}

/// Context attached to `GWLP_USERDATA` on `WM_CREATE` and used by `VideoEventProc`.
pub struct VideoProcContext<'a> {
    pub parent_window: &'a VlcWindow,
    pub gesture: Option<&'a mut Win32GestureSys>,
    pub user_data_attached: bool,
}

/// Platform/backend abstraction for Win32 windowing, message queue, gestures, and sensors.
///
/// This isolates OS-level calls behind safe Rust traits so the exact event loop,
/// window lifecycle, and message dispatch logic execute identically in production
/// and deterministic unit tests.
pub trait Win32WindowBackend: Send + Sync + 'static {
    fn get_module_handle(&self) -> HInstance;
    fn register_class(&self, wc: &WndClassConfig) -> VlcResult<()>;
    fn unregister_class(&self, class_name: &str, h_instance: HInstance) -> VlcResult<()>;
    fn create_window_ex(&self, params: &CreateWindowParams) -> VlcResult<Hwnd>;
    fn destroy_window(&self, hwnd: Hwnd) -> VlcResult<()>;
    fn get_window_style(&self, hwnd: Hwnd) -> u32;
    fn show_window(&self, hwnd: Hwnd, cmd_show: i32);
    fn get_client_rect(&self, hwnd: Hwnd) -> VlcResult<Rect>;
    fn set_window_pos(
        &self,
        hwnd: Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> VlcResult<()>;
    fn post_message(&self, hwnd: Hwnd, message: u32, w_param: usize, l_param: isize)
        -> VlcResult<()>;
    fn get_message(&self) -> Option<Win32Message>;
    fn post_quit_message(&self, exit_code: i32);
    fn validate_rect(&self, hwnd: Hwnd);
    fn def_window_proc(&self, hwnd: Hwnd, message: u32, w_param: usize, l_param: isize) -> isize;
    fn init_gestures(&self, hwnd: Hwnd, is_projected: bool) -> Option<Win32GestureSys>;
    fn decode_gesture(&self, gesture: &mut Win32GestureSys, l_param: isize) -> bool;
    fn close_gestures(&self, gesture: Win32GestureSys);
    fn hook_windows_sensors(
        &self,
        owner: &VoutDisplayOwner,
        hwnd: Hwnd,
    ) -> Option<Win32SensorsHandle>;
    fn unhook_windows_sensors(&self, sensors: Win32SensorsHandle);
}

#[derive(Debug, Default)]
struct VirtualBackendState {
    registered_classes: Vec<String>,
    parent_styles: Vec<(Hwnd, u32)>,
    parent_rects: Vec<(Hwnd, Rect)>,
    created_windows: Vec<(Hwnd, Rect, bool)>,
    window_pos_history: Vec<(Hwnd, i32, i32, i32, i32, u32)>,
    validated_rects: Vec<Hwnd>,
    def_proc_calls: Vec<Win32Message>,
    closed_gestures: usize,
    unhooked_sensors: usize,
    quit_posted: Option<i32>,
    queue: VecDeque<Win32Message>,
    fail_register_class: bool,
    fail_create_window: bool,
    gesture_accept_mask: Option<isize>,
}

/// Safe in-memory Win32 backend implementing real message queueing, window state,
/// class registration, size tracking, gesture decoding, and sensor hooks.
#[derive(Debug)]
pub struct VirtualWin32Backend {
    next_hwnd: AtomicUsize,
    state: Mutex<VirtualBackendState>,
    msg_cv: Condvar,
}

impl Default for VirtualWin32Backend {
    fn default() -> Self {
        Self::new()
    }
}

impl VirtualWin32Backend {
    pub fn new() -> Self {
        Self {
            next_hwnd: AtomicUsize::new(0x1000),
            state: Mutex::new(VirtualBackendState::default()),
            msg_cv: Condvar::new(),
        }
    }

    pub fn set_parent_window_state(&self, parent: Hwnd, style: u32, client_rect: Rect) {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        if let Some(entry) = st.parent_styles.iter_mut().find(|(h, _)| *h == parent) {
            entry.1 = style;
        } else {
            st.parent_styles.push((parent, style));
        }
        if let Some(entry) = st.parent_rects.iter_mut().find(|(h, _)| *h == parent) {
            entry.1 = client_rect;
        } else {
            st.parent_rects.push((parent, client_rect));
        }
    }

    pub fn set_fail_register_class(&self, fail: bool) {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.fail_register_class = fail;
    }

    pub fn set_fail_create_window(&self, fail: bool) {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.fail_create_window = fail;
    }

    pub fn set_gesture_accept_lparam(&self, l_param: Option<isize>) {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.gesture_accept_mask = l_param;
    }

    pub fn registered_classes(&self) -> Vec<String> {
        let st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.registered_classes.clone()
    }

    pub fn window_pos_history(&self) -> Vec<(Hwnd, i32, i32, i32, i32, u32)> {
        let st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.window_pos_history.clone()
    }

    pub fn def_proc_calls(&self) -> Vec<Win32Message> {
        let st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.def_proc_calls.clone()
    }

    pub fn validated_rects(&self) -> Vec<Hwnd> {
        let st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.validated_rects.clone()
    }

    pub fn quit_posted(&self) -> Option<i32> {
        let st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.quit_posted
    }

    pub fn closed_gestures_count(&self) -> usize {
        let st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.closed_gestures
    }

    pub fn unhooked_sensors_count(&self) -> usize {
        let st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.unhooked_sensors
    }
}

impl Win32WindowBackend for VirtualWin32Backend {
    fn get_module_handle(&self) -> HInstance {
        HInstance(0x0040_0000)
    }

    fn register_class(&self, wc: &WndClassConfig) -> VlcResult<()> {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        if st.fail_register_class {
            return Err(VlcError::Generic(
                "Win32VoutCreateWindow RegisterClass FAILED".to_string(),
            ));
        }
        if st.registered_classes.iter().any(|c| c == &wc.class_name) {
            return Err(VlcError::Generic(format!(
                "class '{}' already registered",
                wc.class_name
            )));
        }
        st.registered_classes.push(wc.class_name.clone());
        Ok(())
    }

    fn unregister_class(&self, class_name: &str, _h_instance: HInstance) -> VlcResult<()> {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        if let Some(idx) = st.registered_classes.iter().position(|c| c == class_name) {
            st.registered_classes.remove(idx);
            Ok(())
        } else {
            Err(VlcError::NotFound(format!(
                "window class '{}' not registered",
                class_name
            )))
        }
    }

    fn create_window_ex(&self, params: &CreateWindowParams) -> VlcResult<Hwnd> {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        if st.fail_create_window {
            return Err(VlcError::Generic(
                "Win32VoutCreateWindow create window FAILED".to_string(),
            ));
        }
        if !st.registered_classes.iter().any(|c| c == &params.class_name) {
            return Err(VlcError::NotFound(format!(
                "window class '{}' not registered",
                params.class_name
            )));
        }
        let hwnd = Hwnd(self.next_hwnd.fetch_add(1, Ordering::Relaxed));
        let rect = Rect::new(0, 0, params.width as i32, params.height as i32);
        st.created_windows.push((hwnd, rect, false));
        // Mirror Win32 delivering WM_CREATE synchronously during CreateWindowEx.
        st.queue.push_back(Win32Message {
            hwnd,
            message: WM_CREATE,
            w_param: 0,
            l_param: 0,
        });
        self.msg_cv.notify_one();
        Ok(hwnd)
    }

    fn destroy_window(&self, hwnd: Hwnd) -> VlcResult<()> {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        if let Some(idx) = st.created_windows.iter().position(|(h, _, _)| *h == hwnd) {
            st.created_windows.remove(idx);
            Ok(())
        } else {
            Err(VlcError::NotFound(format!("window {hwnd} does not exist")))
        }
    }

    fn get_window_style(&self, hwnd: Hwnd) -> u32 {
        let st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.parent_styles
            .iter()
            .find(|(h, _)| *h == hwnd)
            .map(|(_, s)| *s)
            .unwrap_or(0)
    }

    fn show_window(&self, hwnd: Hwnd, _cmd_show: i32) {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        if let Some(entry) = st.created_windows.iter_mut().find(|(h, _, _)| *h == hwnd) {
            entry.2 = true;
        }
    }

    fn get_client_rect(&self, hwnd: Hwnd) -> VlcResult<Rect> {
        let st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        if let Some((_, rect)) = st.parent_rects.iter().find(|(h, _)| *h == hwnd) {
            return Ok(*rect);
        }
        if let Some((_, rect, _)) = st.created_windows.iter().find(|(h, _, _)| *h == hwnd) {
            return Ok(*rect);
        }
        Err(VlcError::NotFound(format!("client rect unavailable for {hwnd}")))
    }

    fn set_window_pos(
        &self,
        hwnd: Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> VlcResult<()> {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.window_pos_history.push((hwnd, x, y, cx, cy, flags));
        if let Some(entry) = st.created_windows.iter_mut().find(|(h, _, _)| *h == hwnd) {
            if flags & SWP_NOSIZE == 0 {
                entry.1 = Rect::new(entry.1.left, entry.1.top, entry.1.left + cx, entry.1.top + cy);
            }
            Ok(())
        } else {
            Err(VlcError::NotFound(format!("window {hwnd} not found")))
        }
    }

    fn post_message(
        &self,
        hwnd: Hwnd,
        message: u32,
        w_param: usize,
        l_param: isize,
    ) -> VlcResult<()> {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.queue.push_back(Win32Message {
            hwnd,
            message,
            w_param,
            l_param,
        });
        self.msg_cv.notify_one();
        Ok(())
    }

    fn get_message(&self) -> Option<Win32Message> {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        loop {
            if let Some(msg) = st.queue.pop_front() {
                return Some(msg);
            }
            if st.quit_posted.is_some() {
                return None;
            }
            st = self.msg_cv.wait(st).expect("VirtualWin32Backend condvar poisoned");
        }
    }

    fn post_quit_message(&self, exit_code: i32) {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.quit_posted = Some(exit_code);
        self.msg_cv.notify_all();
    }

    fn validate_rect(&self, hwnd: Hwnd) {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.validated_rects.push(hwnd);
    }

    fn def_window_proc(&self, hwnd: Hwnd, message: u32, w_param: usize, l_param: isize) -> isize {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.def_proc_calls.push(Win32Message {
            hwnd,
            message,
            w_param,
            l_param,
        });
        0
    }

    fn init_gestures(&self, hwnd: Hwnd, is_projected: bool) -> Option<Win32GestureSys> {
        Some(Win32GestureSys {
            hwnd,
            is_projected,
            decoded_count: 0,
        })
    }

    fn decode_gesture(&self, gesture: &mut Win32GestureSys, l_param: isize) -> bool {
        let st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        let accepted = match st.gesture_accept_mask {
            Some(expected) => expected == l_param,
            None => l_param != 0,
        };
        if accepted {
            gesture.decoded_count += 1;
        }
        accepted
    }

    fn close_gestures(&self, _gesture: Win32GestureSys) {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.closed_gestures += 1;
    }

    fn hook_windows_sensors(
        &self,
        owner: &VoutDisplayOwner,
        hwnd: Hwnd,
    ) -> Option<Win32SensorsHandle> {
        Some(Win32SensorsHandle {
            hwnd,
            owner_tag: owner.owner_tag.clone(),
            active: true,
        })
    }

    fn unhook_windows_sensors(&self, _sensors: Win32SensorsHandle) {
        let mut st = self.state.lock().expect("VirtualWin32Backend lock poisoned");
        st.unhooked_sensors += 1;
    }
}

/// Port of `VideoEventProc` from `modules/video_output/win32/events.c`.
///
/// Dispatches Win32 messages for the child video window:
/// - `WM_CREATE`: marks `user_data_attached = true` and returns `0`.
/// - Messages arriving before `WM_CREATE`: forwarded to `DefWindowProc`.
/// - `WM_CLOSE`: reports close to `parent_window` and returns `0`.
/// - `WM_DESTROY`: posts quit message (`0`) and returns `0`.
/// - `WM_GESTURE`: forwards to `DecodeGesture`; returns `0` if handled, else `DefWindowProc`.
/// - `WM_ERASEBKGND`: returns `1` (suppress background erase to minimize flicker).
/// - `WM_PAINT`: validates rect and falls through to `DefWindowProc`.
/// - Any other message: forwarded to `DefWindowProc`.
pub fn video_event_proc<B: Win32WindowBackend>(
    backend: &B,
    ctx: &mut VideoProcContext<'_>,
    hwnd: Hwnd,
    message: u32,
    w_param: usize,
    l_param: isize,
) -> isize {
    if message == WM_CREATE {
        ctx.user_data_attached = true;
        return 0;
    }

    if !ctx.user_data_attached {
        return backend.def_window_proc(hwnd, message, w_param, l_param);
    }

    match message {
        WM_CLOSE => {
            ctx.parent_window.report_close();
            0
        }
        WM_DESTROY => {
            backend.post_quit_message(0);
            0
        }
        WM_GESTURE => {
            if let Some(gesture) = ctx.gesture.as_deref_mut() {
                if backend.decode_gesture(gesture, l_param) {
                    return 0;
                }
            }
            backend.def_window_proc(hwnd, message, w_param, l_param)
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            backend.validate_rect(hwnd);
            backend.def_window_proc(hwnd, message, w_param, l_param)
        }
        _ => backend.def_window_proc(hwnd, message, w_param, l_param),
    }
}

/// Formats the unique video window class name matching
/// `_snwprintf(p_event->class_video, ARRAY_SIZE(...), TEXT("VLC video output %p"), p_event)`
/// bounded to `CLASS_VIDEO_MAX_LEN` characters.
pub fn format_video_class_name(instance_id: usize) -> String {
    let raw = format!("VLC video output 0x{instance_id:x}");
    raw.chars().take(CLASS_VIDEO_MAX_LEN - 1).collect()
}

struct HandshakeState {
    b_ready: bool,
    b_error: bool,
    hvideownd: Hwnd,
}

struct ReadyGuard<'a> {
    lock: &'a Mutex<HandshakeState>,
    wait: &'a Condvar,
    disarmed: bool,
}

impl Drop for ReadyGuard<'_> {
    fn drop(&mut self) {
        if !self.disarmed {
            if let Ok(mut st) = self.lock.lock() {
                st.b_error = true;
                st.b_ready = true;
            }
            self.wait.notify_all();
        }
    }
}

struct SharedThreadState<B: Win32WindowBackend> {
    backend: Arc<B>,
    parent_window: Arc<VlcWindow>,
    lock: Mutex<HandshakeState>,
    wait: Condvar,
    b_done: AtomicBool,
    init_move: Option<VoutDisplayOwner>,
    init_width: u32,
    init_height: u32,
    class_video: String,
    hparent: Hwnd,
}

fn win32_vout_create_window<B: Win32WindowBackend>(
    shared: &SharedThreadState<B>,
) -> VlcResult<(Hwnd, Option<Win32GestureSys>)> {
    if shared.parent_window.window_type != VlcWindowType::Hwnd {
        return Err(VlcError::Unsupported(
            "parent window is not VLC_WINDOW_TYPE_HWND".to_string(),
        ));
    }

    let h_instance = shared.backend.get_module_handle();
    let wc = WndClassConfig {
        style: CS_OWNDC | CS_DBLCLKS,
        class_name: shared.class_video.clone(),
        h_instance,
        background_brush: BLACK_BRUSH,
    };
    shared.backend.register_class(&wc)?;

    let i_style = WS_VISIBLE | WS_CLIPCHILDREN | WS_CHILD | WS_DISABLED;
    let params = CreateWindowParams {
        ex_style: WS_EX_NOPARENTNOTIFY | WS_EX_NOACTIVATE,
        class_name: shared.class_video.clone(),
        window_name: format!("{VOUT_TITLE} (VLC Video Output)"),
        style: i_style,
        x: CW_USEDEFAULT,
        y: CW_USEDEFAULT,
        width: shared.init_width,
        height: shared.init_height,
        parent: shared.hparent,
        h_instance,
    };

    let hvideownd = match shared.backend.create_window_ex(&params) {
        Ok(hwnd) if !hwnd.is_null() => hwnd,
        Ok(_) => {
            let _ = shared.backend.unregister_class(&shared.class_video, h_instance);
            return Err(VlcError::Generic(
                "CreateWindowEx returned null HWND".to_string(),
            ));
        }
        Err(err) => {
            let _ = shared.backend.unregister_class(&shared.class_video, h_instance);
            return Err(err);
        }
    };

    if (shared.backend.get_window_style(shared.hparent) & WS_CLIPCHILDREN) == 0 {
        let _ = shared.backend.destroy_window(hvideownd);
        let _ = shared.backend.unregister_class(&shared.class_video, h_instance);
        return Err(VlcError::InvalidArg(
            "parent HWND must have WS_CLIPCHILDREN style".to_string(),
        ));
    }

    let gesture = shared
        .backend
        .init_gestures(hvideownd, shared.init_move.is_some());

    shared.backend.show_window(hvideownd, SW_SHOWNOACTIVATE);
    Ok((hvideownd, gesture))
}

fn win32_vout_close_window<B: Win32WindowBackend>(
    shared: &SharedThreadState<B>,
    hvideownd: Hwnd,
    gesture: Option<Win32GestureSys>,
) {
    let _ = shared.backend.destroy_window(hvideownd);
    let h_instance = shared.backend.get_module_handle();
    let _ = shared
        .backend
        .unregister_class(&shared.class_video, h_instance);
    if let Some(g) = gesture {
        shared.backend.close_gestures(g);
    }
}

fn run_event_thread<B: Win32WindowBackend>(shared: Arc<SharedThreadState<B>>) {
    let (hvideownd, mut gesture, init_ok) = {
        let mut guard = ReadyGuard {
            lock: &shared.lock,
            wait: &shared.wait,
            disarmed: false,
        };
        let res = win32_vout_create_window(&shared);
        let mut st = shared.lock.lock().expect("EventThread lock poisoned");
        let (hwnd, gest, ok) = match res {
            Ok((hwnd, gest)) => {
                st.hvideownd = hwnd;
                st.b_error = false;
                (hwnd, gest, true)
            }
            Err(_) => {
                st.b_error = true;
                (Hwnd::NULL, None, false)
            }
        };
        st.b_ready = true;
        guard.disarmed = true;
        drop(st);
        shared.wait.notify_all();
        (hwnd, gest, ok)
    };

    if !init_ok {
        return;
    }

    let mut proc_ctx = VideoProcContext {
        parent_window: &shared.parent_window,
        gesture: gesture.as_mut(),
        user_data_attached: false,
    };

    while let Some(msg) = shared.backend.get_message() {
        if shared.b_done.load(Ordering::Acquire) {
            break;
        }
        let _ = video_event_proc(
            shared.backend.as_ref(),
            &mut proc_ctx,
            msg.hwnd,
            msg.message,
            msg.w_param,
            msg.l_param,
        );
    }

    drop(proc_ctx);
    win32_vout_close_window(&shared, hvideownd, gesture);
}

/// Pure-Rust equivalent of `struct event_thread_t` from `modules/video_output/win32/events.c`.
pub struct EventThread<B: Win32WindowBackend = VirtualWin32Backend> {
    shared: Arc<SharedThreadState<B>>,
    thread: Option<JoinHandle<()>>,
    hparent: Hwnd,
    hvideownd: Hwnd,
    sensors: Option<Win32SensorsHandle>,
    destroyed: bool,
}

static NEXT_EVENT_ID: AtomicUsize = AtomicUsize::new(1);

impl<B: Win32WindowBackend> EventThread<B> {
    /// Port of `EventThreadCreate`.
    pub fn create(
        backend: Arc<B>,
        parent_window: Arc<VlcWindow>,
        display: VoutDisplayPlacement,
        owner: Option<VoutDisplayOwner>,
    ) -> VlcResult<Self> {
        if parent_window.window_type != VlcWindowType::Hwnd {
            return Err(VlcError::Unsupported(
                "EventThreadCreate requires VLC_WINDOW_TYPE_HWND".to_string(),
            ));
        }

        let instance_id = NEXT_EVENT_ID.fetch_add(1, Ordering::Relaxed);
        let hparent = parent_window.handle;
        let shared = Arc::new(SharedThreadState {
            backend,
            parent_window,
            lock: Mutex::new(HandshakeState {
                b_ready: false,
                b_error: false,
                hvideownd: Hwnd::NULL,
            }),
            wait: Condvar::new(),
            b_done: AtomicBool::new(false),
            init_move: owner.clone(),
            init_width: display.width,
            init_height: display.height,
            class_video: format_video_class_name(instance_id),
            hparent,
        });

        let thread_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("vlc-vout-hwnd".to_string())
            .spawn(move || run_event_thread(thread_shared))
            .map_err(|e| VlcError::Generic(format!("cannot create Vout EventThread: {e}")))?;

        let (b_error, hvideownd) = {
            let mut st = shared.lock.lock().expect("EventThread lock poisoned");
            while !st.b_ready {
                let (next_st, timeout) = shared
                    .wait
                    .wait_timeout(st, Duration::from_secs(5))
                    .expect("EventThread condvar poisoned");
                st = next_st;
                if timeout.timed_out() && !st.b_ready {
                    drop(st);
                    shared.b_done.store(true, Ordering::Release);
                    let _ = handle.join();
                    return Err(VlcError::Timeout);
                }
            }
            (st.b_error, st.hvideownd)
        };

        if b_error {
            let _ = handle.join();
            return Err(VlcError::Generic(
                "Vout EventThread window creation failed".to_string(),
            ));
        }

        let sensors = owner
            .as_ref()
            .and_then(|o| shared.backend.hook_windows_sensors(o, hvideownd));

        Ok(Self {
            shared,
            thread: Some(handle),
            hparent,
            hvideownd,
            sensors,
            destroyed: false,
        })
    }

    /// Port of `EventThreadVideoHWND`.
    pub fn video_hwnd(&self) -> Hwnd {
        self.hvideownd
    }

    /// Returns the generated Win32 window class name (`class_video`).
    pub fn class_name(&self) -> &str {
        &self.shared.class_video
    }

    /// Port of `EventThreadUpdateSize`.
    pub fn update_size(&self) -> VlcResult<()> {
        let client_rect = self.shared.backend.get_client_rect(self.hparent)?;
        self.shared.backend.set_window_pos(
            self.hvideownd,
            0,
            0,
            client_rect.width(),
            client_rect.height(),
            SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE,
        )
    }

    /// Port of `EventThreadDestroy`.
    pub fn destroy(mut self) {
        self.destroy_inner();
    }

    fn destroy_inner(&mut self) {
        if self.destroyed {
            return;
        }
        self.destroyed = true;

        self.shared.b_done.store(true, Ordering::Release);
        if !self.hvideownd.is_null() {
            let _ = self.shared.backend.post_message(self.hvideownd, WM_NULL, 0, 0);
        }

        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }

        if let Some(sensors) = self.sensors.take() {
            self.shared.backend.unhook_windows_sensors(sensors);
        }
    }
}

impl<B: Win32WindowBackend> Drop for EventThread<B> {
    fn drop(&mut self) {
        self.destroy_inner();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_dimensions_and_non_hwnd_rejection() {
        let r = Rect::new(10, 20, 1290, 740);
        assert_eq!(r.width(), 1280);
        assert_eq!(r.height(), 720);

        let backend = Arc::new(VirtualWin32Backend::new());
        let non_hwnd = Arc::new(VlcWindow::new_other(VlcWindowType::WaylandSurface));
        let res = EventThread::create(
            backend,
            non_hwnd,
            VoutDisplayPlacement {
                width: 640,
                height: 480,
            },
            None,
        );
        assert!(matches!(res, Err(VlcError::Unsupported(_))));
    }

    #[test]
    fn video_event_proc_dispatch_matches_c_semantics() {
        let backend = VirtualWin32Backend::new();
        let parent = VlcWindow::new_hwnd(Hwnd(0x55));
        let hwnd = Hwnd(0x99);
        let mut gesture = backend.init_gestures(hwnd, true);

        let mut ctx = VideoProcContext {
            parent_window: &parent,
            gesture: gesture.as_mut(),
            user_data_attached: false,
        };

        // Pre-WM_CREATE message must go straight to DefWindowProc.
        assert_eq!(video_event_proc(&backend, &mut ctx, hwnd, WM_ERASEBKGND, 0, 0), 0);
        assert_eq!(backend.def_proc_calls().len(), 1);

        // WM_CREATE attaches user data and returns 0.
        assert_eq!(video_event_proc(&backend, &mut ctx, hwnd, WM_CREATE, 0, 0), 0);
        assert!(ctx.user_data_attached);

        // WM_ERASEBKGND returns 1 without DefWindowProc.
        assert_eq!(video_event_proc(&backend, &mut ctx, hwnd, WM_ERASEBKGND, 0, 0), 1);
        assert_eq!(backend.def_proc_calls().len(), 1);

        // WM_PAINT validates rect AND falls through to DefWindowProc.
        assert_eq!(video_event_proc(&backend, &mut ctx, hwnd, WM_PAINT, 0, 0), 0);
        assert_eq!(backend.validated_rects(), vec![hwnd]);
        assert_eq!(backend.def_proc_calls().len(), 2);

        // WM_GESTURE handled when DecodeGesture succeeds, else falls back to DefWindowProc.
        assert_eq!(video_event_proc(&backend, &mut ctx, hwnd, WM_GESTURE, 0, 42), 0);
        assert_eq!(backend.def_proc_calls().len(), 2);
        assert_eq!(video_event_proc(&backend, &mut ctx, hwnd, WM_GESTURE, 0, 0), 0);
        assert_eq!(backend.def_proc_calls().len(), 3);

        // WM_CLOSE notifies parent window.
        assert!(!parent.is_close_reported());
        assert_eq!(video_event_proc(&backend, &mut ctx, hwnd, WM_CLOSE, 0, 0), 0);
        assert!(parent.is_close_reported());

        // WM_DESTROY posts quit message.
        assert_eq!(video_event_proc(&backend, &mut ctx, hwnd, WM_DESTROY, 0, 0), 0);
        assert_eq!(backend.quit_posted(), Some(0));
    }

    #[test]
    fn event_thread_lifecycle_resize_and_cleanup() {
        let backend = Arc::new(VirtualWin32Backend::new());
        let parent_hwnd = Hwnd(0xCAFE);
        backend.set_parent_window_state(
            parent_hwnd,
            WS_CLIPCHILDREN | WS_VISIBLE,
            Rect::new(0, 0, 1920, 1080),
        );
        let parent = Arc::new(VlcWindow::new_hwnd(parent_hwnd));
        let owner = Some(VoutDisplayOwner {
            projection_enabled: true,
            owner_tag: "vr-view".to_string(),
        });

        let evt = EventThread::create(
            Arc::clone(&backend),
            Arc::clone(&parent),
            VoutDisplayPlacement {
                width: 800,
                height: 600,
            },
            owner,
        )
        .expect("EventThreadCreate should succeed");

        let video_hwnd = evt.video_hwnd();
        assert!(!video_hwnd.is_null());
        assert!(evt.class_name().starts_with("VLC video output 0x"));
        assert_eq!(backend.registered_classes(), vec![evt.class_name().to_string()]);

        evt.update_size().expect("EventThreadUpdateSize should succeed");
        let pos_hist = backend.window_pos_history();
        assert_eq!(
            pos_hist,
            vec![(
                video_hwnd,
                0,
                0,
                1920,
                1080,
                SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE
            )]
        );

        evt.destroy();
        assert!(backend.registered_classes().is_empty());
        assert_eq!(backend.closed_gestures_count(), 1);
        assert_eq!(backend.unhooked_sensors_count(), 1);
    }

    #[test]
    fn event_thread_create_propagates_register_class_error() {
        let backend = Arc::new(VirtualWin32Backend::new());
        let parent_hwnd = Hwnd(0xBEEF);
        backend.set_parent_window_state(
            parent_hwnd,
            WS_CLIPCHILDREN,
            Rect::new(0, 0, 640, 480),
        );
        backend.set_fail_register_class(true);

        let parent = Arc::new(VlcWindow::new_hwnd(parent_hwnd));
        let res = EventThread::create(
            Arc::clone(&backend),
            parent,
            VoutDisplayPlacement {
                width: 640,
                height: 480,
            },
            None,
        );
        assert!(matches!(res, Err(VlcError::Generic(_))));
        assert!(backend.registered_classes().is_empty());
    }
}
