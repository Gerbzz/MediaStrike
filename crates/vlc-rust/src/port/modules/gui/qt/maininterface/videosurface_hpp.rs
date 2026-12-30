//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/videosurface.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/videosurface.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (GNU General Public License, version 2 or later)
//!
//! Defines [`VideoSurfaceProvider`] (bridge between Qt/QML surface state and VLC's
//! `vlc_window_t` video output window) and [`VideoSurface`] (the QML `ViewBlockingRectangle`
//! item tracking surface geometry, device-pixel ratio, cursor shape, hover/mouse/wheel/key
//! input, and scene-graph synchronization state).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, Weak};

#[allow(unused_imports)]
use crate::prelude::*;

/// VLC mouse button constant: unrecognized / unmapped button.
pub const VLC_MOUSE_BUTTON_NONE: i32 = -1;
/// VLC mouse button constant: left button (`MOUSE_BUTTON_LEFT`).
pub const VLC_MOUSE_BUTTON_LEFT: i32 = 0;
/// VLC mouse button constant: middle/center button (`MOUSE_BUTTON_CENTER`).
pub const VLC_MOUSE_BUTTON_CENTER: i32 = 1;
/// VLC mouse button constant: right button (`MOUSE_BUTTON_RIGHT`).
pub const VLC_MOUSE_BUTTON_RIGHT: i32 = 2;
/// VLC mouse button constant: wheel up (`MOUSE_BUTTON_WHEEL_UP`).
pub const VLC_MOUSE_BUTTON_WHEEL_UP: i32 = 3;
/// VLC mouse button constant: wheel down (`MOUSE_BUTTON_WHEEL_DOWN`).
pub const VLC_MOUSE_BUTTON_WHEEL_DOWN: i32 = 4;
/// VLC mouse button constant: wheel left (`MOUSE_BUTTON_WHEEL_LEFT`).
pub const VLC_MOUSE_BUTTON_WHEEL_LEFT: i32 = 5;
/// VLC mouse button constant: wheel right (`MOUSE_BUTTON_WHEEL_RIGHT`).
pub const VLC_MOUSE_BUTTON_WHEEL_RIGHT: i32 = 6;

/// Standard Qt wheel delta per discrete notch (15 degrees * 8 = 120 eighths of a degree).
pub const QT_WHEEL_STEP: i32 = 120;

/// Safe handle mirroring `vlc_window_t*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcWindowHandle(pub u64);

impl VlcWindowHandle {
    /// Creates a new non-zero window handle.
    pub fn new(id: u64) -> VlcResult<Self> {
        if id == 0 {
            return Err(VlcError::InvalidArg("vlc_window_t handle cannot be 0".into()));
        }
        Ok(Self(id))
    }
}

/// Safe handle mirroring `MainCtx*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MainCtxHandle(pub u64);

/// 2D floating-point size mirroring `QSizeF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SurfaceSizeF {
    pub width: f64,
    pub height: f64,
}

impl SurfaceSizeF {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    pub fn is_valid(self) -> bool {
        self.width >= 0.0 && self.height >= 0.0 && self.width.is_finite() && self.height.is_finite()
    }
}

/// 2D floating-point point mirroring `QPointF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SurfacePointF {
    pub x: f64,
    pub y: f64,
}

impl SurfacePointF {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Sentinel invalid render position `{-1., -1.}` used by `VideoSurface::invalidatePosition()`.
    pub const fn invalid() -> Self {
        Self { x: -1.0, y: -1.0 }
    }

    pub fn is_invalid_sentinel(self) -> bool {
        self.x == -1.0 && self.y == -1.0
    }
}

/// Optional surface geometry/DPR update payload emitted via `surfacePropertiesChanged`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SurfacePropertiesUpdate {
    pub size: Option<SurfaceSizeF>,
    pub position: Option<SurfacePointF>,
    pub scale: Option<f64>,
}

impl SurfacePropertiesUpdate {
    pub fn is_empty(&self) -> bool {
        self.size.is_none() && self.position.is_none() && self.scale.is_none()
    }
}

/// Qt mouse button enum mirroring `Qt::MouseButton`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtMouseButton {
    #[default]
    NoButton,
    LeftButton,
    RightButton,
    MiddleButton,
    BackButton,
    ForwardButton,
    Other(u32),
}

/// Bitmask mirroring `Qt::KeyboardModifiers`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct KeyboardModifiers(pub u32);

impl KeyboardModifiers {
    pub const NONE: Self = Self(0);
    pub const SHIFT: Self = Self(0x0200_0000);
    pub const CONTROL: Self = Self(0x0400_0000);
    pub const ALT: Self = Self(0x0800_0000);
    pub const META: Self = Self(0x1000_0000);
    pub const KEYPAD: Self = Self(0x2000_0000);
    pub const GROUP_SWITCH: Self = Self(0x4000_0000);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Cursor shapes mirroring `Qt::CursorShape`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CursorShape {
    #[default]
    ArrowCursor,
    UpArrowCursor,
    CrossCursor,
    WaitCursor,
    IBeamCursor,
    SizeVerCursor,
    SizeHorCursor,
    SizeBDiagCursor,
    SizeFDiagCursor,
    SizeAllCursor,
    BlankCursor,
    SplitVCursor,
    SplitHCursor,
    PointingHandCursor,
    ForbiddenCursor,
    OpenHandCursor,
    ClosedHandCursor,
    WhatsThisCursor,
    BusyCursor,
}

/// Scene-graph / QQuickItem lifecycle notification mirroring `QQuickItem::ItemChange`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum ItemChange {
    ItemDevicePixelRatioHasChanged(f64),
    ItemVisibleHasChanged(bool),
    ItemEnabledHasChanged(bool),
    ItemSceneHasChanged,
}

/// Accumulates high-resolution wheel deltas and emits discrete VLC wheel button events,
/// mirroring `WheelToVLCConverter` from `util/vlchotkeyconverter.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WheelToVlcConverter {
    accum_x: i32,
    accum_y: i32,
}

impl WheelToVlcConverter {
    pub const fn new() -> Self {
        Self {
            accum_x: 0,
            accum_y: 0,
        }
    }

    pub fn reset(&mut self) {
        self.accum_x = 0;
        self.accum_y = 0;
    }

    /// Accumulates `(delta_x, delta_y)` in eighths of a degree and returns the sequence of
    /// VLC mouse wheel button codes produced for each full `QT_WHEEL_STEP` (`120`) crossed.
    pub fn convert(&mut self, delta_x: i32, delta_y: i32) -> Vec<i32> {
        let mut buttons = Vec::new();

        self.accum_y = self.accum_y.saturating_add(delta_y);
        while self.accum_y >= QT_WHEEL_STEP {
            self.accum_y -= QT_WHEEL_STEP;
            buttons.push(VLC_MOUSE_BUTTON_WHEEL_UP);
        }
        while self.accum_y <= -QT_WHEEL_STEP {
            self.accum_y += QT_WHEEL_STEP;
            buttons.push(VLC_MOUSE_BUTTON_WHEEL_DOWN);
        }

        self.accum_x = self.accum_x.saturating_add(delta_x);
        while self.accum_x >= QT_WHEEL_STEP {
            self.accum_x -= QT_WHEEL_STEP;
            buttons.push(VLC_MOUSE_BUTTON_WHEEL_LEFT);
        }
        while self.accum_x <= -QT_WHEEL_STEP {
            self.accum_x += QT_WHEEL_STEP;
            buttons.push(VLC_MOUSE_BUTTON_WHEEL_RIGHT);
        }

        buttons
    }
}

/// Signals emitted by [`VideoSurfaceProvider`].
#[derive(Debug, Clone, PartialEq)]
pub enum ProviderSignal {
    CtxChanged(Option<MainCtxHandle>),
    VideoEnabledChanged(bool),
    HasVideoEmbedChanged(bool),
    SurfacePropertiesChanged(SurfacePropertiesUpdate),
}

/// Input / lifecycle events delivered to [`VideoSurfaceProvider`] slots.
#[derive(Debug, Clone, PartialEq)]
pub enum ProviderInputEvent {
    WindowClosed,
    MousePressed(i32),
    MouseReleased(i32),
    MouseDoubleClick(i32),
    MouseMoved { x: f32, y: f32 },
    MouseWheeled(i32),
    KeyPressed {
        key: i32,
        modifiers: KeyboardModifiers,
    },
    SurfacePropertiesChanged(SurfacePropertiesUpdate),
}

/// Pure-Rust port of `VideoSurfaceProvider` (`modules/gui/qt/maininterface/videosurface.hpp`).
#[derive(Debug)]
pub struct VideoSurfaceProvider {
    video_surface: Option<Weak<Mutex<VideoSurface>>>,
    vout_window: Option<VlcWindowHandle>,
    video_embed: bool,
    threaded_surface_updates: bool,
    signals: VecDeque<ProviderSignal>,
    forwarded_events: VecDeque<ProviderInputEvent>,
    last_surface_properties: SurfacePropertiesUpdate,
}

impl Default for VideoSurfaceProvider {
    fn default() -> Self {
        Self::new(false)
    }
}

impl VideoSurfaceProvider {
    /// Constructs a new `VideoSurfaceProvider`.
    pub fn new(threaded_surface_updates: bool) -> Self {
        Self {
            video_surface: None,
            vout_window: None,
            video_embed: false,
            threaded_surface_updates,
            signals: VecDeque::new(),
            forwarded_events: VecDeque::new(),
            last_surface_properties: SurfacePropertiesUpdate::default(),
        }
    }

    /// Enables video surface output for `vout_window` (`enable(vlc_window_t* voutWindow)`).
    pub fn enable(&mut self, vout_window: VlcWindowHandle) -> VlcResult<()> {
        if vout_window.0 == 0 {
            return Err(VlcError::InvalidArg("vout_window handle must be non-zero".into()));
        }
        let was_enabled = self.is_enabled();
        self.vout_window = Some(vout_window);
        if !was_enabled {
            self.signals.push_back(ProviderSignal::VideoEnabledChanged(true));
        }
        Ok(())
    }

    /// Disables the active `vlc_window_t` binding (`disable()`).
    pub fn disable(&mut self) {
        let was_enabled = self.is_enabled();
        self.vout_window = None;
        if was_enabled {
            self.signals.push_back(ProviderSignal::VideoEnabledChanged(false));
        }
        if self.video_embed {
            self.set_video_embed(false);
        }
    }

    /// Returns whether a `vlc_window_t` is currently enabled (`isEnabled()`).
    pub fn is_enabled(&self) -> bool {
        self.vout_window.is_some()
    }

    /// Returns the bound `vlc_window_t` handle, if enabled.
    pub fn vout_window(&self) -> Option<VlcWindowHandle> {
        self.vout_window
    }

    /// Sets whether video is embedded in the UI (`setVideoEmbed(bool)`).
    pub fn set_video_embed(&mut self, embed: bool) {
        if self.video_embed != embed {
            self.video_embed = embed;
            self.signals.push_back(ProviderSignal::HasVideoEmbedChanged(embed));
        }
    }

    /// Returns whether video embedding is active (`hasVideoEmbed()`).
    pub fn has_video_embed(&self) -> bool {
        self.video_embed
    }

    /// Returns a strong reference to the attached [`VideoSurface`], if still alive (`videoSurface()`).
    pub fn video_surface(&self) -> Option<Arc<Mutex<VideoSurface>>> {
        self.video_surface.as_ref().and_then(Weak::upgrade)
    }

    /// Attaches or clears the associated [`VideoSurface`] (`setVideoSurface(...)`).
    pub fn set_video_surface(&mut self, video_surface: Option<&Arc<Mutex<VideoSurface>>>) {
        self.video_surface = video_surface.map(Arc::downgrade);
    }

    /// Returns whether threaded scene-graph surface updates are supported (`supportsThreadedSurfaceUpdates()`).
    pub fn supports_threaded_surface_updates(&self) -> bool {
        self.threaded_surface_updates
    }

    /// Emits `ctxChanged(MainCtx*)`.
    pub fn emit_ctx_changed(&mut self, ctx: Option<MainCtxHandle>) {
        self.signals.push_back(ProviderSignal::CtxChanged(ctx));
    }

    /// Slot `onWindowClosed()`.
    pub fn on_window_closed(&mut self) {
        self.forwarded_events.push_back(ProviderInputEvent::WindowClosed);
        self.disable();
    }

    /// Slot `onMousePressed(int vlcButton)`.
    pub fn on_mouse_pressed(&mut self, vlc_button: i32) {
        if self.is_enabled() {
            self.forwarded_events
                .push_back(ProviderInputEvent::MousePressed(vlc_button));
        }
    }

    /// Slot `onMouseReleased(int vlcButton)`.
    pub fn on_mouse_released(&mut self, vlc_button: i32) {
        if self.is_enabled() {
            self.forwarded_events
                .push_back(ProviderInputEvent::MouseReleased(vlc_button));
        }
    }

    /// Slot `onMouseDoubleClick(int vlcButton)`.
    pub fn on_mouse_double_click(&mut self, vlc_button: i32) {
        if self.is_enabled() {
            self.forwarded_events
                .push_back(ProviderInputEvent::MouseDoubleClick(vlc_button));
        }
    }

    /// Slot `onMouseMoved(float x, float y)`.
    pub fn on_mouse_moved(&mut self, x: f32, y: f32) {
        if self.is_enabled() {
            self.forwarded_events
                .push_back(ProviderInputEvent::MouseMoved { x, y });
        }
    }

    /// Slot `onMouseWheeled(int vlcButton)`.
    pub fn on_mouse_wheeled(&mut self, vlc_button: i32) {
        if self.is_enabled() {
            self.forwarded_events
                .push_back(ProviderInputEvent::MouseWheeled(vlc_button));
        }
    }

    /// Slot `onKeyPressed(int key, Qt::KeyboardModifiers modifiers)`.
    pub fn on_key_pressed(&mut self, key: i32, modifiers: KeyboardModifiers) {
        if self.is_enabled() {
            self.forwarded_events
                .push_back(ProviderInputEvent::KeyPressed { key, modifiers });
        }
    }

    /// Slot `onSurfacePropertiesChanged(...)`.
    pub fn on_surface_properties_changed(
        &mut self,
        size: Option<SurfaceSizeF>,
        position: Option<SurfacePointF>,
        scale: Option<f64>,
    ) {
        let update = SurfacePropertiesUpdate {
            size,
            position,
            scale,
        };
        if let Some(s) = size {
            self.last_surface_properties.size = Some(s);
        }
        if let Some(p) = position {
            self.last_surface_properties.position = Some(p);
        }
        if let Some(sc) = scale {
            self.last_surface_properties.scale = Some(sc);
        }
        self.signals
            .push_back(ProviderSignal::SurfacePropertiesChanged(update.clone()));
        self.forwarded_events
            .push_back(ProviderInputEvent::SurfacePropertiesChanged(update));
    }

    /// Returns the most recently observed surface property values.
    pub fn last_surface_properties(&self) -> &SurfacePropertiesUpdate {
        &self.last_surface_properties
    }

    /// Drains pending emitted signals for inspection or dispatch.
    pub fn drain_signals(&mut self) -> Vec<ProviderSignal> {
        self.signals.drain(..).collect()
    }

    /// Drains pending forwarded slot events for inspection or window dispatch.
    pub fn drain_forwarded_events(&mut self) -> Vec<ProviderInputEvent> {
        self.forwarded_events.drain(..).collect()
    }
}

/// Signals emitted by [`VideoSurface`].
#[derive(Debug, Clone, PartialEq)]
pub enum SurfaceSignal {
    SurfacePropertiesChanged(SurfacePropertiesUpdate),
    MousePressed(i32),
    MouseReleased(i32),
    MouseDblClicked(i32),
    MouseMoved { x: f32, y: f32 },
    KeyPressed {
        key: i32,
        modifiers: KeyboardModifiers,
    },
    HoveredChanged(bool),
    VideoSurfaceProviderChanged,
}

/// Pure-Rust port of `VideoSurface` (`modules/gui/qt/maininterface/videosurface.hpp`).
#[derive(Debug)]
pub struct VideoSurface {
    cursor_shape: Option<CursorShape>,
    hovered: bool,
    old_hover_pos: SurfacePointF,
    wheel_event_converter: WheelToVlcConverter,
    provider: Option<Arc<Mutex<VideoSurfaceProvider>>>,
    synch_connected: bool,
    dpr_changed: bool,
    video_enabled_changed: bool,
    old_render_size: SurfaceSizeF,
    old_render_position: SurfacePointF,
    dpr: f64,
    dpr_dirty: bool,
    all_dirty: bool,
    pending_render_size: SurfaceSizeF,
    pending_render_position: SurfacePointF,
    signals: VecDeque<SurfaceSignal>,
}

impl Default for VideoSurface {
    fn default() -> Self {
        Self::new()
    }
}

impl VideoSurface {
    /// Constructs a new `VideoSurface` with default initial state matching `videosurface.hpp`.
    pub fn new() -> Self {
        Self {
            cursor_shape: None,
            hovered: false,
            old_hover_pos: SurfacePointF::default(),
            wheel_event_converter: WheelToVlcConverter::new(),
            provider: None,
            synch_connected: false,
            dpr_changed: false,
            video_enabled_changed: false,
            old_render_size: SurfaceSizeF::default(),
            old_render_position: SurfacePointF::invalid(),
            dpr: 1.0,
            dpr_dirty: false,
            all_dirty: false,
            pending_render_size: SurfaceSizeF::default(),
            pending_render_position: SurfacePointF::invalid(),
            signals: VecDeque::new(),
        }
    }

    /// Returns the currently attached [`VideoSurfaceProvider`] (`videoSurfaceProvider()`).
    pub fn video_surface_provider(&self) -> Option<Arc<Mutex<VideoSurfaceProvider>>> {
        self.provider.as_ref().map(Arc::clone)
    }

    /// Sets the [`VideoSurfaceProvider`] (`setVideoSurfaceProvider(...)`), emitting
    /// `videoSurfaceProviderChanged` when the provider reference changes.
    pub fn set_video_surface_provider(
        &mut self,
        new_provider: Option<Arc<Mutex<VideoSurfaceProvider>>>,
    ) {
        let same = match (&self.provider, &new_provider) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if same {
            return;
        }
        self.provider = new_provider;
        self.video_enabled_changed = true;
        self.all_dirty = true;
        self.invalidate_position();
        self.signals.push_back(SurfaceSignal::VideoSurfaceProviderChanged);
    }

    /// Marks the cached render position invalid (`invalidatePosition()` -> `{-1., -1.}`).
    /// Only intended to be called during scene graph synchronization.
    pub fn invalidate_position(&mut self) {
        self.old_render_position = SurfacePointF::invalid();
    }

    /// Returns whether the pointer is currently hovering over the surface (`hovered()`).
    pub fn hovered(&self) -> bool {
        self.hovered
    }

    /// Marks that provider video-enabled state changed, forcing full synchronization.
    pub fn mark_video_enabled_changed(&mut self) {
        self.video_enabled_changed = true;
        self.all_dirty = true;
    }

    /// Returns whether scene-graph synchronization connection is active.
    pub fn is_synch_connected(&self) -> bool {
        self.synch_connected
    }

    /// Sets whether the scene-graph synchronization signal is connected.
    pub fn set_synch_connected(&mut self, connected: bool) {
        self.synch_connected = connected;
    }

    /// Maps `Qt::MouseButton` to VLC's mouse button integer constant (`qtMouseButton2VLC`).
    pub fn qt_mouse_button_to_vlc(qt_button: QtMouseButton) -> i32 {
        match qt_button {
            QtMouseButton::LeftButton => VLC_MOUSE_BUTTON_LEFT,
            QtMouseButton::MiddleButton => VLC_MOUSE_BUTTON_CENTER,
            QtMouseButton::RightButton => VLC_MOUSE_BUTTON_RIGHT,
            _ => VLC_MOUSE_BUTTON_NONE,
        }
    }

    /// Handles `mousePressEvent(QMouseEvent*)`.
    pub fn mouse_press_event(&mut self, button: QtMouseButton) {
        let vlc_button = Self::qt_mouse_button_to_vlc(button);
        if vlc_button != VLC_MOUSE_BUTTON_NONE {
            self.signals.push_back(SurfaceSignal::MousePressed(vlc_button));
            if let Some(provider) = &self.provider {
                if let Ok(mut guard) = provider.lock() {
                    guard.on_mouse_pressed(vlc_button);
                }
            }
        }
    }

    /// Handles `mouseReleaseEvent(QMouseEvent*)`.
    pub fn mouse_release_event(&mut self, button: QtMouseButton) {
        let vlc_button = Self::qt_mouse_button_to_vlc(button);
        if vlc_button != VLC_MOUSE_BUTTON_NONE {
            self.signals.push_back(SurfaceSignal::MouseReleased(vlc_button));
            if let Some(provider) = &self.provider {
                if let Ok(mut guard) = provider.lock() {
                    guard.on_mouse_released(vlc_button);
                }
            }
        }
    }

    /// Handles `mouseMoveEvent(QMouseEvent*)`.
    pub fn mouse_move_event(&mut self, pos: SurfacePointF) {
        let x = (pos.x * self.dpr) as f32;
        let y = (pos.y * self.dpr) as f32;
        self.signals.push_back(SurfaceSignal::MouseMoved { x, y });
        if let Some(provider) = &self.provider {
            if let Ok(mut guard) = provider.lock() {
                guard.on_mouse_moved(x, y);
            }
        }
    }

    /// Handles `hoverEnterEvent(QHoverEvent*)`.
    pub fn hover_enter_event(&mut self, pos: SurfacePointF) {
        self.old_hover_pos = pos;
        if !self.hovered {
            self.hovered = true;
            self.signals.push_back(SurfaceSignal::HoveredChanged(true));
        }
    }

    /// Handles `hoverMoveEvent(QHoverEvent*)`.
    pub fn hover_move_event(&mut self, pos: SurfacePointF) {
        if pos != self.old_hover_pos {
            self.old_hover_pos = pos;
            self.mouse_move_event(pos);
        }
    }

    /// Handles `hoverLeaveEvent(QHoverEvent*)`.
    pub fn hover_leave_event(&mut self) {
        if self.hovered {
            self.hovered = false;
            self.signals.push_back(SurfaceSignal::HoveredChanged(false));
        }
    }

    /// Handles `mouseDoubleClickEvent(QMouseEvent*)`.
    pub fn mouse_double_click_event(&mut self, button: QtMouseButton) {
        let vlc_button = Self::qt_mouse_button_to_vlc(button);
        if vlc_button != VLC_MOUSE_BUTTON_NONE {
            self.signals.push_back(SurfaceSignal::MouseDblClicked(vlc_button));
            if let Some(provider) = &self.provider {
                if let Ok(mut guard) = provider.lock() {
                    guard.on_mouse_double_click(vlc_button);
                }
            }
        }
    }

    /// Handles `keyPressEvent(QKeyEvent*)`.
    pub fn key_press_event(&mut self, key: i32, modifiers: KeyboardModifiers) {
        self.signals
            .push_back(SurfaceSignal::KeyPressed { key, modifiers });
        if let Some(provider) = &self.provider {
            if let Ok(mut guard) = provider.lock() {
                guard.on_key_pressed(key, modifiers);
            }
        }
    }

    /// Handles `wheelEvent(QWheelEvent*)` using `WheelToVlcConverter`.
    pub fn wheel_event(&mut self, angle_delta_x: i32, angle_delta_y: i32) {
        let buttons = self.wheel_event_converter.convert(angle_delta_x, angle_delta_y);
        if buttons.is_empty() {
            return;
        }
        if let Some(provider) = &self.provider {
            if let Ok(mut guard) = provider.lock() {
                for btn in buttons {
                    guard.on_mouse_wheeled(btn);
                }
            }
        }
    }

    /// Returns the configured cursor shape (`getCursorShape()`).
    pub fn get_cursor_shape(&self) -> CursorShape {
        self.cursor_shape.unwrap_or(CursorShape::ArrowCursor)
    }

    /// Sets the cursor shape (`setCursorShape(Qt::CursorShape)`).
    pub fn set_cursor_shape(&mut self, shape: CursorShape) {
        self.cursor_shape = Some(shape);
    }

    /// Resets the cursor shape (`RESET unsetCursor`).
    pub fn unset_cursor(&mut self) {
        self.cursor_shape = None;
    }

    /// Handles QQuickItem property/scene changes (`itemChange(...)`).
    pub fn item_change(&mut self, change: ItemChange) {
        match change {
            ItemChange::ItemDevicePixelRatioHasChanged(new_dpr) => {
                if new_dpr.is_finite() && new_dpr > 0.0 && (new_dpr - self.dpr).abs() > f64::EPSILON
                {
                    self.dpr_changed = true;
                    self.dpr_dirty = true;
                }
            }
            ItemChange::ItemVisibleHasChanged(visible) => {
                if !visible {
                    self.hover_leave_event();
                } else {
                    self.all_dirty = true;
                }
            }
            ItemChange::ItemEnabledHasChanged(_) | ItemChange::ItemSceneHasChanged => {
                self.all_dirty = true;
            }
        }
    }

    /// Scene-graph paint node update (`updatePaintNode(...)`).
    ///
    /// Tracks dirty flags for size, position, and device-pixel ratio (`dpr`). If the
    /// provider supports threaded surface updates, synchronization runs immediately;
    /// otherwise the caller invokes [`VideoSurface::synchronize`] on the GUI thread.
    pub fn update_paint_node(
        &mut self,
        render_size: SurfaceSizeF,
        render_position: SurfacePointF,
        current_dpr: f64,
    ) -> Option<SurfacePropertiesUpdate> {
        if current_dpr.is_finite() && current_dpr > 0.0 && (self.dpr != current_dpr || self.dpr_changed)
        {
            self.dpr = current_dpr;
            self.dpr_dirty = true;
            self.dpr_changed = false;
        }

        if self.video_enabled_changed {
            self.all_dirty = true;
            self.video_enabled_changed = false;
        }

        self.pending_render_size = render_size;
        self.pending_render_position = render_position;

        let threaded = self
            .provider
            .as_ref()
            .and_then(|p| p.lock().ok().map(|g| g.supports_threaded_surface_updates()))
            .unwrap_or(false);

        if threaded {
            self.synchronize()
        } else {
            None
        }
    }

    /// Synchronizes surface geometry and DPR with the provider (`synchronize()`).
    pub fn synchronize(&mut self) -> Option<SurfacePropertiesUpdate> {
        let size_changed = self.all_dirty
            || self.dpr_dirty
            || self.pending_render_size != self.old_render_size;
        let pos_changed = self.all_dirty
            || self.dpr_dirty
            || self.pending_render_position != self.old_render_position;
        let scale_changed = self.all_dirty || self.dpr_dirty;

        let update = SurfacePropertiesUpdate {
            size: if size_changed {
                self.old_render_size = self.pending_render_size;
                Some(SurfaceSizeF::new(
                    self.pending_render_size.width * self.dpr,
                    self.pending_render_size.height * self.dpr,
                ))
            } else {
                None
            },
            position: if pos_changed {
                self.old_render_position = self.pending_render_position;
                Some(SurfacePointF::new(
                    self.pending_render_position.x * self.dpr,
                    self.pending_render_position.y * self.dpr,
                ))
            } else {
                None
            },
            scale: if scale_changed {
                Some(self.dpr)
            } else {
                None
            },
        };

        self.dpr_dirty = false;
        self.all_dirty = false;

        if update.is_empty() {
            return None;
        }

        self.signals
            .push_back(SurfaceSignal::SurfacePropertiesChanged(update.clone()));

        if let Some(provider) = &self.provider {
            if let Ok(mut guard) = provider.lock() {
                guard.on_surface_properties_changed(update.size, update.position, update.scale);
            }
        }

        Some(update)
    }

    /// Returns the currently tracked device pixel ratio.
    pub fn dpr(&self) -> f64 {
        self.dpr
    }

    /// Returns the cached render position.
    pub fn old_render_position(&self) -> SurfacePointF {
        self.old_render_position
    }

    /// Returns the cached render size.
    pub fn old_render_size(&self) -> SurfaceSizeF {
        self.old_render_size
    }

    /// Drains pending surface signals for inspection or test verification.
    pub fn drain_signals(&mut self) -> Vec<SurfaceSignal> {
        self.signals.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_enable_disable_and_embed_state() {
        let mut provider = VideoSurfaceProvider::new(true);
        assert!(!provider.is_enabled());
        assert!(!provider.has_video_embed());
        assert!(provider.supports_threaded_surface_updates());

        assert!(provider.enable(VlcWindowHandle(0)).is_err());
        let handle = VlcWindowHandle::new(42).expect("non-zero handle");
        provider.enable(handle).expect("enable succeeds");
        assert!(provider.is_enabled());
        assert_eq!(provider.vout_window(), Some(handle));

        provider.set_video_embed(true);
        assert!(provider.has_video_embed());

        provider.on_window_closed();
        assert!(!provider.is_enabled());
        assert!(!provider.has_video_embed());

        let signals = provider.drain_signals();
        assert_eq!(
            signals,
            vec![
                ProviderSignal::VideoEnabledChanged(true),
                ProviderSignal::HasVideoEmbedChanged(true),
                ProviderSignal::VideoEnabledChanged(false),
                ProviderSignal::HasVideoEmbedChanged(false),
            ]
        );
    }

    #[test]
    fn mouse_wheel_and_keyboard_forwarding() {
        let provider = Arc::new(Mutex::new(VideoSurfaceProvider::new(false)));
        provider
            .lock()
            .unwrap()
            .enable(VlcWindowHandle(7))
            .unwrap();

        let mut surface = VideoSurface::new();
        surface.set_video_surface_provider(Some(Arc::clone(&provider)));

        assert_eq!(
            VideoSurface::qt_mouse_button_to_vlc(QtMouseButton::LeftButton),
            VLC_MOUSE_BUTTON_LEFT
        );
        assert_eq!(
            VideoSurface::qt_mouse_button_to_vlc(QtMouseButton::MiddleButton),
            VLC_MOUSE_BUTTON_CENTER
        );
        assert_eq!(
            VideoSurface::qt_mouse_button_to_vlc(QtMouseButton::RightButton),
            VLC_MOUSE_BUTTON_RIGHT
        );
        assert_eq!(
            VideoSurface::qt_mouse_button_to_vlc(QtMouseButton::BackButton),
            VLC_MOUSE_BUTTON_NONE
        );

        surface.mouse_press_event(QtMouseButton::LeftButton);
        surface.mouse_release_event(QtMouseButton::LeftButton);
        surface.mouse_double_click_event(QtMouseButton::RightButton);
        surface.wheel_event(0, 60);
        surface.wheel_event(0, 60); // sums to 120 -> wheel up
        surface.wheel_event(-240, 0); // 2x wheel right
        surface.key_press_event(0x20, KeyboardModifiers::CONTROL.union(KeyboardModifiers::SHIFT));

        let events = provider.lock().unwrap().drain_forwarded_events();
        assert_eq!(
            events,
            vec![
                ProviderInputEvent::MousePressed(VLC_MOUSE_BUTTON_LEFT),
                ProviderInputEvent::MouseReleased(VLC_MOUSE_BUTTON_LEFT),
                ProviderInputEvent::MouseDoubleClick(VLC_MOUSE_BUTTON_RIGHT),
                ProviderInputEvent::MouseWheeled(VLC_MOUSE_BUTTON_WHEEL_UP),
                ProviderInputEvent::MouseWheeled(VLC_MOUSE_BUTTON_WHEEL_RIGHT),
                ProviderInputEvent::MouseWheeled(VLC_MOUSE_BUTTON_WHEEL_RIGHT),
                ProviderInputEvent::KeyPressed {
                    key: 0x20,
                    modifiers: KeyboardModifiers::CONTROL.union(KeyboardModifiers::SHIFT),
                },
            ]
        );
    }

    #[test]
    fn synchronize_and_invalidate_position_with_dpr() {
        let provider = Arc::new(Mutex::new(VideoSurfaceProvider::new(false)));
        let mut surface = VideoSurface::new();
        surface.set_video_surface_provider(Some(Arc::clone(&provider)));
        assert_eq!(surface.old_render_position(), SurfacePointF::invalid());

        // Non-threaded provider defers emission from update_paint_node until synchronize().
        let immediate =
            surface.update_paint_node(SurfaceSizeF::new(640.0, 360.0), SurfacePointF::new(10.0, 20.0), 2.0);
        assert!(immediate.is_none());

        let synced = surface.synchronize().expect("dirty flags produce update");
        assert_eq!(synced.size, Some(SurfaceSizeF::new(1280.0, 720.0)));
        assert_eq!(synced.position, Some(SurfacePointF::new(20.0, 40.0)));
        assert_eq!(synced.scale, Some(2.0));

        // Subsequent synchronize with unchanged geometry emits nothing.
        assert!(surface.synchronize().is_none());

        // invalidate_position forces re-emission of position on next sync.
        surface.invalidate_position();
        assert_eq!(surface.old_render_position(), SurfacePointF::invalid());
        let resync = surface.synchronize().expect("invalidated position triggers sync");
        assert_eq!(resync.size, None);
        assert_eq!(resync.position, Some(SurfacePointF::new(20.0, 40.0)));
        assert_eq!(resync.scale, None);
    }

    #[test]
    fn hover_and_cursor_lifecycle() {
        let mut surface = VideoSurface::new();
        assert!(!surface.hovered());
        assert_eq!(surface.get_cursor_shape(), CursorShape::ArrowCursor);

        surface.set_cursor_shape(CursorShape::BlankCursor);
        assert_eq!(surface.get_cursor_shape(), CursorShape::BlankCursor);
        surface.unset_cursor();
        assert_eq!(surface.get_cursor_shape(), CursorShape::ArrowCursor);

        surface.hover_enter_event(SurfacePointF::new(5.0, 5.0));
        assert!(surface.hovered());
        surface.hover_move_event(SurfacePointF::new(5.0, 5.0)); // duplicate position ignored
        surface.hover_move_event(SurfacePointF::new(12.0, 18.0));
        surface.item_change(ItemChange::ItemVisibleHasChanged(false));
        assert!(!surface.hovered());

        let signals = surface.drain_signals();
        assert_eq!(
            signals,
            vec![
                SurfaceSignal::HoveredChanged(true),
                SurfaceSignal::MouseMoved { x: 12.0, y: 18.0 },
                SurfaceSignal::HoveredChanged(false),
            ]
        );
    }
}
