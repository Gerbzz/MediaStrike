//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/interface_window_handler.cpp`
//! (and its matching declarations in `modules/gui/qt/maininterface/interface_window_handler.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2020 VideoLAN and AUTHORS
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later
//!   VLC port provenance).
//!
//! Implements the Qt main-interface window state machine, geometry save/restore across video
//! embedding, minimum-size scaling, client-side decoration flags, Konami-code easter-egg
//! detector, hotkey / focus-item event filtering, Ctrl+Wheel interface zoom accumulation,
//! Wayland pre-Qt-6.9 hide inhibition, minimize-to-pause / restore-to-play, boss key, and
//! system-tray close interception.

use std::collections::HashMap;

use crate::prelude::*;

/// Default restored window dimensions passed to `QVLCTools::restoreWindowPosition`.
pub const DEFAULT_WINDOW_WIDTH: i32 = 600;
pub const DEFAULT_WINDOW_HEIGHT: i32 = 420;

/// Minimum window dimensions when `MainCtx::isMinimalView()` is active.
pub const MINIMAL_VIEW_MIN_WIDTH: i32 = 128;
pub const MINIMAL_VIEW_MIN_HEIGHT: i32 = 16;

/// Base minimum window dimensions before extended margins and scale factor are applied.
pub const NORMAL_VIEW_BASE_WIDTH: i32 = 320;
pub const NORMAL_VIEW_BASE_HEIGHT: i32 = 360;

/// Standard wheel delta step (120 eighths of a degree = 15 degrees = 1 detent).
pub const WHEEL_DELTA_STEP: i32 = 120;

/// VLC config variable names inherited via `var_InheritBool` / `var_InheritFloat`.
pub const CFG_QT_PAUSE_MINIMIZED: &str = "qt-pause-minimized";
pub const CFG_QT_OPACITY: &str = "qt-opacity";
pub const CFG_QT_NAME_IN_TITLE: &str = "qt-name-in-title";
pub const CFG_QT_CLOSE_TO_SYSTEM_TRAY: &str = "qt-close-to-system-tray";

/// Konami-code easter-egg key sequence (`InterfaceWindowHandler::kc[10]`).
pub const KONAMI_CODE: [QtKey; 10] = [
    QtKey::Up,
    QtKey::Up,
    QtKey::Down,
    QtKey::Down,
    QtKey::Left,
    QtKey::Right,
    QtKey::Left,
    QtKey::Right,
    QtKey::B,
    QtKey::A,
];

/// Abstract Qt key codes used by `InterfaceWindowHandler`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtKey {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    Tab,
    Backtab,
    Other(i32),
}

/// Bitmask of `Qt::KeyboardModifiers`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct KeyboardModifiers(pub u32);

impl KeyboardModifiers {
    pub const NONE: Self = Self(0);
    pub const SHIFT: Self = Self(1 << 0);
    pub const CONTROL: Self = Self(1 << 1);
    pub const ALT: Self = Self(1 << 2);
    pub const META: Self = Self(1 << 3);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Bitmask of `Qt::WindowStates`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowStates(pub u32);

impl WindowStates {
    pub const NONE: Self = Self(0);
    pub const MINIMIZED: Self = Self(1 << 0);
    pub const MAXIMIZED: Self = Self(1 << 1);
    pub const FULL_SCREEN: Self = Self(1 << 2);
    pub const ACTIVE: Self = Self(1 << 3);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

/// Bitmask of `Qt::WindowFlags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowFlags(pub u32);

impl WindowFlags {
    pub const NONE: Self = Self(0);
    pub const FRAMELESS_WINDOW_HINT: Self = Self(1 << 0);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn set(self, flag: Self, enabled: bool) -> Self {
        if enabled {
            Self(self.0 | flag.0)
        } else {
            Self(self.0 & !flag.0)
        }
    }
}

/// `QWindow::Visibility` states.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowVisibility {
    Hidden,
    #[default]
    AutomaticVisibility,
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
}

/// 2D integer size (`QSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowSize {
    pub width: i32,
    pub height: i32,
}

impl WindowSize {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// 2D integer rectangle (`QRect`), where `width <= 0 || height <= 0` is treated as null.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl WindowRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    pub const fn is_null(self) -> bool {
        self.width <= 0 || self.height <= 0
    }
}

/// `PlayerController::PlayingState` subset inspected on minimize/restore.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayingState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// `vlc::Compositor::Type` subset used for pre-Qt-6.9 Wayland hide inhibition.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CompositorType {
    #[default]
    DummyCompositor,
    WaylandCompositor,
    Win7Compositor,
    X11Compositor,
}

/// Client role passed to `WindowStateHolder::holdOnTop` / `holdFullscreen`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowStateSource {
    Interface,
    Video,
}

/// Tracks `WindowStateHolder` holds for on-top and fullscreen states.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WindowStateHolder {
    pub on_top_sources: Vec<WindowStateSource>,
    pub fullscreen_sources: Vec<WindowStateSource>,
}

impl WindowStateHolder {
    pub fn hold_on_top(&mut self, window: &mut WindowState, source: WindowStateSource, hold: bool) {
        Self::update_source_list(&mut self.on_top_sources, source, hold);
        window.always_on_top = !self.on_top_sources.is_empty();
    }

    pub fn hold_fullscreen(
        &mut self,
        window: &mut WindowState,
        source: WindowStateSource,
        hold: bool,
    ) {
        Self::update_source_list(&mut self.fullscreen_sources, source, hold);
        if !self.fullscreen_sources.is_empty() {
            window.visibility = WindowVisibility::FullScreen;
            window.window_states = window.window_states.with(WindowStates::FULL_SCREEN);
        } else if window.visibility == WindowVisibility::FullScreen {
            window.visibility = WindowVisibility::Windowed;
            window.window_states = window.window_states.without(WindowStates::FULL_SCREEN);
        }
    }

    fn update_source_list(
        list: &mut Vec<WindowStateSource>,
        source: WindowStateSource,
        hold: bool,
    ) {
        if hold {
            if !list.contains(&source) {
                list.push(source);
            }
        } else {
            list.retain(|&s| s != source);
        }
    }
}

/// Mirrors `setWindowState(QWindow *window, Qt::WindowState state)` in `interface_window_handler.cpp`
/// (preserving original window states per VLC issue #28071).
pub fn set_window_state(window: &mut WindowState, state: WindowStates) {
    let original = window.window_states;
    window.window_states = original.with(state);
    if state.contains(WindowStates::MINIMIZED) {
        window.visibility = WindowVisibility::Minimized;
    } else if state.contains(WindowStates::MAXIMIZED) {
        window.visibility = WindowVisibility::Maximized;
    } else if state.contains(WindowStates::FULL_SCREEN) {
        window.visibility = WindowVisibility::FullScreen;
    }
}

/// Models the underlying `QWindow` state manipulated by `InterfaceWindowHandler`.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowState {
    pub flags: WindowFlags,
    pub opacity: f32,
    pub title: String,
    pub geometry: WindowRect,
    pub minimum_size: WindowSize,
    pub visibility: WindowVisibility,
    pub window_states: WindowStates,
    pub always_on_top: bool,
    pub active: bool,
    pub raise_count: u32,
    pub alert_count: u32,
    pub event_filter_installed: bool,
    pub saved_position: Option<WindowRect>,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            flags: WindowFlags::NONE,
            opacity: 1.0,
            title: String::new(),
            geometry: WindowRect::new(0, 0, DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT),
            minimum_size: WindowSize::new(NORMAL_VIEW_BASE_WIDTH, NORMAL_VIEW_BASE_HEIGHT),
            visibility: WindowVisibility::Windowed,
            window_states: WindowStates::NONE,
            always_on_top: false,
            active: false,
            raise_count: 0,
            alert_count: 0,
            event_filter_installed: false,
            saved_position: None,
        }
    }
}

impl WindowState {
    pub fn set_flag(&mut self, flag: WindowFlags, enabled: bool) {
        self.flags = self.flags.set(flag, enabled);
    }

    pub fn set_visible(&mut self, visible: bool) {
        if visible {
            if self.visibility == WindowVisibility::Hidden {
                self.visibility = WindowVisibility::Windowed;
            }
        } else {
            self.visibility = WindowVisibility::Hidden;
        }
    }

    pub fn hide(&mut self) {
        self.set_visible(false);
    }

    pub fn show_normal(&mut self) {
        self.visibility = WindowVisibility::Windowed;
        self.window_states = self
            .window_states
            .without(WindowStates::MINIMIZED)
            .without(WindowStates::MAXIMIZED)
            .without(WindowStates::FULL_SCREEN);
    }

    pub fn request_activate(&mut self) {
        self.active = true;
    }

    pub fn raise(&mut self) {
        self.raise_count = self.raise_count.saturating_add(1);
    }

    pub fn alert(&mut self, _msec: i32) {
        self.alert_count = self.alert_count.saturating_add(1);
    }
}

/// Active QML focus item properties inspected by `InterfaceWindowHandler::applyKeyEvent`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FocusItemInfo {
    /// Value of QML property `"visualFocus"`, if defined on the focused item.
    pub visual_focus: Option<bool>,
    /// True if `item->inherits("QQuickTextInput") || item->inherits("QQuickTextEdit")`.
    pub is_text_input_or_edit: bool,
    /// Value of QML property `"activeFocus"`, checked when `visual_focus` is absent on text items.
    pub active_focus: Option<bool>,
}

/// System tray availability state (`QSystemTrayIcon`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct SysTrayState {
    pub available: bool,
    pub visible: bool,
}

/// `MainCtx` state read and updated by `InterfaceWindowHandler`.
#[derive(Debug, Clone, PartialEq)]
pub struct MainCtxState {
    pub use_client_side_decoration: bool,
    pub interface_always_on_top: bool,
    pub hide_after_creation: bool,
    pub minimal_view: bool,
    pub window_extended_margin: i32,
    pub intf_scale_factor: f64,
    pub prefer_hotkeys: bool,
    pub sys_tray: Option<SysTrayState>,
    pub last_reported_visibility: Option<WindowVisibility>,
    pub scale_factor_updates: u32,
    pub dpr_change_count: u32,
    pub window_close_requested: bool,
    pub sent_hotkeys: Vec<(QtKey, KeyboardModifiers)>,
}

impl Default for MainCtxState {
    fn default() -> Self {
        Self {
            use_client_side_decoration: false,
            interface_always_on_top: false,
            hide_after_creation: false,
            minimal_view: false,
            window_extended_margin: 0,
            intf_scale_factor: 1.0,
            prefer_hotkeys: true,
            sys_tray: None,
            last_reported_visibility: None,
            scale_factor_updates: 0,
            dpr_change_count: 0,
            window_close_requested: false,
            sent_hotkeys: Vec::new(),
        }
    }
}

/// `qt_intf_t` + `PlayerController` / `PlaylistController` + platform runtime context.
#[derive(Debug, Clone, PartialEq)]
pub struct InterfaceEnvironment {
    pub vars: HashMap<String, VlcValue>,
    pub platform_name: String,
    /// Mirrors `QT_VERSION < QT_VERSION_CHECK(6, 9, 0)` branch selection.
    pub qt_version_lt_6_9: bool,
    pub compositor_type: CompositorType,
    pub app_is_dying: bool,
    pub playing_state: PlayingState,
    pub has_video_output: bool,
    pub has_audio_visualization: bool,
    pub play_calls: u32,
    pub pause_calls: u32,
    pub name_in_title_connected: bool,
    pub active_focus_item: Option<FocusItemInfo>,
    pub warnings: Vec<String>,
}

impl Default for InterfaceEnvironment {
    fn default() -> Self {
        Self {
            vars: HashMap::new(),
            platform_name: "xcb".to_string(),
            qt_version_lt_6_9: true,
            compositor_type: CompositorType::X11Compositor,
            app_is_dying: false,
            playing_state: PlayingState::Stopped,
            has_video_output: false,
            has_audio_visualization: false,
            play_calls: 0,
            pause_calls: 0,
            name_in_title_connected: false,
            active_focus_item: None,
            warnings: Vec::new(),
        }
    }
}

impl InterfaceEnvironment {
    pub fn var_inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    pub fn var_inherit_float(&self, name: &str, default: f32) -> f32 {
        match self.vars.get(name) {
            Some(VlcValue::Float(f)) => *f,
            Some(VlcValue::Int(i)) => *i as f32,
            _ => default,
        }
    }

    pub fn is_wayland(&self) -> bool {
        self.platform_name.starts_with("wayland")
    }
}

/// Accumulates wheel angle deltas into discrete steps (`WheelToVLCConverter`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct WheelToVlcConverter {
    accumulated_delta: i32,
}

impl WheelToVlcConverter {
    pub const fn new() -> Self {
        Self { accumulated_delta: 0 }
    }

    /// Feeds an angle delta (in eighths of a degree, 120 per step) and returns completed steps.
    pub fn wheel_event(&mut self, angle_delta_y: i32) -> i32 {
        self.accumulated_delta = self.accumulated_delta.saturating_add(angle_delta_y);
        let steps = self.accumulated_delta / WHEEL_DELTA_STEP;
        self.accumulated_delta %= WHEEL_DELTA_STEP;
        steps
    }

    pub const fn pending_delta(self) -> i32 {
        self.accumulated_delta
    }
}

/// Events handled by `InterfaceWindowHandler::event_filter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InterfaceEvent {
    WindowStateChange {
        old_state: WindowStates,
    },
    KeyPress {
        key: QtKey,
        modifiers: KeyboardModifiers,
        accepted: bool,
    },
    KeyRelease {
        key: QtKey,
        accepted: bool,
    },
    Wheel {
        angle_delta_y: i32,
        modifiers: KeyboardModifiers,
        accepted: bool,
    },
    Close {
        ignored: bool,
    },
    DevicePixelRatioChange,
}

/// Emitted signals recorded by `InterfaceWindowHandler`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum WindowHandlerSignal {
    MinimalViewToggled(bool),
    FullscreenInterfaceToggled(bool),
    InterfaceAlwaysOnTopChanged(bool),
    InterfaceFullScreenChanged(bool),
    IncrementIntfUserScaleFactor(bool),
    KcPressed,
}

/// Pure-Rust equivalent of `InterfaceWindowHandler`.
#[derive(Debug, Clone, PartialEq)]
pub struct InterfaceWindowHandler {
    pub has_paused_when_minimized: bool,
    pub is_window_tiled: bool,
    pub pause_on_minimize: bool,
    pub maximized_view: bool,
    pub hide_after_creation: bool,
    pub has_resize_cursor: bool,
    pub interface_geometry: WindowRect,
    pub wheel_accumulator: WheelToVlcConverter,
    pub kc_offset: usize,
    pub state_holder: WindowStateHolder,
    pub emitted_signals: Vec<WindowHandlerSignal>,
    inhibit_hide_cached: Option<bool>,
}

impl InterfaceWindowHandler {
    /// Constructs and initializes the handler, applying initial window properties, restoring
    /// saved geometry (defaulting to `600x420`), updating minimum size, and installing the filter.
    pub fn new(
        env: &mut InterfaceEnvironment,
        main_ctx: &mut MainCtxState,
        window: &mut WindowState,
    ) -> VlcResult<Self> {
        if !main_ctx.intf_scale_factor.is_finite() || main_ctx.intf_scale_factor <= 0.0 {
            return Err(VlcError::InvalidArg(
                "intf_scale_factor must be finite and positive".to_string(),
            ));
        }

        if main_ctx.use_client_side_decoration {
            window.set_flag(WindowFlags::FRAMELESS_WINDOW_HINT, true);
        }

        let pause_on_minimize = env.var_inherit_bool(CFG_QT_PAUSE_MINIMIZED);
        window.opacity = env.var_inherit_float(CFG_QT_OPACITY, 1.0);

        if let Some(saved) = window.saved_position {
            window.geometry = saved;
        } else {
            window.geometry = WindowRect::new(
                window.geometry.x,
                window.geometry.y,
                DEFAULT_WINDOW_WIDTH,
                DEFAULT_WINDOW_HEIGHT,
            );
        }

        window.title.clear();
        if env.var_inherit_bool(CFG_QT_NAME_IN_TITLE) {
            env.name_in_title_connected = true;
        }

        let mut handler = Self {
            has_paused_when_minimized: false,
            is_window_tiled: false,
            pause_on_minimize,
            maximized_view: false,
            hide_after_creation: main_ctx.hide_after_creation,
            has_resize_cursor: false,
            interface_geometry: WindowRect::default(),
            wheel_accumulator: WheelToVlcConverter::new(),
            kc_offset: 0,
            state_holder: WindowStateHolder::default(),
            emitted_signals: Vec::new(),
            inhibit_hide_cached: None,
        };

        main_ctx.scale_factor_updates = main_ctx.scale_factor_updates.saturating_add(1);
        handler.update_minimum_size(main_ctx, window);
        main_ctx.last_reported_visibility = Some(window.visibility);
        window.event_filter_installed = true;

        Ok(handler)
    }

    /// Executes the deferred `Qt::QueuedConnection` startup callback that locks on-top/fullscreen
    /// state and hides the window if `hide_after_creation` is enabled.
    pub fn complete_async_init(&mut self, main_ctx: &MainCtxState, window: &mut WindowState) {
        self.state_holder.hold_on_top(
            window,
            WindowStateSource::Interface,
            main_ctx.interface_always_on_top,
        );
        self.state_holder.hold_fullscreen(
            window,
            WindowStateSource::Interface,
            window.visibility == WindowVisibility::FullScreen,
        );

        if main_ctx.hide_after_creation {
            window.hide();
        }
    }

    /// Mirrors `~InterfaceWindowHandler()`: removes filter, saves geometry, and releases
    /// on-top/fullscreen holds unless the application is shutting down (`isDying`).
    pub fn shutdown(&mut self, env: &InterfaceEnvironment, window: &mut WindowState) {
        window.event_filter_installed = false;
        window.saved_position = Some(window.geometry);
        if !env.app_is_dying {
            self.state_holder
                .hold_on_top(window, WindowStateSource::Interface, false);
            self.state_holder
                .hold_fullscreen(window, WindowStateSource::Interface, false);
        }
    }

    /// Recomputes and applies `QWindow::setMinimumSize` from `MainCtx` view mode, margin, and scale.
    pub fn update_minimum_size(&self, main_ctx: &MainCtxState, window: &mut WindowState) {
        if main_ctx.minimal_view {
            window.minimum_size = WindowSize::new(MINIMAL_VIEW_MIN_WIDTH, MINIMAL_VIEW_MIN_HEIGHT);
            return;
        }

        let margin = main_ctx.window_extended_margin.saturating_mul(2);
        let width = NORMAL_VIEW_BASE_WIDTH.saturating_add(margin);
        let height = NORMAL_VIEW_BASE_HEIGHT.saturating_add(margin);

        let scale = main_ctx.intf_scale_factor;
        let scaled_width = (scale * f64::from(width)).ceil() as i32;
        let scaled_height = (scale * f64::from(height)).ceil() as i32;

        window.minimum_size = WindowSize::new(scaled_width, scaled_height);
    }

    /// Mirrors `InterfaceWindowHandler::updateCSDWindowSettings()`.
    pub fn update_csd_window_settings(&self, main_ctx: &MainCtxState, window: &mut WindowState) {
        window.set_flag(
            WindowFlags::FRAMELESS_WINDOW_HINT,
            main_ctx.use_client_side_decoration,
        );
    }

    /// Mirrors the `DialogErrorModel::rowsInserted` connection alerting the window.
    pub fn on_dialog_error_rows_inserted(&self, window: &mut WindowState) {
        window.alert(0);
    }

    /// Mirrors `InterfaceWindowHandler::eventFilter`.
    pub fn event_filter(
        &mut self,
        event: &mut InterfaceEvent,
        env: &mut InterfaceEnvironment,
        main_ctx: &mut MainCtxState,
        window: &mut WindowState,
    ) -> bool {
        match event {
            InterfaceEvent::WindowStateChange { old_state } => {
                let new_state = window.window_states;
                let old_state = *old_state;

                if new_state.contains(WindowStates::MAXIMIZED)
                    && !old_state.contains(WindowStates::MAXIMIZED)
                {
                    self.maximized_view = true;
                }

                if !new_state.contains(WindowStates::MAXIMIZED)
                    && old_state.contains(WindowStates::MAXIMIZED)
                {
                    self.maximized_view = false;
                }

                if !new_state.contains(WindowStates::FULL_SCREEN)
                    && old_state.contains(WindowStates::FULL_SCREEN)
                    && self.maximized_view
                {
                    self.set_interface_maximized(window);
                    return false;
                }

                if new_state.contains(WindowStates::MINIMIZED) {
                    self.has_paused_when_minimized = false;
                    if env.playing_state == PlayingState::Playing
                        && env.has_video_output
                        && !env.has_audio_visualization
                        && self.pause_on_minimize
                    {
                        self.has_paused_when_minimized = true;
                        env.pause_calls = env.pause_calls.saturating_add(1);
                        env.playing_state = PlayingState::Paused;
                    }
                } else if old_state.contains(WindowStates::MINIMIZED)
                    && !new_state.contains(WindowStates::MINIMIZED)
                    && self.has_paused_when_minimized
                {
                    env.play_calls = env.play_calls.saturating_add(1);
                    env.playing_state = PlayingState::Playing;
                }

                false
            }
            InterfaceEvent::KeyPress {
                key,
                modifiers,
                accepted,
            } => {
                if *key == KONAMI_CODE[self.kc_offset] {
                    self.kc_offset += 1;
                } else {
                    self.kc_offset = 0;
                }

                if self.kc_offset == KONAMI_CODE.len() {
                    self.kc_offset = 0;
                    self.emitted_signals.push(WindowHandlerSignal::KcPressed);
                }

                if !self.apply_key_event(*key, main_ctx, env.active_focus_item.as_ref()) {
                    return false;
                }

                *accepted = true;
                main_ctx.sent_hotkeys.push((*key, *modifiers));
                true
            }
            InterfaceEvent::KeyRelease { key, accepted } => {
                let handled =
                    self.apply_key_event(*key, main_ctx, env.active_focus_item.as_ref());
                if handled {
                    *accepted = true;
                }
                handled
            }
            InterfaceEvent::Wheel {
                angle_delta_y,
                modifiers,
                accepted,
            } => {
                if *modifiers == KeyboardModifiers::CONTROL {
                    let steps = self.wheel_accumulator.wheel_event(*angle_delta_y);
                    if steps != 0 {
                        self.emitted_signals
                            .push(WindowHandlerSignal::IncrementIntfUserScaleFactor(steps > 0));
                    }
                    *accepted = true;
                    return true;
                }
                false
            }
            InterfaceEvent::Close { ignored } => {
                let platform_is_wayland = env.is_wayland();
                if !env.qt_version_lt_6_9 || !platform_is_wayland {
                    self.set_interface_hidden(env, window);
                }

                if env.var_inherit_bool(CFG_QT_CLOSE_TO_SYSTEM_TRAY) {
                    if let Some(sys_tray) = main_ctx.sys_tray {
                        if sys_tray.available && sys_tray.visible {
                            if env.qt_version_lt_6_9 && platform_is_wayland {
                                self.set_interface_hidden(env, window);
                            }
                            *ignored = true;
                            return true;
                        }
                    }
                }

                main_ctx.window_close_requested = true;
                *ignored = true;
                true
            }
            InterfaceEvent::DevicePixelRatioChange => {
                main_ctx.dpr_change_count = main_ctx.dpr_change_count.saturating_add(1);
                false
            }
        }
    }

    /// Mirrors `InterfaceWindowHandler::onVideoEmbedChanged(bool embed)`.
    pub fn on_video_embed_changed(&mut self, embed: bool, window: &mut WindowState) {
        if embed {
            self.interface_geometry = window.geometry;
        } else if !self.interface_geometry.is_null() {
            window.geometry = self.interface_geometry;
            self.interface_geometry = WindowRect::default();
        }
    }

    /// Mirrors `InterfaceWindowHandler::toggleWindowVisibility(bool _requestActivate)`.
    pub fn toggle_window_visibility(
        &mut self,
        request_activate: bool,
        env: &mut InterfaceEnvironment,
        window: &mut WindowState,
    ) {
        match window.visibility {
            WindowVisibility::Hidden => {
                self.set_interface_shown(window);
                if request_activate {
                    self.request_activate(window);
                }
            }
            WindowVisibility::Minimized => {
                self.set_interface_normal(window);
                if request_activate {
                    self.request_activate(window);
                }
            }
            _ => {
                self.set_interface_hidden(env, window);
            }
        }
    }

    /// Mirrors `InterfaceWindowHandler::setInterfaceVisible(bool visible, bool _requestActivate)`.
    pub fn set_interface_visible(
        &mut self,
        visible: bool,
        request_activate: bool,
        env: &mut InterfaceEnvironment,
        window: &mut WindowState,
    ) {
        if visible {
            match window.visibility {
                WindowVisibility::Hidden => {
                    self.set_interface_shown(window);
                    if request_activate {
                        self.request_activate(window);
                    }
                }
                WindowVisibility::Minimized => {
                    self.set_interface_normal(window);
                    if request_activate {
                        self.request_activate(window);
                    }
                }
                _ => {}
            }
        } else {
            self.set_interface_hidden(env, window);
        }
    }

    /// Mirrors `InterfaceWindowHandler::setFullScreen(bool fs)`.
    pub fn set_full_screen(&mut self, fs: bool, window: &mut WindowState) {
        self.state_holder
            .hold_fullscreen(window, WindowStateSource::Interface, fs);
    }

    /// Mirrors `InterfaceWindowHandler::setInterfaceFullScreen(bool fs)`.
    pub fn set_interface_full_screen(&mut self, fs: bool, window: &mut WindowState) {
        self.set_full_screen(fs, window);
        self.emitted_signals
            .push(WindowHandlerSignal::InterfaceFullScreenChanged(fs));
    }

    /// Mirrors `InterfaceWindowHandler::setRaise()`.
    pub fn set_raise(&self, window: &mut WindowState) {
        match window.visibility {
            WindowVisibility::Hidden => self.set_interface_shown(window),
            WindowVisibility::Minimized => self.set_interface_normal(window),
            _ => {}
        }
        self.request_activate(window);
        window.raise();
    }

    /// Mirrors `InterfaceWindowHandler::setBoss()`.
    pub fn set_boss(
        &mut self,
        env: &mut InterfaceEnvironment,
        main_ctx: &MainCtxState,
        window: &mut WindowState,
    ) {
        env.pause_calls = env.pause_calls.saturating_add(1);
        env.playing_state = PlayingState::Paused;
        if main_ctx.sys_tray.is_some() {
            self.set_interface_hidden(env, window);
        } else {
            self.set_interface_minimized(window);
        }
    }

    /// Mirrors `InterfaceWindowHandler::setInterfaceHiden()` (including pre-Qt-6.9 Wayland inhibit).
    pub fn set_interface_hidden(
        &mut self,
        env: &mut InterfaceEnvironment,
        window: &mut WindowState,
    ) {
        if env.qt_version_lt_6_9 {
            let inhibit = match self.inhibit_hide_cached {
                Some(cached) => cached,
                None => {
                    let ret = env.is_wayland()
                        && env.compositor_type != CompositorType::DummyCompositor;
                    if ret {
                        env.warnings.push(
                            "In this configuration, the interface window can not get hidden."
                                .to_string(),
                        );
                    }
                    self.inhibit_hide_cached = Some(ret);
                    ret
                }
            };

            if inhibit {
                self.set_interface_minimized(window);
                return;
            }
        }

        window.hide();
    }

    /// Mirrors `InterfaceWindowHandler::setInterfaceShown()`.
    pub fn set_interface_shown(&self, window: &mut WindowState) {
        window.set_visible(true);
    }

    /// Mirrors `InterfaceWindowHandler::setInterfaceMinimized()`.
    pub fn set_interface_minimized(&self, window: &mut WindowState) {
        set_window_state(window, WindowStates::MINIMIZED);
    }

    /// Mirrors `InterfaceWindowHandler::setInterfaceMaximized()`.
    pub fn set_interface_maximized(&self, window: &mut WindowState) {
        set_window_state(window, WindowStates::MAXIMIZED);
    }

    /// Mirrors `InterfaceWindowHandler::setInterfaceNormal()`.
    pub fn set_interface_normal(&self, window: &mut WindowState) {
        window.show_normal();
    }

    /// Mirrors `InterfaceWindowHandler::requestActivate()`.
    pub fn request_activate(&self, window: &mut WindowState) {
        window.request_activate();
    }

    /// Mirrors `InterfaceWindowHandler::setInterfaceAlwaysOnTop(bool on_top)`.
    pub fn set_interface_always_on_top(&mut self, on_top: bool, window: &mut WindowState) {
        self.state_holder
            .hold_on_top(window, WindowStateSource::Interface, on_top);
    }

    /// Mirrors `InterfaceWindowHandler::applyKeyEvent(QKeyEvent *) const`.
    pub fn apply_key_event(
        &self,
        key: QtKey,
        main_ctx: &MainCtxState,
        focus_item: Option<&FocusItemInfo>,
    ) -> bool {
        if key == QtKey::Tab || key == QtKey::Backtab || !main_ctx.prefer_hotkeys {
            return false;
        }

        if let Some(item) = focus_item {
            if let Some(visual_focus) = item.visual_focus {
                if visual_focus {
                    return false;
                }
            } else if item.is_text_input_or_edit && item.active_focus == Some(true) {
                return false;
            }
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn konami_code_emits_signal_and_resets_on_mismatch() {
        let mut env = InterfaceEnvironment::default();
        let mut main_ctx = MainCtxState::default();
        let mut window = WindowState::default();
        let mut handler = InterfaceWindowHandler::new(&mut env, &mut main_ctx, &mut window)
            .expect("valid init");

        // Partial sequence interrupted by mismatch resets offset cleanly.
        let mut wrong = InterfaceEvent::KeyPress {
            key: QtKey::Up,
            modifiers: KeyboardModifiers::NONE,
            accepted: false,
        };
        assert!(handler.event_filter(&mut wrong, &mut env, &mut main_ctx, &mut window));
        assert_eq!(handler.kc_offset, 1);

        let mut mismatch = InterfaceEvent::KeyPress {
            key: QtKey::A,
            modifiers: KeyboardModifiers::NONE,
            accepted: false,
        };
        assert!(handler.event_filter(&mut mismatch, &mut env, &mut main_ctx, &mut window));
        assert_eq!(handler.kc_offset, 0);

        for key in KONAMI_CODE {
            let mut ev = InterfaceEvent::KeyPress {
                key,
                modifiers: KeyboardModifiers::NONE,
                accepted: false,
            };
            assert!(handler.event_filter(&mut ev, &mut env, &mut main_ctx, &mut window));
        }

        assert_eq!(handler.kc_offset, 0);
        assert_eq!(handler.emitted_signals, vec![WindowHandlerSignal::KcPressed]);
    }

    #[test]
    fn minimum_size_scaling_and_minimal_view() {
        let mut env = InterfaceEnvironment::default();
        let mut main_ctx = MainCtxState {
            window_extended_margin: 10,
            intf_scale_factor: 1.25,
            ..MainCtxState::default()
        };
        let mut window = WindowState::default();
        let handler = InterfaceWindowHandler::new(&mut env, &mut main_ctx, &mut window)
            .expect("valid init");

        // (320 + 20) * 1.25 = 425, (360 + 20) * 1.25 = 475
        assert_eq!(window.minimum_size, WindowSize::new(425, 475));

        main_ctx.minimal_view = true;
        handler.update_minimum_size(&main_ctx, &mut window);
        assert_eq!(window.minimum_size, WindowSize::new(128, 16));
    }

    #[test]
    fn minimize_pause_restore_play_and_fullscreen_maximized_restore() {
        let mut env = InterfaceEnvironment {
            playing_state: PlayingState::Playing,
            has_video_output: true,
            has_audio_visualization: false,
            ..InterfaceEnvironment::default()
        };
        env.vars
            .insert(CFG_QT_PAUSE_MINIMIZED.to_string(), VlcValue::Bool(true));

        let mut main_ctx = MainCtxState::default();
        let mut window = WindowState::default();
        let mut handler = InterfaceWindowHandler::new(&mut env, &mut main_ctx, &mut window)
            .expect("valid init");

        // Enter maximized -> sets maximized_view = true.
        let prev = window.window_states;
        window.window_states = window.window_states.with(WindowStates::MAXIMIZED);
        let mut ev = InterfaceEvent::WindowStateChange { old_state: prev };
        assert!(!handler.event_filter(&mut ev, &mut env, &mut main_ctx, &mut window));
        assert!(handler.maximized_view);

        // Enter fullscreen while preserving maximized -> keeps maximized_view = true.
        let prev_max = window.window_states;
        window.window_states = prev_max.with(WindowStates::FULL_SCREEN);
        let mut ev_fs = InterfaceEvent::WindowStateChange { old_state: prev_max };
        assert!(!handler.event_filter(&mut ev_fs, &mut env, &mut main_ctx, &mut window));
        assert!(handler.maximized_view);

        // Leave fullscreen while maximized_view is set -> re-maximizes window.
        window.window_states = WindowStates::NONE;
        let mut ev_leave_fs = InterfaceEvent::WindowStateChange {
            old_state: WindowStates::FULL_SCREEN,
        };
        assert!(!handler.event_filter(&mut ev_leave_fs, &mut env, &mut main_ctx, &mut window));
        assert!(window.window_states.contains(WindowStates::MAXIMIZED));
        assert_eq!(window.visibility, WindowVisibility::Maximized);

        // Leave maximized -> clears maximized_view = false.
        let prev_max2 = window.window_states;
        window.window_states = WindowStates::NONE;
        let mut ev_unmax = InterfaceEvent::WindowStateChange {
            old_state: prev_max2,
        };
        assert!(!handler.event_filter(&mut ev_unmax, &mut env, &mut main_ctx, &mut window));
        assert!(!handler.maximized_view);

        // Now minimize while playing video with pause_on_minimize.
        let prev_norm = window.window_states;
        window.window_states = WindowStates::MINIMIZED;
        let mut ev_min = InterfaceEvent::WindowStateChange {
            old_state: prev_norm,
        };
        assert!(!handler.event_filter(&mut ev_min, &mut env, &mut main_ctx, &mut window));
        assert_eq!(env.pause_calls, 1);
        assert_eq!(env.playing_state, PlayingState::Paused);
        assert!(handler.has_paused_when_minimized);

        // Restore from minimized resumes playback.
        window.window_states = WindowStates::NONE;
        let mut ev_restore = InterfaceEvent::WindowStateChange {
            old_state: WindowStates::MINIMIZED,
        };
        assert!(!handler.event_filter(&mut ev_restore, &mut env, &mut main_ctx, &mut window));
        assert_eq!(env.play_calls, 1);
        assert_eq!(env.playing_state, PlayingState::Playing);
    }

    #[test]
    fn wayland_pre_6_9_inhibit_hide_and_apply_key_event_focus_rules() {
        let mut env = InterfaceEnvironment {
            platform_name: "wayland-egl".to_string(),
            qt_version_lt_6_9: true,
            compositor_type: CompositorType::WaylandCompositor,
            ..InterfaceEnvironment::default()
        };
        let mut main_ctx = MainCtxState::default();
        let mut window = WindowState::default();
        let mut handler = InterfaceWindowHandler::new(&mut env, &mut main_ctx, &mut window)
            .expect("valid init");

        handler.set_interface_hidden(&mut env, &mut window);
        assert_eq!(window.visibility, WindowVisibility::Minimized);
        assert_eq!(env.warnings.len(), 1);

        // Tab/Backtab never become hotkeys; text inputs with activeFocus block hotkeys.
        assert!(!handler.apply_key_event(QtKey::Tab, &main_ctx, None));
        let text_item = FocusItemInfo {
            visual_focus: None,
            is_text_input_or_edit: true,
            active_focus: Some(true),
        };
        assert!(!handler.apply_key_event(QtKey::A, &main_ctx, Some(&text_item)));
        assert!(handler.apply_key_event(QtKey::A, &main_ctx, None));
    }

    #[test]
    fn video_embed_geometry_roundtrip_and_ctrl_wheel_zoom() {
        let mut env = InterfaceEnvironment::default();
        let mut main_ctx = MainCtxState::default();
        let mut window = WindowState::default();
        let mut handler = InterfaceWindowHandler::new(&mut env, &mut main_ctx, &mut window)
            .expect("valid init");
        assert_eq!(
            window.geometry,
            WindowRect::new(0, 0, DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT)
        );

        window.geometry = WindowRect::new(40, 50, 800, 600);
        handler.on_video_embed_changed(true, &mut window);
        window.geometry = WindowRect::new(0, 0, 1280, 720);
        handler.on_video_embed_changed(false, &mut window);
        assert_eq!(window.geometry, WindowRect::new(40, 50, 800, 600));

        let mut wheel = InterfaceEvent::Wheel {
            angle_delta_y: 120,
            modifiers: KeyboardModifiers::CONTROL,
            accepted: false,
        };
        assert!(handler.event_filter(&mut wheel, &mut env, &mut main_ctx, &mut window));
        assert!(matches!(
            wheel,
            InterfaceEvent::Wheel { accepted: true, .. }
        ));
        assert_eq!(
            handler.emitted_signals,
            vec![WindowHandlerSignal::IncrementIntfUserScaleFactor(true)]
        );
    }
}
