//! Pure-Rust port of `videolan/vlc` `modules/video_output/android/window.c`.
//!
//! Upstream source: `modules/video_output/android/window.c`
//! Copyright (C) 2013 VLC authors and VideoLAN
//! Author: Adrien Maglo <magsoft@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Module descriptor & capability constants (`vlc_module_begin` ... `end`)
// ---------------------------------------------------------------------------

/// Short name of the primary module (`set_shortname(N_("Android Window"))`).
pub const MODULE_SHORTNAME: &str = "Android Window";
/// Description of the primary module (`set_description(N_("Android native window"))`).
pub const MODULE_DESCRIPTION: &str = "Android native window";
/// Module subcategory (`SUBCAT_VIDEO_VOUT`).
pub const MODULE_SUBCATEGORY: &str = "video/vout";

/// Capability string for window provider modules (`"vout window"`).
pub const VOUT_WINDOW_CAPABILITY: &str = "vout window";
/// Capability priority for the standard `Open` entry point (`10`).
pub const VOUT_WINDOW_PRIORITY: i32 = 10;
/// Capability priority for the libvlc callback `OpenCallback` submodule (`11`).
pub const VOUT_WINDOW_CALLBACK_PRIORITY: i32 = 11;

/// Capability string for decoder device modules (`"decoder device"`).
pub const DECODER_DEVICE_CAPABILITY: &str = "decoder device";
/// Capability priority for `OpenDecDevice` (`1`).
pub const DECODER_DEVICE_PRIORITY: i32 = 1;
/// Shortcut for the Android decoder device submodule (`"android"`).
pub const DECODER_DEVICE_SHORTCUT: &str = "android";

// ---------------------------------------------------------------------------
// VLC object variable names queried via `var_Inherit*`
// ---------------------------------------------------------------------------

pub const VAR_DRAWABLE_ANDROIDWINDOW: &str = "drawable-androidwindow";
pub const VAR_VOUT_CB_TYPE: &str = "vout-cb-type";
pub const VAR_VOUT_CB_OPAQUE: &str = "vout-cb-opaque";
pub const VAR_VOUT_CB_SETUP: &str = "vout-cb-setup";
pub const VAR_VOUT_CB_UPDATE_OUTPUT: &str = "vout-cb-update-output";
pub const VAR_VOUT_CB_CLEANUP: &str = "vout-cb-cleanup";

// ---------------------------------------------------------------------------
// Android NDK `AMOTION_EVENT_ACTION_*` constants (`<android/input.h>`)
// ---------------------------------------------------------------------------

/// A pressed gesture has started (`AMOTION_EVENT_ACTION_DOWN`).
pub const AMOTION_EVENT_ACTION_DOWN: i32 = 0;
/// A pressed gesture has finished (`AMOTION_EVENT_ACTION_UP`).
pub const AMOTION_EVENT_ACTION_UP: i32 = 1;
/// A change has happened during a press gesture (`AMOTION_EVENT_ACTION_MOVE`).
pub const AMOTION_EVENT_ACTION_MOVE: i32 = 2;

// ---------------------------------------------------------------------------
// Core enums (`vlc_window_type`, `AWindow_ID`, `vlc_decoder_device_type`,
// `libvlc_video_engine_t`)
// ---------------------------------------------------------------------------

/// Window handle protocol type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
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

/// Android window surface identifier (`enum AWindow_ID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum AWindowId {
    #[default]
    Video = 0,
    Subtitles = 1,
    Max = 2,
}

/// Hardware decoder device type (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDecoderDeviceType {
    Vaapi,
    Vdpau,
    Dxva2,
    D3d11va,
    Videotoolbox,
    AWindow,
    Nvdec,
    Mmal,
    GstDecode,
}

/// LibVLC external rendering video engine (`enum libvlc_video_engine_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum LibvlcVideoEngine {
    #[default]
    Disable = 0,
    OpenGl = 1,
    Gles2 = 2,
    D3d11 = 3,
    D3d9 = 4,
    Anw = 5,
}

impl LibvlcVideoEngine {
    /// Converts an integer variable (`vout-cb-type`) into a `LibvlcVideoEngine`.
    pub const fn from_i64(value: i64) -> Option<Self> {
        match value {
            0 => Some(Self::Disable),
            1 => Some(Self::OpenGl),
            2 => Some(Self::Gles2),
            3 => Some(Self::D3d11),
            4 => Some(Self::D3d9),
            5 => Some(Self::Anw),
            _ => None,
        }
    }
}

/// Module metadata entry mirroring `vlc_module_begin()` and its submodules.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcModuleDescriptor {
    pub name: &'static str,
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub priority: i32,
    pub shortcut: Option<&'static str>,
}

/// Returns the descriptor table for the primary module and both submodules
/// declared in `modules/video_output/android/window.c`.
pub fn module_descriptors() -> [VlcModuleDescriptor; 3] {
    [
        VlcModuleDescriptor {
            name: "android_window",
            shortname: MODULE_SHORTNAME,
            description: MODULE_DESCRIPTION,
            subcategory: MODULE_SUBCATEGORY,
            capability: VOUT_WINDOW_CAPABILITY,
            priority: VOUT_WINDOW_PRIORITY,
            shortcut: None,
        },
        VlcModuleDescriptor {
            name: "android_window_callback",
            shortname: MODULE_SHORTNAME,
            description: MODULE_DESCRIPTION,
            subcategory: MODULE_SUBCATEGORY,
            capability: VOUT_WINDOW_CAPABILITY,
            priority: VOUT_WINDOW_CALLBACK_PRIORITY,
            shortcut: None,
        },
        VlcModuleDescriptor {
            name: "android_dec_device",
            shortname: MODULE_SHORTNAME,
            description: MODULE_DESCRIPTION,
            subcategory: MODULE_SUBCATEGORY,
            capability: DECODER_DEVICE_CAPABILITY,
            priority: DECODER_DEVICE_PRIORITY,
            shortcut: Some(DECODER_DEVICE_SHORTCUT),
        },
    ]
}

// ---------------------------------------------------------------------------
// Opaque handles, JNI / ANativeWindow wrappers & LibVLC callback contracts
// ---------------------------------------------------------------------------

/// Safe handle to a Java `AWindow` object (`jobject`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct JObjectHandle {
    pub id: u64,
    pub label: String,
}

impl JObjectHandle {
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Safe handle to an Android `ANativeWindow`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ANativeWindowHandle {
    pub id: u64,
    pub label: String,
}

impl ANativeWindowHandle {
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Thread-safe user opaque context passed across LibVLC output callbacks.
pub type OpaqueHandle = Arc<Mutex<Box<dyn Any + Send>>>;

/// Device setup configuration (`libvlc_video_setup_device_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibvlcVideoSetupDeviceCfg {
    pub hardware_decoding: bool,
}

/// Device setup output info (`libvlc_video_setup_device_info_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibvlcVideoSetupDeviceInfo {
    /// Ignored on Android (`(void) out;`).
    pub reserved: usize,
}

/// Render configuration passed to `libvlc_video_update_output_cb`
/// (`libvlc_video_render_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibvlcVideoRenderCfg {
    pub width: u32,
    pub height: u32,
    pub bitdepth: u32,
    pub full_range: bool,
}

/// Android native windows returned by `libvlc_video_update_output_cb`
/// (`libvlc_video_output_cfg_t::u.anw`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibvlcVideoAnwOutput {
    pub video: Option<ANativeWindowHandle>,
    pub subtitle: Option<ANativeWindowHandle>,
}

/// Output configuration filled by `libvlc_video_update_output_cb`
/// (`libvlc_video_output_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibvlcVideoOutputCfg {
    pub anw: LibvlcVideoAnwOutput,
    pub full_range: bool,
}

/// Callback invoked to initialize device/user state (`libvlc_video_output_setup_cb`).
pub type LibvlcVideoOutputSetupCb = Arc<
    dyn Fn(
            &mut Option<OpaqueHandle>,
            &LibvlcVideoSetupDeviceCfg,
            &mut LibvlcVideoSetupDeviceInfo,
        ) -> bool
        + Send
        + Sync,
>;

/// Callback invoked to update rendering output surfaces (`libvlc_video_update_output_cb`).
pub type LibvlcVideoUpdateOutputCb = Arc<
    dyn Fn(
            Option<&OpaqueHandle>,
            &LibvlcVideoRenderCfg,
            &mut LibvlcVideoOutputCfg,
        ) -> bool
        + Send
        + Sync,
>;

/// Callback invoked to release user data (`libvlc_video_output_cleanup_cb`).
pub type LibvlcVideoOutputCleanupCb = Arc<dyn Fn(Option<&OpaqueHandle>) + Send + Sync>;

/// Typed variable value stored on a `VlcWindow` for `var_InheritAddress` /
/// `var_InheritInteger` lookups.
#[derive(Clone)]
pub enum WindowVar {
    Vlc(VlcValue),
    JObject(JObjectHandle),
    Opaque(OpaqueHandle),
    SetupCb(LibvlcVideoOutputSetupCb),
    UpdateOutputCb(LibvlcVideoUpdateOutputCb),
    CleanupCb(LibvlcVideoOutputCleanupCb),
}

impl fmt::Debug for WindowVar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Vlc(v) => f.debug_tuple("Vlc").field(v).finish(),
            Self::JObject(j) => f.debug_tuple("JObject").field(j).finish(),
            Self::Opaque(_) => f.write_str("Opaque(..)"),
            Self::SetupCb(_) => f.write_str("SetupCb(..)"),
            Self::UpdateOutputCb(_) => f.write_str("UpdateOutputCb(..)"),
            Self::CleanupCb(_) => f.write_str("CleanupCb(..)"),
        }
    }
}

// ---------------------------------------------------------------------------
// Mouse coordinates, window events & `AWindowHandler`
// ---------------------------------------------------------------------------

/// Mouse coordinate event delivered by `AWindowHandler` (`struct awh_mouse_coords`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AwhMouseCoords {
    pub i_action: i32,
    pub i_button: i32,
    pub i_x: i32,
    pub i_y: i32,
}

/// Callback table registered with `AWindowHandler_new` (`awh_events_t`).
#[derive(Clone, Default)]
pub struct AwhEvents {
    pub on_new_window_size: Option<fn(&mut VlcWindow, u32, u32)>,
    pub on_new_mouse_coords: Option<fn(&mut VlcWindow, &AwhMouseCoords)>,
}

impl fmt::Debug for AwhEvents {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AwhEvents")
            .field("on_new_window_size", &self.on_new_window_size.is_some())
            .field("on_new_mouse_coords", &self.on_new_mouse_coords.is_some())
            .finish()
    }
}

/// Pure-Rust representation of `AWindowHandler`.
#[derive(Debug, Clone)]
pub struct AWindowHandler {
    pub jobject: Option<JObjectHandle>,
    pub video_anw: Option<ANativeWindowHandle>,
    pub subtitle_anw: Option<ANativeWindowHandle>,
    pub events: Option<AwhEvents>,
    pub headless: bool,
    pub destroyed: bool,
}

impl AWindowHandler {
    /// Mirrors `AWindowHandler_new(VLC_OBJECT(wnd), wnd, events)` with a Java
    /// `AWindow` drawable object.
    pub fn new(jobject: JObjectHandle, events: AwhEvents) -> Self {
        Self {
            jobject: Some(jobject),
            video_anw: None,
            subtitle_anw: None,
            events: Some(events),
            headless: false,
            destroyed: false,
        }
    }

    /// Mirrors `AWindowHandler_new(VLC_OBJECT(device), NULL, NULL)` used by
    /// `OpenDecDevice` when no `VLC_WINDOW_TYPE_ANDROID_NATIVE` window exists.
    pub fn new_headless() -> Self {
        Self {
            jobject: None,
            video_anw: None,
            subtitle_anw: None,
            events: None,
            headless: true,
            destroyed: false,
        }
    }

    /// Mirrors `AWindowHandler_newFromANWs(VLC_OBJECT(wnd), video, subtitle)`.
    pub fn new_from_anws(
        video: ANativeWindowHandle,
        subtitle: Option<ANativeWindowHandle>,
    ) -> Self {
        Self {
            jobject: None,
            video_anw: Some(video),
            subtitle_anw: subtitle,
            events: None,
            headless: false,
            destroyed: false,
        }
    }

    /// Mirrors `AWindowHandler_destroy(awh)`.
    pub fn destroy(&mut self) {
        self.destroyed = true;
    }
}

// ---------------------------------------------------------------------------
// `vlc_wasync_resize_compressor_t` (from `../wasync_resize_compressor.h`)
// ---------------------------------------------------------------------------

/// Events emitted by a `VlcWindow` (`vlc_window_Report*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowEvent {
    Size { width: u32, height: u32 },
    MouseMoved { x: i32, y: i32 },
    MousePressed { button: i32 },
    MouseReleased { button: i32 },
}

/// Shared report sink mirroring `vlc_window_ReportSize` delivery from the
/// resize compressor callback.
#[derive(Debug, Default)]
struct ResizeCompressorState {
    requested_width: u32,
    requested_height: u32,
    current_width: u32,
    current_height: u32,
    resizing: bool,
    armed: bool,
    destroyed: bool,
}

/// Pure-Rust port of `vlc_wasync_resize_compressor_t` used by `window.c`.
///
/// Coalesces rapid `OnNewWindowSize` updates so `vlc_window_ReportSize` is
/// only emitted for the latest requested `(width, height)` when flushed.
#[derive(Debug, Clone)]
pub struct VlcWasyncResizeCompressor {
    state: Arc<Mutex<ResizeCompressorState>>,
    sink: Arc<Mutex<Vec<VlcWindowEvent>>>,
}

impl VlcWasyncResizeCompressor {
    /// Mirrors `vlc_wasync_resize_compressor_init`.
    pub fn init(sink: Arc<Mutex<Vec<VlcWindowEvent>>>) -> VlcResult<Self> {
        Ok(Self {
            state: Arc::new(Mutex::new(ResizeCompressorState::default())),
            sink,
        })
    }

    /// Mirrors `vlc_wasync_resize_compressor_reportSize`.
    pub fn report_size(&self, width: u32, height: u32) {
        let mut st = self.state.lock().expect("resize compressor lock poisoned");
        if st.destroyed {
            return;
        }
        st.requested_width = width;
        st.requested_height = height;
        if !st.resizing {
            st.armed = true;
            st.resizing = true;
        }
    }

    /// Mirrors `wasync_resize_compressor_callback` draining pending resize
    /// updates until `requested == current`.
    pub fn flush(&self) -> usize {
        let mut emitted = 0usize;
        let mut st = self.state.lock().expect("resize compressor lock poisoned");
        if st.destroyed || !st.armed {
            return 0;
        }
        st.armed = false;
        while st.requested_width != st.current_width || st.requested_height != st.current_height {
            let w = st.requested_width;
            let h = st.requested_height;
            drop(st);

            {
                let mut events = self.sink.lock().expect("window event sink lock poisoned");
                events.push(VlcWindowEvent::Size {
                    width: w,
                    height: h,
                });
            }
            emitted += 1;

            st = self.state.lock().expect("resize compressor lock poisoned");
            st.current_width = w;
            st.current_height = h;
            if st.destroyed {
                break;
            }
        }
        st.resizing = false;
        emitted
    }

    /// Mirrors `vlc_wasync_resize_compressor_dropOrWait` (disarms pending timer).
    pub fn drop_or_wait(&self) {
        let mut st = self.state.lock().expect("resize compressor lock poisoned");
        st.armed = false;
        st.resizing = false;
    }

    /// Mirrors `vlc_wasync_resize_compressor_destroy`.
    pub fn destroy(&self) {
        let mut st = self.state.lock().expect("resize compressor lock poisoned");
        st.armed = false;
        st.resizing = false;
        st.destroyed = true;
    }

    /// Returns `(current_width, current_height)` and whether a resize is pending.
    pub fn status(&self) -> (u32, u32, u32, u32, bool) {
        let st = self.state.lock().expect("resize compressor lock poisoned");
        (
            st.requested_width,
            st.requested_height,
            st.current_width,
            st.current_height,
            st.resizing,
        )
    }
}

// ---------------------------------------------------------------------------
// Window private state (`vout_window_sys_t` / `struct vout_window_sys_cb`)
// ---------------------------------------------------------------------------

/// Private state for standard `Open` (`vout_window_sys_t`).
#[derive(Debug, Clone)]
pub struct VoutWindowSys {
    pub compressor: VlcWasyncResizeCompressor,
}

/// Private state for callback-based `OpenCallback` (`struct vout_window_sys_cb`).
#[derive(Clone, Default)]
pub struct VoutWindowSysCb {
    pub opaque: Option<OpaqueHandle>,
    pub cleanup_cb: Option<LibvlcVideoOutputCleanupCb>,
}

impl fmt::Debug for VoutWindowSysCb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VoutWindowSysCb")
            .field("has_opaque", &self.opaque.is_some())
            .field("has_cleanup_cb", &self.cleanup_cb.is_some())
            .finish()
    }
}

/// Active private payload attached to `wnd->sys`.
#[derive(Debug, Clone)]
pub enum WindowSys {
    Native(VoutWindowSys),
    Callback(VoutWindowSysCb),
}

/// Active destroy operation (`vlc_window_operations::destroy`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowDestroyOp {
    Close,
    DestroyCallback,
}

/// Display union subset relevant to Android windows (`wnd->display`).
#[derive(Debug, Clone, Default)]
pub struct VlcWindowDisplay {
    pub anativewindow: Option<Arc<Mutex<AWindowHandler>>>,
}

/// Handle union subset relevant to Android windows (`wnd->handle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowHandle {
    pub android_id: AWindowId,
}

/// Pure-Rust representation of `vlc_window_t`.
#[derive(Debug)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub display: VlcWindowDisplay,
    pub handle: VlcWindowHandle,
    pub sys: Option<WindowSys>,
    pub destroy_op: Option<WindowDestroyOp>,
    pub vars: HashMap<String, WindowVar>,
    pub events: Arc<Mutex<Vec<VlcWindowEvent>>>,
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcWindow {
    /// Creates an uninitialized `VlcWindow` with an empty variable map and event sink.
    pub fn new() -> Self {
        Self {
            window_type: VlcWindowType::Dummy,
            display: VlcWindowDisplay::default(),
            handle: VlcWindowHandle::default(),
            sys: None,
            destroy_op: None,
            vars: HashMap::new(),
            events: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Sets an inherited window variable (`var_Inherit*` lookup source).
    pub fn set_var(&mut self, name: impl Into<String>, value: WindowVar) {
        self.vars.insert(name.into(), value);
    }

    /// Retrieves a variable reference.
    pub fn get_var(&self, name: &str) -> Option<&WindowVar> {
        self.vars.get(name)
    }

    /// Mirrors `var_InheritInteger(wnd, name)` (defaults to `0` if absent or non-int).
    pub fn var_inherit_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(WindowVar::Vlc(VlcValue::Int(v))) => *v,
            _ => 0,
        }
    }

    /// Mirrors `vlc_window_ReportSize`.
    pub fn report_size(&self, width: u32, height: u32) {
        let mut sink = self.events.lock().expect("window event sink lock poisoned");
        sink.push(VlcWindowEvent::Size { width, height });
    }

    /// Mirrors `vlc_window_ReportMouseMoved`.
    pub fn report_mouse_moved(&self, x: i32, y: i32) {
        let mut sink = self.events.lock().expect("window event sink lock poisoned");
        sink.push(VlcWindowEvent::MouseMoved { x, y });
    }

    /// Mirrors `vlc_window_ReportMousePressed`.
    pub fn report_mouse_pressed(&self, button: i32) {
        let mut sink = self.events.lock().expect("window event sink lock poisoned");
        sink.push(VlcWindowEvent::MousePressed { button });
    }

    /// Mirrors `vlc_window_ReportMouseReleased`.
    pub fn report_mouse_released(&self, button: i32) {
        let mut sink = self.events.lock().expect("window event sink lock poisoned");
        sink.push(VlcWindowEvent::MouseReleased { button });
    }

    /// Returns a snapshot of all reported window events.
    pub fn reported_events(&self) -> Vec<VlcWindowEvent> {
        self.events
            .lock()
            .expect("window event sink lock poisoned")
            .clone()
    }

    /// Flushes any pending resize in the native resize compressor, returning the
    /// number of emitted size events.
    pub fn flush_resize_compressor(&self) -> usize {
        match &self.sys {
            Some(WindowSys::Native(sys)) => sys.compressor.flush(),
            _ => 0,
        }
    }

    /// Invokes the configured `ops->destroy` callback (`Close` or `DestroyCallback`).
    pub fn destroy(&mut self) {
        match self.destroy_op {
            Some(WindowDestroyOp::Close) => close(self),
            Some(WindowDestroyOp::DestroyCallback) => destroy_callback(self),
            None => {}
        }
    }
}

// ---------------------------------------------------------------------------
// `vlc_decoder_device` representation (`vlc_codec.h`)
// ---------------------------------------------------------------------------

/// Operations table for a decoder device (`struct vlc_decoder_device_operations`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcDecoderDeviceOps {
    pub has_close: bool,
}

/// Pure-Rust representation of `vlc_decoder_device`.
#[derive(Debug, Default)]
pub struct VlcDecoderDevice {
    pub ops: VlcDecoderDeviceOps,
    pub device_type: Option<VlcDecoderDeviceType>,
    pub opaque: Option<Arc<Mutex<AWindowHandler>>>,
}

impl VlcDecoderDevice {
    pub fn new() -> Self {
        Self::default()
    }
}

// ---------------------------------------------------------------------------
// Ported module functions from `modules/video_output/android/window.c`
// ---------------------------------------------------------------------------

/// Callback invoked when the Android surface size changes (`OnNewWindowSize`).
///
/// Forwards `(i_width, i_height)` to `vlc_wasync_resize_compressor_reportSize`.
pub fn on_new_window_size(wnd: &mut VlcWindow, i_width: u32, i_height: u32) {
    if let Some(WindowSys::Native(sys)) = &wnd.sys {
        sys.compressor.report_size(i_width, i_height);
    }
}

/// Callback invoked on new Android pointer/mouse coordinates (`OnNewMouseCoords`).
///
/// Always reports mouse motion, then reports press/release for
/// `AMOTION_EVENT_ACTION_DOWN` and `AMOTION_EVENT_ACTION_UP`.
pub fn on_new_mouse_coords(wnd: &mut VlcWindow, coords: &AwhMouseCoords) {
    wnd.report_mouse_moved(coords.i_x, coords.i_y);
    match coords.i_action {
        AMOTION_EVENT_ACTION_DOWN => {
            wnd.report_mouse_pressed(coords.i_button);
        }
        AMOTION_EVENT_ACTION_UP => {
            wnd.report_mouse_released(coords.i_button);
        }
        AMOTION_EVENT_ACTION_MOVE => {}
        _ => {}
    }
}

/// Closes a standard Android native window (`Close`).
pub fn close(wnd: &mut VlcWindow) {
    if let Some(WindowSys::Native(sys)) = &wnd.sys {
        sys.compressor.destroy();
    }
    if let Some(awh) = &wnd.display.anativewindow {
        awh.lock()
            .expect("AWindowHandler lock poisoned")
            .destroy();
    }
}

/// Opens the standard Android native window provider (`Open`).
///
/// Requires `drawable-androidwindow` to be present on `wnd`.
pub fn open(wnd: &mut VlcWindow) -> VlcResult<()> {
    let jobj = match wnd.vars.get(VAR_DRAWABLE_ANDROIDWINDOW) {
        Some(WindowVar::JObject(j)) => j.clone(),
        _ => {
            return Err(VlcError::Generic(String::from(
                "missing drawable-androidwindow",
            )));
        }
    };

    let compressor = VlcWasyncResizeCompressor::init(Arc::clone(&wnd.events))?;
    let sys = VoutWindowSys { compressor };

    let events = AwhEvents {
        on_new_window_size: Some(on_new_window_size),
        on_new_mouse_coords: Some(on_new_mouse_coords),
    };
    let awh = AWindowHandler::new(jobj, events);

    wnd.sys = Some(WindowSys::Native(sys));
    wnd.window_type = VlcWindowType::AndroidNative;
    wnd.display.anativewindow = Some(Arc::new(Mutex::new(awh)));
    wnd.handle.android_id = AWindowId::Video;
    wnd.destroy_op = Some(WindowDestroyOp::Close);

    Ok(())
}

/// Destroys a callback-backed Android window (`DestroyCallback`).
pub fn destroy_callback(wnd: &mut VlcWindow) {
    if let Some(WindowSys::Callback(sys)) = &wnd.sys {
        if let Some(cleanup_cb) = &sys.cleanup_cb {
            cleanup_cb(sys.opaque.as_ref());
        }
    }
}

/// Opens the LibVLC external-surface callback window provider (`OpenCallback`).
///
/// Validates `vout-cb-type == libvlc_video_engine_anw`, invokes optional
/// `vout-cb-setup` and mandatory `vout-cb-update-output`, and builds an
/// `AWindowHandler` from the returned video/subtitle `ANativeWindow` handles.
pub fn open_callback(wnd: &mut VlcWindow) -> VlcResult<()> {
    let engine = LibvlcVideoEngine::from_i64(wnd.var_inherit_integer(VAR_VOUT_CB_TYPE));
    if engine != Some(LibvlcVideoEngine::Anw) {
        return Err(VlcError::Generic(String::from(
            "vout-cb-type is not libvlc_video_engine_anw",
        )));
    }

    let opaque = match wnd.vars.get(VAR_VOUT_CB_OPAQUE) {
        Some(WindowVar::Opaque(handle)) => Some(Arc::clone(handle)),
        _ => None,
    };
    let setup_cb = match wnd.vars.get(VAR_VOUT_CB_SETUP) {
        Some(WindowVar::SetupCb(cb)) => Some(Arc::clone(cb)),
        _ => None,
    };
    let update_cb = match wnd.vars.get(VAR_VOUT_CB_UPDATE_OUTPUT) {
        Some(WindowVar::UpdateOutputCb(cb)) => Arc::clone(cb),
        _ => {
            return Err(VlcError::Generic(String::from(
                "missing vout-cb-update-output callback",
            )));
        }
    };
    let cleanup_cb = match wnd.vars.get(VAR_VOUT_CB_CLEANUP) {
        Some(WindowVar::CleanupCb(cb)) => Some(Arc::clone(cb)),
        _ => None,
    };

    let mut sys = VoutWindowSysCb { opaque, cleanup_cb };

    if let Some(cb) = setup_cb {
        let cfg = LibvlcVideoSetupDeviceCfg {
            hardware_decoding: true,
        };
        let mut out = LibvlcVideoSetupDeviceInfo::default();
        if !cb(&mut sys.opaque, &cfg, &mut out) {
            return Err(VlcError::Generic(String::from("vout-cb-setup failed")));
        }
    }

    // Default values, parameters are overridden by the producer.
    let render_cfg = LibvlcVideoRenderCfg {
        width: 1,
        height: 1,
        ..Default::default()
    };
    let mut out = LibvlcVideoOutputCfg::default();
    if !update_cb(sys.opaque.as_ref(), &render_cfg, &mut out) {
        if let Some(cleanup) = &sys.cleanup_cb {
            cleanup(sys.opaque.as_ref());
        }
        return Err(VlcError::Generic(String::from(
            "vout-cb-update-output failed",
        )));
    }

    // Enforces upstream `assert(out.u.anw.video != NULL)` safely.
    let video_anw = match out.anw.video {
        Some(video) => video,
        None => {
            if let Some(cleanup) = &sys.cleanup_cb {
                cleanup(sys.opaque.as_ref());
            }
            return Err(VlcError::InvalidArg(String::from(
                "update_cb returned null video ANativeWindow",
            )));
        }
    };

    let awh = AWindowHandler::new_from_anws(video_anw, out.anw.subtitle);

    wnd.sys = Some(WindowSys::Callback(sys));
    wnd.window_type = VlcWindowType::AndroidNative;
    wnd.display.anativewindow = Some(Arc::new(Mutex::new(awh)));
    wnd.handle.android_id = AWindowId::Video;
    wnd.destroy_op = Some(WindowDestroyOp::DestroyCallback);

    Ok(())
}

/// Opens the Android `AWindow` hardware decoder device (`OpenDecDevice`).
///
/// Reuses the `AWindowHandler` from `window` if it is a
/// `VLC_WINDOW_TYPE_ANDROID_NATIVE` window, or allocates a headless handler.
pub fn open_dec_device(
    device: &mut VlcDecoderDevice,
    window: Option<&VlcWindow>,
) -> VlcResult<()> {
    let awh = match window {
        Some(wnd) if wnd.window_type == VlcWindowType::AndroidNative => wnd
            .display
            .anativewindow
            .as_ref()
            .map(Arc::clone)
            .unwrap_or_else(|| Arc::new(Mutex::new(AWindowHandler::new_headless()))),
        _ => Arc::new(Mutex::new(AWindowHandler::new_headless())),
    };

    device.ops = VlcDecoderDeviceOps { has_close: false };
    device.device_type = Some(VlcDecoderDeviceType::AWindow);
    device.opaque = Some(awh);

    Ok(())
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    #[test]
    fn open_requires_drawable_and_coalesces_resize_and_mouse_events() {
        let mut wnd = VlcWindow::new();
        assert!(open(&mut wnd).is_err());

        wnd.set_var(
            VAR_DRAWABLE_ANDROIDWINDOW,
            WindowVar::JObject(JObjectHandle::new(42, "MainActivity.AWindow")),
        );
        open(&mut wnd).expect("open should succeed with drawable-androidwindow");
        assert_eq!(wnd.window_type, VlcWindowType::AndroidNative);
        assert_eq!(wnd.handle.android_id, AWindowId::Video);
        assert_eq!(wnd.destroy_op, Some(WindowDestroyOp::Close));

        // Rapid consecutive resizes coalesce to the latest dimensions on flush.
        on_new_window_size(&mut wnd, 640, 360);
        on_new_window_size(&mut wnd, 1920, 1080);
        assert_eq!(wnd.flush_resize_compressor(), 1);

        on_new_mouse_coords(
            &mut wnd,
            &AwhMouseCoords {
                i_action: AMOTION_EVENT_ACTION_DOWN,
                i_button: 0,
                i_x: 120,
                i_y: 240,
            },
        );
        on_new_mouse_coords(
            &mut wnd,
            &AwhMouseCoords {
                i_action: AMOTION_EVENT_ACTION_MOVE,
                i_button: 0,
                i_x: 150,
                i_y: 260,
            },
        );
        on_new_mouse_coords(
            &mut wnd,
            &AwhMouseCoords {
                i_action: AMOTION_EVENT_ACTION_UP,
                i_button: 0,
                i_x: 150,
                i_y: 260,
            },
        );

        assert_eq!(
            wnd.reported_events(),
            vec![
                VlcWindowEvent::Size {
                    width: 1920,
                    height: 1080,
                },
                VlcWindowEvent::MouseMoved { x: 120, y: 240 },
                VlcWindowEvent::MousePressed { button: 0 },
                VlcWindowEvent::MouseMoved { x: 150, y: 260 },
                VlcWindowEvent::MouseMoved { x: 150, y: 260 },
                VlcWindowEvent::MouseReleased { button: 0 },
            ]
        );

        let awh_ref = Arc::clone(
            wnd.display
                .anativewindow
                .as_ref()
                .expect("AWindowHandler present"),
        );
        wnd.destroy();
        assert!(awh_ref.lock().expect("lock").destroyed);
    }

    #[test]
    fn open_callback_succeeds_and_invokes_cleanup_on_destroy() {
        let mut wnd = VlcWindow::new();
        wnd.set_var(
            VAR_VOUT_CB_TYPE,
            WindowVar::Vlc(VlcValue::Int(LibvlcVideoEngine::Anw as i64)),
        );

        let setup_called = Arc::new(AtomicBool::new(false));
        let setup_called_clone = Arc::clone(&setup_called);
        let cleanup_calls = Arc::new(AtomicUsize::new(0));
        let cleanup_calls_clone = Arc::clone(&cleanup_calls);

        wnd.set_var(
            VAR_VOUT_CB_SETUP,
            WindowVar::SetupCb(Arc::new(move |opaque, cfg, _out| {
                assert!(cfg.hardware_decoding);
                setup_called_clone.store(true, Ordering::SeqCst);
                *opaque = Some(Arc::new(Mutex::new(Box::new(99u32))));
                true
            })),
        );
        wnd.set_var(
            VAR_VOUT_CB_UPDATE_OUTPUT,
            WindowVar::UpdateOutputCb(Arc::new(|opaque, render_cfg, out| {
                assert_eq!(render_cfg.width, 1);
                assert_eq!(render_cfg.height, 1);
                let val = opaque
                    .expect("opaque set by setup")
                    .lock()
                    .expect("lock")
                    .downcast_ref::<u32>()
                    .copied();
                assert_eq!(val, Some(99));
                out.anw.video = Some(ANativeWindowHandle::new(7, "video-surface"));
                out.anw.subtitle = Some(ANativeWindowHandle::new(8, "sub-surface"));
                true
            })),
        );
        wnd.set_var(
            VAR_VOUT_CB_CLEANUP,
            WindowVar::CleanupCb(Arc::new(move |opaque| {
                assert!(opaque.is_some());
                cleanup_calls_clone.fetch_add(1, Ordering::SeqCst);
            })),
        );

        open_callback(&mut wnd).expect("open_callback should succeed");
        assert!(setup_called.load(Ordering::SeqCst));
        assert_eq!(wnd.window_type, VlcWindowType::AndroidNative);
        assert_eq!(wnd.destroy_op, Some(WindowDestroyOp::DestroyCallback));

        {
            let awh = wnd
                .display
                .anativewindow
                .as_ref()
                .expect("awh")
                .lock()
                .expect("lock");
            assert_eq!(
                awh.video_anw.as_ref().map(|h| h.id),
                Some(7)
            );
            assert_eq!(
                awh.subtitle_anw.as_ref().map(|h| h.id),
                Some(8)
            );
        }

        wnd.destroy();
        assert_eq!(cleanup_calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn open_callback_error_paths_respect_cleanup_contract() {
        // Wrong engine type returns Err without calling cleanup.
        let cleanup_calls = Arc::new(AtomicUsize::new(0));
        let cleanup_clone = Arc::clone(&cleanup_calls);
        let mut wnd = VlcWindow::new();
        wnd.set_var(
            VAR_VOUT_CB_TYPE,
            WindowVar::Vlc(VlcValue::Int(LibvlcVideoEngine::OpenGl as i64)),
        );
        wnd.set_var(
            VAR_VOUT_CB_CLEANUP,
            WindowVar::CleanupCb(Arc::new(move |_| {
                cleanup_clone.fetch_add(1, Ordering::SeqCst);
            })),
        );
        assert!(open_callback(&mut wnd).is_err());
        assert_eq!(cleanup_calls.load(Ordering::SeqCst), 0);

        // Failed update_cb invokes cleanup_cb once.
        wnd.set_var(
            VAR_VOUT_CB_TYPE,
            WindowVar::Vlc(VlcValue::Int(LibvlcVideoEngine::Anw as i64)),
        );
        wnd.set_var(
            VAR_VOUT_CB_UPDATE_OUTPUT,
            WindowVar::UpdateOutputCb(Arc::new(|_, _, _| false)),
        );
        assert!(open_callback(&mut wnd).is_err());
        assert_eq!(cleanup_calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn open_dec_device_reuses_native_window_or_creates_headless() {
        let mut wnd = VlcWindow::new();
        wnd.set_var(
            VAR_DRAWABLE_ANDROIDWINDOW,
            WindowVar::JObject(JObjectHandle::new(11, "AWindow")),
        );
        open(&mut wnd).expect("open native window");

        let mut dev_from_wnd = VlcDecoderDevice::new();
        open_dec_device(&mut dev_from_wnd, Some(&wnd)).expect("dec device from window");
        assert_eq!(dev_from_wnd.device_type, Some(VlcDecoderDeviceType::AWindow));
        assert!(!dev_from_wnd.ops.has_close);
        assert!(Arc::ptr_eq(
            dev_from_wnd.opaque.as_ref().expect("opaque"),
            wnd.display.anativewindow.as_ref().expect("wnd awh"),
        ));

        let mut dev_headless = VlcDecoderDevice::new();
        open_dec_device(&mut dev_headless, None).expect("headless dec device");
        assert_eq!(dev_headless.device_type, Some(VlcDecoderDeviceType::AWindow));
        assert!(
            dev_headless
                .opaque
                .as_ref()
                .expect("opaque")
                .lock()
                .expect("lock")
                .headless
        );
    }

    #[test]
    fn module_descriptors_match_upstream_capabilities() {
        let mods = module_descriptors();
        assert_eq!(mods.len(), 3);
        assert_eq!(mods[0].capability, VOUT_WINDOW_CAPABILITY);
        assert_eq!(mods[0].priority, 10);
        assert_eq!(mods[1].capability, VOUT_WINDOW_CAPABILITY);
        assert_eq!(mods[1].priority, 11);
        assert_eq!(mods[2].capability, DECODER_DEVICE_CAPABILITY);
        assert_eq!(mods[2].priority, 1);
        assert_eq!(mods[2].shortcut, Some("android"));
    }
}
