//! Pure-Rust port of `videolan/vlc` header `modules/gui/qt/maininterface/compositor_common.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/maininterface/compositor_common.hpp` (and `compositor_common.cpp`)
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later
//!
//! Provides pure-Rust representations and state machines for:
//! - [`DummyRenderWindow`]: a minimal raster-backed window with no drawn content,
//!   used on platforms such as Linux to supply a drawable window surface without
//!   flicker or resize stalls.
//! - [`CompositorOffscreenWindow`]: an offscreen `QQuickWindow`-equivalent model
//!   that supports pseudo-visibility and normalized window state transitions when
//!   Qt Quick private visibility hooks are available.

#[allow(unused_imports)]
use crate::prelude::*;

/// 2D integer size in device-independent pixels (`QSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowSize {
    pub width: u32,
    pub height: u32,
}

impl WindowSize {
    /// Creates a new [`WindowSize`].
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Returns `true` if either dimension is zero.
    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

/// 2D integer rectangle (`QRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl WindowRect {
    /// Creates a new [`WindowRect`].
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Window surface backing type (`QSurface::SurfaceType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SurfaceType {
    #[default]
    RasterSurface,
    OpenGLSurface,
    VulkanSurface,
}

/// Surface pixel format attributes (`QSurfaceFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SurfaceFormat {
    pub alpha_buffer_size: u8,
    pub red_buffer_size: u8,
    pub green_buffer_size: u8,
    pub blue_buffer_size: u8,
}

impl Default for SurfaceFormat {
    fn default() -> Self {
        Self {
            alpha_buffer_size: 0,
            red_buffer_size: 8,
            green_buffer_size: 8,
            blue_buffer_size: 8,
        }
    }
}

/// Accessible root descriptor returned by [`DummyRenderWindow::accessible_root`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AccessibleInterface {
    pub object_name: String,
    pub role: &'static str,
}

/// Minimal software backing store (`QBackingStore`) owned by [`DummyRenderWindow`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BackingStore {
    size: WindowSize,
    flush_count: u64,
    last_flushed_rect: Option<WindowRect>,
}

impl BackingStore {
    /// Creates a backing store sized to `initial_size`.
    pub const fn new(initial_size: WindowSize) -> Self {
        Self {
            size: initial_size,
            flush_count: 0,
            last_flushed_rect: None,
        }
    }

    /// Returns the current backing-store size.
    pub const fn size(&self) -> WindowSize {
        self.size
    }

    /// Resizes the backing store buffer.
    pub fn resize(&mut self, new_size: WindowSize) {
        self.size = new_size;
    }

    /// Flushes the given region (`QBackingStore::flush`).
    pub fn flush(&mut self, rect: WindowRect) {
        self.flush_count = self.flush_count.saturating_add(1);
        self.last_flushed_rect = Some(rect);
    }

    /// Number of flushes performed since creation.
    pub const fn flush_count(&self) -> u64 {
        self.flush_count
    }

    /// Most recently flushed rectangle, if any.
    pub const fn last_flushed_rect(&self) -> Option<WindowRect> {
        self.last_flushed_rect
    }
}

/// Window event types dispatched to [`DummyRenderWindow::event`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum WindowEvent {
    UpdateRequest,
    Expose,
    Resize(WindowSize),
    Other(u32),
}

/// A minimal window with no drawn content (`vlc::DummyRenderWindow`).
///
/// Useful on platforms such as Linux to provide a bare window handle that can be
/// drawn into externally while avoiding resize freezes and flicker.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DummyRenderWindow {
    parent_id: Option<u64>,
    surface_type: SurfaceType,
    format: SurfaceFormat,
    size: WindowSize,
    exposed: bool,
    update_requested: bool,
    accessibility_enabled: bool,
    backing_store: Option<BackingStore>,
    initialized: bool,
}

impl Default for DummyRenderWindow {
    fn default() -> Self {
        Self::new(None)
    }
}

impl DummyRenderWindow {
    /// Constructs a [`DummyRenderWindow`] with an optional parent window ID.
    ///
    /// Configures `SurfaceType::RasterSurface` and an 8-bit alpha channel,
    /// matching `DummyRenderWindow::DummyRenderWindow(QWindow* parent)`.
    pub fn new(parent_id: Option<u64>) -> Self {
        let format = SurfaceFormat {
            alpha_buffer_size: 8,
            ..SurfaceFormat::default()
        };
        Self {
            parent_id,
            surface_type: SurfaceType::RasterSurface,
            format,
            size: WindowSize::default(),
            exposed: false,
            update_requested: false,
            accessibility_enabled: true,
            backing_store: None,
            initialized: false,
        }
    }

    /// Returns the optional parent window identifier.
    pub const fn parent_id(&self) -> Option<u64> {
        self.parent_id
    }

    /// Returns the configured [`SurfaceType`].
    pub const fn surface_type(&self) -> SurfaceType {
        self.surface_type
    }

    /// Returns the configured [`SurfaceFormat`].
    pub const fn format(&self) -> SurfaceFormat {
        self.format
    }

    /// Returns the current window size.
    pub const fn size(&self) -> WindowSize {
        self.size
    }

    /// Returns the window width.
    pub const fn width(&self) -> u32 {
        self.size.width
    }

    /// Returns the window height.
    pub const fn height(&self) -> u32 {
        self.size.height
    }

    /// Sets the exposed state (`QWindow::isExposed`).
    pub fn set_exposed(&mut self, exposed: bool) {
        self.exposed = exposed;
    }

    /// Returns whether the window is currently exposed.
    pub const fn is_exposed(&self) -> bool {
        self.exposed
    }

    /// Enables or disables accessibility root creation (mirrors `QT_NO_ACCESSIBILITY`).
    pub fn set_accessibility_enabled(&mut self, enabled: bool) {
        self.accessibility_enabled = enabled;
    }

    /// Returns whether a pending update has been requested (`QWindow::requestUpdate`).
    pub const fn update_requested(&self) -> bool {
        self.update_requested
    }

    /// Requests a repaint update on the window (`QWindow::requestUpdate`).
    pub fn request_update(&mut self) {
        self.update_requested = true;
    }

    /// Returns whether the internal backing store has been initialized.
    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Returns a reference to the backing store, if initialized.
    pub const fn backing_store(&self) -> Option<&BackingStore> {
        self.backing_store.as_ref()
    }

    /// Queries the accessible root interface (`DummyRenderWindow::accessibleRoot`).
    pub fn accessible_root(&self) -> Option<AccessibleInterface> {
        if !self.accessibility_enabled {
            return None;
        }
        Some(AccessibleInterface {
            object_name: "DummyRenderWindow".to_string(),
            role: "Window",
        })
    }

    /// Processes a window event (`DummyRenderWindow::event`).
    ///
    /// - `UpdateRequest`: clears pending request flag, runs [`Self::render`], returns `true`.
    /// - `Expose`: if exposed, calls [`Self::request_update`], returns `true`.
    /// - `Resize(new_size)`: calls [`Self::resize_event`] and returns `false` (base handled).
    /// - `Other(_)`: delegates to base handler (`false`).
    pub fn event(&mut self, event: WindowEvent) -> bool {
        match event {
            WindowEvent::UpdateRequest => {
                self.update_requested = false;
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
                self.resize_event(new_size);
                false
            }
            WindowEvent::Other(_) => false,
        }
    }

    /// Handles window resize events (`DummyRenderWindow::resizeEvent`).
    pub fn resize_event(&mut self, new_size: WindowSize) {
        self.size = new_size;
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

    /// Renders nothing and flushes a 1x1 rect to avoid flickering (`DummyRenderWindow::render`).
    fn render(&mut self) {
        if !self.initialized {
            self.init();
        }
        if !self.is_exposed() {
            return;
        }
        if let Some(store) = self.backing_store.as_mut() {
            if store.size() != self.size {
                store.resize(self.size);
            }
            // Note: we don't draw anything into the backing store because drawing
            // would cause flickering; flushing (0, 0, 1, 1) satisfies the surface.
            store.flush(WindowRect::new(0, 0, 1, 1));
        }
    }
}

/// Bitflags representing `Qt::WindowStates` / `Qt::WindowState`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowStates(u32);

impl WindowStates {
    pub const NO_STATE: Self = Self(0x0000_0000);
    pub const MINIMIZED: Self = Self(0x0000_0001);
    pub const MAXIMIZED: Self = Self(0x0000_0002);
    pub const FULL_SCREEN: Self = Self(0x0000_0004);
    pub const ACTIVE: Self = Self(0x0000_0008);

    /// Creates a [`WindowStates`] bitmask from raw flags.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the raw flag bits.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if all bits of `other` are present in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Combines two [`WindowStates`] masks.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Mutually exclusive `Qt::WindowState` values.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowState {
    #[default]
    NoState,
    Minimized,
    Maximized,
    FullScreen,
    Active,
}

impl WindowState {
    /// Converts a single [`WindowState`] into its [`WindowStates`] bitmask.
    pub const fn to_states(self) -> WindowStates {
        match self {
            Self::NoState => WindowStates::NO_STATE,
            Self::Minimized => WindowStates::MINIMIZED,
            Self::Maximized => WindowStates::MAXIMIZED,
            Self::FullScreen => WindowStates::FULL_SCREEN,
            Self::Active => WindowStates::ACTIVE,
        }
    }
}

/// Resolves a `Qt::WindowStates` bitmask into a single mutually exclusive
/// `Qt::WindowState`, matching `resolveWindowState` in `compositor_common.cpp`.
///
/// Precedence: `Minimized` > `Maximized` > `FullScreen` > `NoState`
/// (`WindowActive` is intentionally ignored).
pub const fn resolve_window_state(states: WindowStates) -> WindowState {
    if states.contains(WindowStates::MINIMIZED) {
        WindowState::Minimized
    } else if states.contains(WindowStates::MAXIMIZED) {
        WindowState::Maximized
    } else if states.contains(WindowStates::FULL_SCREEN) {
        WindowState::FullScreen
    } else {
        WindowState::NoState
    }
}

/// Window visibility mode (`QWindow::Visibility`).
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

/// Lightweight handle representing a `QQuickRenderControl` passed to [`CompositorOffscreenWindow`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct QuickRenderControl {
    pub id: u64,
}

impl QuickRenderControl {
    /// Creates a new render control descriptor.
    pub const fn new(id: u64) -> Self {
        Self { id }
    }
}

/// Offscreen Quick window that supports faking visibility (`vlc::CompositorOffscreenWindow`).
///
/// When `qt_quick_private_available` is `true`, [`Self::set_pseudo_visible`] toggles
/// the logical `visible` flag and updates `visibility` (`Windowed` vs `Hidden`,
/// working around `QTBUG-49054`) without creating or showing a native OS window.
/// When `qt_quick_private_available` is `false`, `set_pseudo_visible` is a no-op
/// to avoid unintentionally realizing an on-screen window.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CompositorOffscreenWindow {
    render_control: Option<QuickRenderControl>,
    qt_quick_private_available: bool,
    visible: bool,
    visibility: WindowVisibility,
    window_state: WindowState,
    visible_changed_count: u64,
    visibility_changed_count: u64,
}

impl CompositorOffscreenWindow {
    /// Constructs a [`CompositorOffscreenWindow`] bound to an optional render control.
    ///
    /// Defaults `qt_quick_private_available` to `true` (call
    /// [`Self::with_qt_quick_private`] to configure fallback behavior).
    pub const fn new(render_control: Option<QuickRenderControl>) -> Self {
        Self {
            render_control,
            qt_quick_private_available: true,
            visible: false,
            visibility: WindowVisibility::Hidden,
            window_state: WindowState::NoState,
            visible_changed_count: 0,
            visibility_changed_count: 0,
        }
    }

    /// Configures whether `QT_QUICK_PRIVATE` pseudo-visibility hooks are available.
    pub const fn with_qt_quick_private(mut self, available: bool) -> Self {
        self.qt_quick_private_available = available;
        self
    }

    /// Returns the associated [`QuickRenderControl`], if any.
    pub const fn render_control(&self) -> Option<QuickRenderControl> {
        self.render_control
    }

    /// Returns whether `QT_QUICK_PRIVATE` support is enabled.
    pub const fn qt_quick_private_available(&self) -> bool {
        self.qt_quick_private_available
    }

    /// Returns the logical visibility state.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns the current [`WindowVisibility`].
    pub const fn visibility(&self) -> WindowVisibility {
        self.visibility
    }

    /// Returns the current [`WindowState`].
    pub const fn window_state(&self) -> WindowState {
        self.window_state
    }

    /// Returns how many times `visibleChanged` was emitted.
    pub const fn visible_changed_count(&self) -> u64 {
        self.visible_changed_count
    }

    /// Returns how many times `visibilityChanged` was emitted.
    pub const fn visibility_changed_count(&self) -> u64 {
        self.visibility_changed_count
    }

    /// Sets the window state (`CompositorOffscreenWindow::setWindowStateExt`).
    ///
    /// When `QT_QUICK_PRIVATE` is available, normalizes flags via
    /// [`resolve_window_state`] so `WindowActive` or multiple state bits do not
    /// leave an invalid combined state.
    pub fn set_window_state_ext(&mut self, state: WindowState) {
        if self.qt_quick_private_available {
            self.window_state = resolve_window_state(state.to_states());
        } else {
            self.window_state = state;
        }
    }

    /// Sets extended window state from a raw `Qt::WindowStates` bitmask.
    pub fn set_window_states_ext(&mut self, states: WindowStates) {
        self.window_state = resolve_window_state(states);
    }

    /// Sets pseudo-visibility (`CompositorOffscreenWindow::setPseudoVisible`).
    ///
    /// Matches `OffscreenWindowPrivate::setVisible` when `QT_QUICK_PRIVATE` is
    /// available, and is an intentional no-op otherwise.
    pub fn set_pseudo_visible(&mut self, new_visible: bool) {
        if !self.qt_quick_private_available {
            // Do not set the window visible without QT_QUICK_PRIVATE:
            // doing so would create and show an actual native window.
            return;
        }
        if self.visible != new_visible {
            self.visible = new_visible;
            self.visible_changed_count = self.visible_changed_count.saturating_add(1);
            self.visibility = if new_visible {
                WindowVisibility::Windowed
            } else {
                WindowVisibility::Hidden
            };
            self.visibility_changed_count = self.visibility_changed_count.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dummy_render_window_initializes_and_flushes_1x1_when_exposed() {
        let mut win = DummyRenderWindow::new(Some(42));
        assert_eq!(win.parent_id(), Some(42));
        assert_eq!(win.surface_type(), SurfaceType::RasterSurface);
        assert_eq!(win.format().alpha_buffer_size, 8);
        assert!(!win.is_initialized());
        assert!(win.accessible_root().is_some());

        // Expose while unexposed does not request update.
        assert!(win.event(WindowEvent::Expose));
        assert!(!win.update_requested());

        // Expose while exposed triggers update request, then UpdateRequest renders and flushes 1x1.
        win.set_exposed(true);
        win.resize_event(WindowSize::new(1280, 720));
        assert!(win.event(WindowEvent::Expose));
        assert!(win.update_requested());

        assert!(win.event(WindowEvent::UpdateRequest));
        assert!(!win.update_requested());
        assert!(win.is_initialized());

        let store = win.backing_store().expect("backing store initialized");
        assert_eq!(store.size(), WindowSize::new(1280, 720));
        assert_eq!(store.flush_count(), 1);
        assert_eq!(store.last_flushed_rect(), Some(WindowRect::new(0, 0, 1, 1)));
    }

    #[test]
    fn dummy_render_window_resize_only_resizes_existing_backing_store() {
        let mut win = DummyRenderWindow::default();
        win.resize_event(WindowSize::new(640, 480));
        assert!(!win.is_initialized());
        assert!(win.backing_store().is_none());

        win.set_exposed(true);
        assert!(win.event(WindowEvent::UpdateRequest));
        assert!(win.is_initialized());

        assert!(!win.event(WindowEvent::Resize(WindowSize::new(800, 600))));
        assert_eq!(
            win.backing_store().unwrap().size(),
            WindowSize::new(800, 600)
        );
    }

    #[test]
    fn resolve_window_state_precedence_and_active_ignored() {
        assert_eq!(
            resolve_window_state(WindowStates::ACTIVE),
            WindowState::NoState
        );
        assert_eq!(
            resolve_window_state(WindowStates::MINIMIZED.union(WindowStates::MAXIMIZED)),
            WindowState::Minimized
        );
        assert_eq!(
            resolve_window_state(WindowStates::MAXIMIZED.union(WindowStates::FULL_SCREEN)),
            WindowState::Maximized
        );
        assert_eq!(
            resolve_window_state(WindowStates::FULL_SCREEN.union(WindowStates::ACTIVE)),
            WindowState::FullScreen
        );
    }

    #[test]
    fn compositor_offscreen_window_pseudo_visible_respects_qt_quick_private() {
        let mut offscreen = CompositorOffscreenWindow::new(Some(QuickRenderControl::new(7)));
        assert_eq!(offscreen.render_control(), Some(QuickRenderControl::new(7)));
        assert!(!offscreen.is_visible());
        assert_eq!(offscreen.visibility(), WindowVisibility::Hidden);

        // Setting true transitions visible + visibility and emits once each.
        offscreen.set_pseudo_visible(true);
        assert!(offscreen.is_visible());
        assert_eq!(offscreen.visibility(), WindowVisibility::Windowed);
        assert_eq!(offscreen.visible_changed_count(), 1);
        assert_eq!(offscreen.visibility_changed_count(), 1);

        // Idempotent repeat does not emit extra notifications.
        offscreen.set_pseudo_visible(true);
        assert_eq!(offscreen.visible_changed_count(), 1);
        assert_eq!(offscreen.visibility_changed_count(), 1);

        // WindowActive normalizes to NoState when QT_QUICK_PRIVATE is enabled.
        offscreen.set_window_state_ext(WindowState::Active);
        assert_eq!(offscreen.window_state(), WindowState::NoState);

        // Without QT_QUICK_PRIVATE, set_pseudo_visible is a no-op.
        let mut fallback = CompositorOffscreenWindow::new(None).with_qt_quick_private(false);
        fallback.set_pseudo_visible(true);
        assert!(!fallback.is_visible());
        assert_eq!(fallback.visibility(), WindowVisibility::Hidden);
        assert_eq!(fallback.visible_changed_count(), 0);
    }
}
