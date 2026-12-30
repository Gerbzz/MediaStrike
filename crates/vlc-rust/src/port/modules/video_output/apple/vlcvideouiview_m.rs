//! Pure-Rust port of `videolan/vlc` `modules/video_output/apple/VLCVideoUIView.m`.
//!
//! Upstream provenance:
//! - File: `modules/video_output/apple/VLCVideoUIView.m` (~564 LOC)
//! - Description: iOS `UIView` vout window provider (`vlc_window_t` provider)
//! - License: LGPL-2.1-or-later (as distributed in `videolan/vlc`)
//!
//! This module ports the state machine, lock discipline, subview tracking,
//! asynchronous serial event queue, coalesced resize reporting, display-scale
//! trait change handling, tap-to-mouse forwarding, and `Open`/`Enable`/`Disable`/`Close`
//! window operations into 100% safe, self-contained Rust.

use std::collections::HashMap;
use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

/// Upstream VLC module metadata constants (`vlc_module_begin` .. `vlc_module_end`).
pub const MODULE_SHORTNAME: &str = "UIView";
pub const MODULE_DESCRIPTION: &str = "iOS UIView vout window provider";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VOUT";
pub const MODULE_CAPABILITY: &str = "vout window";
pub const MODULE_SCORE: i32 = 300;
pub const MODULE_SHORTCUTS: &[&str] = &["uiview", "ios"];

/// Upstream CFRunLoop mode name used by `-[VLCVideoUIView reportEvent:]`.
pub const VLC_WINDOW_RUNLOOP_MODE: &str = "org.videolan.vlccore.window";

/// Upstream serial dispatch queue label used by `-[VLCVideoUIView initWithWindow:]`.
pub const VLC_EVENTQ_LABEL: &str = "vlc_eventq";

/// VLC variable names inherited via `var_InheritBool` / `var_InheritAddress`.
pub const VAR_MOUSE_EVENTS: &str = "mouse-events";
pub const VAR_DRAWABLE_NSOBJECT: &str = "drawable-nsobject";

/// `UIViewAutoresizing` flags used for the video view.
pub const UI_VIEW_AUTORESIZING_NONE: u32 = 0;
pub const UI_VIEW_AUTORESIZING_FLEXIBLE_WIDTH: u32 = 1 << 1;
pub const UI_VIEW_AUTORESIZING_FLEXIBLE_HEIGHT: u32 = 1 << 4;

/// Default initial frame dimensions from `initWithFrame:CGRectMake(0., 0., 320., 240.)`.
pub const DEFAULT_VIEW_WIDTH: f64 = 320.0;
pub const DEFAULT_VIEW_HEIGHT: f64 = 240.0;

/// Primary mouse button constant (`MOUSE_BUTTON_LEFT` in `<vlc_mouse.h>`).
pub const MOUSE_BUTTON_LEFT: u32 = 0;

/// Bounded wait duration for synchronous dispatch barriers.
const SYNC_DISPATCH_TIMEOUT: Duration = Duration::from_secs(2);

/// 2D point (`CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgPoint {
    pub x: f64,
    pub y: f64,
}

impl CgPoint {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size (`CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgSize {
    pub width: f64,
    pub height: f64,
}

impl CgSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle (`CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgRect {
    pub origin: CgPoint,
    pub size: CgSize,
}

impl CgRect {
    pub const ZERO: Self = Self {
        origin: CgPoint::ZERO,
        size: CgSize::ZERO,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: CgPoint::new(x, y),
            size: CgSize::new(width, height),
        }
    }
}

/// `vlc_window_type` assigned by `Open()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    NsObject,
}

/// `vlc_window_cfg_t` passed to `Enable()`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

/// Events reported to the VLC core from `VLCVideoUIView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcWindowEvent {
    Size { width: u32, height: u32 },
    MouseMoved { x: i32, y: i32 },
    MousePressed { button: u32 },
    MouseReleased { button: u32 },
}

/// Trait representing a host `UIView`-compatible container (`drawable-nsobject`).
pub trait ViewContainer: Send + Sync + fmt::Debug {
    /// Stable identity used to detect container pointer changes in `refreshViewContainer`.
    fn id(&self) -> u64;

    /// Current container bounds (`-[UIView bounds]`).
    fn bounds(&self) -> CgRect;

    /// Attaches the VLC video view (`-[UIView addSubview:]`).
    fn add_subview(&self, subview_id: u64);

    /// Detaches the VLC video view (`-[UIView removeFromSuperview]`).
    fn remove_subview(&self, subview_id: u64);
}

/// In-memory `ViewContainer` implementation suitable for hosts and tests.
#[derive(Debug)]
pub struct UiViewContainer {
    id: u64,
    bounds: Mutex<CgRect>,
    subviews: Mutex<Vec<u64>>,
}

impl UiViewContainer {
    pub fn new(id: u64, bounds: CgRect) -> Self {
        Self {
            id,
            bounds: Mutex::new(bounds),
            subviews: Mutex::new(Vec::new()),
        }
    }

    pub fn set_bounds(&self, bounds: CgRect) {
        let mut guard = self.bounds.lock().unwrap_or_else(|e| e.into_inner());
        *guard = bounds;
    }

    pub fn subviews(&self) -> Vec<u64> {
        self.subviews
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl ViewContainer for UiViewContainer {
    fn id(&self) -> u64 {
        self.id
    }

    fn bounds(&self) -> CgRect {
        *self.bounds.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn add_subview(&self, subview_id: u64) {
        let mut guard = self.subviews.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.contains(&subview_id) {
            guard.push(subview_id);
        }
    }

    fn remove_subview(&self, subview_id: u64) {
        let mut guard = self.subviews.lock().unwrap_or_else(|e| e.into_inner());
        guard.retain(|&id| id != subview_id);
    }
}

/// Result of resolving `drawable-nsobject` in `+[VLCVideoUIView viewContainerForWindow:]`.
#[derive(Clone, Debug)]
pub enum DrawableContainerProbe {
    /// Null pointer (`viewContainer == nil`).
    Null,
    /// Non-ObjC object (`![viewContainer respondsToSelector:@selector(isKindOfClass:)]`).
    NotObjcObject,
    /// Missing `addSubview:` selector.
    MissingAddSubview,
    /// Missing `bounds` selector.
    MissingBounds,
    /// Simulated Objective-C `@catch (NSException *)` failure.
    ObjcException { name: String, reason: String },
    /// Valid container object responding to `isKindOfClass:`, `addSubview:`, and `bounds`.
    Valid(Arc<dyn ViewContainer>),
}

/// `UIGestureRecognizerState` values.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GestureRecognizerState {
    #[default]
    Possible,
    Began,
    Changed,
    Ended,
    Cancelled,
    Failed,
}

/// Pure-Rust representation of `UITapGestureRecognizer`.
#[derive(Debug, Clone, PartialEq)]
pub struct TapGestureRecognizer {
    pub cancels_touches_in_view: bool,
    pub attached_to_view: bool,
    pub state: GestureRecognizerState,
}

impl Default for TapGestureRecognizer {
    fn default() -> Self {
        Self {
            cancels_touches_in_view: true,
            attached_to_view: false,
            state: GestureRecognizerState::Possible,
        }
    }
}

/// Pure-Rust representation of `UITraitCollection`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TraitCollection {
    pub display_scale: f64,
}

impl Default for TraitCollection {
    fn default() -> Self {
        Self { display_scale: 1.0 }
    }
}

/// Pure-Rust representation of `vlc_window_t` passed to `Open`, `Enable`, `Disable`, and `Close`.
#[derive(Clone, Debug)]
pub struct VlcWindow {
    inner: Arc<VlcWindowInner>,
}

#[derive(Debug)]
struct VlcWindowInner {
    vars: Mutex<HashMap<String, VlcValue>>,
    drawable: Mutex<DrawableContainerProbe>,
    window_type: Mutex<Option<VlcWindowType>>,
    handle_nsobject: Mutex<Option<u64>>,
    events: Mutex<Vec<VlcWindowEvent>>,
    error_logs: Mutex<Vec<String>>,
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcWindow {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(VlcWindowInner {
                vars: Mutex::new(HashMap::new()),
                drawable: Mutex::new(DrawableContainerProbe::Null),
                window_type: Mutex::new(None),
                handle_nsobject: Mutex::new(None),
                events: Mutex::new(Vec::new()),
                error_logs: Mutex::new(Vec::new()),
            }),
        }
    }

    pub fn set_var(&self, name: impl Into<String>, value: VlcValue) {
        let mut guard = self.inner.vars.lock().unwrap_or_else(|e| e.into_inner());
        guard.insert(name.into(), value);
    }

    pub fn inherit_bool(&self, name: &str) -> bool {
        let guard = self.inner.vars.lock().unwrap_or_else(|e| e.into_inner());
        matches!(guard.get(name), Some(VlcValue::Bool(true)))
    }

    pub fn set_drawable_probe(&self, probe: DrawableContainerProbe) {
        let mut guard = self.inner.drawable.lock().unwrap_or_else(|e| e.into_inner());
        *guard = probe;
    }

    pub fn set_view_container(&self, container: Arc<dyn ViewContainer>) {
        self.set_drawable_probe(DrawableContainerProbe::Valid(container));
    }

    pub fn drawable_probe(&self) -> DrawableContainerProbe {
        self.inner
            .drawable
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn set_window_type(&self, window_type: VlcWindowType) {
        let mut guard = self
            .inner
            .window_type
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *guard = Some(window_type);
    }

    pub fn window_type(&self) -> Option<VlcWindowType> {
        *self
            .inner
            .window_type
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_handle_nsobject(&self, handle: u64) {
        let mut guard = self
            .inner
            .handle_nsobject
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *guard = Some(handle);
    }

    pub fn handle_nsobject(&self) -> Option<u64> {
        *self
            .inner
            .handle_nsobject
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    pub fn log_err(&self, msg: impl Into<String>) {
        let mut guard = self
            .inner
            .error_logs
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        guard.push(msg.into());
    }

    pub fn error_logs(&self) -> Vec<String> {
        self.inner
            .error_logs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn report_size(&self, width: u32, height: u32) {
        let mut guard = self.inner.events.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(VlcWindowEvent::Size { width, height });
    }

    pub fn report_mouse_moved(&self, x: i32, y: i32) {
        let mut guard = self.inner.events.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(VlcWindowEvent::MouseMoved { x, y });
    }

    pub fn report_mouse_pressed(&self, button: u32) {
        let mut guard = self.inner.events.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(VlcWindowEvent::MousePressed { button });
    }

    pub fn report_mouse_released(&self, button: u32) {
        let mut guard = self.inner.events.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(VlcWindowEvent::MouseReleased { button });
    }

    pub fn events(&self) -> Vec<VlcWindowEvent> {
        self.inner
            .events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn take_events(&self) -> Vec<VlcWindowEvent> {
        let mut guard = self.inner.events.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }
}

enum SerialJob {
    Task(Box<dyn FnOnce() + Send>),
    Barrier(SyncSender<()>),
    Shutdown,
}

/// Serial dispatch queue equivalent to `dispatch_queue_create("vlc_eventq", DISPATCH_QUEUE_SERIAL)`
/// and `dispatch_get_main_queue()`.
#[derive(Debug)]
pub struct SerialDispatchQueue {
    tx: Sender<SerialJob>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl SerialDispatchQueue {
    pub fn new(label: &str) -> VlcResult<Self> {
        let (tx, rx): (Sender<SerialJob>, Receiver<SerialJob>) = mpsc::channel();
        let handle = thread::Builder::new()
            .name(label.to_string())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    match job {
                        SerialJob::Task(task) => task(),
                        SerialJob::Barrier(done) => {
                            let _ = done.send(());
                        }
                        SerialJob::Shutdown => break,
                    }
                }
            })
            .map_err(|e| VlcError::Generic(format!("failed to spawn queue {label}: {e}")))?;

        Ok(Self {
            tx,
            handle: Mutex::new(Some(handle)),
        })
    }

    pub fn dispatch_async<F>(&self, task: F)
    where
        F: FnOnce() + Send + 'static,
    {
        let _ = self.tx.send(SerialJob::Task(Box::new(task)));
    }

    pub fn dispatch_sync<F>(&self, task: F) -> VlcResult<()>
    where
        F: FnOnce() + Send + 'static,
    {
        let (done_tx, done_rx) = mpsc::sync_channel(1);
        self.tx
            .send(SerialJob::Task(Box::new(move || {
                task();
                let _ = done_tx.send(());
            })))
            .map_err(|_| VlcError::Generic("dispatch queue closed".to_string()))?;

        done_rx
            .recv_timeout(SYNC_DISPATCH_TIMEOUT)
            .map_err(|_| VlcError::Timeout)
    }

    /// Waits until all previously submitted async jobs on this queue have completed.
    pub fn flush(&self) -> VlcResult<()> {
        let (done_tx, done_rx) = mpsc::sync_channel(1);
        self.tx
            .send(SerialJob::Barrier(done_tx))
            .map_err(|_| VlcError::Generic("dispatch queue closed".to_string()))?;

        done_rx
            .recv_timeout(SYNC_DISPATCH_TIMEOUT)
            .map_err(|_| VlcError::Timeout)
    }
}

impl Drop for SerialDispatchQueue {
    fn drop(&mut self) {
        let _ = self.tx.send(SerialJob::Shutdown);
        if let Some(handle) = self
            .handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            let _ = handle.join();
        }
    }
}

/// Shared synchronization state matching `_wnd`, `_mutex`, `_drawable_mutex`, and `_size_mutex`.
#[derive(Debug)]
struct SharedWindowLocks {
    /// Guards `_wnd` during event reporting (`_mutex`).
    wnd_mutex: Mutex<Option<VlcWindow>>,
    /// Guards `_wnd` during `refreshViewContainer`; never held while reporting events (`_drawable_mutex`).
    drawable_mutex: Mutex<Option<VlcWindow>>,
}

#[derive(Debug, Copy, Clone, Default)]
struct SizeTrackingState {
    requested_width: u32,
    requested_height: u32,
    width: u32,
    height: u32,
    resizing: bool,
}

#[derive(Debug)]
struct UiViewFields {
    view_id: u64,
    frame: CgRect,
    autoresizing_mask: u32,
    content_scale_factor: f64,
    trait_collection: TraitCollection,
    has_window: bool,
    view_container: Option<Arc<dyn ViewContainer>>,
    tap_recognizer: Option<TapGestureRecognizer>,
    enabled: bool,
    subviews: i32,
}

/// Pure-Rust port of `@interface VLCVideoUIView : UIView`.
#[derive(Clone, Debug)]
pub struct VlcVideoUiView {
    inner: Arc<VlcVideoUiViewInner>,
}

#[derive(Debug)]
struct VlcVideoUiViewInner {
    shared: Arc<SharedWindowLocks>,
    size_mutex: Arc<Mutex<SizeTrackingState>>,
    ui: Mutex<UiViewFields>,
    eventq: Arc<SerialDispatchQueue>,
}

impl VlcVideoUiView {
    /// `+[VLCVideoUIView viewContainerForWindow:]`
    pub fn view_container_for_window(wnd: &VlcWindow) -> Option<Arc<dyn ViewContainer>> {
        match wnd.drawable_probe() {
            DrawableContainerProbe::Null => {
                wnd.log_err("provided view container is nil");
                None
            }
            DrawableContainerProbe::NotObjcObject => {
                wnd.log_err("void pointer not an ObjC object");
                None
            }
            DrawableContainerProbe::MissingAddSubview => {
                wnd.log_err("view container doesn't responds to addSubview:");
                None
            }
            DrawableContainerProbe::MissingBounds => {
                wnd.log_err("view container doesn't responds to bounds");
                None
            }
            DrawableContainerProbe::ObjcException { name, reason } => {
                wnd.log_err(format!(
                    "Handling the view container failed due to an Obj-C exception ({name}, {reason}"
                ));
                None
            }
            DrawableContainerProbe::Valid(container) => Some(container),
        }
    }

    /// `-[VLCVideoUIView initWithWindow:]`
    pub fn init_with_window(wnd: VlcWindow) -> Option<Self> {
        let view_container = Self::view_container_for_window(&wnd)?;
        let eventq = Arc::new(SerialDispatchQueue::new(VLC_EVENTQ_LABEL).ok()?);

        let tap_recognizer = if wnd.inherit_bool(VAR_MOUSE_EVENTS) {
            Some(TapGestureRecognizer::default())
        } else {
            None
        };

        let container_bounds = view_container.bounds();
        let scale = 1.0_f64;
        let initial_w = (container_bounds.size.width * scale) as u32;
        let initial_h = (container_bounds.size.height * scale) as u32;

        let shared = Arc::new(SharedWindowLocks {
            wnd_mutex: Mutex::new(Some(wnd)),
            drawable_mutex: Mutex::new(None),
        });
        {
            let wnd_clone = shared
                .wnd_mutex
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let mut drawable_guard = shared
                .drawable_mutex
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            *drawable_guard = wnd_clone;
        }

        let size_mutex = Arc::new(Mutex::new(SizeTrackingState {
            requested_width: 0,
            requested_height: 0,
            width: initial_w,
            height: initial_h,
            resizing: false,
        }));

        let view_id = Self::next_view_id();
        let ui = Mutex::new(UiViewFields {
            view_id,
            frame: container_bounds,
            autoresizing_mask: UI_VIEW_AUTORESIZING_FLEXIBLE_WIDTH
                | UI_VIEW_AUTORESIZING_FLEXIBLE_HEIGHT,
            content_scale_factor: scale,
            trait_collection: TraitCollection {
                display_scale: scale,
            },
            has_window: false,
            view_container: Some(view_container),
            tap_recognizer,
            enabled: false,
            subviews: 0,
        });

        let view = Self {
            inner: Arc::new(VlcVideoUiViewInner {
                shared,
                size_mutex,
                ui,
                eventq,
            }),
        };

        view.report_event(move |shared| {
            let guard = shared.wnd_mutex.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ref wnd) = *guard {
                wnd.report_size(initial_w, initial_h);
            }
        });

        Some(view)
    }

    fn next_view_id() -> u64 {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    }

    /// Unique synthetic identifier corresponding to the `UIView *` pointer.
    pub fn view_id(&self) -> u64 {
        self.inner
            .ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .view_id
    }

    /// `-[VLCVideoUIView viewContainerBounds]`
    pub fn view_container_bounds(&self) -> CgRect {
        let ui = self.inner.ui.lock().unwrap_or_else(|e| e.into_inner());
        ui.view_container
            .as_ref()
            .map_or(CgRect::ZERO, |vc| vc.bounds())
    }

    /// `-[VLCVideoUIView frame]`
    pub fn frame(&self) -> CgRect {
        self.inner
            .ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .frame
    }

    /// Sets `self.frame` (simulating host Auto Layout / parent bounds resizing).
    pub fn set_frame(&self, frame: CgRect) {
        self.inner
            .ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .frame = frame;
    }

    pub fn autoresizing_mask(&self) -> u32 {
        self.inner
            .ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .autoresizing_mask
    }

    pub fn content_scale_factor(&self) -> f64 {
        self.inner
            .ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .content_scale_factor
    }

    pub fn is_enabled(&self) -> bool {
        self.inner
            .ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .enabled
    }

    pub fn subview_count(&self) -> i32 {
        self.inner
            .ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .subviews
    }

    pub fn tap_recognizer(&self) -> Option<TapGestureRecognizer> {
        self.inner
            .ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .tap_recognizer
            .clone()
    }

    /// `-[VLCVideoUIView isOpaque]`
    pub fn is_opaque(&self) -> bool {
        true
    }

    /// `-[VLCVideoUIView acceptsFirstResponder]`
    pub fn accepts_first_responder(&self) -> bool {
        true
    }

    /// `-[VLCVideoUIView reportEventAsync:]`
    fn report_event_async<F>(&self, event_block: F)
    where
        F: FnOnce(&SharedWindowLocks) + Send + 'static,
    {
        let shared = Arc::clone(&self.inner.shared);
        self.inner.eventq.dispatch_async(move || {
            event_block(&shared);
        });
    }

    /// `-[VLCVideoUIView reportEvent:]`
    ///
    /// Executes the block asynchronously on `_eventq` and waits for completion
    /// (mirroring the `CFRunLoopPerformBlock` + `CFRunLoopRunInMode` + `CFRunLoopStop`
    /// handshake on the caller thread).
    fn report_event<F>(&self, event_block: F)
    where
        F: FnOnce(&SharedWindowLocks) + Send + 'static,
    {
        let shared = Arc::clone(&self.inner.shared);
        let _ = self.inner.eventq.dispatch_sync(move || {
            event_block(&shared);
        });
    }

    /// Waits for all queued asynchronous events on `_eventq` to drain.
    pub fn flush_events(&self) -> VlcResult<()> {
        self.inner.eventq.flush()
    }

    /// `-[VLCVideoUIView detachFromParent]`
    pub fn detach_from_parent(&self) {
        let mut wnd_guard = self
            .inner
            .shared
            .wnd_mutex
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut drawable_guard = self
            .inner
            .shared
            .drawable_mutex
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *wnd_guard = None;
        *drawable_guard = None;
    }

    /// `-[VLCVideoUIView refreshViewContainer]`
    pub fn refresh_view_container(&self) {
        let candidate = {
            let drawable_guard = self
                .inner
                .shared
                .drawable_mutex
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            drawable_guard
                .as_ref()
                .and_then(Self::view_container_for_window)
        };

        let Some(view_container) = candidate else {
            return;
        };

        let mut ui = self.inner.ui.lock().unwrap_or_else(|e| e.into_inner());
        let current_id = ui.view_container.as_ref().map(|vc| vc.id());
        if current_id == Some(view_container.id()) {
            return;
        }

        let bounds = view_container.bounds();
        ui.view_container = Some(view_container);
        ui.frame = bounds;
    }

    /// `-[VLCVideoUIView didAddSubview:]`
    pub fn did_add_subview(&self) -> VlcResult<()> {
        let (view_id, attach_container) = {
            let mut ui = self.inner.ui.lock().unwrap_or_else(|e| e.into_inner());
            if !ui.enabled {
                return Err(VlcError::Generic(
                    "didAddSubview called while view is disabled".to_string(),
                ));
            }
            ui.subviews += 1;
            if ui.subviews == 1 {
                (ui.view_id, true)
            } else {
                (ui.view_id, false)
            }
        };

        if attach_container {
            self.refresh_view_container();
            let vc = {
                let ui = self.inner.ui.lock().unwrap_or_else(|e| e.into_inner());
                ui.view_container.clone()
            };
            if let Some(container) = vc {
                container.add_subview(view_id);
            }
        }

        Ok(())
    }

    /// `-[VLCVideoUIView willRemoveSubview:]`
    pub fn will_remove_subview(&self) {
        let (view_id, container_to_detach) = {
            let mut ui = self.inner.ui.lock().unwrap_or_else(|e| e.into_inner());
            ui.subviews -= 1;
            if ui.enabled && ui.subviews == 0 {
                (ui.view_id, ui.view_container.clone())
            } else {
                (ui.view_id, None)
            }
        };

        if let Some(container) = container_to_detach {
            container.remove_subview(view_id);
        }
    }

    /// `-[VLCVideoUIView enableWithViewContainer:]`
    pub fn enable_with_view_container(
        &self,
        view_container: Arc<dyn ViewContainer>,
    ) -> VlcResult<()> {
        let mut ui = self.inner.ui.lock().unwrap_or_else(|e| e.into_inner());
        if ui.enabled {
            return Ok(());
        }

        if ui.subviews != 0 {
            return Err(VlcError::Generic(
                "enableWithViewContainer called with non-zero subviews".to_string(),
            ));
        }

        ui.enabled = true;
        let bounds = view_container.bounds();
        ui.view_container = Some(view_container);
        ui.frame = bounds;

        if let Some(ref mut recognizer) = ui.tap_recognizer {
            recognizer.attached_to_view = true;
            recognizer.cancels_touches_in_view = false;
        }

        Ok(())
    }

    /// `-[VLCVideoUIView disable]`
    pub fn disable(&self) -> VlcResult<()> {
        let (view_id, old_container) = {
            let mut ui = self.inner.ui.lock().unwrap_or_else(|e| e.into_inner());
            if !ui.enabled {
                return Ok(());
            }

            if ui.subviews != 0 {
                return Err(VlcError::Generic(
                    "disable called with non-zero subviews".to_string(),
                ));
            }

            ui.enabled = false;
            let old_container = ui.view_container.take();
            if let Some(ref mut recognizer) = ui.tap_recognizer {
                recognizer.attached_to_view = false;
            }
            (ui.view_id, old_container)
        };

        if let Some(container) = old_container {
            container.remove_subview(view_id);
        }

        Ok(())
    }

    /// `-[VLCVideoUIView didMoveToWindow]`
    pub fn did_move_to_window(&self, has_window: bool) {
        {
            let mut ui = self.inner.ui.lock().unwrap_or_else(|e| e.into_inner());
            ui.has_window = has_window;
        }
        if has_window {
            self.display_scale_did_change();
        }
    }

    /// Updates the current `traitCollection` and fires `traitCollectionDidChange:`.
    pub fn set_trait_collection(&self, new_traits: TraitCollection) {
        let previous = {
            let mut ui = self.inner.ui.lock().unwrap_or_else(|e| e.into_inner());
            let prev = ui.trait_collection;
            ui.trait_collection = new_traits;
            prev
        };
        self.trait_collection_did_change(previous);
    }

    /// `-[VLCVideoUIView displayScaleDidChange]`
    pub fn display_scale_did_change(&self) {
        let should_reshape = {
            let mut ui = self.inner.ui.lock().unwrap_or_else(|e| e.into_inner());
            let scale = ui.trait_collection.display_scale;
            if scale <= 0.0 {
                false
            } else {
                ui.content_scale_factor = scale;
                true
            }
        };
        if should_reshape {
            self.reshape();
        }
    }

    /// `-[VLCVideoUIView traitCollectionDidChange:]`
    pub fn trait_collection_did_change(&self, previous: TraitCollection) {
        let current_scale = self
            .inner
            .ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .trait_collection
            .display_scale;
        if previous.display_scale != current_scale {
            self.display_scale_did_change();
        }
    }

    /// `-[VLCVideoUIView layoutSubviews]`
    pub fn layout_subviews(&self) {
        self.reshape();
    }

    /// `-[VLCVideoUIView updateConstraints]`
    pub fn update_constraints(&self) {
        self.reshape();
    }

    /// `-[VLCVideoUIView reshape]`
    pub fn reshape(&self) {
        let (view_size, scale_factor) = {
            let ui = self.inner.ui.lock().unwrap_or_else(|e| e.into_inner());
            (ui.frame.size, ui.content_scale_factor)
        };

        let mut sz = self
            .inner
            .size_mutex
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        sz.requested_width = (view_size.width * scale_factor) as u32;
        sz.requested_height = (view_size.height * scale_factor) as u32;

        if !sz.resizing {
            sz.resizing = true;
            let size_mutex = Arc::clone(&self.inner.size_mutex);
            self.report_event_async(move |shared| {
                loop {
                    let (w, h) = {
                        let mut sz = size_mutex.lock().unwrap_or_else(|e| e.into_inner());
                        if sz.requested_width == sz.width && sz.requested_height == sz.height {
                            sz.resizing = false;
                            break;
                        }
                        (sz.requested_width, sz.requested_height)
                    };

                    {
                        let wnd_guard = shared.wnd_mutex.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(ref wnd) = *wnd_guard {
                            wnd.report_size(w, h);
                        }
                    }

                    let mut sz = size_mutex.lock().unwrap_or_else(|e| e.into_inner());
                    sz.width = w;
                    sz.height = h;
                }
            });
        }
    }

    /// `-[VLCVideoUIView tapRecognized:]`
    pub fn tap_recognized(&self, state: GestureRecognizerState, touch_point: CgPoint) {
        let scale_factor = {
            let mut ui = self.inner.ui.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ref mut recognizer) = ui.tap_recognizer {
                recognizer.state = state;
            }
            ui.content_scale_factor
        };

        let wnd_guard = self
            .inner
            .shared
            .wnd_mutex
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let Some(ref wnd) = *wnd_guard else {
            return;
        };

        let x = (((touch_point.x as i32) as f64) * scale_factor) as i32;
        let y = (((touch_point.y as i32) as f64) * scale_factor) as i32;
        wnd.report_mouse_moved(x, y);
        wnd.report_mouse_pressed(MOUSE_BUTTON_LEFT);
        wnd.report_mouse_released(MOUSE_BUTTON_LEFT);
    }
}

/// Core C wrapper state holding `wnd->sys` (`VLCVideoUIView *`) and the main-thread dispatch queue.
#[derive(Debug)]
pub struct VlcWindowUiViewOps {
    sys: VlcVideoUiView,
    main_queue: Arc<SerialDispatchQueue>,
}

impl VlcWindowUiViewOps {
    /// `Open(vlc_window_t *wnd)`
    pub fn open(wnd: &VlcWindow) -> VlcResult<Self> {
        let main_queue = Arc::new(SerialDispatchQueue::new("com.apple.main-thread")?);
        Self::open_with_main_queue(wnd, main_queue)
    }

    /// `Open(vlc_window_t *wnd)` with an explicit main-thread queue.
    pub fn open_with_main_queue(
        wnd: &VlcWindow,
        main_queue: Arc<SerialDispatchQueue>,
    ) -> VlcResult<Self> {
        let result_slot: Arc<Mutex<Option<VlcVideoUiView>>> = Arc::new(Mutex::new(None));
        let slot_clone = Arc::clone(&result_slot);
        let wnd_clone = wnd.clone();

        main_queue.dispatch_sync(move || {
            let sys = VlcVideoUiView::init_with_window(wnd_clone);
            let mut guard = slot_clone.lock().unwrap_or_else(|e| e.into_inner());
            *guard = sys;
        })?;

        let sys = result_slot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .ok_or_else(|| {
                wnd.log_err("Creating UIView window provider failed");
                VlcError::Generic("Creating UIView window provider failed".to_string())
            })?;

        wnd.set_window_type(VlcWindowType::NsObject);
        wnd.set_handle_nsobject(sys.view_id());

        Ok(Self { sys, main_queue })
    }

    /// `Enable(vlc_window_t *wnd, const vlc_window_cfg_t *cfg)`
    pub fn enable(&self, wnd: &VlcWindow, _cfg: &VlcWindowCfg) -> VlcResult<()> {
        let view_container = VlcVideoUiView::view_container_for_window(wnd)
            .ok_or_else(|| VlcError::Generic("viewContainerForWindow failed".to_string()))?;

        let sys = self.sys.clone();
        self.main_queue.dispatch_async(move || {
            let _ = sys.enable_with_view_container(view_container);
        });

        Ok(())
    }

    /// `Disable(vlc_window_t *wnd)`
    pub fn disable(&self, _wnd: &VlcWindow) {
        let sys = self.sys.clone();
        self.main_queue.dispatch_async(move || {
            let _ = sys.disable();
        });
    }

    /// `Close(vlc_window_t *wnd)`
    pub fn close(self, _wnd: &VlcWindow) {
        self.sys.detach_from_parent();
    }

    /// Access to the underlying `VlcVideoUiView`.
    pub fn view(&self) -> &VlcVideoUiView {
        &self.sys
    }

    /// Flushes pending main-queue operations (`Enable` / `Disable`) and `_eventq`.
    pub fn flush_all(&self) -> VlcResult<()> {
        self.main_queue.flush()?;
        self.sys.flush_events()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_window_with_container(
        width: f64,
        height: f64,
        mouse_events: bool,
    ) -> (VlcWindow, Arc<UiViewContainer>) {
        let wnd = VlcWindow::new();
        wnd.set_var(VAR_MOUSE_EVENTS, VlcValue::Bool(mouse_events));
        let container = Arc::new(UiViewContainer::new(42, CgRect::new(0.0, 0.0, width, height)));
        wnd.set_view_container(container.clone());
        (wnd, container)
    }

    #[test]
    fn open_reports_initial_size_and_validates_container() {
        let empty_wnd = VlcWindow::new();
        assert!(VlcWindowUiViewOps::open(&empty_wnd).is_err());
        assert_eq!(
            empty_wnd.error_logs(),
            vec![
                "provided view container is nil".to_string(),
                "Creating UIView window provider failed".to_string()
            ]
        );

        let (wnd, _container) = make_window_with_container(375.0, 667.0, true);
        let ops = VlcWindowUiViewOps::open(&wnd).expect("open should succeed");
        assert_eq!(wnd.window_type(), Some(VlcWindowType::NsObject));
        assert_eq!(wnd.handle_nsobject(), Some(ops.view().view_id()));
        assert_eq!(
            ops.view().autoresizing_mask(),
            UI_VIEW_AUTORESIZING_FLEXIBLE_WIDTH | UI_VIEW_AUTORESIZING_FLEXIBLE_HEIGHT
        );
        assert!(ops.view().is_opaque());
        assert!(ops.view().accepts_first_responder());
        assert_eq!(
            wnd.take_events(),
            vec![VlcWindowEvent::Size {
                width: 375,
                height: 667
            }]
        );
        ops.close(&wnd);
    }

    #[test]
    fn enable_subview_lifecycle_and_disable() {
        let (wnd, container) = make_window_with_container(320.0, 240.0, true);
        let ops = VlcWindowUiViewOps::open(&wnd).expect("open");
        let view = ops.view().clone();

        ops.enable(&wnd, &VlcWindowCfg::default()).expect("enable");
        ops.flush_all().expect("flush");
        assert!(view.is_enabled());
        assert!(container.subviews().is_empty());

        let recognizer = view.tap_recognizer().expect("tap recognizer");
        assert!(recognizer.attached_to_view);
        assert!(!recognizer.cancels_touches_in_view);

        // First subview attaches our view to the container; second does not duplicate.
        view.did_add_subview().expect("first subview");
        view.did_add_subview().expect("second subview");
        assert_eq!(view.subview_count(), 2);
        assert_eq!(container.subviews(), vec![view.view_id()]);

        // Removing first subview keeps view attached; removing second detaches.
        view.will_remove_subview();
        assert_eq!(container.subviews(), vec![view.view_id()]);
        view.will_remove_subview();
        assert!(container.subviews().is_empty());

        ops.disable(&wnd);
        ops.flush_all().expect("flush");
        assert!(!view.is_enabled());
        assert!(!view.tap_recognizer().expect("tap recognizer").attached_to_view);
        ops.close(&wnd);
    }

    #[test]
    fn scale_change_and_reshape_report_scaled_size() {
        let (wnd, _container) = make_window_with_container(320.0, 240.0, false);
        let ops = VlcWindowUiViewOps::open(&wnd).expect("open");
        let view = ops.view().clone();
        let _ = wnd.take_events();

        // Scale <= 0 is ignored; valid scale updates contentScaleFactor and reshapes.
        view.set_trait_collection(TraitCollection { display_scale: 0.0 });
        assert_eq!(view.content_scale_factor(), 1.0);

        view.set_trait_collection(TraitCollection { display_scale: 2.0 });
        ops.flush_all().expect("flush");
        assert_eq!(view.content_scale_factor(), 2.0);
        assert_eq!(
            wnd.take_events(),
            vec![VlcWindowEvent::Size {
                width: 640,
                height: 480
            }]
        );

        view.set_frame(CgRect::new(0.0, 0.0, 400.0, 300.0));
        view.layout_subviews();
        ops.flush_all().expect("flush");
        assert_eq!(
            wnd.take_events(),
            vec![VlcWindowEvent::Size {
                width: 800,
                height: 600
            }]
        );
        ops.close(&wnd);
    }

    #[test]
    fn tap_recognized_forwards_mouse_and_close_detaches() {
        let (wnd, _container) = make_window_with_container(320.0, 240.0, true);
        let ops = VlcWindowUiViewOps::open(&wnd).expect("open");
        let view = ops.view().clone();
        let _ = wnd.take_events();

        view.set_trait_collection(TraitCollection { display_scale: 2.0 });
        ops.flush_all().expect("flush");
        let _ = wnd.take_events();

        view.tap_recognized(GestureRecognizerState::Ended, CgPoint::new(10.5, 20.2));
        assert_eq!(
            wnd.take_events(),
            vec![
                VlcWindowEvent::MouseMoved { x: 20, y: 40 },
                VlcWindowEvent::MousePressed {
                    button: MOUSE_BUTTON_LEFT
                },
                VlcWindowEvent::MouseReleased {
                    button: MOUSE_BUTTON_LEFT
                },
            ]
        );

        // After Close(), detachFromParent clears _wnd so subsequent taps do not emit events.
        ops.close(&wnd);
        view.tap_recognized(GestureRecognizerState::Ended, CgPoint::new(50.0, 60.0));
        assert!(wnd.take_events().is_empty());
    }
}
