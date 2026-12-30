//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_common.cpp`.
//!
//! Preserves upstream VLC provenance (GPL-2.0-or-later / LGPL-2.1-or-later,
//! Copyright (C) 2023 VLC authors and VideoLAN).
//!
//! Provides the windowing and offscreen compositor helpers used by the Qt
//! compositor backends:
//! - [`DummyRenderWindow`]: a minimal raster-surface window with lazy backing
//!   store initialization, expose/update handling, and no-flicker 1x1 flush.
//! - [`OffscreenWindowPrivate`] and [`CompositorOffscreenWindow`]: offscreen
//!   `QQuickWindow` wrapper supporting pseudo-visibility without mapping a real
//!   native window (including the `QTBUG-49054` `visibilityChanged` workaround)
//!   and mutually-exclusive window-state resolution via [`resolve_window_state`].

#[allow(unused_imports)]
use crate::prelude::*;

use std::ops::{BitAnd, BitOr, BitOrAssign};

/// Surface backing type corresponding to `QSurface::SurfaceType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SurfaceType {
    #[default]
    RasterSurface,
    OpenGLSurface,
    VulkanSurface,
    MetalSurface,
    Direct3DSurface,
}

/// Surface pixel format properties corresponding to `QSurfaceFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SurfaceFormat {
    pub alpha_buffer_size: u8,
}

impl SurfaceFormat {
    /// Creates a default `SurfaceFormat`.
    pub const fn new() -> Self {
        Self {
            alpha_buffer_size: 0,
        }
    }

    /// Sets the alpha channel buffer size in bits (`QSurfaceFormat::setAlphaBufferSize`).
    pub fn set_alpha_buffer_size(&mut self, size: u8) {
        self.alpha_buffer_size = size;
    }

    /// Returns the configured alpha buffer size in bits.
    pub const fn alpha_buffer_size(&self) -> u8 {
        self.alpha_buffer_size
    }
}

/// 2D integer size corresponding to `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowSize {
    pub width: i32,
    pub height: i32,
}

impl WindowSize {
    /// Creates a new `WindowSize`.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// 2D integer rectangle corresponding to `QRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl WindowRect {
    /// Creates a new `WindowRect`.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Window visibility state corresponding to `QWindow::Visibility`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowVisibility {
    #[default]
    Hidden,
    AutomaticVisibility,
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
}

/// Individual window state corresponding to `Qt::WindowState`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowState {
    #[default]
    NoState,
    Minimized,
    Maximized,
    FullScreen,
    Active,
}

/// Bitmask of window states corresponding to `Qt::WindowStates`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowStates(pub u32);

impl WindowStates {
    pub const NO_STATE: Self = Self(0);
    pub const MINIMIZED: Self = Self(1 << 0);
    pub const MAXIMIZED: Self = Self(1 << 1);
    pub const FULL_SCREEN: Self = Self(1 << 2);
    pub const ACTIVE: Self = Self(1 << 3);

    /// Returns `true` if all bits in `flag` are set in `self`.
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    /// Returns `true` if any bit in `flag` is set in `self`.
    pub const fn intersects(self, flag: Self) -> bool {
        (self.0 & flag.0) != 0
    }
}

impl From<WindowState> for WindowStates {
    fn from(state: WindowState) -> Self {
        match state {
            WindowState::NoState => Self::NO_STATE,
            WindowState::Minimized => Self::MINIMIZED,
            WindowState::Maximized => Self::MAXIMIZED,
            WindowState::FullScreen => Self::FULL_SCREEN,
            WindowState::Active => Self::ACTIVE,
        }
    }
}

impl BitOr for WindowStates {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for WindowStates {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for WindowStates {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Window event variants handled by `DummyRenderWindow::event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowEvent {
    UpdateRequest,
    Expose,
    Resize(WindowSize),
    Other(u32),
}

/// Software raster backing store corresponding to `QBackingStore`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BackingStore {
    size: WindowSize,
    flushed_rects: Vec<WindowRect>,
}

impl BackingStore {
    /// Creates a new `BackingStore` matching the current window size.
    pub fn new(size: WindowSize) -> Self {
        Self {
            size,
            flushed_rects: Vec::new(),
        }
    }

    /// Returns the current size of the backing store.
    pub const fn size(&self) -> WindowSize {
        self.size
    }

    /// Resizes the backing store (`QBackingStore::resize`).
    pub fn resize(&mut self, size: WindowSize) {
        self.size = size;
    }

    /// Flushes the given region (`QBackingStore::flush`).
    pub fn flush(&mut self, rect: WindowRect) {
        self.flushed_rects.push(rect);
    }

    /// Returns the recorded flush rectangles in order.
    pub fn flushed_rects(&self) -> &[WindowRect] {
        &self.flushed_rects
    }

    /// Returns the total number of flush operations performed.
    pub fn flush_count(&self) -> usize {
        self.flushed_rects.len()
    }
}

/// Accessible root descriptor returned by `DummyRenderWindow::accessible_root`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AccessibleInterface {
    pub role_name: &'static str,
    pub parent_id: Option<u64>,
    pub size: WindowSize,
}

/// Minimal raster window with no drawn content (`vlc::DummyRenderWindow`).
///
/// Useful on Linux platforms to provide a window that can be drawn into, using
/// a bare `QWindow` that otherwise tends to freeze on resize.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DummyRenderWindow {
    parent_id: Option<u64>,
    surface_type: SurfaceType,
    format: SurfaceFormat,
    size: WindowSize,
    exposed: bool,
    update_requests: u64,
    backing_store: Option<BackingStore>,
    initialized: bool,
    accessibility_enabled: bool,
}

impl Default for DummyRenderWindow {
    fn default() -> Self {
        Self::new(None)
    }
}

impl DummyRenderWindow {
    /// Constructs a `DummyRenderWindow` with `RasterSurface` and 8-bit alpha format.
    pub fn new(parent_id: Option<u64>) -> Self {
        let mut fmt = SurfaceFormat::new();
        fmt.set_alpha_buffer_size(8);
        Self {
            parent_id,
            surface_type: SurfaceType::RasterSurface,
            format: fmt,
            size: WindowSize::default(),
            exposed: false,
            update_requests: 0,
            backing_store: None,
            initialized: false,
            accessibility_enabled: true,
        }
    }

    /// Returns the optional parent window identifier.
    pub const fn parent_id(&self) -> Option<u64> {
        self.parent_id
    }

    /// Returns the configured surface type (`RasterSurface` by default).
    pub const fn surface_type(&self) -> SurfaceType {
        self.surface_type
    }

    /// Sets the surface type (`QWindow::setSurfaceType`).
    pub fn set_surface_type(&mut self, surface_type: SurfaceType) {
        self.surface_type = surface_type;
    }

    /// Returns the surface format (`QWindow::format`).
    pub const fn format(&self) -> SurfaceFormat {
        self.format
    }

    /// Sets the surface format (`QWindow::setFormat`).
    pub fn set_format(&mut self, format: SurfaceFormat) {
        self.format = format;
    }

    /// Returns the current window size (`QWindow::size`).
    pub const fn size(&self) -> WindowSize {
        self.size
    }

    /// Returns the window width (`QWindow::width`).
    pub const fn width(&self) -> i32 {
        self.size.width
    }

    /// Returns the window height (`QWindow::height`).
    pub const fn height(&self) -> i32 {
        self.size.height
    }

    /// Sets the window size directly.
    pub fn set_size(&mut self, size: WindowSize) {
        self.size = size;
    }

    /// Returns whether the window is currently exposed (`QWindow::isExposed`).
    pub const fn is_exposed(&self) -> bool {
        self.exposed
    }

    /// Sets the exposed state of the window.
    pub fn set_exposed(&mut self, exposed: bool) {
        self.exposed = exposed;
    }

    /// Schedules a window update (`QWindow::requestUpdate`).
    pub fn request_update(&mut self) {
        self.update_requests = self.update_requests.saturating_add(1);
    }

    /// Returns the number of update requests issued.
    pub const fn update_requests(&self) -> u64 {
        self.update_requests
    }

    /// Returns whether the backing store has been initialized.
    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Returns a reference to the internal backing store, if initialized.
    pub const fn backing_store(&self) -> Option<&BackingStore> {
        self.backing_store.as_ref()
    }

    /// Configures whether accessibility queries are enabled (`!QT_NO_ACCESSIBILITY`).
    pub fn set_accessibility_enabled(&mut self, enabled: bool) {
        self.accessibility_enabled = enabled;
    }

    /// Queries the accessible interface root (`DummyRenderWindow::accessibleRoot`).
    ///
    /// Returns `None` when accessibility is disabled (mirroring `QT_NO_ACCESSIBILITY`).
    pub fn accessible_root(&self) -> Option<AccessibleInterface> {
        if self.accessibility_enabled {
            Some(AccessibleInterface {
                role_name: "Window",
                parent_id: self.parent_id,
                size: self.size,
            })
        } else {
            None
        }
    }

    /// Handles window events (`DummyRenderWindow::event`).
    ///
    /// - `UpdateRequest` triggers `render()` and returns `true`.
    /// - `Expose` triggers `request_update()` if exposed and returns `true`.
    /// - Other events fall through to base `QWindow::event` handling (`false`).
    pub fn event(&mut self, event: WindowEvent) -> bool {
        match event {
            WindowEvent::UpdateRequest => {
                self.render();
                true
            }
            WindowEvent::Expose => {
                if self.is_exposed() {
                    self.request_update();
                }
                true
            }
            WindowEvent::Resize(new_size) => {
                self.size = new_size;
                self.resize_event(new_size);
                false
            }
            WindowEvent::Other(_) => false,
        }
    }

    /// Handles window resize events (`DummyRenderWindow::resizeEvent`).
    ///
    /// Matches upstream behavior: returns early if no backing store exists yet,
    /// ensures initialization, and resizes the backing store.
    pub fn resize_event(&mut self, new_size: WindowSize) {
        if self.backing_store.is_none() {
            return;
        }
        if !self.initialized {
            self.init();
        }
        if let Some(store) = self.backing_store.as_mut() {
            store.resize(new_size);
        }
    }

    /// Lazily initializes the backing store (`DummyRenderWindow::init`).
    fn init(&mut self) {
        if self.initialized {
            return;
        }
        self.initialized = true;
        self.backing_store = Some(BackingStore::new(self.size));
    }

    /// Performs a minimal non-flickering flush (`DummyRenderWindow::render`).
    pub fn render(&mut self) {
        if !self.initialized {
            self.init();
        }
        if !self.is_exposed() {
            return;
        }
        let _rect = WindowRect::new(0, 0, self.width(), self.height());
        let current_size = self.size();
        if let Some(store) = self.backing_store.as_mut() {
            if store.size() != current_size {
                store.resize(current_size);
            }
            // Note: we don't need to actually use our backing store;
            // drawing anything would just lead to flickering.
            store.flush(WindowRect::new(0, 0, 1, 1));
        }
    }

    /// Fallible render helper validating positive dimensions before rendering.
    pub fn render_checked(&mut self) -> VlcResult<()> {
        if self.size.width < 0 || self.size.height < 0 {
            return Err(VlcError::InvalidArg(
                "DummyRenderWindow dimensions cannot be negative".to_string(),
            ));
        }
        self.render();
        Ok(())
    }
}

/// Handle representing `QQuickRenderControl` passed to [`CompositorOffscreenWindow`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QuickRenderControl {
    pub id: u64,
    pub label: String,
}

impl QuickRenderControl {
    /// Creates a new `QuickRenderControl` descriptor.
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Signals emitted by [`OffscreenWindowPrivate`] / [`CompositorOffscreenWindow`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OffscreenWindowSignal {
    VisibleChanged(bool),
    VisibilityChanged(WindowVisibility),
}

/// Private implementation mirroring `OffscreenWindowPrivate` (`QT_QUICK_PRIVATE`).
///
/// Tracks pseudo-visibility while keeping the underlying native window unmapped,
/// emitting `visibleChanged` and `visibilityChanged` (workaround for `QTBUG-49054`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OffscreenWindowPrivate {
    visible: bool,
    visibility: WindowVisibility,
    emitted_signals: Vec<OffscreenWindowSignal>,
}

impl OffscreenWindowPrivate {
    /// Creates a new hidden `OffscreenWindowPrivate`.
    pub fn new() -> Self {
        Self {
            visible: false,
            visibility: WindowVisibility::Hidden,
            emitted_signals: Vec::new(),
        }
    }

    /// Returns the pseudo-visible flag.
    pub const fn visible(&self) -> bool {
        self.visible
    }

    /// Returns the tracked visibility enum.
    pub const fn visibility(&self) -> WindowVisibility {
        self.visibility
    }

    /// Returns all signals emitted so far.
    pub fn emitted_signals(&self) -> &[OffscreenWindowSignal] {
        &self.emitted_signals
    }

    /// Clears the recorded signal log.
    pub fn clear_signals(&mut self) {
        self.emitted_signals.clear();
    }

    /// Updates visibility state and emits `visibleChanged` + `visibilityChanged`
    /// (`OffscreenWindowPrivate::setVisible`).
    pub fn set_visible(&mut self, new_visible: bool) {
        if self.visible != new_visible {
            self.visible = new_visible;
            self.emitted_signals
                .push(OffscreenWindowSignal::VisibleChanged(new_visible));
            // This stays always invisible; update reported visibility only.
            self.visibility = if new_visible {
                WindowVisibility::Windowed
            } else {
                WindowVisibility::Hidden
            };
            // Workaround for QTBUG-49054.
            self.emitted_signals
                .push(OffscreenWindowSignal::VisibilityChanged(self.visibility));
        }
    }
}

/// Resolves a `Qt::WindowStates` bitmask into a single mutually-exclusive `Qt::WindowState`.
///
/// Mirrors `resolveWindowState` in `compositor_common.cpp`:
/// - At most one of `Minimized`, `Maximized`, `FullScreen` is returned (in that priority).
/// - `Active` is ignored; no matching state yields `WindowState::NoState` ("windowed").
pub const fn resolve_window_state(states: WindowStates) -> WindowState {
    if states.intersects(WindowStates::MINIMIZED) {
        return WindowState::Minimized;
    }
    if states.intersects(WindowStates::MAXIMIZED) {
        return WindowState::Maximized;
    }
    if states.intersects(WindowStates::FULL_SCREEN) {
        return WindowState::FullScreen;
    }
    // No state means "windowed" - we ignore Qt::WindowActive.
    WindowState::NoState
}

/// Offscreen `QQuickWindow` wrapper (`vlc::CompositorOffscreenWindow`).
///
/// Supports both the `QT_QUICK_PRIVATE` mode (pseudo-visibility + `resolve_window_state`)
/// and the fallback public-Qt mode (`set_pseudo_visible` is a no-op and
/// `set_window_state_ext` sets state directly).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CompositorOffscreenWindow {
    render_control: QuickRenderControl,
    quick_private: bool,
    window_state: WindowState,
    window_states_raw: WindowStates,
    private_state: OffscreenWindowPrivate,
}

impl CompositorOffscreenWindow {
    /// Constructs a `CompositorOffscreenWindow` with `QT_QUICK_PRIVATE` enabled.
    pub fn new(render_control: QuickRenderControl) -> Self {
        Self::with_quick_private(render_control, true)
    }

    /// Constructs a `CompositorOffscreenWindow`, explicitly selecting whether
    /// `QT_QUICK_PRIVATE` semantics are active.
    pub fn with_quick_private(render_control: QuickRenderControl, quick_private: bool) -> Self {
        Self {
            render_control,
            quick_private,
            window_state: WindowState::NoState,
            window_states_raw: WindowStates::NO_STATE,
            private_state: OffscreenWindowPrivate::new(),
        }
    }

    /// Returns the associated render control descriptor.
    pub const fn render_control(&self) -> &QuickRenderControl {
        &self.render_control
    }

    /// Returns whether `QT_QUICK_PRIVATE` behavior is enabled.
    pub const fn has_quick_private(&self) -> bool {
        self.quick_private
    }

    /// Returns the resolved single `WindowState`.
    pub const fn window_state(&self) -> WindowState {
        self.window_state
    }

    /// Returns the raw `WindowStates` passed to `set_window_state_ext`.
    pub const fn window_states_raw(&self) -> WindowStates {
        self.window_states_raw
    }

    /// Returns the pseudo-visibility state tracked by `OffscreenWindowPrivate`.
    pub const fn is_pseudo_visible(&self) -> bool {
        self.private_state.visible()
    }

    /// Returns the tracked visibility enum.
    pub const fn visibility(&self) -> WindowVisibility {
        self.private_state.visibility()
    }

    /// Returns emitted visibility signals.
    pub fn emitted_signals(&self) -> &[OffscreenWindowSignal] {
        self.private_state.emitted_signals()
    }

    /// Sets the window state (`CompositorOffscreenWindow::setWindowStateExt`).
    ///
    /// In `QT_QUICK_PRIVATE` mode, resolves bitflags via [`resolve_window_state`].
    /// Otherwise sets the resolved state directly from `states`.
    pub fn set_window_state_ext(&mut self, states: WindowStates) {
        self.window_states_raw = states;
        if self.quick_private {
            self.window_state = resolve_window_state(states);
        } else {
            self.window_state = if states == WindowStates::ACTIVE {
                WindowState::Active
            } else {
                resolve_window_state(states)
            };
        }
    }

    /// Sets pseudo-visibility (`CompositorOffscreenWindow::setPseudoVisible`).
    ///
    /// In `QT_QUICK_PRIVATE` mode, calls `OffscreenWindowPrivate::set_visible`.
    /// Without `QT_QUICK_PRIVATE`, intentionally does nothing so the native
    /// window is neither created nor shown.
    pub fn set_pseudo_visible(&mut self, visible: bool) {
        if self.quick_private {
            self.private_state.set_visible(visible);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dummy_render_window_defaults_and_accessibility() {
        let mut win = DummyRenderWindow::new(Some(42));
        assert_eq!(win.parent_id(), Some(42));
        assert_eq!(win.surface_type(), SurfaceType::RasterSurface);
        assert_eq!(win.format().alpha_buffer_size(), 8);
        assert!(!win.is_initialized());
        assert!(win.accessible_root().is_some());

        win.set_accessibility_enabled(false);
        assert!(win.accessible_root().is_none());
    }

    #[test]
    fn dummy_render_window_expose_resize_and_flush() {
        let mut win = DummyRenderWindow::new(None);
        win.set_size(WindowSize::new(640, 480));

        // Resize before init is a no-op because backing_store is None.
        win.resize_event(WindowSize::new(800, 600));
        assert!(!win.is_initialized());
        assert!(win.backing_store().is_none());

        // Expose while unexposed does not request update.
        assert!(win.event(WindowEvent::Expose));
        assert_eq!(win.update_requests(), 0);

        // Expose while exposed requests an update.
        win.set_exposed(true);
        assert!(win.event(WindowEvent::Expose));
        assert_eq!(win.update_requests(), 1);

        // UpdateRequest initializes backing store and flushes 1x1 rect.
        assert!(win.event(WindowEvent::UpdateRequest));
        assert!(win.is_initialized());
        let store = win.backing_store().expect("backing store initialized");
        assert_eq!(store.size(), WindowSize::new(640, 480));
        assert_eq!(store.flushed_rects(), &[WindowRect::new(0, 0, 1, 1)]);

        // Subsequent resize resizes the existing backing store.
        win.set_size(WindowSize::new(1280, 720));
        win.render();
        let store = win.backing_store().expect("backing store present");
        assert_eq!(store.size(), WindowSize::new(1280, 720));
        assert_eq!(store.flush_count(), 2);
    }

    #[test]
    fn resolve_window_state_precedence() {
        assert_eq!(resolve_window_state(WindowStates::NO_STATE), WindowState::NoState);
        assert_eq!(resolve_window_state(WindowStates::ACTIVE), WindowState::NoState);
        assert_eq!(
            resolve_window_state(WindowStates::FULL_SCREEN | WindowStates::ACTIVE),
            WindowState::FullScreen
        );
        assert_eq!(
            resolve_window_state(WindowStates::MAXIMIZED | WindowStates::FULL_SCREEN),
            WindowState::Maximized
        );
        assert_eq!(
            resolve_window_state(
                WindowStates::MINIMIZED | WindowStates::MAXIMIZED | WindowStates::FULL_SCREEN
            ),
            WindowState::Minimized
        );
    }

    #[test]
    fn offscreen_window_pseudo_visible_and_fallback() {
        let rc = QuickRenderControl::new(7, "qt-compositor");
        let mut offscreen = CompositorOffscreenWindow::new(rc.clone());

        // Setting false when already false emits nothing.
        offscreen.set_pseudo_visible(false);
        assert!(offscreen.emitted_signals().is_empty());

        // Transition false -> true emits VisibleChanged(true) and VisibilityChanged(Windowed).
        offscreen.set_pseudo_visible(true);
        assert!(offscreen.is_pseudo_visible());
        assert_eq!(offscreen.visibility(), WindowVisibility::Windowed);
        assert_eq!(
            offscreen.emitted_signals(),
            &[
                OffscreenWindowSignal::VisibleChanged(true),
                OffscreenWindowSignal::VisibilityChanged(WindowVisibility::Windowed),
            ]
        );

        // Transition true -> false emits VisibleChanged(false) and VisibilityChanged(Hidden).
        offscreen.set_pseudo_visible(false);
        assert!(!offscreen.is_pseudo_visible());
        assert_eq!(offscreen.visibility(), WindowVisibility::Hidden);
        assert_eq!(offscreen.emitted_signals().len(), 4);

        // Window state resolution in QT_QUICK_PRIVATE mode ignores Active.
        offscreen.set_window_state_ext(WindowStates::ACTIVE);
        assert_eq!(offscreen.window_state(), WindowState::NoState);

        // Fallback mode without QT_QUICK_PRIVATE makes set_pseudo_visible a no-op.
        let mut fallback = CompositorOffscreenWindow::with_quick_private(rc, false);
        fallback.set_pseudo_visible(true);
        assert!(!fallback.is_pseudo_visible());
        assert!(fallback.emitted_signals().is_empty());
        fallback.set_window_state_ext(WindowStates::ACTIVE);
        assert_eq!(fallback.window_state(), WindowState::Active);
    }
}
