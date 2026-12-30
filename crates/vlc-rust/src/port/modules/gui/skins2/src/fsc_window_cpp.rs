//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/fsc_window.cpp`.
//!
//! Fullscreen controller (FSC) window state machine for the Skins2 interface,
//! handling user configuration (`qt-fs-opacity`, `mouse-hide-timeout`,
//! `qt-fs-controller`), fade-out timer transitions, hover/leave interactions,
//! fullscreen visibility tracking, and centered bottom-margin placement.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/src/fsc_window.cpp` (and `fsc_window.hpp`)
//! - Copyright (C) 2010 the VideoLAN team
//! - Author: Erwan Tulou
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Period for fading out in milliseconds (`FSC_DELAY`).
pub const FSC_DELAY: i32 = 50;

/// Total number of transitions before hiding the controller (`FSC_COUNT`).
pub const FSC_COUNT: i32 = 60;

/// Number of initial transitions with opacity unaltered (`FSC_COUNT2`).
pub const FSC_COUNT2: i32 = 20;

/// Default full opacity value (`0..=255`).
pub const FSC_DEFAULT_OPACITY: i32 = 255;

/// Window kind tag corresponding to `GenericWindow::FscWindow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GenericWindowType {
    TopWindow,
    FscWindow,
}

/// Mouse motion event (`EvtMotion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EvtMotion {
    pub x: i32,
    pub y: i32,
}

/// Mouse leave event (`EvtLeave`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EvtLeave;

/// User configuration overrides queried during `FscWindow` initialization.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FscConfig {
    /// Inherited value of `"qt-fs-opacity"` when configured (`None` if unset).
    pub qt_fs_opacity: Option<f32>,
    /// Inherited value of `"mouse-hide-timeout"` in milliseconds (`None` if unset).
    pub mouse_hide_timeout_ms: Option<i64>,
    /// Inherited value of `"qt-fs-controller"` when configured (`None` if unset).
    pub qt_fs_controller: Option<bool>,
}

/// State of the Skins2 `OSTimer` owned by `FscWindow`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OsTimerState {
    pub active: bool,
    pub delay_ms: i32,
    pub one_shot: bool,
}

impl OsTimerState {
    /// Starts the timer with `delay_ms` period and `one_shot` mode.
    pub fn start(&mut self, delay_ms: i32, one_shot: bool) {
        self.delay_ms = delay_ms;
        self.one_shot = one_shot;
        self.active = true;
    }

    /// Stops the timer.
    pub fn stop(&mut self) {
        self.active = false;
    }
}

/// Command callback corresponding to `FscWindow::CmdFscHide`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CmdFscHide;

impl CmdFscHide {
    /// Executes the hide/fade transition step on the parent `FscWindow`.
    pub fn execute(&self, parent: &mut FscWindow) {
        parent.on_timer_expired();
    }
}

/// Fullscreen controller window (`FscWindow`) ported from Skins2.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FscWindow {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    drag_drop: bool,
    play_on_drop: bool,
    visible: bool,
    window_type: GenericWindowType,
    opacity: i32,
    base_opacity: i32,
    delay: i32,
    count: i32,
    enabled: bool,
    fullscreen: bool,
    registered_with_vout: bool,
    observing_fullscreen: bool,
    timer: OsTimerState,
}

impl FscWindow {
    /// Constructs a new `FscWindow` matching `FscWindow::FscWindow(...)`.
    ///
    /// Note that upstream ignores the `visible` argument (`(void)visible;`) and
    /// initializes the underlying `TopWindow` hidden (`visible = false`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        drag_drop: bool,
        play_on_drop: bool,
        _visible: bool,
        config: &FscConfig,
        fullscreen: bool,
    ) -> Self {
        let base_opacity = match config.qt_fs_opacity {
            Some(factor) => (255.0_f32 * factor) as i32,
            None => FSC_DEFAULT_OPACITY,
        };

        let raw_delay = match config.mouse_hide_timeout_ms {
            Some(timeout_ms) => (timeout_ms / i64::from(FSC_COUNT)) as i32,
            None => 0,
        };
        let delay = if raw_delay <= 0 { FSC_DELAY } else { raw_delay };

        let enabled = config.qt_fs_controller.unwrap_or(true);

        Self {
            left,
            top,
            width,
            height,
            drag_drop,
            play_on_drop,
            visible: false,
            window_type: GenericWindowType::FscWindow,
            opacity: base_opacity,
            base_opacity,
            delay,
            count: 0,
            enabled,
            fullscreen,
            registered_with_vout: true,
            observing_fullscreen: true,
            timer: OsTimerState::default(),
        }
    }

    /// Unregisters the FSC window and detaches the fullscreen observer
    /// (mirrors `FscWindow::~FscWindow()`).
    pub fn unregister(&mut self) {
        self.timer.stop();
        self.registered_with_vout = false;
        self.observing_fullscreen = false;
    }

    /// Shows the window if currently hidden (`GenericWindow::show()` -> `innerShow()`).
    pub fn show(&mut self) {
        if !self.visible {
            self.inner_show();
        }
    }

    /// Hides the window if currently visible (`GenericWindow::hide()` -> `innerHide()`).
    pub fn hide(&mut self) {
        if self.visible {
            self.inner_hide();
        }
    }

    /// Action when window is shown (`FscWindow::innerShow()`).
    pub fn inner_show(&mut self) {
        if !self.enabled {
            return;
        }

        self.visible = true;
        self.count = FSC_COUNT;
        self.set_opacity(self.base_opacity);
        self.timer.start(self.delay, false);
    }

    /// Action when window is hidden (`FscWindow::innerHide()`).
    pub fn inner_hide(&mut self) {
        self.timer.stop();
        self.count = 0;
        self.visible = false;
    }

    /// Action when mouse moved over the video output (`FscWindow::onMouseMoved()`).
    pub fn on_mouse_moved(&mut self) {
        if self.fullscreen {
            self.show();
            if self.count < FSC_COUNT - FSC_COUNT2 {
                self.timer.stop();
                self.count = FSC_COUNT;
                self.set_opacity(self.base_opacity);
                self.timer.start(self.delay, false);
            }
        }
    }

    /// Action for each transition of fading out (`FscWindow::onTimerExpired()`).
    pub fn on_timer_expired(&mut self) {
        if self.count != 0 {
            let fade_steps = FSC_COUNT - FSC_COUNT2;
            if self.count < fade_steps {
                self.set_opacity(self.base_opacity * self.count / fade_steps);
            }
            self.count -= 1;
        }

        if self.count == 0 {
            self.hide();
        }
    }

    /// Handles pointer motion inside the FSC window (`FscWindow::processEvent(EvtMotion&)`).
    pub fn process_motion_event(&mut self, _evt: &EvtMotion) {
        if self.count != 0 {
            self.timer.stop();
            self.count = 0;
            self.set_opacity(self.base_opacity);
        }
    }

    /// Handles pointer leave from the FSC window (`FscWindow::processEvent(EvtLeave&)`).
    pub fn process_leave_event(&mut self, _evt: &EvtLeave) {
        if self.count != 0 {
            self.timer.stop();
            self.count = 0;
        }

        self.count = FSC_COUNT;
        self.set_opacity(self.base_opacity);
        self.timer.start(self.delay, false);
    }

    /// Called when the fullscreen indicator variable updates (`FscWindow::onUpdate(...)`).
    pub fn on_update_fullscreen(&mut self, is_fullscreen: bool) {
        self.fullscreen = is_fullscreen;
        if !self.fullscreen {
            self.hide();
        }
    }

    /// Relocates the FSC window centered horizontally and lowered vertically
    /// with a 3% bottom margin (`FscWindow::moveTo(int, int, int, int)`).
    pub fn move_to(&mut self, x: i32, y: i32, width: i32, height: i32) {
        let x_fsc = x + (width - self.width) / 2;
        let y_fsc = y + height - self.height - height * 3 / 100;
        self.move_window(x_fsc, y_fsc);
    }

    /// Moves the window origin (`GenericWindow::move(int, int)`).
    pub fn move_window(&mut self, x: i32, y: i32) {
        self.left = x;
        self.top = y;
    }

    /// Sets the current window opacity (`GenericWindow::setOpacity(int)`).
    pub fn set_opacity(&mut self, opacity: i32) {
        self.opacity = opacity;
    }

    /// Returns the fade step period as a `VlcTick`.
    pub fn delay_tick(&self) -> VlcTick {
        vlc_tick_from_ms(i64::from(self.delay))
    }

    pub fn left(&self) -> i32 {
        self.left
    }

    pub fn top(&self) -> i32 {
        self.top
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn drag_drop(&self) -> bool {
        self.drag_drop
    }

    pub fn play_on_drop(&self) -> bool {
        self.play_on_drop
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn window_type(&self) -> GenericWindowType {
        self.window_type
    }

    pub fn opacity(&self) -> i32 {
        self.opacity
    }

    pub fn base_opacity(&self) -> i32 {
        self.base_opacity
    }

    pub fn delay(&self) -> i32 {
        self.delay
    }

    pub fn count(&self) -> i32 {
        self.count
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    pub fn is_registered_with_vout(&self) -> bool {
        self.registered_with_vout
    }

    pub fn is_observing_fullscreen(&self) -> bool {
        self.observing_fullscreen
    }

    pub fn timer(&self) -> &OsTimerState {
        &self.timer
    }
}

impl Drop for FscWindow {
    fn drop(&mut self) {
        self.unregister();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_defaults_and_overrides() {
        let default_win = FscWindow::new(0, 0, 320, 48, true, false, true, &FscConfig::default(), false);
        assert!(!default_win.is_visible());
        assert_eq!(default_win.window_type(), GenericWindowType::FscWindow);
        assert_eq!(default_win.base_opacity(), 255);
        assert_eq!(default_win.delay(), FSC_DELAY);
        assert_eq!(default_win.delay_tick(), vlc_tick_from_ms(50));
        assert!(default_win.is_enabled());
        assert!(default_win.is_registered_with_vout());
        assert!(default_win.is_observing_fullscreen());

        let custom_cfg = FscConfig {
            qt_fs_opacity: Some(0.5),
            mouse_hide_timeout_ms: Some(6000),
            qt_fs_controller: Some(false),
        };
        let mut custom_win = FscWindow::new(0, 0, 320, 48, false, false, false, &custom_cfg, true);
        assert_eq!(custom_win.base_opacity(), 127);
        assert_eq!(custom_win.delay(), 100);
        assert!(!custom_win.is_enabled());
        custom_win.inner_show();
        assert!(!custom_win.is_visible());

        let fallback_delay_cfg = FscConfig {
            mouse_hide_timeout_ms: Some(30),
            ..FscConfig::default()
        };
        let fallback_win = FscWindow::new(0, 0, 100, 20, false, false, false, &fallback_delay_cfg, false);
        assert_eq!(fallback_win.delay(), FSC_DELAY);
    }

    #[test]
    fn test_fade_out_plateau_and_linear_decay() {
        let mut win = FscWindow::new(0, 0, 400, 60, false, false, false, &FscConfig::default(), true);
        let cmd = CmdFscHide;

        win.show();
        assert!(win.is_visible());
        assert_eq!(win.count(), FSC_COUNT);
        assert_eq!(win.opacity(), 255);
        assert!(win.timer().active);
        assert!(!win.timer().one_shot);

        // First 21 expirations (count 60 down through 40) leave opacity unaltered.
        for _ in 0..=FSC_COUNT2 {
            cmd.execute(&mut win);
        }
        assert_eq!(win.count(), FSC_COUNT - FSC_COUNT2 - 1);
        assert_eq!(win.opacity(), 255);
        assert!(win.is_visible());

        // Next expiration (count == 39) begins linear fade.
        cmd.execute(&mut win);
        assert_eq!(win.opacity(), 255 * 39 / 40);
        assert_eq!(win.count(), 38);

        // Step until count == 1.
        while win.count() > 1 {
            cmd.execute(&mut win);
        }
        assert!(win.is_visible());

        // Final step transitions count 1 -> 0 and hides the window.
        cmd.execute(&mut win);
        assert_eq!(win.count(), 0);
        assert_eq!(win.opacity(), 255 / 40);
        assert!(!win.is_visible());
        assert!(!win.timer().active);
    }

    #[test]
    fn test_motion_leave_and_fullscreen_transitions() {
        let mut win = FscWindow::new(0, 0, 400, 60, false, false, false, &FscConfig::default(), false);

        // Ignored when not fullscreen.
        win.on_mouse_moved();
        assert!(!win.is_visible());

        win.on_update_fullscreen(true);
        win.on_mouse_moved();
        assert!(win.is_visible());
        assert_eq!(win.count(), FSC_COUNT);

        // Advance into fade-out phase (count < 40), then verify mouse motion resets fade.
        for _ in 0..30 {
            win.on_timer_expired();
        }
        assert!(win.count() < FSC_COUNT - FSC_COUNT2);
        assert!(win.opacity() < 255);

        win.on_mouse_moved();
        assert_eq!(win.count(), FSC_COUNT);
        assert_eq!(win.opacity(), 255);
        assert!(win.timer().active);

        // Hovering over the FSC stops timer and restores full opacity.
        win.process_motion_event(&EvtMotion { x: 10, y: 10 });
        assert_eq!(win.count(), 0);
        assert!(!win.timer().active);
        assert_eq!(win.opacity(), 255);

        // Leaving restarts fade timer.
        win.process_leave_event(&EvtLeave);
        assert_eq!(win.count(), FSC_COUNT);
        assert!(win.timer().active);

        // Exiting fullscreen hides immediately and stops timer.
        win.on_update_fullscreen(false);
        assert!(!win.is_visible());
        assert!(!win.timer().active);
        assert_eq!(win.count(), 0);
    }

    #[test]
    fn test_move_to_centered_with_three_percent_margin() {
        let mut win = FscWindow::new(0, 0, 400, 60, false, false, false, &FscConfig::default(), true);
        win.move_to(100, 50, 1920, 1080);
        assert_eq!(win.left(), 100 + (1920 - 400) / 2);
        assert_eq!(win.top(), 50 + 1080 - 60 - (1080 * 3) / 100);
    }
}
