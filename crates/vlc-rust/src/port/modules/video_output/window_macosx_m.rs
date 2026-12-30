//! Pure-Rust port of `videolan/vlc` `modules/video_output/window_macosx.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/video_output/window_macosx.m` ("macOS Window and View output provider")
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - Author: Marvin Scholz <epirat 07 at gmail dot com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides a pure-Rust, thread-safe, `no-unsafe` model of the macOS
//! Cocoa `vout window` provider (`Open` / `macos-window` and `EmbedOpen` /
//! `macos-embed`), including:
//! - `NSWindowStyleMask` decorated/undecorated/fullscreen bitmasks
//! - `VlcVideoWindowModuleDelegate` with serial event dispatch and coalesced
//!   backing-size reporting
//! - `VlcVideoWindowContentView` with Retina backing-coordinate conversion,
//!   Y-inverted mouse tracking, and Cocoa mouse-button filtering
//! - `VlcVideoStandaloneWindowController` lifecycle, fullscreen toggling,
//!   decoration, title updates, and close/dealloc invalidation

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream `VOUT_TITLE` base string combined with `" (VLC Video Output)"`.
pub const DEFAULT_VOUT_TITLE: &str = "VLC";
/// Suffix appended to the initial standalone window title.
pub const VOUT_TITLE_SUFFIX: &str = " (VLC Video Output)";
/// Window frame autosave name used by `VLCVideoStandaloneWindowController`.
pub const WINDOW_FRAME_AUTOSAVE_NAME: &str = "VLCVideoStandaloneWindow";
/// Serial dispatch queue label used by `VLCVideoWindowModuleDelegate`.
pub const EVENT_QUEUE_LABEL: &str = "org.videolan.vlc.vout";
/// Variable name inherited by `EmbedOpen` for the host `NSView*` drawable.
pub const DRAWABLE_NSOBJECT_VAR: &str = "drawable-nsobject";

/// `NSWindowStyleMask` flag: borderless window (`0`).
pub const NS_WINDOW_STYLE_MASK_BORDERLESS: u64 = 0;
/// `NSWindowStyleMask` flag: titled window (`1 << 0`).
pub const NS_WINDOW_STYLE_MASK_TITLED: u64 = 1 << 0;
/// `NSWindowStyleMask` flag: closable window (`1 << 1`).
pub const NS_WINDOW_STYLE_MASK_CLOSABLE: u64 = 1 << 1;
/// `NSWindowStyleMask` flag: miniaturizable window (`1 << 2`).
pub const NS_WINDOW_STYLE_MASK_MINIATURIZABLE: u64 = 1 << 2;
/// `NSWindowStyleMask` flag: resizable window (`1 << 3`).
pub const NS_WINDOW_STYLE_MASK_RESIZABLE: u64 = 1 << 3;
/// `NSWindowStyleMask` flag: fullscreen window (`1 << 14`).
pub const NS_WINDOW_STYLE_MASK_FULL_SCREEN: u64 = 1 << 14;

/// Style mask for a decorated window (`decoratedWindowStyleMask`).
pub const DECORATED_WINDOW_STYLE_MASK: u64 = NS_WINDOW_STYLE_MASK_TITLED
    | NS_WINDOW_STYLE_MASK_CLOSABLE
    | NS_WINDOW_STYLE_MASK_MINIATURIZABLE
    | NS_WINDOW_STYLE_MASK_RESIZABLE;

/// Style mask for a non-decorated window (`undecoratedWindowStyleMask`).
pub const UNDECORATED_WINDOW_STYLE_MASK: u64 =
    NS_WINDOW_STYLE_MASK_BORDERLESS | NS_WINDOW_STYLE_MASK_RESIZABLE;

/// `NSViewWidthSizable | NSViewHeightSizable`.
pub const NS_VIEW_WIDTH_SIZABLE: u32 = 1 << 1;
pub const NS_VIEW_HEIGHT_SIZABLE: u32 = 1 << 4;

/// `NSTrackingMouseMoved | NSTrackingActiveAlways`.
pub const NS_TRACKING_MOUSE_MOVED: u32 = 0x02;
pub const NS_TRACKING_ACTIVE_ALWAYS: u32 = 0x80;

/// `NSEventModifierFlagControl` bitmask.
pub const NS_EVENT_MODIFIER_FLAG_CONTROL: u64 = 1 << 18;

/// `NSWindowCollectionBehaviorFullScreenPrimary` bitmask.
pub const NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_PRIMARY: u64 = 1 << 7;

/// Mouse button indices from `vlc_mouse.h`.
pub const MOUSE_BUTTON_LEFT: i32 = 0;
pub const MOUSE_BUTTON_CENTER: i32 = 1;
pub const MOUSE_BUTTON_RIGHT: i32 = 2;

/// Upstream VLC module declaration metadata (`vlc_module_begin` ... `vlc_module_end`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacOsWindowModuleDescriptor {
    pub description: &'static str,
    pub shortname: Option<&'static str>,
    pub subcategory: Option<&'static str>,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
    pub callback_name: &'static str,
}

/// Primary standalone window module descriptor (`macos-window`).
pub const VLC_MODULE_WINDOW_MACOSX: MacOsWindowModuleDescriptor = MacOsWindowModuleDescriptor {
    description: "macOS Video Output Window",
    shortname: None,
    subcategory: None,
    capability: "vout window",
    score: 1,
    shortcut: "macos-window",
    callback_name: "Open",
};

/// Embedded drawable submodule descriptor (`macos-embed`).
pub const VLC_MODULE_WINDOW_MACOSX_EMBED: MacOsWindowModuleDescriptor =
    MacOsWindowModuleDescriptor {
        description: "macOS Video Output Window",
        shortname: Some("NSObject Drawable"),
        subcategory: Some("SUBCAT_VIDEO_VOUT"),
        capability: "vout window",
        score: 10,
        shortcut: "macos-embed",
        callback_name: "EmbedOpen",
    };

/// Cocoa `NSPoint` / `CGPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Cocoa `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Cocoa `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    pub const ZERO: Self = Self {
        origin: NsPoint::new(0.0, 0.0),
        size: NsSize::new(0.0, 0.0),
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    /// Mirrors `-[NSView mouse:inRect:]`.
    pub fn contains_point(self, point: NsPoint) -> bool {
        point.x >= self.origin.x
            && point.x < (self.origin.x + self.size.width)
            && point.y >= self.origin.y
            && point.y < (self.origin.y + self.size.height)
    }

    /// Mirrors `convertRectFromBacking:`.
    pub fn from_backing(self, backing_scale: f64) -> Self {
        let scale = sanitize_scale(backing_scale);
        Self::new(
            self.origin.x / scale,
            self.origin.y / scale,
            self.size.width / scale,
            self.size.height / scale,
        )
    }

    /// Mirrors `convertRectToBacking:`.
    pub fn to_backing(self, backing_scale: f64) -> Self {
        let scale = sanitize_scale(backing_scale);
        Self::new(
            self.origin.x * scale,
            self.origin.y * scale,
            self.size.width * scale,
            self.size.height * scale,
        )
    }
}

fn sanitize_scale(scale: f64) -> f64 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

/// Converts a point from view coordinates to backing pixel coordinates.
pub fn convert_point_to_backing(point: NsPoint, backing_scale: f64) -> NsPoint {
    let scale = sanitize_scale(backing_scale);
    NsPoint::new(point.x * scale, point.y * scale)
}

/// `vlc_window_type` subset relevant to `window_macosx.m`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Dummy,
    NsObject,
}

/// Opaque safe window handle replacing `vlc_window_t::handle.nsobject`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct NsObjectHandle(pub u64);

/// `vlc_window_cfg_t` configuration passed to `WindowEnable` / `showWindowWithConfig:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Default for VlcWindowCfg {
    fn default() -> Self {
        Self {
            is_fullscreen: false,
            is_decorated: true,
            x: 0,
            y: 0,
            width: 640,
            height: 480,
        }
    }
}

/// Core window events emitted via `vlc_window_Report*`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcWindowEvent {
    Fullscreen { id: Option<String> },
    Windowed,
    SizeChanged { width: u32, height: u32 },
    MousePressed { button: i32 },
    MouseReleased { button: i32 },
    MouseMoved { x: f64, y: f64 },
    Closed,
}

/// Sink receiving events from `VlcVideoWindowModuleDelegate` on the core event queue.
pub trait VlcWindowEventSink: Send + Sync {
    fn set_window_handle(&self, window_type: VlcWindowType, handle: NsObjectHandle);
    fn on_event(&self, event: VlcWindowEvent);
}

/// Thread-safe recording sink useful for verification and host integration.
#[derive(Debug, Default)]
pub struct RecordingWindowEventSink {
    window_type: Mutex<VlcWindowType>,
    handle: Mutex<Option<NsObjectHandle>>,
    events: Mutex<Vec<VlcWindowEvent>>,
}

impl RecordingWindowEventSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn window_type(&self) -> VlcWindowType {
        *self.window_type.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn handle(&self) -> Option<NsObjectHandle> {
        *self.handle.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn events(&self) -> Vec<VlcWindowEvent> {
        self.events.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn take_events(&self) -> Vec<VlcWindowEvent> {
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }
}

impl VlcWindowEventSink for RecordingWindowEventSink {
    fn set_window_handle(&self, window_type: VlcWindowType, handle: NsObjectHandle) {
        *self.window_type.lock().unwrap_or_else(|e| e.into_inner()) = window_type;
        *self.handle.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);
    }

    fn on_event(&self, event: VlcWindowEvent) {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(event);
    }
}

/// Cocoa `NSEventType` subset handled by `VLCVideoWindowContentView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NsEventType {
    LeftMouseDown,
    LeftMouseUp,
    OtherMouseDown,
    OtherMouseUp,
    MouseMoved,
    LeftMouseDragged,
    OtherMouseDragged,
    RightMouseDragged,
}

/// Safe pure-Rust representation of an `NSEvent` delivered to `VLCVideoWindowContentView`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct NsEvent {
    pub event_type: NsEventType,
    pub modifier_flags: u64,
    pub click_count: u32,
    pub location_in_window: NsPoint,
}

impl NsEvent {
    pub const fn new(event_type: NsEventType, location_in_window: NsPoint) -> Self {
        Self {
            event_type,
            modifier_flags: 0,
            click_count: 1,
            location_in_window,
        }
    }

    pub const fn with_modifiers(mut self, modifier_flags: u64) -> Self {
        self.modifier_flags = modifier_flags;
        self
    }

    pub const fn with_click_count(mut self, click_count: u32) -> Self {
        self.click_count = click_count;
        self
    }
}

/// Environment context supplied to `open_window` / `embed_open_window`.
#[derive(Debug, Clone)]
pub struct MacOsWindowEnvironment {
    /// Whether `NSApp != nil` (connection to the macOS Window Server exists).
    pub has_ns_application: bool,
    /// Value of `var_InheritAddress(wnd, "drawable-nsobject")` for `EmbedOpen`.
    pub drawable_nsobject: Option<NsObjectHandle>,
    /// Frame of the host drawable `NSView` for `EmbedOpen`.
    pub drawable_frame: NsRect,
    /// Backing scale factor (1.0 standard, 2.0 Retina).
    pub backing_scale_factor: f64,
    /// Optional window title override (`VOUT_TITLE`).
    pub vout_title: String,
    /// Whether `dispatch_async(eventQueue, ...)` runs immediately or queues until flushed.
    pub deferred_event_queue: bool,
}

impl Default for MacOsWindowEnvironment {
    fn default() -> Self {
        Self {
            has_ns_application: true,
            drawable_nsobject: None,
            drawable_frame: NsRect::new(0.0, 0.0, 640.0, 480.0),
            backing_scale_factor: 1.0,
            vout_title: DEFAULT_VOUT_TITLE.to_string(),
            deferred_event_queue: false,
        }
    }
}

#[derive(Debug, Default)]
struct ResizeCoalesceState {
    requested_width: u32,
    requested_height: u32,
    width: u32,
    height: u32,
    resizing: bool,
}

#[derive(Debug, Clone)]
enum QueuedDelegateTask {
    ReportFullscreen,
    ReportWindowed,
    DrainResizeCoalesced,
    ReportMousePressed(i32),
    ReportMouseReleased(i32),
    ReportMouseMoved(NsPoint),
    ReportClose,
}

/// Port of `VLCVideoWindowModuleDelegate`.
///
/// Mediates communication between Cocoa view/window delegates and the VLC core
/// `vlc_window_t` over a serial queue (`org.videolan.vlc.vout`), coalescing
/// resize notifications and safely invalidating the core reference on close.
pub struct VlcVideoWindowModuleDelegate {
    lock: Mutex<ResizeCoalesceState>,
    sink: Mutex<Option<Arc<dyn VlcWindowEventSink>>>,
    queue: Mutex<VecDeque<QueuedDelegateTask>>,
    is_view_set: AtomicBool,
    deferred_dispatch: AtomicBool,
}

impl std::fmt::Debug for VlcVideoWindowModuleDelegate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("VlcVideoWindowModuleDelegate")
            .field("requested_width", &state.requested_width)
            .field("requested_height", &state.requested_height)
            .field("width", &state.width)
            .field("height", &state.height)
            .field("resizing", &state.resizing)
            .field("is_view_set", &self.is_view_set.load(Ordering::Acquire))
            .field(
                "has_active_window",
                &self.sink.lock().unwrap_or_else(|e| e.into_inner()).is_some(),
            )
            .finish()
    }
}

impl VlcVideoWindowModuleDelegate {
    pub fn new(sink: Arc<dyn VlcWindowEventSink>, deferred_dispatch: bool) -> Self {
        Self {
            lock: Mutex::new(ResizeCoalesceState::default()),
            sink: Mutex::new(Some(sink)),
            queue: Mutex::new(VecDeque::new()),
            is_view_set: AtomicBool::new(false),
            deferred_dispatch: AtomicBool::new(deferred_dispatch),
        }
    }

    pub fn set_deferred_dispatch(&self, deferred: bool) {
        self.deferred_dispatch.store(deferred, Ordering::Release);
    }

    /// Sets the `NSView` handle once (`setViewObject:`).
    pub fn set_view_object(&self, view_handle: NsObjectHandle) -> VlcResult<()> {
        if self
            .is_view_set
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(VlcError::InvalidArg(
                "VLCVideoWindowDelegate's viewObject must only be set once".to_string(),
            ));
        }

        if let Some(sink) = self.sink.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            sink.set_window_handle(VlcWindowType::NsObject, view_handle);
        }
        Ok(())
    }

    /// Invalidates the core window reference, matching `-[VLCVideoWindowModuleDelegate dealloc]`.
    pub fn invalidate(&self) {
        self.flush_events();
        *self.sink.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    pub fn is_valid(&self) -> bool {
        self.sink.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    pub fn report_fullscreen(&self) {
        self.enqueue_event_task(QueuedDelegateTask::ReportFullscreen);
    }

    pub fn report_windowed(&self) {
        self.enqueue_event_task(QueuedDelegateTask::ReportWindowed);
    }

    /// Coalesces resize requests matching `-[VLCVideoWindowModuleDelegate reportSizeChanged:]`.
    pub fn report_size_changed(&self, new_size: NsSize) {
        let req_w = clamp_dimension_to_u32(new_size.width);
        let req_h = clamp_dimension_to_u32(new_size.height);

        let should_enqueue = {
            let mut state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
            state.requested_width = req_w;
            state.requested_height = req_h;
            if !state.resizing {
                state.resizing = true;
                true
            } else {
                false
            }
        };

        if should_enqueue {
            self.enqueue_event_task(QueuedDelegateTask::DrainResizeCoalesced);
        }
    }

    pub fn report_mouse_pressed(&self, button: i32) {
        self.enqueue_event_task(QueuedDelegateTask::ReportMousePressed(button));
    }

    pub fn report_mouse_released(&self, button: i32) {
        self.enqueue_event_task(QueuedDelegateTask::ReportMouseReleased(button));
    }

    pub fn report_mouse_moved(&self, location: NsPoint) {
        self.enqueue_event_task(QueuedDelegateTask::ReportMouseMoved(location));
    }

    pub fn report_close(&self) {
        self.enqueue_event_task(QueuedDelegateTask::ReportClose);
    }

    /// Flushes all queued tasks in serial FIFO order.
    pub fn flush_events(&self) {
        loop {
            let next_task = {
                let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
                q.pop_front()
            };
            match next_task {
                Some(task) => self.execute_task(task),
                None => break,
            }
        }
    }

    fn enqueue_event_task(&self, task: QueuedDelegateTask) {
        {
            let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
            q.push_back(task);
        }
        if !self.deferred_dispatch.load(Ordering::Acquire) {
            self.flush_events();
        }
    }

    fn emit(&self, event: VlcWindowEvent) {
        let sink_opt = self.sink.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(sink) = sink_opt {
            sink.on_event(event);
        }
    }

    fn execute_task(&self, task: QueuedDelegateTask) {
        match task {
            QueuedDelegateTask::ReportFullscreen => {
                self.emit(VlcWindowEvent::Fullscreen { id: None });
            }
            QueuedDelegateTask::ReportWindowed => {
                self.emit(VlcWindowEvent::Windowed);
            }
            QueuedDelegateTask::DrainResizeCoalesced => {
                loop {
                    let next_dims = {
                        let mut state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
                        if state.requested_width != state.width
                            || state.requested_height != state.height
                        {
                            Some((state.requested_width, state.requested_height))
                        } else {
                            state.resizing = false;
                            None
                        }
                    };

                    let Some((w, h)) = next_dims else {
                        break;
                    };

                    self.emit(VlcWindowEvent::SizeChanged {
                        width: w,
                        height: h,
                    });

                    let mut state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
                    state.width = w;
                    state.height = h;
                }
            }
            QueuedDelegateTask::ReportMousePressed(button) => {
                self.emit(VlcWindowEvent::MousePressed { button });
            }
            QueuedDelegateTask::ReportMouseReleased(button) => {
                self.emit(VlcWindowEvent::MouseReleased { button });
            }
            QueuedDelegateTask::ReportMouseMoved(location) => {
                self.emit(VlcWindowEvent::MouseMoved {
                    x: location.x,
                    y: location.y,
                });
            }
            QueuedDelegateTask::ReportClose => {
                self.emit(VlcWindowEvent::Closed);
            }
        }
    }
}

fn clamp_dimension_to_u32(val: f64) -> u32 {
    if !val.is_finite() || val <= 0.0 {
        0
    } else if val >= u32::MAX as f64 {
        u32::MAX
    } else {
        val as u32
    }
}

/// Tracking area metadata mirroring `NSTrackingArea`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct NsTrackingArea {
    pub rect: NsRect,
    pub options: u32,
}

static NEXT_VIEW_HANDLE_ID: AtomicU64 = AtomicU64::new(1);

/// Port of `VLCVideoWindowContentView`.
#[derive(Debug)]
pub struct VlcVideoWindowContentView {
    pub handle: NsObjectHandle,
    pub autoresizing_mask: u32,
    pub bounds: NsRect,
    pub frame: NsRect,
    pub backing_scale_factor: f64,
    pub tracking_area: Option<NsTrackingArea>,
    module_delegate: Arc<VlcVideoWindowModuleDelegate>,
}

impl VlcVideoWindowContentView {
    pub fn new(
        module_delegate: Arc<VlcVideoWindowModuleDelegate>,
        backing_scale_factor: f64,
    ) -> Self {
        let id = NEXT_VIEW_HANDLE_ID.fetch_add(1, Ordering::Relaxed);
        Self {
            handle: NsObjectHandle(id),
            autoresizing_mask: NS_VIEW_WIDTH_SIZABLE | NS_VIEW_HEIGHT_SIZABLE,
            bounds: NsRect::ZERO,
            frame: NsRect::ZERO,
            backing_scale_factor: sanitize_scale(backing_scale_factor),
            tracking_area: None,
            module_delegate,
        }
    }

    pub fn accepts_first_responder(&self) -> bool {
        true
    }

    pub fn mouse_down_can_move_window(&self) -> bool {
        true
    }

    /// Mirrors `-[VLCVideoWindowContentView reportBackingSize]`.
    pub fn report_backing_size(&self) {
        let backing_bounds = self.bounds.to_backing(self.backing_scale_factor);
        self.module_delegate
            .report_size_changed(backing_bounds.size);
    }

    /// Mirrors `-[VLCVideoWindowContentView layout]`.
    pub fn layout(&self) {
        self.report_backing_size();
    }

    /// Mirrors `-[VLCVideoWindowContentView resizeSubviewsWithOldSize:]`.
    pub fn resize_subviews_with_old_size(&mut self, new_size: NsSize) {
        self.bounds.size = new_size;
        self.frame.size = new_size;
        self.report_backing_size();
    }

    /// Mirrors `-[VLCVideoWindowContentView viewDidChangeBackingProperties]`.
    pub fn view_did_change_backing_properties(&mut self, new_backing_scale: f64) {
        self.backing_scale_factor = sanitize_scale(new_backing_scale);
        self.report_backing_size();
    }

    /// Mirrors `-[VLCVideoWindowContentView updateTrackingAreas]`.
    pub fn update_tracking_areas(&mut self) {
        self.tracking_area = Some(NsTrackingArea {
            rect: self.bounds,
            options: NS_TRACKING_MOUSE_MOVED | NS_TRACKING_ACTIVE_ALWAYS,
        });
    }

    /// Mirrors `-[VLCVideoWindowContentView mouseDown:]`.
    pub fn mouse_down(&self, event: NsEvent) {
        if event.event_type == NsEventType::LeftMouseDown
            && (event.modifier_flags & NS_EVENT_MODIFIER_FLAG_CONTROL) == 0
            && event.click_count == 1
        {
            self.module_delegate.report_mouse_pressed(MOUSE_BUTTON_LEFT);
        }
    }

    /// Mirrors `-[VLCVideoWindowContentView mouseUp:]`.
    pub fn mouse_up(&self, event: NsEvent) {
        if event.event_type == NsEventType::LeftMouseUp {
            self.module_delegate
                .report_mouse_released(MOUSE_BUTTON_LEFT);
        }
    }

    /// Mirrors `-[VLCVideoWindowContentView otherMouseDown:]`.
    pub fn other_mouse_down(&self, _event: NsEvent) {
        self.module_delegate
            .report_mouse_pressed(MOUSE_BUTTON_CENTER);
    }

    /// Mirrors `-[VLCVideoWindowContentView otherMouseUp:]`.
    pub fn other_mouse_up(&self, _event: NsEvent) {
        self.module_delegate
            .report_mouse_released(MOUSE_BUTTON_CENTER);
    }

    /// Mirrors `-[VLCVideoWindowContentView mouseMovedInternal:]`.
    pub fn mouse_moved_internal(&self, event: NsEvent) {
        // In window-local view coordinates (`origin` at bottom-left of bounds).
        let point_in_view = NsPoint::new(
            event.location_in_window.x - self.frame.origin.x,
            event.location_in_window.y - self.frame.origin.y,
        );
        if self.bounds.contains_point(point_in_view) {
            // Invert Y coordinates to top-left origin expected by VLC core.
            let point_in_window =
                NsPoint::new(point_in_view.x, self.bounds.size.height - point_in_view.y);
            let point_in_backing =
                convert_point_to_backing(point_in_window, self.backing_scale_factor);
            self.module_delegate.report_mouse_moved(point_in_backing);
        }
    }

    /// Mirrors `mouseMoved:`, `mouseDragged:`, `otherMouseDragged:`, `rightMouseDragged:`.
    pub fn handle_mouse_motion(&self, event: NsEvent) {
        match event.event_type {
            NsEventType::MouseMoved
            | NsEventType::LeftMouseDragged
            | NsEventType::OtherMouseDragged
            | NsEventType::RightMouseDragged => self.mouse_moved_internal(event),
            _ => {}
        }
    }
}

/// Port of `VLCVideoWindow` (`NSWindow` subclass).
#[derive(Debug, Clone)]
pub struct VlcVideoWindow {
    pub title: String,
    pub style_mask: u64,
    pub content_size: NsSize,
    pub backing_scale_factor: f64,
    pub preserves_content_during_live_resize: bool,
    pub released_when_closed: bool,
    pub collection_behavior: u64,
    pub is_centered: bool,
    pub is_visible: bool,
    pub is_key_window: bool,
}

impl VlcVideoWindow {
    pub fn new(title: String, backing_scale_factor: f64) -> Self {
        Self {
            title,
            style_mask: DECORATED_WINDOW_STYLE_MASK,
            content_size: NsSize::default(),
            backing_scale_factor: sanitize_scale(backing_scale_factor),
            preserves_content_during_live_resize: false,
            released_when_closed: false,
            collection_behavior: NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_PRIMARY,
            is_centered: true,
            is_visible: false,
            is_key_window: false,
        }
    }

    /// Mirrors `-[VLCVideoWindow canBecomeKeyWindow]`.
    ///
    /// A borderless window normally cannot become key; VLC overrides this to `YES`.
    pub fn can_become_key_window(&self) -> bool {
        true
    }

    pub fn convert_rect_from_backing(&self, backing_rect: NsRect) -> NsRect {
        backing_rect.from_backing(self.backing_scale_factor)
    }
}

/// Port of `VLCVideoStandaloneWindowController`.
#[derive(Debug)]
pub struct VlcVideoStandaloneWindowController {
    pub window: VlcVideoWindow,
    pub content_view: VlcVideoWindowContentView,
    pub window_frame_autosave_name: &'static str,
    module_delegate: Arc<VlcVideoWindowModuleDelegate>,
}

impl VlcVideoStandaloneWindowController {
    pub fn new(
        module_delegate: Arc<VlcVideoWindowModuleDelegate>,
        vout_title: &str,
        backing_scale_factor: f64,
    ) -> VlcResult<Self> {
        let full_title = format!("{vout_title}{VOUT_TITLE_SUFFIX}");
        let window = VlcVideoWindow::new(full_title, backing_scale_factor);
        let content_view =
            VlcVideoWindowContentView::new(Arc::clone(&module_delegate), backing_scale_factor);
        module_delegate.set_view_object(content_view.handle)?;

        Ok(Self {
            window,
            content_view,
            window_frame_autosave_name: WINDOW_FRAME_AUTOSAVE_NAME,
            module_delegate,
        })
    }

    /// Mirrors `-[VLCVideoStandaloneWindowController showWindowWithConfig:]`.
    pub fn show_window_with_config(&mut self, cfg: &VlcWindowCfg) {
        self.set_content_size_from_backing(cfg.width, cfg.height, true);
        self.set_window_decorated(cfg.is_decorated);
        self.window.is_visible = true;
        if self.window.can_become_key_window() {
            self.window.is_key_window = true;
        }
    }

    /// Mirrors `WindowResize` + `resizeSubviewsWithOldSize:` without double-reporting.
    pub fn set_content_size_from_backing(
        &mut self,
        width: u32,
        height: u32,
        report_size: bool,
    ) {
        let backing_rect = NsRect::new(0.0, 0.0, width as f64, height as f64);
        let window_rect = self.window.convert_rect_from_backing(backing_rect);
        self.window.content_size = window_rect.size;
        if report_size {
            self.content_view
                .resize_subviews_with_old_size(window_rect.size);
        } else {
            self.content_view.bounds.size = window_rect.size;
            self.content_view.frame.size = window_rect.size;
        }
    }

    /// Mirrors `-[VLCVideoStandaloneWindowController windowShouldClose:]`.
    pub fn window_should_close(&mut self) -> bool {
        self.module_delegate.report_close();
        self.close();
        true
    }

    pub fn close(&mut self) {
        self.window.is_visible = false;
        self.window.is_key_window = false;
    }

    /// Mirrors `-[VLCVideoStandaloneWindowController isWindowFullscreen]`.
    pub fn is_window_fullscreen(&self) -> bool {
        (self.window.style_mask & NS_WINDOW_STYLE_MASK_FULL_SCREEN)
            == NS_WINDOW_STYLE_MASK_FULL_SCREEN
    }

    /// Mirrors `-[VLCVideoStandaloneWindowController setWindowDecorated:]`.
    pub fn set_window_decorated(&mut self, decorated: bool) {
        let mask = if decorated {
            DECORATED_WINDOW_STYLE_MASK
        } else {
            UNDECORATED_WINDOW_STYLE_MASK
        };
        self.window.style_mask = mask;
    }

    /// Mirrors `-[VLCVideoStandaloneWindowController setWindowFullscreen:]`.
    pub fn set_window_fullscreen(&mut self, fullscreen: bool) {
        if fullscreen == self.is_window_fullscreen() {
            if fullscreen {
                self.module_delegate.report_fullscreen();
            } else {
                self.module_delegate.report_windowed();
            }
            return;
        }

        if fullscreen {
            self.window.style_mask |= NS_WINDOW_STYLE_MASK_FULL_SCREEN;
            self.window_did_enter_full_screen();
        } else {
            self.window.style_mask &= !NS_WINDOW_STYLE_MASK_FULL_SCREEN;
            self.window_did_exit_full_screen();
        }
    }

    pub fn window_did_enter_full_screen(&self) {
        self.module_delegate.report_fullscreen();
    }

    pub fn window_did_exit_full_screen(&self) {
        self.module_delegate.report_windowed();
    }
}

/// Port of `VLCVoutWindow` and `vlc_window_operations` callbacks (`Open` / `EmbedOpen`).
#[derive(Debug)]
pub struct VlcMacOsWindow {
    window_controller: Option<VlcVideoStandaloneWindowController>,
    embedded_content_view: Option<VlcVideoWindowContentView>,
    delegate: Arc<VlcVideoWindowModuleDelegate>,
    closed: bool,
}

impl VlcMacOsWindow {
    /// Port of `Open(vlc_window_t *wnd)` (`macos-window` capability score 1).
    pub fn open(
        env: &MacOsWindowEnvironment,
        sink: Arc<dyn VlcWindowEventSink>,
    ) -> VlcResult<Self> {
        if !env.has_ns_application {
            return Err(VlcError::Generic(
                "cannot create video output window without NSApplication".to_string(),
            ));
        }

        let delegate = Arc::new(VlcVideoWindowModuleDelegate::new(
            sink,
            env.deferred_event_queue,
        ));
        let controller = VlcVideoStandaloneWindowController::new(
            Arc::clone(&delegate),
            &env.vout_title,
            env.backing_scale_factor,
        )?;

        Ok(Self {
            window_controller: Some(controller),
            embedded_content_view: None,
            delegate,
            closed: false,
        })
    }

    /// Port of `EmbedOpen(vlc_window_t *wnd)` (`macos-embed` capability score 10).
    pub fn embed_open(
        env: &MacOsWindowEnvironment,
        sink: Arc<dyn VlcWindowEventSink>,
    ) -> VlcResult<Self> {
        let Some(drawable) = env.drawable_nsobject else {
            return Err(VlcError::Generic(
                "cannot create video output window without drawable-nsobject".to_string(),
            ));
        };
        if drawable.0 == 0 {
            return Err(VlcError::Generic(
                "cannot create video output window with null drawable-nsobject".to_string(),
            ));
        }
        if !env.has_ns_application {
            return Err(VlcError::Generic(
                "cannot create video output window without NSApplication".to_string(),
            ));
        }

        let delegate = Arc::new(VlcVideoWindowModuleDelegate::new(
            sink,
            env.deferred_event_queue,
        ));
        let mut content_view =
            VlcVideoWindowContentView::new(Arc::clone(&delegate), env.backing_scale_factor);
        content_view.frame = env.drawable_frame;
        content_view.bounds = NsRect::new(
            0.0,
            0.0,
            env.drawable_frame.size.width,
            env.drawable_frame.size.height,
        );

        delegate.set_view_object(content_view.handle)?;

        Ok(Self {
            window_controller: None,
            embedded_content_view: Some(content_view),
            delegate,
            closed: false,
        })
    }

    /// Port of `WindowEnable`.
    pub fn enable(&mut self, cfg: &VlcWindowCfg) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Generic("window already closed".to_string()));
        }
        if let Some(wc) = self.window_controller.as_mut() {
            wc.show_window_with_config(cfg);
        }
        Ok(())
    }

    /// Port of `WindowDisable`.
    pub fn disable(&mut self) {
        if let Some(wc) = self.window_controller.as_mut() {
            wc.close();
        }
    }

    /// Port of `WindowResize`.
    pub fn resize(&mut self, width: u32, height: u32) {
        if let Some(wc) = self.window_controller.as_mut() {
            // Matching upstream comment: do not explicitly emit SizeChanged here
            // because `resizeSubviewsWithOldSize:` handles reporting when resized.
            wc.set_content_size_from_backing(width, height, false);
        } else if let Some(view) = self.embedded_content_view.as_mut() {
            let scale = view.backing_scale_factor;
            let win_size = NsRect::new(0.0, 0.0, width as f64, height as f64)
                .from_backing(scale)
                .size;
            view.frame.size = win_size;
            view.bounds.size = win_size;
        }
    }

    /// Port of `WindowSetFullscreen`.
    pub fn set_fullscreen(&mut self, _idstr: Option<&str>) {
        if let Some(wc) = self.window_controller.as_mut() {
            wc.set_window_fullscreen(true);
        }
    }

    /// Port of `WindowUnsetFullscreen`.
    pub fn unset_fullscreen(&mut self) {
        if let Some(wc) = self.window_controller.as_mut() {
            wc.set_window_fullscreen(false);
        }
    }

    /// Port of `WindowSetTitle`.
    pub fn set_title(&mut self, title: &str) {
        if let Some(wc) = self.window_controller.as_mut() {
            wc.window.title = title.to_string();
        }
    }

    /// Port of `Close` (plus delegate invalidation matching `dealloc`).
    pub fn close(&mut self) {
        self.disable();
        self.delegate.invalidate();
        self.window_controller = None;
        self.embedded_content_view = None;
        self.closed = true;
    }

    pub fn delegate(&self) -> &Arc<VlcVideoWindowModuleDelegate> {
        &self.delegate
    }

    pub fn window_controller(&self) -> Option<&VlcVideoStandaloneWindowController> {
        self.window_controller.as_ref()
    }

    pub fn window_controller_mut(&mut self) -> Option<&mut VlcVideoStandaloneWindowController> {
        self.window_controller.as_mut()
    }

    pub fn content_view(&self) -> Option<&VlcVideoWindowContentView> {
        if let Some(wc) = self.window_controller.as_ref() {
            Some(&wc.content_view)
        } else {
            self.embedded_content_view.as_ref()
        }
    }

    pub fn content_view_mut(&mut self) -> Option<&mut VlcVideoWindowContentView> {
        if let Some(wc) = self.window_controller.as_mut() {
            Some(&mut wc.content_view)
        } else {
            self.embedded_content_view.as_mut()
        }
    }
}

impl Drop for VlcMacOsWindow {
    fn drop(&mut self) {
        if !self.closed {
            self.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_masks_and_module_descriptors() {
        assert_eq!(DECORATED_WINDOW_STYLE_MASK, 0b1111);
        assert_eq!(UNDECORATED_WINDOW_STYLE_MASK, 0b1000);
        assert_ne!(
            DECORATED_WINDOW_STYLE_MASK & NS_WINDOW_STYLE_MASK_TITLED,
            0
        );
        assert_eq!(
            UNDECORATED_WINDOW_STYLE_MASK & NS_WINDOW_STYLE_MASK_TITLED,
            0
        );
        assert_eq!(VLC_MODULE_WINDOW_MACOSX.shortcut, "macos-window");
        assert_eq!(VLC_MODULE_WINDOW_MACOSX.score, 1);
        assert_eq!(VLC_MODULE_WINDOW_MACOSX_EMBED.shortcut, "macos-embed");
        assert_eq!(VLC_MODULE_WINDOW_MACOSX_EMBED.score, 10);

        let win = VlcVideoWindow::new("test".to_string(), 2.0);
        assert!(win.can_become_key_window());
    }

    #[test]
    fn standalone_window_lifecycle_and_fullscreen_state_machine() {
        let sink = Arc::new(RecordingWindowEventSink::new());
        let env = MacOsWindowEnvironment {
            backing_scale_factor: 2.0,
            ..Default::default()
        };
        let mut wnd = VlcMacOsWindow::open(&env, sink.clone()).expect("open succeeds");

        assert_eq!(sink.window_type(), VlcWindowType::NsObject);
        assert!(sink.handle().is_some());

        let cfg = VlcWindowCfg {
            width: 1920,
            height: 1080,
            is_decorated: false,
            ..Default::default()
        };
        wnd.enable(&cfg).expect("enable succeeds");

        let wc = wnd.window_controller().expect("standalone controller");
        assert!(wc.window.is_visible);
        assert!(wc.window.is_key_window);
        assert_eq!(wc.window.style_mask, UNDECORATED_WINDOW_STYLE_MASK);
        assert_eq!(wc.window.content_size, NsSize::new(960.0, 540.0));

        // Unsetting fullscreen when already windowed reports Windowed without toggling.
        wnd.unset_fullscreen();
        wnd.set_fullscreen(None);
        wnd.set_fullscreen(None);
        wnd.set_title("Custom Title");
        assert_eq!(
            wnd.window_controller().unwrap().window.title,
            "Custom Title"
        );

        let events = sink.take_events();
        assert_eq!(
            events,
            vec![
                VlcWindowEvent::SizeChanged {
                    width: 1920,
                    height: 1080
                },
                VlcWindowEvent::Windowed,
                VlcWindowEvent::Fullscreen { id: None },
                VlcWindowEvent::Fullscreen { id: None },
            ]
        );

        wnd.close();
        assert!(!wnd.delegate().is_valid());
        wnd.delegate().report_close();
        assert!(sink.take_events().is_empty());
    }

    #[test]
    fn resize_coalescing_on_deferred_serial_queue() {
        let sink = Arc::new(RecordingWindowEventSink::new());
        let delegate = VlcVideoWindowModuleDelegate::new(sink.clone(), true);

        delegate.report_size_changed(NsSize::new(800.0, 600.0));
        delegate.report_size_changed(NsSize::new(1024.0, 768.0));
        delegate.report_size_changed(NsSize::new(1280.0, 720.0));

        // Nothing emitted before queue flush.
        assert!(sink.events().is_empty());

        delegate.flush_events();
        assert_eq!(
            sink.events(),
            vec![VlcWindowEvent::SizeChanged {
                width: 1280,
                height: 720
            }]
        );
    }

    #[test]
    fn mouse_events_and_y_inversion_with_hidpi_scale() {
        let sink = Arc::new(RecordingWindowEventSink::new());
        let delegate = Arc::new(VlcVideoWindowModuleDelegate::new(sink.clone(), false));
        let mut view = VlcVideoWindowContentView::new(delegate, 2.0);
        view.bounds = NsRect::new(0.0, 0.0, 500.0, 300.0);
        view.frame = view.bounds;
        view.update_tracking_areas();
        assert!(view.tracking_area.is_some());

        // Control+click and double-click are ignored by left mouseDown:.
        view.mouse_down(
            NsEvent::new(NsEventType::LeftMouseDown, NsPoint::new(10.0, 10.0))
                .with_modifiers(NS_EVENT_MODIFIER_FLAG_CONTROL),
        );
        view.mouse_down(
            NsEvent::new(NsEventType::LeftMouseDown, NsPoint::new(10.0, 10.0))
                .with_click_count(2),
        );
        assert!(sink.events().is_empty());

        view.mouse_down(NsEvent::new(
            NsEventType::LeftMouseDown,
            NsPoint::new(10.0, 10.0),
        ));
        view.mouse_up(NsEvent::new(
            NsEventType::LeftMouseUp,
            NsPoint::new(10.0, 10.0),
        ));
        view.other_mouse_down(NsEvent::new(
            NsEventType::OtherMouseDown,
            NsPoint::new(10.0, 10.0),
        ));
        view.other_mouse_up(NsEvent::new(
            NsEventType::OtherMouseUp,
            NsPoint::new(10.0, 10.0),
        ));

        // Point inside bounds: y=50 from bottom -> 300 - 50 = 250; * 2.0 backing = (200.0, 500.0).
        view.handle_mouse_motion(NsEvent::new(
            NsEventType::MouseMoved,
            NsPoint::new(100.0, 50.0),
        ));
        // Point outside bounds should be ignored.
        view.handle_mouse_motion(NsEvent::new(
            NsEventType::MouseMoved,
            NsPoint::new(600.0, 50.0),
        ));

        assert_eq!(
            sink.events(),
            vec![
                VlcWindowEvent::MousePressed {
                    button: MOUSE_BUTTON_LEFT
                },
                VlcWindowEvent::MouseReleased {
                    button: MOUSE_BUTTON_LEFT
                },
                VlcWindowEvent::MousePressed {
                    button: MOUSE_BUTTON_CENTER
                },
                VlcWindowEvent::MouseReleased {
                    button: MOUSE_BUTTON_CENTER
                },
                VlcWindowEvent::MouseMoved { x: 200.0, y: 500.0 },
            ]
        );
    }

    #[test]
    fn embed_open_validates_nsapp_and_drawable() {
        let sink = Arc::new(RecordingWindowEventSink::new());

        let missing_drawable = MacOsWindowEnvironment::default();
        assert!(matches!(
            VlcMacOsWindow::embed_open(&missing_drawable, sink.clone()),
            Err(VlcError::Generic(_))
        ));

        let missing_app = MacOsWindowEnvironment {
            has_ns_application: false,
            drawable_nsobject: Some(NsObjectHandle(42)),
            ..Default::default()
        };
        assert!(matches!(
            VlcMacOsWindow::embed_open(&missing_app, sink.clone()),
            Err(VlcError::Generic(_))
        ));

        let valid = MacOsWindowEnvironment {
            has_ns_application: true,
            drawable_nsobject: Some(NsObjectHandle(42)),
            drawable_frame: NsRect::new(10.0, 20.0, 320.0, 240.0),
            ..Default::default()
        };
        let wnd = VlcMacOsWindow::embed_open(&valid, sink.clone()).expect("embed open succeeds");
        assert!(wnd.window_controller().is_none());
        let view = wnd.content_view().expect("embedded content view");
        assert_eq!(view.frame, valid.drawable_frame);
        assert_eq!(sink.window_type(), VlcWindowType::NsObject);
        assert_eq!(sink.handle(), Some(view.handle));
    }
}
