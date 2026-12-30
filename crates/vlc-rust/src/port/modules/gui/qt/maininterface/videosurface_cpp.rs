//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/videosurface.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/videosurface.cpp` (and companion declarations in
//!   `modules/gui/qt/maininterface/videosurface.hpp`)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later dual
//!   module licensing; see upstream COPYING / COPYING.LIB).
//!
//! Implements [`VideoSurfaceProvider`] (bridging Qt surface/input signals to `vlc_window_t`
//! reporting callbacks) and [`VideoSurface`] (a `ViewBlockingRectangle` / `QQuickItem`-style
//! surface tracking hover, mouse, key, wheel, cursor, DPR, visibility, and scene-graph
//! synchronization state).

use std::sync::{
    Arc, Mutex, Weak,
    atomic::{AtomicU64, Ordering},
};

use crate::prelude::*;

static NEXT_PROVIDER_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_SURFACE_ID: AtomicU64 = AtomicU64::new(1);

/// VLC key modifier bitflags (`vlc_actions.h`).
pub const KEY_MODIFIER_ALT: i32 = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: i32 = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: i32 = 0x0400_0000;
pub const KEY_MODIFIER_META: i32 = 0x0800_0000;

/// VLC special key constants (`vlc_actions.h`).
pub const KEY_ESC: i32 = 0x0000_001B;
pub const KEY_LEFT: i32 = 0x0020_0000;
pub const KEY_RIGHT: i32 = 0x0021_0000;
pub const KEY_UP: i32 = 0x0022_0000;
pub const KEY_DOWN: i32 = 0x0023_0000;
pub const KEY_HOME: i32 = 0x0047_0000;
pub const KEY_END: i32 = 0x0048_0000;
pub const KEY_INSERT: i32 = 0x0049_0000;
pub const KEY_DELETE: i32 = 0x004A_0000;
pub const KEY_MENU: i32 = 0x004B_0000;
pub const KEY_PAGEUP: i32 = 0x004C_0000;
pub const KEY_PAGEDOWN: i32 = 0x004D_0000;
pub const KEY_PRINT: i32 = 0x004E_0000;
pub const KEY_PAUSE: i32 = 0x004F_0000;

pub const KEY_MOUSEWHEELUP: i32 = 0x00F0_0000;
pub const KEY_MOUSEWHEELDOWN: i32 = 0x00F1_0000;
pub const KEY_MOUSEWHEELLEFT: i32 = 0x00F2_0000;
pub const KEY_MOUSEWHEELRIGHT: i32 = 0x00F3_0000;

/// Standard Qt wheel angle delta per notch (`QWheelEvent::DefaultDeltasPerStep`).
pub const DEFAULT_DELTAS_PER_STEP: i32 = 120;

/// VLC mouse button codes produced by `VideoSurface::qtMouseButton2VLC`.
pub const VLC_MOUSE_BUTTON_LEFT: i32 = 0;
pub const VLC_MOUSE_BUTTON_MIDDLE: i32 = 1;
pub const VLC_MOUSE_BUTTON_RIGHT: i32 = 2;

/// 2D floating-point size (`QSizeF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SizeF {
    pub width: f64,
    pub height: f64,
}

impl SizeF {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Mirrors `QSizeF::isEmpty()`: true if either dimension is `<= 0.0` (or NaN).
    pub fn is_empty(self) -> bool {
        !(self.width > 0.0 && self.height > 0.0)
    }

    /// Multiplies both dimensions by a scalar device-pixel ratio.
    pub fn scaled(self, factor: f64) -> Self {
        Self {
            width: self.width * factor,
            height: self.height * factor,
        }
    }
}

/// 2D floating-point point (`QPointF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PointF {
    pub x: f64,
    pub y: f64,
}

impl PointF {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Multiplies both coordinates by a scalar device-pixel ratio.
    pub fn scaled(self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
        }
    }
}

/// Qt mouse button subset relevant to `VideoSurface::qtMouseButton2VLC`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtMouseButton {
    NoButton,
    LeftButton,
    RightButton,
    MiddleButton,
    BackButton,
    ForwardButton,
    Other(u32),
}

/// Qt mouse button mask (`Qt::MouseButtons`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QtMouseButtons(pub u32);

impl QtMouseButtons {
    pub const NONE: Self = Self(0);
    pub const ALL_BUTTONS: Self = Self(0x07FF_FFFF);
}

/// Qt keyboard modifier flags (`Qt::KeyboardModifiers`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtKeyboardModifiers(pub u32);

impl QtKeyboardModifiers {
    pub const NONE: Self = Self(0);
    pub const SHIFT: Self = Self(0x0200_0000);
    pub const CTRL: Self = Self(0x0400_0000);
    pub const ALT: Self = Self(0x0800_0000);
    pub const META: Self = Self(0x1000_0000);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Qt cursor shape (`Qt::CursorShape`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtCursorShape {
    #[default]
    ArrowCursor,
    BlankCursor,
    PointingHandCursor,
    WaitCursor,
    CrossCursor,
    OpenHandCursor,
    ClosedHandCursor,
    Custom(i32),
}

/// Input event structs modeling Qt's event acceptance state.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct MouseEvent {
    pub button: QtMouseButton,
    pub position: PointF,
    pub accepted: Option<bool>,
}

impl MouseEvent {
    pub fn new(button: QtMouseButton, position: PointF) -> Self {
        Self {
            button,
            position,
            accepted: None,
        }
    }

    pub fn accept(&mut self) {
        self.accepted = Some(true);
    }

    pub fn ignore(&mut self) {
        self.accepted = Some(false);
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct HoverEvent {
    pub position: PointF,
    pub accepted: Option<bool>,
}

impl HoverEvent {
    pub fn new(position: PointF) -> Self {
        Self {
            position,
            accepted: None,
        }
    }

    pub fn accept(&mut self) {
        self.accepted = Some(true);
    }

    pub fn ignore(&mut self) {
        self.accepted = Some(false);
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct KeyEvent {
    pub key: i32,
    pub modifiers: QtKeyboardModifiers,
    pub accepted: Option<bool>,
}

impl KeyEvent {
    pub fn new(key: i32, modifiers: QtKeyboardModifiers) -> Self {
        Self {
            key,
            modifiers,
            accepted: None,
        }
    }

    pub fn accept(&mut self) {
        self.accepted = Some(true);
    }

    pub fn ignore(&mut self) {
        self.accepted = Some(false);
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WheelEvent {
    pub angle_delta_x: i32,
    pub angle_delta_y: i32,
    pub modifiers: QtKeyboardModifiers,
    pub inverted: bool,
    pub accepted: Option<bool>,
}

impl WheelEvent {
    pub fn new(angle_delta_x: i32, angle_delta_y: i32) -> Self {
        Self {
            angle_delta_x,
            angle_delta_y,
            modifiers: QtKeyboardModifiers::NONE,
            inverted: false,
            accepted: None,
        }
    }

    pub fn accept(&mut self) {
        self.accepted = Some(true);
    }

    pub fn ignore(&mut self) {
        self.accepted = Some(false);
    }
}

/// Converts Qt key + modifiers into a VLC key code (`qtEventToVLCKey` in `vlchotkeyconverter.cpp`).
pub fn qt_event_to_vlc_key(key: i32, modifiers: QtKeyboardModifiers) -> i32 {
    let mut vlc_key: u32 = if (0..=0xFF).contains(&key) {
        if (b'A' as i32..=b'Z' as i32).contains(&key) {
            (key + 32) as u32
        } else if (0xC0..=0xDE).contains(&key) && key != 0xD7 {
            (key + 32) as u32
        } else {
            key as u32
        }
    } else {
        match key {
            0x0100_0000 => KEY_ESC as u32,
            0x0100_0001 => b'\t' as u32,
            0x0100_0003 => b'\x08' as u32,
            0x0100_0004 | 0x0100_0005 => b'\r' as u32,
            0x0100_0006 => KEY_INSERT as u32,
            0x0100_0007 => KEY_DELETE as u32,
            0x0100_0008 => KEY_PAUSE as u32,
            0x0100_0009 => KEY_PRINT as u32,
            0x0100_0010 => KEY_HOME as u32,
            0x0100_0011 => KEY_END as u32,
            0x0100_0012 => KEY_LEFT as u32,
            0x0100_0013 => KEY_UP as u32,
            0x0100_0014 => KEY_RIGHT as u32,
            0x0100_0015 => KEY_DOWN as u32,
            0x0100_0016 => KEY_PAGEUP as u32,
            0x0100_0017 => KEY_PAGEDOWN as u32,
            0x0100_0030..=0x0100_0052 => {
                let n = (key - 0x0100_0030 + 1) as u32;
                0x0023_0000 + (n << 16)
            }
            0x0100_0055 => KEY_MENU as u32,
            _ => 0,
        }
    };

    if modifiers.contains(QtKeyboardModifiers::SHIFT) {
        vlc_key |= KEY_MODIFIER_SHIFT as u32;
    }
    if modifiers.contains(QtKeyboardModifiers::ALT) {
        vlc_key |= KEY_MODIFIER_ALT as u32;
    }
    if modifiers.contains(QtKeyboardModifiers::CTRL) {
        vlc_key |= KEY_MODIFIER_CTRL as u32;
    }
    if modifiers.contains(QtKeyboardModifiers::META) {
        vlc_key |= KEY_MODIFIER_META as u32;
    }

    vlc_key as i32
}

/// Accumulates wheel angle deltas and emits VLC wheel key events (`WheelToVLCConverter`).
#[derive(Debug, Default)]
pub struct WheelToVlcConverter {
    delta_x: i32,
    delta_y: i32,
    last_modifiers: QtKeyboardModifiers,
}

impl WheelToVlcConverter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Processes a wheel event and returns emitted VLC wheel key codes (`vlcWheelKey`).
    pub fn wheel_event(&mut self, event: &WheelEvent) -> Vec<i32> {
        if event.modifiers != self.last_modifiers {
            self.delta_x = 0;
            self.delta_y = 0;
            self.last_modifiers = event.modifiers;
        }

        let sign = if event.inverted { -1 } else { 1 };
        let dx = event.angle_delta_x.saturating_mul(sign);
        let dy = event.angle_delta_y.saturating_mul(sign);

        let mut mod_mask = 0i32;
        if event.modifiers.contains(QtKeyboardModifiers::SHIFT) {
            mod_mask |= KEY_MODIFIER_SHIFT;
        }
        if event.modifiers.contains(QtKeyboardModifiers::ALT) {
            mod_mask |= KEY_MODIFIER_ALT;
        }
        if event.modifiers.contains(QtKeyboardModifiers::CTRL) {
            mod_mask |= KEY_MODIFIER_CTRL;
        }
        if event.modifiers.contains(QtKeyboardModifiers::META) {
            mod_mask |= KEY_MODIFIER_META;
        }

        let mut emitted = Vec::new();
        let (use_vertical, use_horizontal) = match (dx, dy) {
            (0, 0) => (false, false),
            _ => {
                let norm = ((dx as f64).powi(2) + (dy as f64).powi(2)).sqrt();
                let cos = (dx as f64).abs() / norm;
                if cos < 0.45 {
                    (true, false)
                } else if cos > 0.95 {
                    (false, true)
                } else {
                    (false, false)
                }
            }
        };

        if use_vertical {
            self.delta_y = self.delta_y.saturating_add(dy);
            while self.delta_y >= DEFAULT_DELTAS_PER_STEP {
                self.delta_y -= DEFAULT_DELTAS_PER_STEP;
                emitted.push(KEY_MOUSEWHEELUP | mod_mask);
            }
            while self.delta_y <= -DEFAULT_DELTAS_PER_STEP {
                self.delta_y += DEFAULT_DELTAS_PER_STEP;
                emitted.push(KEY_MOUSEWHEELDOWN | mod_mask);
            }
        } else if use_horizontal {
            self.delta_x = self.delta_x.saturating_add(dx);
            while self.delta_x >= DEFAULT_DELTAS_PER_STEP {
                self.delta_x -= DEFAULT_DELTAS_PER_STEP;
                emitted.push(KEY_MOUSEWHEELLEFT | mod_mask);
            }
            while self.delta_x <= -DEFAULT_DELTAS_PER_STEP {
                self.delta_x += DEFAULT_DELTAS_PER_STEP;
                emitted.push(KEY_MOUSEWHEELRIGHT | mod_mask);
            }
        }

        emitted
    }
}

/// Reports emitted to `vlc_window_t` (`vlc_window_Report*` callbacks).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcWindowReport {
    Close,
    MousePressed { button: i32 },
    MouseReleased { button: i32 },
    MouseDoubleClick { button: i32 },
    MouseMoved { x: f32, y: f32 },
    KeyPress { key: i32 },
    Size { width: u32, height: u32 },
}

/// Sink abstraction for `vlc_window_t` callbacks invoked by [`VideoSurfaceProvider`].
pub trait VlcWindowSink: Send + Sync {
    fn report_close(&self);
    fn report_mouse_pressed(&self, button: i32);
    fn report_mouse_released(&self, button: i32);
    fn report_mouse_double_click(&self, button: i32);
    fn report_mouse_moved(&self, x: f32, y: f32);
    fn report_key_press(&self, key: i32);
    fn report_size(&self, width: u32, height: u32);
}

/// Built-in thread-safe recording implementation of [`VlcWindowSink`].
#[derive(Debug, Default)]
pub struct RecordingVlcWindow {
    reports: Mutex<Vec<VlcWindowReport>>,
}

impl RecordingVlcWindow {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn take_reports(&self) -> Vec<VlcWindowReport> {
        let mut guard = self.reports.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }

    pub fn reports(&self) -> Vec<VlcWindowReport> {
        self.reports
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl VlcWindowSink for RecordingVlcWindow {
    fn report_close(&self) {
        self.reports
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(VlcWindowReport::Close);
    }

    fn report_mouse_pressed(&self, button: i32) {
        self.reports
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(VlcWindowReport::MousePressed { button });
    }

    fn report_mouse_released(&self, button: i32) {
        self.reports
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(VlcWindowReport::MouseReleased { button });
    }

    fn report_mouse_double_click(&self, button: i32) {
        self.reports
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(VlcWindowReport::MouseDoubleClick { button });
    }

    fn report_mouse_moved(&self, x: f32, y: f32) {
        self.reports
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(VlcWindowReport::MouseMoved { x, y });
    }

    fn report_key_press(&self, key: i32) {
        self.reports
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(VlcWindowReport::KeyPress { key });
    }

    fn report_size(&self, width: u32, height: u32) {
        self.reports
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(VlcWindowReport::Size { width, height });
    }
}

/// Signals emitted by [`VideoSurfaceProvider`].
#[derive(Debug, Clone, PartialEq)]
pub enum ProviderSignal {
    VideoEnabledChanged(bool),
    HasVideoEmbedChanged(bool),
    SurfacePropertiesChanged {
        size: Option<SizeF>,
        position: Option<PointF>,
        scale: Option<f64>,
    },
}

struct VideoSurfaceProviderInner {
    id: u64,
    video_surface: Weak<Mutex<VideoSurfaceInner>>,
    vout_window: Option<Arc<dyn VlcWindowSink>>,
    video_embed: bool,
    threaded_surface_updates: bool,
    emitted_signals: Vec<ProviderSignal>,
}

/// Pure-Rust port of `VideoSurfaceProvider`.
#[derive(Clone)]
pub struct VideoSurfaceProvider {
    inner: Arc<Mutex<VideoSurfaceProviderInner>>,
}

impl PartialEq for VideoSurfaceProvider {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for VideoSurfaceProvider {}

impl std::fmt::Debug for VideoSurfaceProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("VideoSurfaceProvider")
            .field("id", &guard.id)
            .field("enabled", &guard.vout_window.is_some())
            .field("video_embed", &guard.video_embed)
            .field("threaded_surface_updates", &guard.threaded_surface_updates)
            .finish()
    }
}

impl VideoSurfaceProvider {
    /// `VideoSurfaceProvider::VideoSurfaceProvider(bool threadedSurfaceUpdates, QObject* parent)`
    pub fn new(threaded_surface_updates: bool) -> Self {
        Self {
            inner: Arc::new(Mutex::new(VideoSurfaceProviderInner {
                id: NEXT_PROVIDER_ID.fetch_add(1, Ordering::Relaxed),
                video_surface: Weak::new(),
                vout_window: None,
                video_embed: false,
                threaded_surface_updates,
                emitted_signals: Vec::new(),
            })),
        }
    }

    pub fn id(&self) -> u64 {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).id
    }

    /// `VideoSurfaceProvider::isEnabled()`
    pub fn is_enabled(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .vout_window
            .is_some()
    }

    /// `VideoSurfaceProvider::hasVideoEmbed() const`
    pub fn has_video_embed(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .video_embed
    }

    /// `VideoSurfaceProvider::supportsThreadedSurfaceUpdates() const`
    pub fn supports_threaded_surface_updates(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .threaded_surface_updates
    }

    /// `VideoSurfaceProvider::videoSurface()`
    pub fn video_surface(&self) -> Option<VideoSurface> {
        let weak = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.video_surface.clone()
        };
        weak.upgrade().map(|inner| VideoSurface { inner })
    }

    fn set_video_surface_weak(&self, surface: Weak<Mutex<VideoSurfaceInner>>) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.video_surface = surface;
    }

    /// `VideoSurfaceProvider::enable(vlc_window_t* voutWindow)`
    pub fn enable(&self, vout_window: Arc<dyn VlcWindowSink>) {
        let surface = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.vout_window = Some(vout_window);
            guard
                .emitted_signals
                .push(ProviderSignal::VideoEnabledChanged(true));
            guard.video_surface.upgrade()
        };

        if let Some(surface_inner) = surface {
            VideoSurface {
                inner: surface_inner,
            }
            .on_video_enabled_changed(true);
        }
    }

    /// `VideoSurfaceProvider::disable()`
    pub fn disable(&self) {
        self.set_video_embed(false);
        let surface = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.vout_window = None;
            guard
                .emitted_signals
                .push(ProviderSignal::VideoEnabledChanged(false));
            guard.video_surface.upgrade()
        };

        if let Some(surface_inner) = surface {
            VideoSurface {
                inner: surface_inner,
            }
            .on_video_enabled_changed(false);
        }
    }

    /// `VideoSurfaceProvider::setVideoEmbed(bool embed)`
    pub fn set_video_embed(&self, embed: bool) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.video_embed = embed;
        guard
            .emitted_signals
            .push(ProviderSignal::HasVideoEmbedChanged(embed));
    }

    /// `VideoSurfaceProvider::onWindowClosed()`
    pub fn on_window_closed(&self) {
        let window = self
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .vout_window
            .clone();
        if let Some(w) = window {
            w.report_close();
        }
    }

    /// `VideoSurfaceProvider::onMousePressed(int vlcButton)`
    pub fn on_mouse_pressed(&self, vlc_button: i32) {
        let window = self
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .vout_window
            .clone();
        if let Some(w) = window {
            w.report_mouse_pressed(vlc_button);
        }
    }

    /// `VideoSurfaceProvider::onMouseReleased(int vlcButton)`
    pub fn on_mouse_released(&self, vlc_button: i32) {
        let window = self
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .vout_window
            .clone();
        if let Some(w) = window {
            w.report_mouse_released(vlc_button);
        }
    }

    /// `VideoSurfaceProvider::onMouseDoubleClick(int vlcButton)`
    pub fn on_mouse_double_click(&self, vlc_button: i32) {
        let window = self
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .vout_window
            .clone();
        if let Some(w) = window {
            w.report_mouse_double_click(vlc_button);
        }
    }

    /// `VideoSurfaceProvider::onMouseMoved(float x, float y)`
    pub fn on_mouse_moved(&self, x: f32, y: f32) {
        let window = self
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .vout_window
            .clone();
        if let Some(w) = window {
            w.report_mouse_moved(x, y);
        }
    }

    /// `VideoSurfaceProvider::onMouseWheeled(int vlcButton)`
    pub fn on_mouse_wheeled(&self, vlc_button: i32) {
        let window = self
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .vout_window
            .clone();
        if let Some(w) = window {
            w.report_key_press(vlc_button);
        }
    }

    /// `VideoSurfaceProvider::onKeyPressed(int key, Qt::KeyboardModifiers modifiers)`
    pub fn on_key_pressed(&self, key: i32, modifiers: QtKeyboardModifiers) {
        let vlc_key = qt_event_to_vlc_key(key, modifiers);
        let window = self
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .vout_window
            .clone();
        if let Some(w) = window {
            w.report_key_press(vlc_key);
        }
    }

    /// `VideoSurfaceProvider::onSurfacePropertiesChanged(...)`
    pub fn on_surface_properties_changed(
        &self,
        size: Option<SizeF>,
        position: Option<PointF>,
        scale: Option<f64>,
    ) {
        let window = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard
                .emitted_signals
                .push(ProviderSignal::SurfacePropertiesChanged {
                    size,
                    position,
                    scale,
                });
            guard.vout_window.clone()
        };

        if let (Some(w), Some(s)) = (window, size) {
            let width = s.width.ceil().max(0.0) as u32;
            let height = s.height.ceil().max(0.0) as u32;
            w.report_size(width, height);
        }
    }

    /// Drains recorded provider signals for inspection/testing.
    pub fn take_signals(&self) -> Vec<ProviderSignal> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut guard.emitted_signals)
    }
}

/// Signals emitted by [`VideoSurface`].
#[derive(Debug, Clone, PartialEq)]
pub enum SurfaceSignal {
    SurfacePropertiesChanged {
        size: Option<SizeF>,
        position: Option<PointF>,
        scale: Option<f64>,
    },
    MousePressed(i32),
    MouseReleased(i32),
    MouseDblClicked(i32),
    MouseMoved(f32, f32),
    KeyPressed(i32, QtKeyboardModifiers),
    HoveredChanged(bool),
    VideoSurfaceProviderChanged,
}

/// `QQuickItem::ItemChange` variants handled by [`VideoSurface::item_change`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ItemChange {
    ItemSceneChange { has_window: bool },
    ItemDevicePixelRatioHasChanged,
    ItemVisibleHasChanged(bool),
    Other,
}

/// Synchronization connection kind established in `VideoSurface::updatePaintNode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SynchConnection {
    AfterRenderingDirect,
    AfterAnimating,
}

/// Result of `VideoSurface::update_paint_node`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PaintNodeStatus {
    UnchangedNoProvider,
    Updated {
        synch_connection: Option<SynchConnection>,
    },
}

struct VideoSurfaceInner {
    id: u64,
    // QQuickItem / ViewBlockingRectangle configuration set in constructor:
    accept_hover_events: bool,
    accepted_mouse_buttons: QtMouseButtons,
    item_accepts_input_method: bool,
    update_render_position: bool,
    item_has_contents: bool,
    cursor_shape: QtCursorShape,
    visible: bool,
    update_requests: u64,

    // Window & scene-graph geometry state:
    has_window: bool,
    window_effective_dpr: f64,
    render_size: SizeF,
    render_position: PointF,

    // VideoSurface fields from videosurface.hpp / videosurface.cpp:
    hovered: bool,
    old_hover_pos: PointF,
    wheel_event_converter: WheelToVlcConverter,
    provider: Option<VideoSurfaceProvider>,
    synch_connection: Option<SynchConnection>,

    dpr_changed: bool,
    video_enabled_changed: bool,

    old_render_size: SizeF,
    old_render_position: PointF,

    dpr: f64,
    dpr_dirty: bool,
    all_dirty: bool,

    emitted_signals: Vec<SurfaceSignal>,
}

/// Pure-Rust port of `VideoSurface` (`modules/gui/qt/maininterface/videosurface.cpp`).
#[derive(Clone)]
pub struct VideoSurface {
    inner: Arc<Mutex<VideoSurfaceInner>>,
}

impl std::fmt::Debug for VideoSurface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("VideoSurface")
            .field("id", &guard.id)
            .field("hovered", &guard.hovered)
            .field("item_has_contents", &guard.item_has_contents)
            .field("dpr", &guard.dpr)
            .field("synch_connection", &guard.synch_connection)
            .finish()
    }
}

impl Default for VideoSurface {
    fn default() -> Self {
        Self::new()
    }
}

impl VideoSurface {
    /// `VideoSurface::VideoSurface(QQuickItem* parent)`
    pub fn new() -> Self {
        // Mirrors:
        // setAcceptHoverEvents(true);
        // setAcceptedMouseButtons(Qt::AllButtons);
        // setFlag(ItemAcceptsInputMethod, true);
        // setUpdateRenderPosition(true);
        // setFlag(ItemHasContents, false);
        Self {
            inner: Arc::new(Mutex::new(VideoSurfaceInner {
                id: NEXT_SURFACE_ID.fetch_add(1, Ordering::Relaxed),
                accept_hover_events: true,
                accepted_mouse_buttons: QtMouseButtons::ALL_BUTTONS,
                item_accepts_input_method: true,
                update_render_position: true,
                item_has_contents: false,
                cursor_shape: QtCursorShape::ArrowCursor,
                visible: true,
                update_requests: 0,
                has_window: true,
                window_effective_dpr: 1.0,
                render_size: SizeF::default(),
                render_position: PointF::new(-1.0, -1.0),
                hovered: false,
                old_hover_pos: PointF::default(),
                wheel_event_converter: WheelToVlcConverter::new(),
                provider: None,
                synch_connection: None,
                dpr_changed: false,
                video_enabled_changed: false,
                old_render_size: SizeF::default(),
                old_render_position: PointF::new(-1.0, -1.0),
                dpr: 1.0,
                dpr_dirty: false,
                all_dirty: false,
                emitted_signals: Vec::new(),
            })),
        }
    }

    pub fn id(&self) -> u64 {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).id
    }

    pub fn accept_hover_events(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .accept_hover_events
    }

    pub fn accepted_mouse_buttons(&self) -> QtMouseButtons {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .accepted_mouse_buttons
    }

    pub fn item_accepts_input_method(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .item_accepts_input_method
    }

    pub fn update_render_position_enabled(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .update_render_position
    }

    pub fn item_has_contents(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .item_has_contents
    }

    pub fn update_requests(&self) -> u64 {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .update_requests
    }

    pub fn hovered(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .hovered
    }

    pub fn synch_connection(&self) -> Option<SynchConnection> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .synch_connection
    }

    pub fn video_surface_provider(&self) -> Option<VideoSurfaceProvider> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .provider
            .clone()
    }

    /// Configures attached window presence and its effective device pixel ratio (`QQuickWindow`).
    pub fn set_window_state(&self, has_window: bool, effective_dpr: f64) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.has_window = has_window;
        guard.window_effective_dpr = effective_dpr;
    }

    /// Sets current item visibility (`QQuickItem::isVisible()`).
    pub fn set_visible(&self, visible: bool) {
        {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.visible = visible;
        }
        self.item_change(ItemChange::ItemVisibleHasChanged(visible));
    }

    /// Sets current render size and position (`renderSize()`, `renderPosition()`).
    pub fn set_render_geometry(&self, size: SizeF, position: PointF) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.render_size = size;
        guard.render_position = position;
    }

    /// `VideoSurface::invalidatePosition()`
    pub fn invalidate_position(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.old_render_position = PointF::new(-1.0, -1.0);
    }

    /// `VideoSurface::qtMouseButton2VLC(Qt::MouseButton qtButton)`
    pub fn qt_mouse_button_to_vlc(qt_button: QtMouseButton) -> i32 {
        match qt_button {
            QtMouseButton::LeftButton => VLC_MOUSE_BUTTON_LEFT,
            QtMouseButton::RightButton => VLC_MOUSE_BUTTON_RIGHT,
            QtMouseButton::MiddleButton => VLC_MOUSE_BUTTON_MIDDLE,
            _ => -1,
        }
    }

    /// `VideoSurface::mousePressEvent(QMouseEvent* event)`
    pub fn mouse_press_event(&self, event: &mut MouseEvent) {
        let vlc_button = Self::qt_mouse_button_to_vlc(event.button);
        if vlc_button >= 0 {
            let provider = {
                let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                guard
                    .emitted_signals
                    .push(SurfaceSignal::MousePressed(vlc_button));
                guard.provider.clone()
            };
            event.accept();
            if let Some(p) = provider {
                p.on_mouse_pressed(vlc_button);
            }
        } else {
            event.ignore();
        }
    }

    /// `VideoSurface::mouseReleaseEvent(QMouseEvent* event)`
    pub fn mouse_release_event(&self, event: &mut MouseEvent) {
        let vlc_button = Self::qt_mouse_button_to_vlc(event.button);
        if vlc_button >= 0 {
            let provider = {
                let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                guard
                    .emitted_signals
                    .push(SurfaceSignal::MouseReleased(vlc_button));
                guard.provider.clone()
            };
            event.accept();
            if let Some(p) = provider {
                p.on_mouse_released(vlc_button);
            }
        } else {
            event.ignore();
        }
    }

    /// `VideoSurface::mouseMoveEvent(QMouseEvent* event)`
    pub fn mouse_move_event(&self, event: &mut MouseEvent) {
        let (x, y, provider) = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if !guard.has_window {
                return;
            }
            let dpr = guard.window_effective_dpr;
            let x = (event.position.x * dpr) as f32;
            let y = (event.position.y * dpr) as f32;
            guard
                .emitted_signals
                .push(SurfaceSignal::MouseMoved(x, y));
            (x, y, guard.provider.clone())
        };
        event.accept();
        if let Some(p) = provider {
            p.on_mouse_moved(x, y);
        }
    }

    /// `VideoSurface::hoverEnterEvent(QHoverEvent* event)`
    pub fn hover_enter_event(&self, event: &mut HoverEvent) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.hovered {
            guard.hovered = true;
            guard
                .emitted_signals
                .push(SurfaceSignal::HoveredChanged(true));
        }
        event.accept();
    }

    /// `VideoSurface::hoverMoveEvent(QHoverEvent* event)`
    pub fn hover_move_event(&self, event: &mut HoverEvent) {
        let current_pos = event.position;
        let moved = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if current_pos != guard.old_hover_pos {
                if !guard.has_window {
                    return;
                }
                let dpr = guard.window_effective_dpr;
                let x = (current_pos.x * dpr) as f32;
                let y = (current_pos.y * dpr) as f32;
                guard
                    .emitted_signals
                    .push(SurfaceSignal::MouseMoved(x, y));
                guard.old_hover_pos = current_pos;
                Some((x, y, guard.provider.clone()))
            } else {
                None
            }
        };
        event.accept();
        if let Some((x, y, Some(p))) = moved {
            p.on_mouse_moved(x, y);
        }
    }

    /// `VideoSurface::hoverLeaveEvent(QHoverEvent* event)`
    pub fn hover_leave_event(&self, event: &mut HoverEvent) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.hovered {
            guard.hovered = false;
            guard
                .emitted_signals
                .push(SurfaceSignal::HoveredChanged(false));
        }
        event.accept();
    }

    /// `VideoSurface::mouseDoubleClickEvent(QMouseEvent* event)`
    pub fn mouse_double_click_event(&self, event: &mut MouseEvent) {
        let vlc_button = Self::qt_mouse_button_to_vlc(event.button);
        if vlc_button >= 0 {
            let provider = {
                let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                guard
                    .emitted_signals
                    .push(SurfaceSignal::MouseDblClicked(vlc_button));
                guard.provider.clone()
            };
            event.accept();
            if let Some(p) = provider {
                p.on_mouse_double_click(vlc_button);
            }
        } else {
            event.ignore();
        }
    }

    /// `VideoSurface::keyPressEvent(QKeyEvent* event)`
    pub fn key_press_event(&self, event: &mut KeyEvent) {
        let provider = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard
                .emitted_signals
                .push(SurfaceSignal::KeyPressed(event.key, event.modifiers));
            guard.provider.clone()
        };
        event.ignore();
        if let Some(p) = provider {
            p.on_key_pressed(event.key, event.modifiers);
        }
    }

    /// `VideoSurface::wheelEvent(QWheelEvent* event)`
    pub fn wheel_event(&self, event: &mut WheelEvent) {
        let (keys, provider) = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let keys = guard.wheel_event_converter.wheel_event(event);
            (keys, guard.provider.clone())
        };
        event.accept();
        if let Some(p) = provider {
            for key in keys {
                p.on_mouse_wheeled(key);
            }
        }
    }

    /// `VideoSurface::getCursorShape() const`
    pub fn cursor_shape(&self) -> QtCursorShape {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .cursor_shape
    }

    /// `VideoSurface::setCursorShape(Qt::CursorShape shape)`
    pub fn set_cursor_shape(&self, shape: QtCursorShape) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.cursor_shape = shape;
    }

    /// `VideoSurface::synchronize()`
    pub fn synchronize(&self) {
        let (props, provider) = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let size = guard.render_size;
            let position = guard.render_position;
            let dpr = guard.dpr;

            let mut new_size: Option<SizeF> = None;
            let mut new_position: Option<PointF> = None;
            let mut new_scale: Option<f64> = None;

            if (guard.all_dirty || guard.dpr_dirty || guard.old_render_size != size)
                && !size.is_empty()
            {
                new_size = Some(size.scaled(dpr));
                guard.old_render_size = size;
            }

            if (guard.all_dirty || guard.dpr_dirty || guard.old_render_position != position)
                && position.x >= 0.0
                && position.y >= 0.0
            {
                new_position = Some(position.scaled(dpr));
                guard.old_render_position = position;
            }

            if guard.all_dirty || guard.dpr_dirty {
                new_scale = Some(dpr);
                guard.dpr_dirty = false;
            }

            guard.all_dirty = false;

            if new_position.is_some() || new_size.is_some() || new_scale.is_some() {
                guard
                    .emitted_signals
                    .push(SurfaceSignal::SurfacePropertiesChanged {
                        size: new_size,
                        position: new_position,
                        scale: new_scale,
                    });
                (
                    Some((new_size, new_position, new_scale)),
                    guard.provider.clone(),
                )
            } else {
                (None, None)
            }
        };

        if let (Some((new_size, new_position, new_scale)), Some(p)) = (props, provider) {
            p.on_surface_properties_changed(new_size, new_position, new_scale);
        }
    }

    /// `VideoSurface::itemChange(ItemChange change, const ItemChangeData& value)`
    pub fn item_change(&self, change: ItemChange) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match change {
            ItemChange::ItemSceneChange { has_window } => {
                guard.synch_connection = None;
                if has_window {
                    // Explicit fallthrough to ItemDevicePixelRatioHasChanged.
                    guard.dpr_changed = true;
                    if guard.item_has_contents {
                        guard.update_requests = guard.update_requests.saturating_add(1);
                    }
                }
            }
            ItemChange::ItemDevicePixelRatioHasChanged => {
                guard.dpr_changed = true;
                if guard.item_has_contents {
                    guard.update_requests = guard.update_requests.saturating_add(1);
                }
            }
            ItemChange::ItemVisibleHasChanged(visible) => {
                guard.visible = visible;
                if !visible {
                    guard.synch_connection = None;
                }
            }
            ItemChange::Other => {}
        }
    }

    /// `VideoSurface::setVideoSurfaceProvider(VideoSurfaceProvider* newVideoSurfaceProvider)`
    pub fn set_video_surface_provider(&self, new_provider: Option<VideoSurfaceProvider>) {
        let (self_id, old_provider) = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if guard.provider == new_provider {
                return;
            }
            (guard.id, guard.provider.clone())
        };

        if let Some(old) = old_provider {
            if let Some(attached) = old.video_surface() {
                if attached.id() == self_id {
                    old.set_video_surface_weak(Weak::new());
                }
            }
        }

        if let Some(ref new_p) = new_provider {
            if let Some(current) = new_p.video_surface() {
                if current.id() != self_id {
                    current.set_video_surface_provider(None);
                }
            }
            new_p.set_video_surface_weak(Arc::downgrade(&self.inner));
        }

        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.provider = new_provider;
        if guard.provider.is_some() {
            guard.item_has_contents = true;
            guard.update_requests = guard.update_requests.saturating_add(1);
        } else {
            guard.item_has_contents = false;
            guard.synch_connection = None;
        }
        guard
            .emitted_signals
            .push(SurfaceSignal::VideoSurfaceProviderChanged);
    }

    /// Slot invoked when the connected provider emits `videoEnabledChanged(bool)`.
    fn on_video_enabled_changed(&self, enabled: bool) {
        if enabled {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.video_enabled_changed = true;
            if guard.item_has_contents {
                guard.update_requests = guard.update_requests.saturating_add(1);
            }
        }
    }

    /// `VideoSurface::updatePaintNode(QSGNode* node, UpdatePaintNodeData* data)`
    pub fn update_paint_node(&self) -> VlcResult<PaintNodeStatus> {
        let (has_window, visible, provider, has_synch, dpr_changed, window_dpr, video_enabled) = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            (
                guard.has_window,
                guard.visible,
                guard.provider.clone(),
                guard.synch_connection.is_some(),
                guard.dpr_changed,
                guard.window_effective_dpr,
                guard.video_enabled_changed,
            )
        };

        if !has_window {
            return Err(VlcError::NoObj);
        }

        let Some(provider) = provider else {
            return Ok(PaintNodeStatus::UnchangedNoProvider);
        };

        let threaded = provider.supports_threaded_surface_updates();

        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !has_synch && visible && guard.synch_connection.is_none() {
            guard.synch_connection = Some(if threaded {
                SynchConnection::AfterRenderingDirect
            } else {
                SynchConnection::AfterAnimating
            });
        }

        if dpr_changed {
            guard.dpr = window_dpr;
            guard.dpr_dirty = true;
            guard.dpr_changed = false;
        }

        if video_enabled {
            guard.all_dirty = true;
            guard.video_enabled_changed = false;
        }

        Ok(PaintNodeStatus::Updated {
            synch_connection: guard.synch_connection,
        })
    }

    /// Drains recorded surface signals for inspection/testing.
    pub fn take_signals(&self) -> Vec<SurfaceSignal> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut guard.emitted_signals)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_button_mapping_and_events_report_to_vlc_window() {
        assert_eq!(
            VideoSurface::qt_mouse_button_to_vlc(QtMouseButton::LeftButton),
            0
        );
        assert_eq!(
            VideoSurface::qt_mouse_button_to_vlc(QtMouseButton::MiddleButton),
            1
        );
        assert_eq!(
            VideoSurface::qt_mouse_button_to_vlc(QtMouseButton::RightButton),
            2
        );
        assert_eq!(
            VideoSurface::qt_mouse_button_to_vlc(QtMouseButton::BackButton),
            -1
        );

        let window = RecordingVlcWindow::new();
        let provider = VideoSurfaceProvider::new(false);
        provider.enable(window.clone());

        let surface = VideoSurface::new();
        surface.set_video_surface_provider(Some(provider.clone()));

        let mut press = MouseEvent::new(QtMouseButton::LeftButton, PointF::new(10.0, 20.0));
        surface.mouse_press_event(&mut press);
        assert_eq!(press.accepted, Some(true));

        let mut ignored = MouseEvent::new(QtMouseButton::BackButton, PointF::new(10.0, 20.0));
        surface.mouse_press_event(&mut ignored);
        assert_eq!(ignored.accepted, Some(false));

        let mut dbl = MouseEvent::new(QtMouseButton::RightButton, PointF::new(10.0, 20.0));
        surface.mouse_double_click_event(&mut dbl);
        assert_eq!(dbl.accepted, Some(true));

        let mut rel = MouseEvent::new(QtMouseButton::MiddleButton, PointF::new(10.0, 20.0));
        surface.mouse_release_event(&mut rel);
        assert_eq!(rel.accepted, Some(true));

        assert_eq!(
            window.take_reports(),
            vec![
                VlcWindowReport::MousePressed { button: 0 },
                VlcWindowReport::MouseDoubleClick { button: 2 },
                VlcWindowReport::MouseReleased { button: 1 },
            ]
        );
    }

    #[test]
    fn hover_and_mouse_move_scale_by_dpr_and_deduplicate_hover() {
        let window = RecordingVlcWindow::new();
        let provider = VideoSurfaceProvider::new(false);
        provider.enable(window.clone());

        let surface = VideoSurface::new();
        surface.set_window_state(true, 2.0);
        surface.set_video_surface_provider(Some(provider));

        let mut enter = HoverEvent::new(PointF::new(0.0, 0.0));
        surface.hover_enter_event(&mut enter);
        assert!(surface.hovered());
        assert_eq!(enter.accepted, Some(true));

        // Duplicate hover at (0.0, 0.0) matches initial old_hover_pos -> no move emitted.
        let mut h_same = HoverEvent::new(PointF::new(0.0, 0.0));
        surface.hover_move_event(&mut h_same);
        assert_eq!(h_same.accepted, Some(true));
        assert!(window.take_reports().is_empty());

        let mut h_move = HoverEvent::new(PointF::new(12.5, 7.5));
        surface.hover_move_event(&mut h_move);
        assert_eq!(h_move.accepted, Some(true));
        assert_eq!(
            window.take_reports(),
            vec![VlcWindowReport::MouseMoved { x: 25.0, y: 15.0 }]
        );

        let mut leave = HoverEvent::new(PointF::new(12.5, 7.5));
        surface.hover_leave_event(&mut leave);
        assert!(!surface.hovered());
        assert_eq!(leave.accepted, Some(true));

        assert_eq!(
            surface.take_signals(),
            vec![
                SurfaceSignal::VideoSurfaceProviderChanged,
                SurfaceSignal::HoveredChanged(true),
                SurfaceSignal::MouseMoved(25.0, 15.0),
                SurfaceSignal::HoveredChanged(false),
            ]
        );
    }

    #[test]
    fn synchronize_update_paint_node_and_item_change_lifecycle() {
        let window = RecordingVlcWindow::new();
        let provider = VideoSurfaceProvider::new(true);
        provider.enable(window.clone());

        let surface = VideoSurface::new();
        assert!(!surface.item_has_contents());
        assert_eq!(
            surface.update_paint_node(),
            Ok(PaintNodeStatus::UnchangedNoProvider)
        );

        surface.set_video_surface_provider(Some(provider.clone()));
        assert!(surface.item_has_contents());

        surface.set_window_state(true, 1.5);
        surface.set_render_geometry(SizeF::new(640.3, 480.2), PointF::new(10.0, 20.0));
        surface.item_change(ItemChange::ItemSceneChange { has_window: true });

        let status = surface.update_paint_node().unwrap();
        assert_eq!(
            status,
            PaintNodeStatus::Updated {
                synch_connection: Some(SynchConnection::AfterRenderingDirect)
            }
        );

        surface.synchronize();
        assert_eq!(
            window.take_reports(),
            vec![VlcWindowReport::Size {
                width: 961,
                height: 721,
            }]
        );

        // Hiding the item disconnects the sync connection.
        surface.set_visible(false);
        assert_eq!(surface.synch_connection(), None);

        // Re-enabling video marks all_dirty so next synchronize re-emits size/pos/scale.
        surface.set_visible(true);
        provider.enable(window.clone());
        let _ = surface.update_paint_node().unwrap();
        surface.synchronize();
        assert_eq!(
            window.take_reports(),
            vec![VlcWindowReport::Size {
                width: 961,
                height: 721,
            }]
        );
    }

    #[test]
    fn provider_rebind_and_key_wheel_events() {
        let window = RecordingVlcWindow::new();
        let provider = VideoSurfaceProvider::new(false);
        provider.enable(window.clone());

        let surface_a = VideoSurface::new();
        let surface_b = VideoSurface::new();

        surface_a.set_video_surface_provider(Some(provider.clone()));
        assert!(surface_a.item_has_contents());

        // Binding provider to surface_b automatically detaches surface_a.
        surface_b.set_video_surface_provider(Some(provider.clone()));
        assert!(!surface_a.item_has_contents());
        assert!(surface_b.item_has_contents());
        assert_eq!(provider.video_surface().unwrap().id(), surface_b.id());

        let mut key_ev = KeyEvent::new('A' as i32, QtKeyboardModifiers::CTRL);
        surface_b.key_press_event(&mut key_ev);
        assert_eq!(key_ev.accepted, Some(false));

        let mut wheel_ev = WheelEvent::new(0, 120);
        surface_b.wheel_event(&mut wheel_ev);
        assert_eq!(wheel_ev.accepted, Some(true));

        provider.on_window_closed();

        assert_eq!(
            window.take_reports(),
            vec![
                VlcWindowReport::KeyPress {
                    key: ('a' as i32) | KEY_MODIFIER_CTRL
                },
                VlcWindowReport::KeyPress {
                    key: KEY_MOUSEWHEELUP
                },
                VlcWindowReport::Close,
            ]
        );

        provider.disable();
        assert!(!provider.is_enabled());
        assert!(!provider.has_video_embed());
    }
}
