//! Pure-Rust port of `videolan/vlc` `modules/gui/minimal_macosx/intf.m`.
//!
//! Original C/Objective-C file: `modules/gui/minimal_macosx/intf.m`
//! Copyright (C) 2002-2017 VLC authors and VideoLAN
//! Authors: Pierre d'Herbemont, Felix Paul Kühne
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Foreground operation arguments passed to `CPSEnableForegroundOperation`
/// in `Run()` to register the process with the macOS Dock.
pub const CPS_FOREGROUND_ARG2: u32 = 0x03;
pub const CPS_FOREGROUND_ARG3: u32 = 0x3C;
pub const CPS_FOREGROUND_ARG4: u32 = 0x2C;
pub const CPS_FOREGROUND_ARG5: u32 = 0x1103;

/// Window type constant corresponding to `VLC_WINDOW_TYPE_NSOBJECT`.
pub const VLC_WINDOW_TYPE_NSOBJECT: VlcWindowType = VlcWindowType::NsObject;

/// Log severity level for minimal macOS interface diagnostics (`msg_Dbg`, `msg_Err`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Debug,
    Error,
}

/// Recorded diagnostic log entry emitted via `msg_Dbg` / `msg_Err`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IntfLogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Dock connection process serial number (`CPSProcessSerNum`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CpsProcessSerNum {
    pub lo: u32,
    pub hi: u32,
}

/// Trait abstracting macOS CoreProcessServices (`CPS*`) calls used by `Run()`.
pub trait CpsProcessService {
    /// Mirrors `CPSGetCurrentProcess(CPSProcessSerNum *psn)`.
    fn get_current_process(&mut self, psn: &mut CpsProcessSerNum) -> Result<(), i32>;

    /// Mirrors `CPSEnableForegroundOperation(psn, arg2, arg3, arg4, arg5)`.
    fn enable_foreground_operation(
        &mut self,
        psn: &CpsProcessSerNum,
        arg2: u32,
        arg3: u32,
        arg4: u32,
        arg5: u32,
    ) -> Result<(), i32>;

    /// Mirrors `CPSSetFrontProcess(CPSProcessSerNum *psn)`.
    fn set_front_process(&mut self, psn: &CpsProcessSerNum) -> Result<(), i32>;
}

/// Default pure-Rust CoreProcessServices state model for headless/non-macOS verification.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DefaultCpsProcessService {
    pub current_psn: CpsProcessSerNum,
    pub foreground_enabled: bool,
    pub is_front_process: bool,
    pub last_foreground_args: Option<(u32, u32, u32, u32)>,
    pub inject_error_code: Option<i32>,
}

impl Default for DefaultCpsProcessService {
    fn default() -> Self {
        Self {
            current_psn: CpsProcessSerNum { lo: 1, hi: 0 },
            foreground_enabled: false,
            is_front_process: false,
            last_foreground_args: None,
            inject_error_code: None,
        }
    }
}

impl CpsProcessService for DefaultCpsProcessService {
    fn get_current_process(&mut self, psn: &mut CpsProcessSerNum) -> Result<(), i32> {
        if let Some(err) = self.inject_error_code {
            return Err(err);
        }
        *psn = self.current_psn;
        Ok(())
    }

    fn enable_foreground_operation(
        &mut self,
        psn: &CpsProcessSerNum,
        arg2: u32,
        arg3: u32,
        arg4: u32,
        arg5: u32,
    ) -> Result<(), i32> {
        if let Some(err) = self.inject_error_code {
            return Err(err);
        }
        if *psn != self.current_psn {
            return Err(-600); // procNotFound-equivalent OSStatus
        }
        self.foreground_enabled = true;
        self.last_foreground_args = Some((arg2, arg3, arg4, arg5));
        Ok(())
    }

    fn set_front_process(&mut self, psn: &CpsProcessSerNum) -> Result<(), i32> {
        if let Some(err) = self.inject_error_code {
            return Err(err);
        }
        if *psn != self.current_psn || !self.foreground_enabled {
            return Err(-600);
        }
        self.is_front_process = true;
        Ok(())
    }
}

/// Minimal macOS interface state (`intf_thread_t` + `p_sys`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MinimalIntfThread {
    pub p_sys: Option<Vec<u8>>,
    pub application_initialized: bool,
    pub logs: Vec<IntfLogEntry>,
}

impl MinimalIntfThread {
    pub fn new() -> Self {
        Self::default()
    }

    fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(IntfLogEntry {
            level: LogLevel::Debug,
            message: msg.into(),
        });
    }

    fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push(IntfLogEntry {
            level: LogLevel::Error,
            message: msg.into(),
        });
    }
}

/// Initialize the minimal macOS interface (`OpenIntf`).
///
/// Uses the default CoreProcessServices backend.
pub fn open_intf(intf: &mut MinimalIntfThread) -> VlcResult<()> {
    open_intf_with_cps(intf, &mut DefaultCpsProcessService::default())
}

/// Initialize the minimal macOS interface (`OpenIntf`) with a custom CPS backend.
pub fn open_intf_with_cps<S: CpsProcessService>(
    intf: &mut MinimalIntfThread,
    cps: &mut S,
) -> VlcResult<()> {
    intf.msg_dbg("Using minimal macosx interface");
    intf.p_sys = None;
    run_with_cps(intf, cps);
    Ok(())
}

/// Destroy the minimal macOS interface (`CloseIntf`).
pub fn close_intf(intf: &mut MinimalIntfThread) {
    intf.p_sys = None;
}

/// Main interface loop / Dock foreground registration (`Run`).
pub fn run(intf: &mut MinimalIntfThread) {
    run_with_cps(intf, &mut DefaultCpsProcessService::default());
}

/// Main interface loop / Dock foreground registration (`Run`) with an explicit CPS service.
pub fn run_with_cps<S: CpsProcessService>(intf: &mut MinimalIntfThread, cps: &mut S) {
    let mut psn = CpsProcessSerNum::default();
    intf.application_initialized = true;

    let ok = cps.get_current_process(&mut psn).is_ok()
        && cps
            .enable_foreground_operation(
                &psn,
                CPS_FOREGROUND_ARG2,
                CPS_FOREGROUND_ARG3,
                CPS_FOREGROUND_ARG4,
                CPS_FOREGROUND_ARG5,
            )
            .is_ok()
        && cps.set_front_process(&psn).is_ok();

    if !ok {
        intf.msg_err("Failed to start VLC minimal interface");
    }
}

/// VLC window handle type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    NsObject,
}

/// Window creation configuration (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub is_fullscreen: bool,
}

/// Pure-Rust representation of `NSRect` (`NSMakeRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl NsRect {
    pub const fn make(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Pure-Rust model of `VLCMinimalVoutWindow` (`NSWindow` + retained `contentView`).
#[derive(Debug, Clone, PartialEq)]
pub struct MinimalVoutWindow {
    pub frame: NsRect,
    pub is_key_and_front: bool,
    pub level: u32,
    pub is_fullscreen: bool,
    pub last_display: bool,
    pub last_animate: bool,
    pub retain_count: usize,
}

impl MinimalVoutWindow {
    /// Mirrors `[[VLCMinimalVoutWindow alloc] initWithContentRect:proposedVideoViewPosition]`.
    pub fn with_content_rect(rect: NsRect) -> Option<Self> {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return None;
        }
        Some(Self {
            frame: rect,
            is_key_and_front: false,
            level: 0,
            is_fullscreen: false,
            last_display: false,
            last_animate: false,
            retain_count: 1,
        })
    }

    /// Mirrors `[o_window makeKeyAndOrderFront:nil]`.
    pub fn make_key_and_order_front(&mut self) {
        self.is_key_and_front = true;
    }

    /// Mirrors `[o_window setFrame:theFrame display:YES animate:YES]`.
    pub fn set_frame(&mut self, frame: NsRect, display: bool, animate: bool) {
        self.frame = frame;
        self.last_display = display;
        self.last_animate = animate;
    }

    /// Mirrors `[o_window setLevel:state]`.
    pub fn set_level(&mut self, state: u32) {
        self.level = state;
    }

    /// Mirrors `[(VLCMinimalVoutWindow*)o_window enterFullscreen]`.
    pub fn enter_fullscreen(&mut self) {
        self.is_fullscreen = true;
    }

    /// Mirrors `[(VLCMinimalVoutWindow*)o_window leaveFullscreen]`.
    pub fn leave_fullscreen(&mut self) {
        self.is_fullscreen = false;
    }
}

/// Callback table mirroring `struct vlc_window_operations`.
#[derive(Copy, Clone)]
pub struct VlcWindowOperations {
    pub enable: fn(&mut VlcWindow, &VlcWindowCfg) -> VlcResult<()>,
    pub disable: fn(&mut VlcWindow),
    pub resize: fn(&mut VlcWindow, u32, u32),
    pub set_state: fn(&mut VlcWindow, u32),
    pub unset_fullscreen: fn(&mut VlcWindow),
    pub set_fullscreen: fn(&mut VlcWindow, Option<&str>),
}

impl std::fmt::Debug for VlcWindowOperations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcWindowOperations")
            .field("enable", &(self.enable as usize))
            .field("disable", &(self.disable as usize))
            .field("resize", &(self.resize as usize))
            .field("set_state", &(self.set_state as usize))
            .field("unset_fullscreen", &(self.unset_fullscreen as usize))
            .field("set_fullscreen", &(self.set_fullscreen as usize))
            .finish()
    }
}

/// Minimal macOS video output window handle (`vlc_window_t`).
#[derive(Debug, Clone)]
pub struct VlcWindow {
    pub window_type: Option<VlcWindowType>,
    pub handle_nsobject: Option<MinimalVoutWindow>,
    pub ops: Option<VlcWindowOperations>,
    pub logs: Vec<IntfLogEntry>,
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcWindow {
    pub fn new() -> Self {
        Self {
            window_type: None,
            handle_nsobject: None,
            ops: None,
            logs: Vec::new(),
        }
    }

    fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(IntfLogEntry {
            level: LogLevel::Debug,
            message: msg.into(),
        });
    }

    fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push(IntfLogEntry {
            level: LogLevel::Error,
            message: msg.into(),
        });
    }
}

/// Static operations table mirroring `static const struct vlc_window_operations ops`.
pub const MINIMAL_MACOSX_WINDOW_OPS: VlcWindowOperations = VlcWindowOperations {
    enable: window_enable,
    disable: window_disable,
    resize: window_resize,
    set_state: window_set_state,
    unset_fullscreen: window_unset_fullscreen,
    set_fullscreen: window_set_fullscreen,
};

/// Enable the vout window (`WindowEnable`).
pub fn window_enable(wnd: &mut VlcWindow, cfg: &VlcWindowCfg) -> VlcResult<()> {
    let proposed_video_view_position =
        NsRect::make(cfg.x as f64, cfg.y as f64, cfg.width as f64, cfg.height as f64);

    let mut window = match MinimalVoutWindow::with_content_rect(proposed_video_view_position) {
        Some(w) => w,
        None => {
            wnd.msg_err("window creation failed");
            return Err(VlcError::Generic("window creation failed".to_string()));
        }
    };

    window.make_key_and_order_front();
    wnd.msg_dbg(format!(
        "returning video window with proposed position x={}, y={}, width={}, height={}",
        cfg.x, cfg.y, cfg.width, cfg.height
    ));
    wnd.handle_nsobject = Some(window);

    if cfg.is_fullscreen {
        window_set_fullscreen(wnd, None);
    }

    Ok(())
}

/// Disable and release the vout window (`WindowDisable`).
pub fn window_disable(wnd: &mut VlcWindow) {
    wnd.handle_nsobject = None;
}

/// Resize the vout window (`WindowResize`).
pub fn window_resize(wnd: &mut VlcWindow, width: u32, height: u32) {
    if let Some(window) = wnd.handle_nsobject.as_mut() {
        let mut frame = window.frame;
        frame.width = width as f64;
        frame.height = height as f64;
        window.set_frame(frame, true, true);
    }
}

/// Set the window level/state (`WindowSetState`).
pub fn window_set_state(wnd: &mut VlcWindow, state: u32) {
    if let Some(window) = wnd.handle_nsobject.as_mut() {
        window.set_level(state);
    }
}

/// Leave fullscreen mode (`WindowUnsetFullscreen`).
pub fn window_unset_fullscreen(wnd: &mut VlcWindow) {
    if let Some(window) = wnd.handle_nsobject.as_mut() {
        window.leave_fullscreen();
    }
}

/// Enter fullscreen mode (`WindowSetFullscreen`).
pub fn window_set_fullscreen(wnd: &mut VlcWindow, _id: Option<&str>) {
    if let Some(window) = wnd.handle_nsobject.as_mut() {
        window.enter_fullscreen();
    }
}

/// Open the minimal macOS vout window provider (`WindowOpen`).
pub fn window_open(wnd: &mut VlcWindow) -> VlcResult<()> {
    wnd.window_type = Some(VLC_WINDOW_TYPE_NSOBJECT);
    wnd.ops = Some(MINIMAL_MACOSX_WINDOW_OPS);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_and_close_intf_registers_foreground_process() {
        let mut intf = MinimalIntfThread::new();
        intf.p_sys = Some(vec![1, 2, 3]);
        let mut cps = DefaultCpsProcessService::default();

        open_intf_with_cps(&mut intf, &mut cps).expect("open_intf should succeed");

        assert!(intf.p_sys.is_none());
        assert!(intf.application_initialized);
        assert!(cps.foreground_enabled);
        assert!(cps.is_front_process);
        assert_eq!(
            cps.last_foreground_args,
            Some((
                CPS_FOREGROUND_ARG2,
                CPS_FOREGROUND_ARG3,
                CPS_FOREGROUND_ARG4,
                CPS_FOREGROUND_ARG5
            ))
        );
        assert_eq!(
            intf.logs,
            vec![IntfLogEntry {
                level: LogLevel::Debug,
                message: "Using minimal macosx interface".to_string(),
            }]
        );

        intf.p_sys = Some(vec![42]);
        close_intf(&mut intf);
        assert!(intf.p_sys.is_none());
    }

    #[test]
    fn run_logs_error_when_cps_fails() {
        let mut intf = MinimalIntfThread::new();
        let mut cps = DefaultCpsProcessService {
            inject_error_code: Some(-50),
            ..Default::default()
        };

        run_with_cps(&mut intf, &mut cps);

        assert!(!cps.foreground_enabled);
        assert!(!cps.is_front_process);
        assert_eq!(
            intf.logs,
            vec![IntfLogEntry {
                level: LogLevel::Error,
                message: "Failed to start VLC minimal interface".to_string(),
            }]
        );
    }

    #[test]
    fn window_open_enable_resize_state_fullscreen_and_disable() {
        let mut wnd = VlcWindow::new();
        window_open(&mut wnd).expect("window_open should succeed");
        assert_eq!(wnd.window_type, Some(VLC_WINDOW_TYPE_NSOBJECT));

        let ops = wnd.ops.expect("ops must be populated");
        let cfg = VlcWindowCfg {
            x: 100,
            y: 200,
            width: 1280,
            height: 720,
            is_fullscreen: true,
        };
        (ops.enable)(&mut wnd, &cfg).expect("enable should succeed");

        let handle = wnd.handle_nsobject.as_ref().expect("window handle present");
        assert!(handle.is_key_and_front);
        assert!(handle.is_fullscreen);
        assert_eq!(handle.frame, NsRect::make(100.0, 200.0, 1280.0, 720.0));

        (ops.resize)(&mut wnd, 1920, 1080);
        (ops.set_state)(&mut wnd, 3);
        (ops.unset_fullscreen)(&mut wnd);

        let handle = wnd.handle_nsobject.as_ref().expect("window handle present");
        assert_eq!(handle.frame, NsRect::make(100.0, 200.0, 1920.0, 1080.0));
        assert!(handle.last_display);
        assert!(handle.last_animate);
        assert_eq!(handle.level, 3);
        assert!(!handle.is_fullscreen);

        (ops.set_fullscreen)(&mut wnd, Some("display-0"));
        assert!(
            wnd.handle_nsobject
                .as_ref()
                .expect("window handle present")
                .is_fullscreen
        );

        (ops.disable)(&mut wnd);
        assert!(wnd.handle_nsobject.is_none());
    }

    #[test]
    fn window_enable_rejects_zero_dimensions() {
        let mut wnd = VlcWindow::new();
        let cfg = VlcWindowCfg {
            x: 0,
            y: 0,
            width: 0,
            height: 480,
            is_fullscreen: false,
        };

        let err = window_enable(&mut wnd, &cfg).expect_err("zero width should fail");
        assert_eq!(err, VlcError::Generic("window creation failed".to_string()));
        assert!(wnd.handle_nsobject.is_none());
        assert_eq!(
            wnd.logs.last(),
            Some(&IntfLogEntry {
                level: LogLevel::Error,
                message: "window creation failed".to_string(),
            })
        );
    }
}
