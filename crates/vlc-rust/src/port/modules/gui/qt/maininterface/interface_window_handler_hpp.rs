//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/interface_window_handler.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/maininterface/interface_window_handler.hpp`
//! - Copyright (C) 2020 VideoLAN and AUTHORS
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later / LGPL-2.1-or-later provenance)
//!
//! Defines `InterfaceWindowHandler`, its window/context state abstractions,
//! signal/event types, wheel-step accumulator (`WheelDeltaAccumulator`),
//! and the virtual slot/hook contract (`InterfaceWindowOps`) governing
//! visibility, fullscreen, always-on-top, CSD flags, boss key, and hotkey
//! filtering for the Qt main interface window.

use std::fmt;

use crate::prelude::*;

/// Standard Qt wheel delta corresponding to one full detent (15 degrees * 8 = 120).
pub const WHEEL_STEP_DELTA: i32 = 120;

/// Minimum window dimensions `(width, height)` when minimal view mode is active.
pub const MINIMAL_VIEW_MIN_SIZE: (i32, i32) = (128, 16);

/// Base window dimensions `(width, height)` before extended margins and scaling.
pub const DEFAULT_MIN_SIZE: (i32, i32) = (320, 360);

/// Default restored window size `(width, height)` when no persisted geometry exists.
pub const DEFAULT_RESTORED_SIZE: (i32, i32) = (600, 420);

/// Key identifiers mirrored from `Qt::Key` for `InterfaceWindowHandler` filtering
/// and the Konami easter-egg sequence.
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
    Other(u32),
}

/// Easter-egg key sequence (`InterfaceWindowHandler::kc[10]`):
/// `Up, Up, Down, Down, Left, Right, Left, Right, B, A`.
pub const KC_SEQUENCE: [QtKey; 10] = [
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

/// Bitmask mirroring `Qt::KeyboardModifiers`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct KeyboardModifiers(pub u32);

impl KeyboardModifiers {
    pub const NONE: Self = Self(0);
    pub const SHIFT: Self = Self(1 << 0);
    pub const CONTROL: Self = Self(1 << 1);
    pub const ALT: Self = Self(1 << 2);
    pub const META: Self = Self(1 << 3);

    /// Returns `true` when `self` exactly matches `other`.
    pub const fn is_exact(self, other: Self) -> bool {
        self.0 == other.0
    }

    /// Returns `true` when all bits in `flag` are set.
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }
}

/// Window visibility states mirroring `QWindow::Visibility`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowVisibility {
    Hidden,
    AutomaticVisibility,
    #[default]
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
}

/// Bitmask mirroring `Qt::WindowStates`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowStates(pub u32);

impl WindowStates {
    pub const NONE: Self = Self(0);
    pub const MINIMIZED: Self = Self(1 << 0);
    pub const MAXIMIZED: Self = Self(1 << 1);
    pub const FULL_SCREEN: Self = Self(1 << 2);
    pub const ACTIVE: Self = Self(1 << 3);

    /// Returns `true` if all bits in `flag` are set.
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    /// Returns a new `WindowStates` with `flag` set or cleared.
    pub const fn with_flag(self, flag: Self, enabled: bool) -> Self {
        if enabled {
            Self(self.0 | flag.0)
        } else {
            Self(self.0 & !flag.0)
        }
    }

    /// Combines two `WindowStates` bitmasks.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Bitmask mirroring relevant `Qt::WindowFlags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowFlags(pub u32);

impl WindowFlags {
    pub const NONE: Self = Self(0);
    pub const FRAMELESS_WINDOW_HINT: Self = Self(1 << 0);
    pub const WINDOW_STAYS_ON_TOP_HINT: Self = Self(1 << 1);

    /// Returns `true` if all bits in `flag` are set.
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    /// Sets or clears `flag`.
    pub const fn with_flag(self, flag: Self, enabled: bool) -> Self {
        if enabled {
            Self(self.0 | flag.0)
        } else {
            Self(self.0 & !flag.0)
        }
    }
}

/// Rectangle mirroring `QRect` for `m_interfaceGeometry`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowGeometry {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl WindowGeometry {
    /// Creates a new rectangle.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Mirrors `QRect::isNull()` (true when both width and height are non-positive/zero).
    pub const fn is_null(self) -> bool {
        self.width == 0 && self.height == 0
    }
}

/// Accumulates fractional wheel deltas into whole steps (`WheelToVLCConverter`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WheelDeltaAccumulator {
    pub scroll_x: i32,
    pub scroll_y: i32,
    pub modifiers: KeyboardModifiers,
}

impl WheelDeltaAccumulator {
    /// Creates a zeroed wheel accumulator.
    pub const fn new() -> Self {
        Self {
            scroll_x: 0,
            scroll_y: 0,
            modifiers: KeyboardModifiers::NONE,
        }
    }

    /// Resets accumulated deltas when modifiers change and adds `angle_delta_y`,
    /// returning the number of complete `WHEEL_STEP_DELTA` steps if reached.
    pub fn accumulate_vertical(
        &mut self,
        angle_delta_y: i32,
        modifiers: KeyboardModifiers,
    ) -> Option<i32> {
        if self.modifiers != modifiers {
            self.scroll_x = 0;
            self.scroll_y = 0;
            self.modifiers = modifiers;
        }
        self.scroll_y = self.scroll_y.saturating_add(angle_delta_y);
        let steps = self.scroll_y / WHEEL_STEP_DELTA;
        if steps != 0 {
            self.scroll_y -= steps * WHEEL_STEP_DELTA;
            Some(steps)
        } else {
            None
        }
    }
}

/// Signals declared on `InterfaceWindowHandler`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum InterfaceWindowSignal {
    MinimalViewToggled(bool),
    FullscreenInterfaceToggled(bool),
    InterfaceAlwaysOnTopChanged(bool),
    InterfaceFullScreenChanged(bool),
    IncrementIntfUserScaleFactor(bool),
    KcPressed,
}

/// Side-effect actions dispatched by `InterfaceWindowHandler` onto `MainCtx` / `THEMPL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum InterfaceAction {
    PausePlayback,
    ResumePlayback,
    SendHotkey {
        key: QtKey,
        modifiers: KeyboardModifiers,
    },
    NotifyWindowClose,
    NotifyDevicePixelRatioChanged,
    SaveWindowPosition(WindowGeometry),
    WarnWaylandHideInhibited,
}

/// Events inspected by `InterfaceWindowHandler::event_filter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum InterfaceWindowEvent {
    WindowStateChange {
        old_state: WindowStates,
    },
    KeyPress {
        key: QtKey,
        modifiers: KeyboardModifiers,
        has_visual_focus: bool,
        is_text_input_active: bool,
    },
    KeyRelease {
        key: QtKey,
        modifiers: KeyboardModifiers,
        has_visual_focus: bool,
        is_text_input_active: bool,
    },
    Wheel {
        angle_delta_y: i32,
        modifiers: KeyboardModifiers,
    },
    Close,
    DevicePixelRatioChange,
    Other,
}

/// Configuration snapshot mirroring `qt_intf_t` options read by `InterfaceWindowHandler`.
#[derive(Debug, Clone, PartialEq)]
pub struct QtIntfConfig {
    pub pause_minimized: bool,
    pub close_to_system_tray: bool,
    pub name_in_title: bool,
    pub opacity: f32,
    pub is_wayland: bool,
    pub has_non_dummy_compositor: bool,
    pub is_dying: bool,
}

impl Default for QtIntfConfig {
    fn default() -> Self {
        Self {
            pause_minimized: false,
            close_to_system_tray: false,
            name_in_title: false,
            opacity: 1.0,
            is_wayland: false,
            has_non_dummy_compositor: false,
            is_dying: false,
        }
    }
}

/// Host state mirroring `MainCtx` properties used by `InterfaceWindowHandler`.
#[derive(Debug, Clone, PartialEq)]
pub struct MainCtxState {
    pub use_client_side_decoration: bool,
    pub interface_always_on_top: bool,
    pub hide_after_creation: bool,
    pub minimal_view: bool,
    pub window_extended_margin: i32,
    pub intf_scale_factor: f64,
    pub prefer_hotkeys: bool,
    pub has_sys_tray: bool,
    pub sys_tray_visible: bool,
    pub is_playing: bool,
    pub has_video_output: bool,
    pub has_audio_visualization: bool,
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
            has_sys_tray: false,
            sys_tray_visible: false,
            is_playing: false,
            has_video_output: false,
            has_audio_visualization: false,
        }
    }
}

/// Window state mirroring `QPointer<QWindow>` manipulated by `InterfaceWindowHandler`.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowState {
    pub visibility: WindowVisibility,
    pub window_states: WindowStates,
    pub flags: WindowFlags,
    pub geometry: WindowGeometry,
    pub minimum_size: (i32, i32),
    pub opacity: f32,
    pub title: String,
    pub raised: bool,
    pub active_requested: bool,
    pub held_on_top: bool,
    pub held_fullscreen: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            visibility: WindowVisibility::Windowed,
            window_states: WindowStates::NONE,
            flags: WindowFlags::NONE,
            geometry: WindowGeometry::new(0, 0, DEFAULT_RESTORED_SIZE.0, DEFAULT_RESTORED_SIZE.1),
            minimum_size: DEFAULT_MIN_SIZE,
            opacity: 1.0,
            title: String::new(),
            raised: false,
            active_requested: false,
            held_on_top: false,
            held_fullscreen: false,
        }
    }
}

/// Virtual slot and filter contract declared in `InterfaceWindowHandler`.
pub trait InterfaceWindowOps {
    fn on_video_embed_changed(&mut self, embed: bool);
    fn set_full_screen(&mut self, fs: bool);
    fn set_interface_full_screen(&mut self, fs: bool);
    fn set_interface_always_on_top(&mut self, on_top: bool);
    fn toggle_window_visibility(&mut self, request_activate: bool);
    fn set_interface_visible(&mut self, visible: bool, request_activate: bool);
    fn set_interface_hiden(&mut self);
    fn set_interface_shown(&mut self);
    fn set_interface_minimized(&mut self);
    fn set_interface_maximized(&mut self);
    fn set_interface_normal(&mut self);
    fn set_raise(&mut self);
    fn set_boss(&mut self);
    fn request_activate(&mut self);
    fn event_filter(&mut self, event: &InterfaceWindowEvent) -> bool;
    fn update_csd_window_settings(&mut self);
}

/// Pure-Rust port of `class InterfaceWindowHandler`.
#[derive(Debug, Clone, PartialEq)]
pub struct InterfaceWindowHandler {
    pub intf: QtIntfConfig,
    pub window: WindowState,
    pub main_ctx: MainCtxState,

    pub has_paused_when_minimized: bool,
    pub is_window_tiled: bool,
    pub pause_on_minimize: bool,
    pub maximized_view: bool,
    pub hide_after_creation: bool,
    pub has_resize_cursor: bool,

    pub interface_geometry: WindowGeometry,
    pub wheel_accumulator: WheelDeltaAccumulator,
    pub kc_offset: usize,

    emitted_signals: Vec<InterfaceWindowSignal>,
    actions: Vec<InterfaceAction>,
}

impl InterfaceWindowHandler {
    /// Upstream Konami easter-egg key sequence (`InterfaceWindowHandler::kc`).
    pub const KC: [QtKey; 10] = KC_SEQUENCE;

    /// Constructs a new `InterfaceWindowHandler` after validating interface parameters.
    pub fn try_new(
        intf: QtIntfConfig,
        main_ctx: MainCtxState,
        mut window: WindowState,
    ) -> VlcResult<Self> {
        if !(0.0..=1.0).contains(&intf.opacity) || intf.opacity.is_nan() {
            return Err(VlcError::InvalidArg(format!(
                "qt-opacity out of [0.0, 1.0]: {}",
                intf.opacity
            )));
        }
        if main_ctx.intf_scale_factor <= 0.0 || !main_ctx.intf_scale_factor.is_finite() {
            return Err(VlcError::InvalidArg(format!(
                "invalid intf_scale_factor: {}",
                main_ctx.intf_scale_factor
            )));
        }

        if main_ctx.use_client_side_decoration {
            window.flags = window
                .flags
                .with_flag(WindowFlags::FRAMELESS_WINDOW_HINT, true);
        }
        window.opacity = intf.opacity;
        window.title.clear();
        window.held_on_top = main_ctx.interface_always_on_top;
        window.held_fullscreen = window.visibility == WindowVisibility::FullScreen;

        if main_ctx.hide_after_creation {
            window.visibility = WindowVisibility::Hidden;
        }

        let pause_on_minimize = intf.pause_minimized;
        let hide_after_creation = main_ctx.hide_after_creation;

        let mut handler = Self {
            intf,
            window,
            main_ctx,
            has_paused_when_minimized: false,
            is_window_tiled: false,
            pause_on_minimize,
            maximized_view: false,
            hide_after_creation,
            has_resize_cursor: false,
            interface_geometry: WindowGeometry::default(),
            wheel_accumulator: WheelDeltaAccumulator::new(),
            kc_offset: 0,
            emitted_signals: Vec::new(),
            actions: Vec::new(),
        };

        handler.update_minimum_size();
        Ok(handler)
    }

    /// Destructor-equivalent cleanup (`~InterfaceWindowHandler`), saving geometry
    /// and releasing on-top/fullscreen holds unless the application is dying.
    pub fn shutdown(&mut self) {
        self.actions
            .push(InterfaceAction::SaveWindowPosition(self.window.geometry));
        if !self.intf.is_dying {
            self.window.held_on_top = false;
            self.window.flags = self
                .window
                .flags
                .with_flag(WindowFlags::WINDOW_STAYS_ON_TOP_HINT, false);
            self.window.held_fullscreen = false;
            self.window.window_states = self
                .window
                .window_states
                .with_flag(WindowStates::FULL_SCREEN, false);
        }
    }

    /// Recomputes `window.minimum_size` from `MainCtxState` scale factor and view mode.
    pub fn update_minimum_size(&mut self) {
        if self.main_ctx.minimal_view {
            self.window.minimum_size = MINIMAL_VIEW_MIN_SIZE;
            return;
        }
        let margin = self.main_ctx.window_extended_margin.saturating_mul(2);
        let width = DEFAULT_MIN_SIZE.0.saturating_add(margin);
        let height = DEFAULT_MIN_SIZE.1.saturating_add(margin);
        let scaled_w = (self.main_ctx.intf_scale_factor * width as f64).ceil() as i32;
        let scaled_h = (self.main_ctx.intf_scale_factor * height as f64).ceil() as i32;
        self.window.minimum_size = (scaled_w, scaled_h);
    }

    /// Drains signals emitted since the previous drain.
    pub fn drain_signals(&mut self) -> Vec<InterfaceWindowSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    /// Drains side-effect actions emitted since the previous drain.
    pub fn drain_actions(&mut self) -> Vec<InterfaceAction> {
        std::mem::take(&mut self.actions)
    }

    /// Returns a read-only slice of queued signals.
    pub fn signals(&self) -> &[InterfaceWindowSignal] {
        &self.emitted_signals
    }

    /// Returns a read-only slice of queued actions.
    pub fn actions(&self) -> &[InterfaceAction] {
        &self.actions
    }

    /// Mirrors `InterfaceWindowHandler::applyKeyEvent(QKeyEvent*) const`.
    ///
    /// Rejects `Tab`, `Backtab`, disabled hotkeys, or keys destined for a QML item
    /// with active/visual focus so navigation and text entry are preserved.
    pub fn apply_key_event(
        &self,
        key: QtKey,
        has_visual_focus: bool,
        is_text_input_active: bool,
    ) -> bool {
        if key == QtKey::Tab || key == QtKey::Backtab || !self.main_ctx.prefer_hotkeys {
            return false;
        }
        if has_visual_focus || is_text_input_active {
            return false;
        }
        true
    }

    fn set_window_state_flag(&mut self, state: WindowStates) {
        self.window.window_states = self.window.window_states.union(state);
        if state.contains(WindowStates::MINIMIZED) {
            self.window.visibility = WindowVisibility::Minimized;
        } else if state.contains(WindowStates::MAXIMIZED) {
            self.window.visibility = WindowVisibility::Maximized;
        } else if state.contains(WindowStates::FULL_SCREEN) {
            self.window.visibility = WindowVisibility::FullScreen;
        }
    }

    fn step_kc_sequence(&mut self, key: QtKey) {
        if key == Self::KC[self.kc_offset] {
            self.kc_offset += 1;
        } else {
            self.kc_offset = 0;
        }
        if self.kc_offset == Self::KC.len() {
            self.kc_offset = 0;
            self.emitted_signals.push(InterfaceWindowSignal::KcPressed);
        }
    }
}

impl fmt::Display for InterfaceWindowHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "InterfaceWindowHandler(visibility={:?}, maximized_view={}, kc_offset={})",
            self.window.visibility, self.maximized_view, self.kc_offset
        )
    }
}

impl InterfaceWindowOps for InterfaceWindowHandler {
    fn on_video_embed_changed(&mut self, embed: bool) {
        if embed {
            self.interface_geometry = self.window.geometry;
        } else if !self.interface_geometry.is_null() {
            self.window.geometry = self.interface_geometry;
            self.interface_geometry = WindowGeometry::default();
        }
    }

    fn set_full_screen(&mut self, fs: bool) {
        self.window.held_fullscreen = fs;
        self.window.window_states = self
            .window
            .window_states
            .with_flag(WindowStates::FULL_SCREEN, fs);
        if fs {
            self.window.visibility = WindowVisibility::FullScreen;
        } else if self.window.visibility == WindowVisibility::FullScreen {
            self.window.visibility = if self.maximized_view {
                WindowVisibility::Maximized
            } else {
                WindowVisibility::Windowed
            };
        }
    }

    fn set_interface_full_screen(&mut self, fs: bool) {
        self.set_full_screen(fs);
        self.emitted_signals
            .push(InterfaceWindowSignal::InterfaceFullScreenChanged(fs));
    }

    fn set_interface_always_on_top(&mut self, on_top: bool) {
        self.window.held_on_top = on_top;
        self.window.flags = self
            .window
            .flags
            .with_flag(WindowFlags::WINDOW_STAYS_ON_TOP_HINT, on_top);
    }

    fn toggle_window_visibility(&mut self, request_activate: bool) {
        match self.window.visibility {
            WindowVisibility::Hidden => {
                self.set_interface_shown();
                if request_activate {
                    self.request_activate();
                }
            }
            WindowVisibility::Minimized => {
                self.set_interface_normal();
                if request_activate {
                    self.request_activate();
                }
            }
            _ => self.set_interface_hiden(),
        }
    }

    fn set_interface_visible(&mut self, visible: bool, request_activate: bool) {
        if visible {
            match self.window.visibility {
                WindowVisibility::Hidden => {
                    self.set_interface_shown();
                    if request_activate {
                        self.request_activate();
                    }
                }
                WindowVisibility::Minimized => {
                    self.set_interface_normal();
                    if request_activate {
                        self.request_activate();
                    }
                }
                _ => {}
            }
        } else {
            self.set_interface_hiden();
        }
    }

    fn set_interface_hiden(&mut self) {
        if self.intf.is_wayland && self.intf.has_non_dummy_compositor {
            self.actions.push(InterfaceAction::WarnWaylandHideInhibited);
            self.set_interface_minimized();
            return;
        }
        self.window.visibility = WindowVisibility::Hidden;
    }

    fn set_interface_shown(&mut self) {
        if self.window.visibility == WindowVisibility::Hidden {
            self.window.visibility = WindowVisibility::Windowed;
        }
    }

    fn set_interface_minimized(&mut self) {
        self.set_window_state_flag(WindowStates::MINIMIZED);
    }

    fn set_interface_maximized(&mut self) {
        self.set_window_state_flag(WindowStates::MAXIMIZED);
    }

    fn set_interface_normal(&mut self) {
        self.window.window_states = self
            .window
            .window_states
            .with_flag(WindowStates::MINIMIZED, false)
            .with_flag(WindowStates::MAXIMIZED, false)
            .with_flag(WindowStates::FULL_SCREEN, false);
        self.window.visibility = WindowVisibility::Windowed;
    }

    fn set_raise(&mut self) {
        match self.window.visibility {
            WindowVisibility::Hidden => self.set_interface_shown(),
            WindowVisibility::Minimized => self.set_interface_normal(),
            _ => {}
        }
        self.request_activate();
        self.window.raised = true;
    }

    fn set_boss(&mut self) {
        self.actions.push(InterfaceAction::PausePlayback);
        if self.main_ctx.has_sys_tray {
            self.set_interface_hiden();
        } else {
            self.set_interface_minimized();
        }
    }

    fn request_activate(&mut self) {
        self.window.active_requested = true;
        self.window.window_states = self
            .window
            .window_states
            .with_flag(WindowStates::ACTIVE, true);
    }

    fn event_filter(&mut self, event: &InterfaceWindowEvent) -> bool {
        match *event {
            InterfaceWindowEvent::WindowStateChange { old_state } => {
                let new_state = self.window.window_states;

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
                    self.set_interface_maximized();
                    return false;
                }

                if new_state.contains(WindowStates::MINIMIZED) {
                    self.has_paused_when_minimized = false;
                    if self.main_ctx.is_playing
                        && self.main_ctx.has_video_output
                        && !self.main_ctx.has_audio_visualization
                        && self.pause_on_minimize
                    {
                        self.has_paused_when_minimized = true;
                        self.actions.push(InterfaceAction::PausePlayback);
                    }
                } else if old_state.contains(WindowStates::MINIMIZED)
                    && !new_state.contains(WindowStates::MINIMIZED)
                    && self.has_paused_when_minimized
                {
                    self.has_paused_when_minimized = false;
                    self.actions.push(InterfaceAction::ResumePlayback);
                }
                false
            }
            InterfaceWindowEvent::KeyPress {
                key,
                modifiers,
                has_visual_focus,
                is_text_input_active,
            } => {
                self.step_kc_sequence(key);
                if !self.apply_key_event(key, has_visual_focus, is_text_input_active) {
                    return false;
                }
                self.actions
                    .push(InterfaceAction::SendHotkey { key, modifiers });
                true
            }
            InterfaceWindowEvent::KeyRelease {
                key,
                has_visual_focus,
                is_text_input_active,
                ..
            } => self.apply_key_event(key, has_visual_focus, is_text_input_active),
            InterfaceWindowEvent::Wheel {
                angle_delta_y,
                modifiers,
            } => {
                if modifiers.is_exact(KeyboardModifiers::CONTROL) {
                    if let Some(steps) = self
                        .wheel_accumulator
                        .accumulate_vertical(angle_delta_y, modifiers)
                    {
                        self.emitted_signals
                            .push(InterfaceWindowSignal::IncrementIntfUserScaleFactor(
                                steps > 0,
                            ));
                    }
                    return true;
                }
                false
            }
            InterfaceWindowEvent::Close => {
                if !self.intf.is_wayland {
                    self.set_interface_hiden();
                }
                if self.intf.close_to_system_tray
                    && self.main_ctx.has_sys_tray
                    && self.main_ctx.sys_tray_visible
                {
                    if self.intf.is_wayland {
                        self.set_interface_hiden();
                    }
                    return true;
                }
                self.actions.push(InterfaceAction::NotifyWindowClose);
                true
            }
            InterfaceWindowEvent::DevicePixelRatioChange => {
                self.actions
                    .push(InterfaceAction::NotifyDevicePixelRatioChanged);
                false
            }
            InterfaceWindowEvent::Other => false,
        }
    }

    fn update_csd_window_settings(&mut self) {
        self.window.flags = self.window.flags.with_flag(
            WindowFlags::FRAMELESS_WINDOW_HINT,
            self.main_ctx.use_client_side_decoration,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_handler() -> InterfaceWindowHandler {
        InterfaceWindowHandler::try_new(
            QtIntfConfig::default(),
            MainCtxState::default(),
            WindowState::default(),
        )
        .expect("default configuration should succeed")
    }

    #[test]
    fn konami_sequence_emits_kc_pressed_and_resets() {
        let mut handler = make_handler();
        // Partial mismatch before full sequence must reset offset cleanly.
        assert!(handler.event_filter(&InterfaceWindowEvent::KeyPress {
            key: QtKey::Up,
            modifiers: KeyboardModifiers::NONE,
            has_visual_focus: false,
            is_text_input_active: false,
        }));
        assert_eq!(handler.kc_offset, 1);

        assert!(handler.event_filter(&InterfaceWindowEvent::KeyPress {
            key: QtKey::A,
            modifiers: KeyboardModifiers::NONE,
            has_visual_focus: false,
            is_text_input_active: false,
        }));
        assert_eq!(handler.kc_offset, 0);

        for key in InterfaceWindowHandler::KC {
            assert!(handler.event_filter(&InterfaceWindowEvent::KeyPress {
                key,
                modifiers: KeyboardModifiers::NONE,
                has_visual_focus: false,
                is_text_input_active: false,
            }));
        }
        assert_eq!(handler.kc_offset, 0);
        assert_eq!(
            handler.drain_signals(),
            vec![InterfaceWindowSignal::KcPressed]
        );
    }

    #[test]
    fn ctrl_wheel_accumulates_fractional_deltas_into_scale_signals() {
        let mut handler = make_handler();
        assert!(handler.event_filter(&InterfaceWindowEvent::Wheel {
            angle_delta_y: 60,
            modifiers: KeyboardModifiers::CONTROL,
        }));
        assert!(handler.signals().is_empty());

        assert!(handler.event_filter(&InterfaceWindowEvent::Wheel {
            angle_delta_y: 60,
            modifiers: KeyboardModifiers::CONTROL,
        }));
        assert_eq!(
            handler.drain_signals(),
            vec![InterfaceWindowSignal::IncrementIntfUserScaleFactor(true)]
        );

        assert!(!handler.event_filter(&InterfaceWindowEvent::Wheel {
            angle_delta_y: 120,
            modifiers: KeyboardModifiers::NONE,
        }));
    }

    #[test]
    fn video_embed_preserves_and_restores_interface_geometry() {
        let mut handler = make_handler();
        let initial = WindowGeometry::new(100, 120, 800, 600);
        handler.window.geometry = initial;

        handler.on_video_embed_changed(true);
        assert_eq!(handler.interface_geometry, initial);

        handler.window.geometry = WindowGeometry::new(0, 0, 1280, 720);
        handler.on_video_embed_changed(false);
        assert_eq!(handler.window.geometry, initial);
        assert!(handler.interface_geometry.is_null());
    }

    #[test]
    fn minimize_pause_resume_and_boss_key_transitions() {
        let mut intf = QtIntfConfig::default();
        intf.pause_minimized = true;
        let mut ctx = MainCtxState::default();
        ctx.is_playing = true;
        ctx.has_video_output = true;
        ctx.has_sys_tray = true;

        let mut handler = InterfaceWindowHandler::try_new(intf, ctx, WindowState::default())
            .expect("valid handler");

        handler.window.window_states = WindowStates::MINIMIZED;
        handler.event_filter(&InterfaceWindowEvent::WindowStateChange {
            old_state: WindowStates::NONE,
        });
        assert!(handler.has_paused_when_minimized);
        assert_eq!(handler.drain_actions(), vec![InterfaceAction::PausePlayback]);

        handler.window.window_states = WindowStates::NONE;
        handler.event_filter(&InterfaceWindowEvent::WindowStateChange {
            old_state: WindowStates::MINIMIZED,
        });
        assert!(!handler.has_paused_when_minimized);
        assert_eq!(
            handler.drain_actions(),
            vec![InterfaceAction::ResumePlayback]
        );

        handler.set_boss();
        assert_eq!(handler.window.visibility, WindowVisibility::Hidden);
        assert_eq!(handler.drain_actions(), vec![InterfaceAction::PausePlayback]);
    }

    #[test]
    fn apply_key_event_respects_tab_and_qml_focus_and_rejects_bad_config() {
        let handler = make_handler();
        assert!(!handler.apply_key_event(QtKey::Tab, false, false));
        assert!(!handler.apply_key_event(QtKey::Backtab, false, false));
        assert!(!handler.apply_key_event(QtKey::A, true, false));
        assert!(!handler.apply_key_event(QtKey::A, false, true));
        assert!(handler.apply_key_event(QtKey::A, false, false));

        let mut bad_intf = QtIntfConfig::default();
        bad_intf.opacity = 1.5;
        let err = InterfaceWindowHandler::try_new(
            bad_intf,
            MainCtxState::default(),
            WindowState::default(),
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
