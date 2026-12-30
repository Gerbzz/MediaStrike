//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/video/VLCVoutView.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/windows/video/VLCVoutView.m` (and `VLCVoutView.h`)
//! - Copyright (C) 2002-2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (with core `vlc_actions.h` / `vlc_mouse.h` / `vlc_window.h`
//!   interfaces under LGPL-2.1-or-later)
//!
//! This module models the macOS `VLCVoutView` video-output view controller logic in
//! self-contained safe Rust:
//! - Thread-safe `vlc_window_t` binding and serial async event queue (`layout`, mouse press/release/move)
//! - Backing-scale coordinate conversion and top-down Y inversion for pointer events
//! - Scroll-wheel axis locking, device-inversion handling, mouse-wheel sensitivity clamping,
//!   accumulated delta key emission, and 400 ms direction-reset timer
//! - Pinch-to-magnify fullscreen gesture thresholds (`0.3` / `-0.3`)
//! - `vout_thread_t` hold/release lifecycle and `"viewpoint-changeable"` window-drag policy
//! - Hotkey dispatch, context menu popup triggers, tracking areas, and drag-and-drop pasteboard handling

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Notification posted when the cursor moves inside the video output view.
pub const VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER: &str =
    "VLCVideoWindowShouldShowFullscreenController";

/// Serial GCD event queue label used by upstream `VLCVoutView`.
pub const VOUT_EVENT_QUEUE_LABEL: &str = "org.videolan.vlc.vout.events";

/// Upstream `vlc_actions.h` key codes emitted by `scrollWheel:`.
pub const KEY_MOUSEWHEELUP: i64 = 0x00F0_0000;
pub const KEY_MOUSEWHEELDOWN: i64 = 0x00F1_0000;
pub const KEY_MOUSEWHEELLEFT: i64 = 0x00F2_0000;
pub const KEY_MOUSEWHEELRIGHT: i64 = 0x00F3_0000;

/// Upstream `scrollWheel:` thresholds (`VLCVoutView.m` lines 241-243).
pub const SCROLL_X_THRESHOLD: f64 = 0.8;
pub const SCROLL_Y_THRESHOLD: f64 = 1.0;
pub const SCROLL_DIRECTION_THRESHOLD: f64 = 0.05;

/// Upstream scroll direction reset timeout (`0.4` seconds = `400 ms`).
pub const SCROLL_RESET_TIMEOUT_MS: i64 = 400;
pub const SCROLL_RESET_TIMEOUT_TICKS: VlcTick = vlc_tick_from_ms(SCROLL_RESET_TIMEOUT_MS);

/// Upstream `magnifyWithEvent:` threshold (`0.3`).
pub const MAGNIFICATION_THRESHOLD: f64 = 0.3;

/// Upstream VLC variable names referenced by `VLCVoutView.m`.
pub const VAR_KEY_PRESSED: &str = "key-pressed";
pub const VAR_VIEWPOINT_CHANGEABLE: &str = "viewpoint-changeable";

/// Mouse button indices matching `enum vlc_mouse_button` in `vlc_mouse.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum MouseButton {
    Left = 0,
    Center = 1,
    Right = 2,
    WheelUp = 3,
    WheelDown = 4,
    WheelLeft = 5,
    WheelRight = 6,
}

/// 2D point (`NSPoint` / `CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    /// Equivalent to AppKit `-[NSView mouse:inRect:]` (non-flipped bounds hit test).
    pub fn contains_point(&self, p: Point) -> bool {
        self.size.width > 0.0
            && self.size.height > 0.0
            && p.x >= self.origin.x
            && p.x < self.origin.x + self.size.width
            && p.y >= self.origin.y
            && p.y < self.origin.y + self.size.height
    }

    /// Scales a rectangle into backing-store pixel coordinates.
    pub fn to_backing(&self, backing_scale: f64) -> Self {
        let scale = if backing_scale > 0.0 { backing_scale } else { 1.0 };
        Self::new(
            self.origin.x * scale,
            self.origin.y * scale,
            self.size.width * scale,
            self.size.height * scale,
        )
    }
}

/// AppKit modifier flags relevant to `VLCVoutView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ModifierFlags(pub u32);

impl ModifierFlags {
    pub const NONE: Self = Self(0);
    pub const CONTROL: Self = Self(1 << 0);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// AppKit event types handled by `VLCVoutView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EventType {
    LeftMouseDown,
    LeftMouseUp,
    RightMouseDown,
    RightMouseUp,
    MouseMoved,
    KeyDown,
    ScrollWheel,
    Magnify,
    BeginGesture,
}

/// AppKit event subtype (`NSEventSubtypeMouseEvent` vs trackpad/other).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EventSubtype {
    #[default]
    Other,
    MouseEvent,
}

/// Input event snapshot matching `NSEvent` fields read in `VLCVoutView.m`.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewEvent {
    pub event_type: EventType,
    pub subtype: EventSubtype,
    pub modifier_flags: ModifierFlags,
    pub click_count: usize,
    pub location_in_window: Point,
    pub delta_x: f64,
    pub delta_y: f64,
    pub direction_inverted_from_device: bool,
    pub magnification: f64,
    pub key_code: u32,
    pub characters: String,
}

impl Default for ViewEvent {
    fn default() -> Self {
        Self {
            event_type: EventType::MouseMoved,
            subtype: EventSubtype::Other,
            modifier_flags: ModifierFlags::NONE,
            click_count: 1,
            location_in_window: Point::default(),
            delta_x: 0.0,
            delta_y: 0.0,
            direction_inverted_from_device: false,
            magnification: 0.0,
            key_code: 0,
            characters: String::new(),
        }
    }
}

/// Tracking area configuration (`NSTrackingArea`).
#[derive(Debug, Clone, PartialEq)]
pub struct TrackingArea {
    pub rect: Rect,
    pub mouse_moved: bool,
    pub active_always: bool,
}

/// Events reported to `vlc_window_t` by `VLCVoutView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VoutWindowEvent {
    Resized { width: u32, height: u32 },
    MousePressed(MouseButton),
    MouseReleased(MouseButton),
    MouseMoved { x: i32, y: i32 },
}

/// Pure-Rust representation of `vlc_window_t` event sink.
#[derive(Debug, Default)]
pub struct VoutWindow {
    events: Mutex<Vec<VoutWindowEvent>>,
}

impl VoutWindow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn report_size(&self, width: u32, height: u32) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(VoutWindowEvent::Resized { width, height });
        }
    }

    pub fn report_mouse_pressed(&self, button: MouseButton) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(VoutWindowEvent::MousePressed(button));
        }
    }

    pub fn report_mouse_released(&self, button: MouseButton) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(VoutWindowEvent::MouseReleased(button));
        }
    }

    pub fn report_mouse_moved(&self, x: i32, y: i32) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(VoutWindowEvent::MouseMoved { x, y });
        }
    }

    pub fn take_events(&self) -> Vec<VoutWindowEvent> {
        match self.events.lock() {
            Ok(mut guard) => std::mem::take(&mut *guard),
            Err(_) => Vec::new(),
        }
    }
}

/// Pure-Rust representation of `vout_thread_t` with explicit `Hold`/`Release` count
/// and VLC object variable state (`"viewpoint-changeable"`).
#[derive(Debug)]
pub struct VoutThread {
    ref_count: AtomicUsize,
    viewpoint_changeable: AtomicBool,
}

impl Default for VoutThread {
    fn default() -> Self {
        Self::new(false)
    }
}

impl VoutThread {
    pub fn new(viewpoint_changeable: bool) -> Self {
        Self {
            ref_count: AtomicUsize::new(1),
            viewpoint_changeable: AtomicBool::new(viewpoint_changeable),
        }
    }

    /// Mirrors `vout_Hold(p_vout)`.
    pub fn hold(&self) -> usize {
        self.ref_count.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Mirrors `vout_Release(p_vout)`, returning the remaining reference count.
    pub fn release(&self) -> usize {
        let prev = self.ref_count.load(Ordering::SeqCst);
        if prev == 0 {
            return 0;
        }
        self.ref_count.fetch_sub(1, Ordering::SeqCst) - 1
    }

    pub fn ref_count(&self) -> usize {
        self.ref_count.load(Ordering::SeqCst)
    }

    /// Mirrors `var_GetBool(p_vout, "viewpoint-changeable")`.
    pub fn get_bool_var(&self, name: &str) -> bool {
        match name {
            VAR_VIEWPOINT_CHANGEABLE => self.viewpoint_changeable.load(Ordering::SeqCst),
            _ => false,
        }
    }

    pub fn set_viewpoint_changeable(&self, changeable: bool) {
        self.viewpoint_changeable.store(changeable, Ordering::SeqCst);
    }
}

/// Locked scroll-wheel direction (`i_lastScrollWheelDirection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ScrollWheelDirection {
    HorizontalX = -1,
    #[default]
    None = 0,
    VerticalY = 1,
}

/// Result of `draw_rect`, matching black fallback fill before first frame render.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct DrawFillRect {
    pub rect: Rect,
    pub rgba: [f32; 4],
}

/// Outcome of `key_down` dispatch.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum KeyDispatchOutcome {
    HandledByHotkeys,
    ForwardedToSuper,
}

/// Host abstraction decoupling `VLCVoutView` from Cocoa/VLC singletons while
/// preserving every upstream interaction contract.
pub trait VoutViewHost {
    fn handle_video_output_key_down(
        &mut self,
        event: &ViewEvent,
        vout: Option<&VoutThread>,
    ) -> bool;
    fn perform_key_equivalent(&mut self, event: &ViewEvent) -> bool;
    fn toggle_fullscreen(&mut self);
    fn is_window_fullscreen(&self) -> bool;
    fn popup_vout_context_menu(&mut self, event: &ViewEvent);
    fn post_notification(&mut self, name: &str);
    fn set_intf_var(&mut self, name: &str, value: VlcValue);
    fn make_window_first_responder(&mut self, subview_id: &str);
    fn handle_pasteboard_as_play_queue_items(&mut self, pasteboard_items: &[String]) -> bool;
    fn msg_dbg(&mut self, message: &str);
}

/// Recording host implementation suitable for headless execution and unit tests.
#[derive(Debug, Default)]
pub struct RecordingVoutHost {
    pub accept_hotkeys: bool,
    pub accept_key_equivalents: bool,
    pub fullscreen: bool,
    pub toggle_fullscreen_calls: usize,
    pub context_menu_popups: usize,
    pub notifications: Vec<String>,
    pub intf_vars: Vec<(String, VlcValue)>,
    pub first_responder_subview: Option<String>,
    pub accepted_pasteboard_items: Vec<String>,
    pub debug_logs: Vec<String>,
}

impl VoutViewHost for RecordingVoutHost {
    fn handle_video_output_key_down(
        &mut self,
        _event: &ViewEvent,
        _vout: Option<&VoutThread>,
    ) -> bool {
        self.accept_hotkeys
    }

    fn perform_key_equivalent(&mut self, _event: &ViewEvent) -> bool {
        self.accept_key_equivalents
    }

    fn toggle_fullscreen(&mut self) {
        self.fullscreen = !self.fullscreen;
        self.toggle_fullscreen_calls += 1;
    }

    fn is_window_fullscreen(&self) -> bool {
        self.fullscreen
    }

    fn popup_vout_context_menu(&mut self, _event: &ViewEvent) {
        self.context_menu_popups += 1;
    }

    fn post_notification(&mut self, name: &str) {
        self.notifications.push(name.to_string());
    }

    fn set_intf_var(&mut self, name: &str, value: VlcValue) {
        self.intf_vars.push((name.to_string(), value));
    }

    fn make_window_first_responder(&mut self, subview_id: &str) {
        self.first_responder_subview = Some(subview_id.to_string());
    }

    fn handle_pasteboard_as_play_queue_items(&mut self, pasteboard_items: &[String]) -> bool {
        if pasteboard_items.is_empty() {
            return false;
        }
        self.accepted_pasteboard_items
            .extend(pasteboard_items.iter().cloned());
        true
    }

    fn msg_dbg(&mut self, message: &str) {
        self.debug_logs.push(message.to_string());
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
enum QueuedWindowTask {
    ReportSize { width: u32, height: u32 },
}

/// Pure-Rust port of `VLCVoutView` (`modules/gui/macosx/windows/video/VLCVoutView.m`).
#[derive(Debug)]
pub struct VlcVoutView {
    bounds: Rect,
    backing_scale: f64,
    drop_target_enabled: bool,

    scroll_timer_deadline: Option<VlcTick>,
    last_scroll_wheel_direction: ScrollWheelDirection,
    cumulated_x_scroll_value: f64,
    cumulated_y_scroll_value: f64,
    cumulated_magnification: f64,

    vout: Option<Arc<VoutThread>>,
    wnd: Arc<Mutex<Option<Arc<VoutWindow>>>>,
    event_queue_label: &'static str,
    event_queue: Mutex<VecDeque<QueuedWindowTask>>,
    tracking_area: Option<TrackingArea>,
}

impl Default for VlcVoutView {
    fn default() -> Self {
        Self::init_with_frame(Rect::default())
    }
}

impl VlcVoutView {
    /// Mirrors `-[VLCVoutView initWithFrame:]` + `-[VLCVoutView setup]`.
    pub fn init_with_frame(frame_rect: Rect) -> Self {
        Self {
            bounds: Rect::new(0.0, 0.0, frame_rect.size.width, frame_rect.size.height),
            backing_scale: 1.0,
            drop_target_enabled: true,
            scroll_timer_deadline: None,
            last_scroll_wheel_direction: ScrollWheelDirection::None,
            cumulated_x_scroll_value: 0.0,
            cumulated_y_scroll_value: 0.0,
            cumulated_magnification: 0.0,
            vout: None,
            wnd: Arc::new(Mutex::new(None)),
            event_queue_label: VOUT_EVENT_QUEUE_LABEL,
            event_queue: Mutex::new(VecDeque::new()),
            tracking_area: None,
        }
    }

    /// Mirrors `-[VLCVoutView awakeFromNib]` -> `setup`.
    pub fn setup(&mut self) {
        self.drop_target_enabled = true;
        self.last_scroll_wheel_direction = ScrollWheelDirection::None;
        self.cumulated_magnification = 0.0;
    }

    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    pub fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    pub fn backing_scale(&self) -> f64 {
        self.backing_scale
    }

    pub fn set_backing_scale(&mut self, scale: f64) -> VlcResult<()> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(VlcError::InvalidArg(
                "backing scale must be finite and positive".to_string(),
            ));
        }
        self.backing_scale = scale;
        Ok(())
    }

    pub fn event_queue_label(&self) -> &'static str {
        self.event_queue_label
    }

    pub fn is_drop_target_enabled(&self) -> bool {
        self.drop_target_enabled
    }

    pub fn tracking_area(&self) -> Option<&TrackingArea> {
        self.tracking_area.as_ref()
    }

    pub fn convert_rect_to_backing(&self, rect: Rect) -> Rect {
        rect.to_backing(self.backing_scale)
    }

    pub fn convert_point_to_backing(&self, point: Point) -> Point {
        Point::new(point.x * self.backing_scale, point.y * self.backing_scale)
    }

    /// Converts window-space point into view-local coordinates using view origin.
    pub fn convert_point_from_window(&self, location_in_window: Point) -> Point {
        Point::new(
            location_in_window.x - self.bounds.origin.x,
            location_in_window.y - self.bounds.origin.y,
        )
    }

    /// Mirrors `-[VLCVoutView layout]`: converts bounds to backing pixels and enqueues
    /// an async `vlc_window_ReportSize` task on `_eventQueue`.
    pub fn layout(&self) {
        let backing = self.convert_rect_to_backing(self.bounds);
        let width = backing.size.width.max(0.0).round() as u32;
        let height = backing.size.height.max(0.0).round() as u32;
        if let Ok(mut queue) = self.event_queue.lock() {
            queue.push_back(QueuedWindowTask::ReportSize { width, height });
        }
    }

    /// Drains pending tasks on `_eventQueue` serially, mirroring GCD serial execution
    /// with the upstream `if (self->_wnd == NULL) return;` guard.
    pub fn flush_event_queue(&self) -> usize {
        let mut drained = 0usize;
        loop {
            let task = match self.event_queue.lock() {
                Ok(mut queue) => queue.pop_front(),
                Err(_) => break,
            };
            let Some(task) = task else {
                break;
            };
            match task {
                QueuedWindowTask::ReportSize { width, height } => {
                    if let Ok(wnd_guard) = self.wnd.lock() {
                        if let Some(wnd) = wnd_guard.as_ref() {
                            wnd.report_size(width, height);
                        }
                    }
                }
            }
            drained += 1;
        }
        drained
    }

    /// Mirrors `-[VLCVoutView drawRect:]`: fills black area before first frame.
    pub fn draw_rect(&self, rect: Rect) -> DrawFillRect {
        DrawFillRect {
            rect,
            rgba: [0.0, 0.0, 0.0, 1.0],
        }
    }

    /// Mirrors `-[VLCVoutView keyDown:]`.
    pub fn key_down(
        &self,
        event: &ViewEvent,
        host: &mut impl VoutViewHost,
    ) -> KeyDispatchOutcome {
        if host.handle_video_output_key_down(event, self.vout.as_deref()) {
            KeyDispatchOutcome::HandledByHotkeys
        } else {
            KeyDispatchOutcome::ForwardedToSuper
        }
    }

    /// Mirrors `-[VLCVoutView performKeyEquivalent:]`.
    pub fn perform_key_equivalent(
        &self,
        event: &ViewEvent,
        host: &mut impl VoutViewHost,
    ) -> bool {
        host.perform_key_equivalent(event)
    }

    /// Mirrors `-[VLCVoutView updateTrackingAreas]`.
    pub fn update_tracking_areas(&mut self) {
        self.tracking_area = Some(TrackingArea {
            rect: self.bounds,
            mouse_moved: true,
            active_always: true,
        });
    }

    /// Mirrors `-[VLCVoutView mouseDown:]`.
    pub fn mouse_down(&self, event: &ViewEvent, host: &mut impl VoutViewHost) {
        if event.event_type == EventType::LeftMouseDown
            && !event.modifier_flags.contains(ModifierFlags::CONTROL)
        {
            if event.click_count == 1 {
                if let Ok(guard) = self.wnd.lock() {
                    if let Some(wnd) = guard.as_ref() {
                        wnd.report_mouse_pressed(MouseButton::Left);
                    }
                }
            } else if event.click_count == 2 {
                host.toggle_fullscreen();
            }
        } else if event.event_type == EventType::RightMouseDown
            || (event.event_type == EventType::LeftMouseDown
                && event.modifier_flags.contains(ModifierFlags::CONTROL))
        {
            host.popup_vout_context_menu(event);
        }
    }

    /// Mirrors `-[VLCVoutView mouseUp:]`.
    pub fn mouse_up(&self, event: &ViewEvent) {
        if event.event_type == EventType::LeftMouseUp {
            if let Ok(guard) = self.wnd.lock() {
                if let Some(wnd) = guard.as_ref() {
                    wnd.report_mouse_released(MouseButton::Left);
                }
            }
        }
    }

    /// Mirrors `-[VLCVoutView rightMouseDown:]`.
    pub fn right_mouse_down(&self, event: &ViewEvent, host: &mut impl VoutViewHost) {
        if event.event_type == EventType::RightMouseDown {
            host.popup_vout_context_menu(event);
        }
    }

    /// Mirrors `-[VLCVoutView rightMouseUp:]`.
    pub fn right_mouse_up(&self, event: &ViewEvent, host: &mut impl VoutViewHost) {
        if event.event_type == EventType::RightMouseUp {
            host.popup_vout_context_menu(event);
        }
    }

    /// Mirrors `-[VLCVoutView mouseMoved:]`.
    pub fn mouse_moved(&self, event: &ViewEvent, host: &mut impl VoutViewHost) {
        let point_in_view = self.convert_point_from_window(event.location_in_window);
        if self.bounds.contains_point(point_in_view) {
            host.post_notification(VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER);
            // Invert Y coordinates for VLC's top-left origin.
            let point_in_window = Point::new(
                point_in_view.x,
                self.bounds.size.height - point_in_view.y,
            );
            let point_in_backing = self.convert_point_to_backing(point_in_window);

            if let Ok(guard) = self.wnd.lock() {
                if let Some(wnd) = guard.as_ref() {
                    wnd.report_mouse_moved(
                        point_in_backing.x.round() as i32,
                        point_in_backing.y.round() as i32,
                    );
                }
            }
        }
    }

    /// Mirrors `-[VLCVoutView resetScrollWheelDirection]`.
    pub fn reset_scroll_wheel_direction(&mut self, host: &mut impl VoutViewHost) {
        self.last_scroll_wheel_direction = ScrollWheelDirection::None;
        self.cumulated_x_scroll_value = 0.0;
        self.cumulated_y_scroll_value = 0.0;
        self.scroll_timer_deadline = None;
        host.msg_dbg("Reset scrolling timer");
    }

    /// Advances the deterministic scroll-direction reset timer.
    pub fn tick_scroll_timer(&mut self, now: VlcTick, host: &mut impl VoutViewHost) -> bool {
        if let Some(deadline) = self.scroll_timer_deadline {
            if now >= deadline {
                self.reset_scroll_wheel_direction(host);
                return true;
            }
        }
        false
    }

    pub fn scroll_timer_deadline(&self) -> Option<VlcTick> {
        self.scroll_timer_deadline
    }

    pub fn last_scroll_wheel_direction(&self) -> ScrollWheelDirection {
        self.last_scroll_wheel_direction
    }

    /// Mirrors `-[VLCVoutView scrollWheel:]` with deterministic tick input `now`.
    pub fn scroll_wheel_at(
        &mut self,
        event: &ViewEvent,
        now: VlcTick,
        host: &mut impl VoutViewHost,
    ) {
        let mut delta_x = event.delta_x;
        let mut delta_y = event.delta_y;

        if event.direction_inverted_from_device {
            delta_x = -delta_x;
            delta_y = -delta_y;
        }

        let delta_x_abs = delta_x.abs();
        let delta_y_abs = delta_y.abs();

        // Mouse scroll wheels have lower sensitivity; emit at least one step per event.
        let is_mouse_scroll_wheel = event.subtype == EventSubtype::MouseEvent;
        if is_mouse_scroll_wheel && delta_y_abs < SCROLL_Y_THRESHOLD {
            delta_y = if delta_y > 0.0 {
                SCROLL_Y_THRESHOLD
            } else {
                -SCROLL_Y_THRESHOLD
            };
        }

        if is_mouse_scroll_wheel && delta_x_abs < SCROLL_X_THRESHOLD {
            delta_x = if delta_x > 0.0 {
                SCROLL_X_THRESHOLD
            } else {
                -SCROLL_X_THRESHOLD
            };
        }

        if delta_y_abs > SCROLL_DIRECTION_THRESHOLD {
            if self.last_scroll_wheel_direction == ScrollWheelDirection::HorizontalX {
                return;
            }
            self.last_scroll_wheel_direction = ScrollWheelDirection::VerticalY;

            self.cumulated_y_scroll_value += delta_y;
            let key = if self.cumulated_y_scroll_value < 0.0 {
                KEY_MOUSEWHEELDOWN
            } else {
                KEY_MOUSEWHEELUP
            };

            while self.cumulated_y_scroll_value.abs() >= SCROLL_Y_THRESHOLD {
                self.cumulated_y_scroll_value -= if self.cumulated_y_scroll_value > 0.0 {
                    SCROLL_Y_THRESHOLD
                } else {
                    -SCROLL_Y_THRESHOLD
                };
                host.set_intf_var(VAR_KEY_PRESSED, VlcValue::Int(key));
                host.msg_dbg("Scrolling in y direction");
            }
        } else if delta_x_abs > SCROLL_DIRECTION_THRESHOLD {
            if self.last_scroll_wheel_direction == ScrollWheelDirection::VerticalY {
                return;
            }
            self.last_scroll_wheel_direction = ScrollWheelDirection::HorizontalX;

            self.cumulated_x_scroll_value += delta_x;
            let key = if self.cumulated_x_scroll_value < 0.0 {
                KEY_MOUSEWHEELRIGHT
            } else {
                KEY_MOUSEWHEELLEFT
            };

            while self.cumulated_x_scroll_value.abs() >= SCROLL_X_THRESHOLD {
                self.cumulated_x_scroll_value -= if self.cumulated_x_scroll_value > 0.0 {
                    SCROLL_X_THRESHOLD
                } else {
                    -SCROLL_X_THRESHOLD
                };
                host.set_intf_var(VAR_KEY_PRESSED, VlcValue::Int(key));
                host.msg_dbg("Scrolling in x direction");
            }
        }

        self.scroll_timer_deadline = Some(now.saturating_add(SCROLL_RESET_TIMEOUT_TICKS));
    }

    /// Mirrors `-[VLCVoutView setVoutWindow:]`.
    pub fn set_vout_window(&self, wnd: Option<Arc<VoutWindow>>) {
        if let Ok(mut guard) = self.wnd.lock() {
            *guard = wnd;
        }
    }

    /// Mirrors `-[VLCVoutView voutWindow]`.
    pub fn vout_window(&self) -> Option<Arc<VoutWindow>> {
        self.wnd.lock().ok().and_then(|guard| guard.clone())
    }

    /// Mirrors `-[VLCVoutView setVoutThread:]` (enforcing `assert(p_vout == NULL)`).
    pub fn set_vout_thread(&mut self, vout_thread: Arc<VoutThread>) -> VlcResult<()> {
        if self.vout.is_some() {
            return Err(VlcError::InvalidArg(
                "vout thread is already attached; call release_vout_thread first".to_string(),
            ));
        }
        vout_thread.hold();
        self.vout = Some(vout_thread);
        Ok(())
    }

    /// Mirrors `-[VLCVoutView voutThread]` (calls `vout_Hold` when present).
    pub fn vout_thread(&self) -> Option<Arc<VoutThread>> {
        self.vout.as_ref().map(|vout| {
            vout.hold();
            Arc::clone(vout)
        })
    }

    /// Mirrors `-[VLCVoutView releaseVoutThread]`.
    pub fn release_vout_thread(&mut self) {
        if let Some(vout) = self.vout.take() {
            vout.release();
        }
    }

    /// Mirrors `-[VLCVoutView mouseDownCanMoveWindow]`.
    pub fn mouse_down_can_move_window(&self) -> bool {
        if let Some(vout) = self.vout.as_ref() {
            let vrnav_can_change = vout.get_bool_var(VAR_VIEWPOINT_CHANGEABLE);
            return !vrnav_can_change;
        }
        true
    }

    /// Mirrors `-[VLCVoutView acceptsFirstResponder]`.
    pub fn accepts_first_responder(&self) -> bool {
        true
    }

    /// Mirrors `-[VLCVoutView becomeFirstResponder]`.
    pub fn become_first_responder(&self) -> bool {
        true
    }

    /// Mirrors `-[VLCVoutView resignFirstResponder]`.
    pub fn resign_first_responder(&self) -> bool {
        true
    }

    /// Mirrors `-[VLCVoutView didAddSubview:]`.
    pub fn did_add_subview(&self, subview_id: &str, host: &mut impl VoutViewHost) {
        host.make_window_first_responder(subview_id);
    }

    /// Mirrors `-[VLCVoutView magnifyWithEvent:]`.
    pub fn magnify_with_event(&mut self, event: &ViewEvent, host: &mut impl VoutViewHost) {
        self.cumulated_magnification += event.magnification;
        let is_fullscreen = host.is_window_fullscreen();

        if (self.cumulated_magnification > MAGNIFICATION_THRESHOLD && !is_fullscreen)
            || (self.cumulated_magnification < -MAGNIFICATION_THRESHOLD && is_fullscreen)
        {
            self.cumulated_magnification = 0.0;
            host.toggle_fullscreen();
        }
    }

    /// Mirrors `-[VLCVoutView beginGestureWithEvent:]`.
    pub fn begin_gesture_with_event(&mut self, _event: &ViewEvent) {
        self.cumulated_magnification = 0.0;
    }

    pub fn cumulated_magnification(&self) -> f64 {
        self.cumulated_magnification
    }

    /// Mirrors `-[VLCVoutView handlePasteBoardFromDragSession:]`.
    pub fn handle_pasteboard_from_drag_session(
        &self,
        pasteboard_items: &[String],
        host: &mut impl VoutViewHost,
    ) -> bool {
        host.handle_pasteboard_as_play_queue_items(pasteboard_items)
    }
}

impl Drop for VlcVoutView {
    /// Mirrors `-[VLCVoutView dealloc]`.
    fn drop(&mut self) {
        if let Ok(mut guard) = self.wnd.lock() {
            *guard = None;
        }
        self.release_vout_thread();
        self.drop_target_enabled = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_event_queue_and_mouse_moved_y_inversion() {
        let mut view = VlcVoutView::init_with_frame(Rect::new(10.0, 20.0, 640.0, 360.0));
        view.set_backing_scale(2.0).unwrap();
        let wnd = Arc::new(VoutWindow::new());
        view.set_vout_window(Some(Arc::clone(&wnd)));

        view.layout();
        assert_eq!(view.flush_event_queue(), 1);

        let mut host = RecordingVoutHost::default();
        // Inside bounds: (100, 90) -> inverted Y = 360 - 90 = 270 -> *2.0 backing = (200, 540)
        view.mouse_moved(
            &ViewEvent {
                event_type: EventType::MouseMoved,
                location_in_window: Point::new(100.0, 90.0),
                ..Default::default()
            },
            &mut host,
        );
        // Outside bounds: should not notify or report mouse move.
        view.mouse_moved(
            &ViewEvent {
                event_type: EventType::MouseMoved,
                location_in_window: Point::new(700.0, 90.0),
                ..Default::default()
            },
            &mut host,
        );

        assert_eq!(
            host.notifications,
            vec![VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER.to_string()]
        );
        assert_eq!(
            wnd.take_events(),
            vec![
                VoutWindowEvent::Resized {
                    width: 1280,
                    height: 720,
                },
                VoutWindowEvent::MouseMoved { x: 200, y: 540 },
            ]
        );

        // If window is detached before flush_event_queue, queued resize is skipped safely.
        view.layout();
        view.set_vout_window(None);
        assert_eq!(view.flush_event_queue(), 1);
        assert!(wnd.take_events().is_empty());
    }

    #[test]
    fn mouse_clicks_double_click_and_context_menu() {
        let view = VlcVoutView::init_with_frame(Rect::new(0.0, 0.0, 800.0, 600.0));
        let wnd = Arc::new(VoutWindow::new());
        view.set_vout_window(Some(Arc::clone(&wnd)));
        let mut host = RecordingVoutHost::default();

        // Single left click -> press + release
        view.mouse_down(
            &ViewEvent {
                event_type: EventType::LeftMouseDown,
                click_count: 1,
                ..Default::default()
            },
            &mut host,
        );
        view.mouse_up(&ViewEvent {
            event_type: EventType::LeftMouseUp,
            ..Default::default()
        });

        // Double left click -> toggle fullscreen
        view.mouse_down(
            &ViewEvent {
                event_type: EventType::LeftMouseDown,
                click_count: 2,
                ..Default::default()
            },
            &mut host,
        );

        // Ctrl+Left click and Right click -> context menu
        view.mouse_down(
            &ViewEvent {
                event_type: EventType::LeftMouseDown,
                modifier_flags: ModifierFlags::CONTROL,
                ..Default::default()
            },
            &mut host,
        );
        view.right_mouse_down(
            &ViewEvent {
                event_type: EventType::RightMouseDown,
                ..Default::default()
            },
            &mut host,
        );

        assert_eq!(
            wnd.take_events(),
            vec![
                VoutWindowEvent::MousePressed(MouseButton::Left),
                VoutWindowEvent::MouseReleased(MouseButton::Left),
            ]
        );
        assert!(host.fullscreen);
        assert_eq!(host.toggle_fullscreen_calls, 1);
        assert_eq!(host.context_menu_popups, 2);
    }

    #[test]
    fn scroll_wheel_direction_lock_clamping_and_timer_reset() {
        let mut view = VlcVoutView::init_with_frame(Rect::new(0.0, 0.0, 320.0, 240.0));
        let mut host = RecordingVoutHost::default();
        let t0 = VLC_TICK_0;

        // Small mouse wheel vertical delta gets clamped to +1.0, locking direction to Y.
        view.scroll_wheel_at(
            &ViewEvent {
                event_type: EventType::ScrollWheel,
                subtype: EventSubtype::MouseEvent,
                delta_y: 0.2,
                ..Default::default()
            },
            t0,
            &mut host,
        );
        // Horizontal delta while locked to Y is ignored.
        view.scroll_wheel_at(
            &ViewEvent {
                event_type: EventType::ScrollWheel,
                subtype: EventSubtype::MouseEvent,
                delta_x: 1.5,
                ..Default::default()
            },
            t0 + vlc_tick_from_ms(100),
            &mut host,
        );

        assert_eq!(
            view.last_scroll_wheel_direction(),
            ScrollWheelDirection::VerticalY
        );
        assert_eq!(
            host.intf_vars,
            vec![(
                VAR_KEY_PRESSED.to_string(),
                VlcValue::Int(KEY_MOUSEWHEELUP)
            )]
        );

        // Timer fires at 400ms, resetting scroll lock; inverted horizontal scroll emits twice.
        assert!(!view.tick_scroll_timer(t0 + vlc_tick_from_ms(399), &mut host));
        assert!(view.tick_scroll_timer(t0 + vlc_tick_from_ms(400), &mut host));
        assert_eq!(
            view.last_scroll_wheel_direction(),
            ScrollWheelDirection::None
        );

        host.intf_vars.clear();
        view.scroll_wheel_at(
            &ViewEvent {
                event_type: EventType::ScrollWheel,
                subtype: EventSubtype::Other,
                delta_x: 1.7,
                direction_inverted_from_device: true,
                ..Default::default()
            },
            t0 + vlc_tick_from_ms(500),
            &mut host,
        );
        assert_eq!(
            view.last_scroll_wheel_direction(),
            ScrollWheelDirection::HorizontalX
        );
        assert_eq!(
            host.intf_vars,
            vec![
                (
                    VAR_KEY_PRESSED.to_string(),
                    VlcValue::Int(KEY_MOUSEWHEELRIGHT)
                ),
                (
                    VAR_KEY_PRESSED.to_string(),
                    VlcValue::Int(KEY_MOUSEWHEELRIGHT)
                ),
            ]
        );
    }

    #[test]
    fn magnification_gesture_thresholds_toggle_fullscreen() {
        let mut view = VlcVoutView::init_with_frame(Rect::new(0.0, 0.0, 400.0, 300.0));
        let mut host = RecordingVoutHost::default();

        view.begin_gesture_with_event(&ViewEvent {
            event_type: EventType::BeginGesture,
            ..Default::default()
        });
        view.magnify_with_event(
            &ViewEvent {
                event_type: EventType::Magnify,
                magnification: 0.2,
                ..Default::default()
            },
            &mut host,
        );
        assert!(!host.fullscreen);

        view.magnify_with_event(
            &ViewEvent {
                event_type: EventType::Magnify,
                magnification: 0.15,
                ..Default::default()
            },
            &mut host,
        );
        assert!(host.fullscreen);
        assert_eq!(view.cumulated_magnification(), 0.0);

        view.magnify_with_event(
            &ViewEvent {
                event_type: EventType::Magnify,
                magnification: -0.35,
                ..Default::default()
            },
            &mut host,
        );
        assert!(!host.fullscreen);
        assert_eq!(host.toggle_fullscreen_calls, 2);
    }

    #[test]
    fn vout_thread_refcount_vr_drag_policy_hotkeys_and_drop() {
        let mut view = VlcVoutView::init_with_frame(Rect::new(0.0, 0.0, 300.0, 200.0));
        let mut host = RecordingVoutHost {
            accept_hotkeys: false,
            accept_key_equivalents: true,
            ..Default::default()
        };

        assert!(view.mouse_down_can_move_window());
        assert!(view.accepts_first_responder());
        assert!(view.become_first_responder());
        assert!(view.resign_first_responder());

        let vout = Arc::new(VoutThread::new(true));
        assert_eq!(vout.ref_count(), 1);
        view.set_vout_thread(Arc::clone(&vout)).unwrap();
        assert_eq!(vout.ref_count(), 2);
        assert!(view.set_vout_thread(Arc::clone(&vout)).is_err());

        // viewpoint-changeable = true prevents dragging window by mouseDown.
        assert!(!view.mouse_down_can_move_window());
        vout.set_viewpoint_changeable(false);
        assert!(view.mouse_down_can_move_window());

        let held = view.vout_thread().unwrap();
        assert_eq!(vout.ref_count(), 3);
        held.release();
        assert_eq!(vout.ref_count(), 2);

        view.update_tracking_areas();
        assert_eq!(
            view.tracking_area(),
            Some(&TrackingArea {
                rect: Rect::new(0.0, 0.0, 300.0, 200.0),
                mouse_moved: true,
                active_always: true,
            })
        );

        let key_evt = ViewEvent {
            event_type: EventType::KeyDown,
            key_code: 49,
            characters: " ".to_string(),
            ..Default::default()
        };
        assert_eq!(
            view.key_down(&key_evt, &mut host),
            KeyDispatchOutcome::ForwardedToSuper
        );
        host.accept_hotkeys = true;
        assert_eq!(
            view.key_down(&key_evt, &mut host),
            KeyDispatchOutcome::HandledByHotkeys
        );
        assert!(view.perform_key_equivalent(&key_evt, &mut host));

        view.did_add_subview("gl_layer", &mut host);
        assert_eq!(host.first_responder_subview.as_deref(), Some("gl_layer"));

        assert!(view.handle_pasteboard_from_drag_session(&["file:///tmp/movie.mkv".into()], &mut host));
        assert_eq!(
            host.accepted_pasteboard_items,
            vec!["file:///tmp/movie.mkv".to_string()]
        );

        let fill = view.draw_rect(Rect::new(0.0, 0.0, 300.0, 200.0));
        assert_eq!(fill.rgba, [0.0, 0.0, 0.0, 1.0]);

        drop(view);
        assert_eq!(vout.ref_count(), 1);
    }
}
