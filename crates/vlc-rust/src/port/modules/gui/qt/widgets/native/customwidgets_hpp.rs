//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/customwidgets.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/widgets/native/customwidgets.hpp`
//! - Copyright (C) 2006-2011 the VideoLAN team
//! - Authors: Clément Stenac <zorglub@videolan.org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with VideoLAN LGPL-2.1-or-later / GPL-2.0-or-later licensing.
//!
//! Provides pure-Rust representations and state machines for VLC Qt custom
//! widgets: `QFramelessButton`, `VLCQDial`, `QToolButtonExt`,
//! `QVLCDebugLevelSpinBox`, `SpinningIcon` (with `PixmapAnimator` state), and
//! `YesNoCheckBox`.

#[allow(unused_imports)]
use crate::prelude::*;

/// Default spinner frame raster dimension (pixels) used by `SpinningIcon`.
pub const SPINNER_SIZE: u32 = 32;

/// Default fixed display dimension (pixels) used by `SpinningIcon`.
pub const SPINNING_ICON_DISPLAY_SIZE: u32 = 16;

/// Default platform double-click interval fallback (ms) when `ms <= 0` in `QToolButtonExt`.
pub const DEFAULT_DOUBLE_CLICK_INTERVAL_MS: i32 = 400;

/// Default auto-repeat interval (ms) for `QToolButtonExt`.
pub const DEFAULT_AUTO_REPEAT_INTERVAL_MS: i32 = 100;

/// Default SVG frame resources for `SpinningIcon`.
pub const SPINNING_ICON_FRAMES: [&str; 4] = [
    ":/misc/wait1.svg",
    ":/misc/wait2.svg",
    ":/misc/wait3.svg",
    ":/misc/wait4.svg",
];

/// Unchecked indicator SVG resource for `YesNoCheckBox`.
pub const YES_NO_UNCHECKED_ICON: &str = ":/menu/clear.svg";

/// Checked indicator SVG resource for `YesNoCheckBox`.
pub const YES_NO_CHECKED_ICON: &str = ":/menu/valid.svg";

/// 2D integer widget size (`QSize` equivalent).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WidgetSize {
    pub width: i32,
    pub height: i32,
}

impl WidgetSize {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// 2D integer rectangle (`QRect` equivalent).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WidgetRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl WidgetRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }
}

/// Floating-point rectangle (`QRectF` equivalent) used by `VLCQDial::paintEvent`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct WidgetRectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Qt widget sizing policy (`QSizePolicy::Policy` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SizePolicy {
    Fixed,
    #[default]
    Preferred,
    Expanding,
}

/// Frameless icon push-button (`QFramelessButton`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QFramelessButton {
    pub size: WidgetSize,
    pub icon_size: WidgetSize,
    pub horizontal_policy: SizePolicy,
    pub vertical_policy: SizePolicy,
}

impl Default for QFramelessButton {
    fn default() -> Self {
        Self::new()
    }
}

impl QFramelessButton {
    /// Constructs a `QFramelessButton` with `Preferred` size policies.
    pub fn new() -> Self {
        Self {
            size: WidgetSize::default(),
            icon_size: WidgetSize::default(),
            horizontal_policy: SizePolicy::Preferred,
            vertical_policy: SizePolicy::Preferred,
        }
    }

    /// Returns the preferred size hint (`iconSize()` in upstream `customwidgets.hpp`).
    pub const fn size_hint(&self) -> WidgetSize {
        self.icon_size
    }

    /// Sets the button's icon size.
    pub fn set_icon_size(&mut self, icon_size: WidgetSize) {
        self.icon_size = icon_size;
    }

    /// Sets the current widget size.
    pub fn set_size(&mut self, size: WidgetSize) {
        self.size = size;
    }

    /// Computes the icon paint rectangle `(0, 0, width, height)` for `paintEvent`.
    pub const fn paint_event_rect(&self) -> WidgetRect {
        WidgetRect::new(0, 0, self.size.width, self.size.height)
    }
}

/// Dial widget displaying its current numeric value overlay (`VLCQDial`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCQDial {
    pub minimum: i32,
    pub maximum: i32,
    pub value: i32,
    pub size: WidgetSize,
}

impl Default for VLCQDial {
    fn default() -> Self {
        Self::new(0, 99, 0)
    }
}

/// Computed paint overlay for `VLCQDial::paintEvent`.
#[derive(Debug, Clone, PartialEq)]
pub struct DialPaintOverlay {
    pub text_rect: WidgetRectF,
    pub label: String,
}

impl VLCQDial {
    /// Constructs a `VLCQDial` with bounded `[minimum, maximum]` range and initial `value`.
    pub fn new(minimum: i32, maximum: i32, value: i32) -> Self {
        let (min_val, max_val) = if minimum <= maximum {
            (minimum, maximum)
        } else {
            (maximum, minimum)
        };
        Self {
            minimum: min_val,
            maximum: max_val,
            value: value.clamp(min_val, max_val),
            size: WidgetSize::new(64, 64),
        }
    }

    /// Sets the dial value, clamped to `[minimum, maximum]`.
    pub fn set_value(&mut self, value: i32) {
        self.value = value.clamp(self.minimum, self.maximum);
    }

    /// Returns the current dial value.
    pub const fn value(&self) -> i32 {
        self.value
    }

    /// Computes the value text rect and text rendered by `VLCQDial::paintEvent`.
    pub fn paint_overlay(&self) -> DialPaintOverlay {
        let min_dim = self.size.width.min(self.size.height).max(0) as f64;
        let radius = 0.5 * 0.707106 * min_dim;
        let center_x = (self.size.width as f64) * 0.5;
        let center_y = (self.size.height as f64) * 0.5;
        DialPaintOverlay {
            text_rect: WidgetRectF {
                x: center_x + radius,
                y: center_y + radius,
                width: self.size.width as f64,
                height: self.size.height as f64,
            },
            label: self.value.to_string(),
        }
    }
}

/// Signal emitted by `QToolButtonExt::clickedSlot`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ToolButtonClickSignal {
    ShortClicked,
    LongClicked,
}

/// Extended tool button distinguishing short clicks from long auto-repeat clicks (`QToolButtonExt`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QToolButtonExt {
    short_click: bool,
    long_click: bool,
    down: bool,
    pub auto_repeat: bool,
    pub auto_repeat_delay_ms: i32,
    pub auto_repeat_interval_ms: i32,
}

impl Default for QToolButtonExt {
    fn default() -> Self {
        Self::new(0)
    }
}

impl QToolButtonExt {
    /// Constructs a `QToolButtonExt` with optional long-click delay `ms`.
    /// When `ms <= 0`, defaults to `2 * DEFAULT_DOUBLE_CLICK_INTERVAL_MS`.
    pub fn new(ms: i32) -> Self {
        let delay_ms = if ms > 0 {
            ms
        } else {
            2 * DEFAULT_DOUBLE_CLICK_INTERVAL_MS
        };
        Self {
            short_click: false,
            long_click: false,
            down: false,
            auto_repeat: true,
            auto_repeat_delay_ms: delay_ms,
            auto_repeat_interval_ms: DEFAULT_AUTO_REPEAT_INTERVAL_MS,
        }
    }

    /// Returns the configured auto-repeat delay as a `VlcTick`.
    pub const fn auto_repeat_delay_ticks(&self) -> VlcTick {
        vlc_tick_from_ms(self.auto_repeat_delay_ms as i64)
    }

    /// Returns whether the button is currently pressed (`isDown()`).
    pub const fn is_down(&self) -> bool {
        self.down
    }

    /// Updates pressed state (`isDown()`).
    pub fn set_down(&mut self, down: bool) {
        self.down = down;
    }

    /// Returns the internal `shortClick` flag.
    pub const fn is_short_click(&self) -> bool {
        self.short_click
    }

    /// Returns the internal `longClick` flag.
    pub const fn is_long_click(&self) -> bool {
        self.long_click
    }

    /// State transition executed when Qt emits `released()` (`QToolButtonExt::releasedSlot`).
    pub fn released_slot(&mut self) {
        if self.down {
            // Beginning a long click.
            self.long_click = true;
            self.short_click = false;
        } else if self.long_click {
            // Stopping a long click.
            self.long_click = false;
            self.short_click = false;
        } else {
            // Generating a short click.
            self.long_click = false;
            self.short_click = true;
        }
    }

    /// Signal resolution executed when Qt emits `clicked()` (`QToolButtonExt::clickedSlot`).
    pub const fn clicked_slot(&self) -> Option<ToolButtonClickSignal> {
        if self.long_click {
            Some(ToolButtonClickSignal::LongClicked)
        } else if self.short_click {
            Some(ToolButtonClickSignal::ShortClicked)
        } else {
            None
        }
    }
}

/// Read-only spinbox formatting VLC verbosity/debug levels (`QVLCDebugLevelSpinBox`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QVLCDebugLevelSpinBox {
    pub value: i32,
}

impl QVLCDebugLevelSpinBox {
    /// Constructs a new `QVLCDebugLevelSpinBox`.
    pub const fn new() -> Self {
        Self { value: 0 }
    }

    /// Formats debug level `v` (clamped to `0..=2`) as `"<v> (<description>)"`.
    pub fn text_from_value(&self, mut v: i32) -> String {
        const TEXTS: [&str; 3] = ["errors and info", "warnings", "debug"];
        if v < 0 {
            v = 0;
        }
        if v >= 2 {
            v = 2;
        }
        format!("{v} ({})", TEXTS[v as usize])
    }

    /// Read-only parser override returning `-1` (`valueFromText` in `customwidgets.hpp`).
    pub const fn value_from_text(&self, _text: &str) -> i32 {
        -1
    }
}

/// Animation playback state matching `PixmapAnimator::State`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AnimatorState {
    #[default]
    Stopped,
    Running,
    Paused,
}

/// Frame-based pixmap animator model backing `SpinningIcon`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PixmapAnimator {
    frames: Vec<String>,
    frame_size: WidgetSize,
    loop_count: i32,
    fps: i32,
    current_time_ms: i32,
    current_frame: usize,
    completed_loops: i32,
    state: AnimatorState,
}

impl PixmapAnimator {
    /// Creates a new `PixmapAnimator` over `frames` at `width x height`.
    pub fn new(frames: Vec<String>, width: i32, height: i32) -> Self {
        Self {
            frames,
            frame_size: WidgetSize::new(width, height),
            loop_count: 1,
            fps: 10,
            current_time_ms: 0,
            current_frame: 0,
            completed_loops: 0,
            state: AnimatorState::Stopped,
        }
    }

    pub fn set_loop_count(&mut self, loops: i32) {
        self.loop_count = loops;
    }

    pub const fn loop_count(&self) -> i32 {
        self.loop_count
    }

    pub fn set_fps(&mut self, fps: i32) {
        self.fps = fps;
    }

    pub const fn fps(&self) -> i32 {
        self.fps
    }

    pub fn set_current_time(&mut self, msecs: i32) {
        self.current_time_ms = msecs.max(0);
    }

    pub const fn current_time(&self) -> i32 {
        self.current_time_ms
    }

    pub const fn frame_size(&self) -> WidgetSize {
        self.frame_size
    }

    pub const fn state(&self) -> AnimatorState {
        self.state
    }

    pub fn start(&mut self) {
        self.completed_loops = 0;
        self.state = AnimatorState::Running;
    }

    pub fn stop(&mut self) {
        self.state = AnimatorState::Stopped;
        self.current_frame = 0;
        self.current_time_ms = 0;
        self.completed_loops = 0;
    }

    /// Returns the active frame resource path, if any frames exist.
    pub fn current_frame_path(&self) -> Option<&str> {
        self.frames.get(self.current_frame).map(String::as_str)
    }

    /// Advances the animator by one frame when `Running`, honoring `loop_count` (`< 0` = infinite).
    pub fn step_frame(&mut self) {
        if self.state != AnimatorState::Running || self.frames.is_empty() {
            return;
        }
        let next = self.current_frame + 1;
        if next >= self.frames.len() {
            self.completed_loops = self.completed_loops.saturating_add(1);
            if self.loop_count >= 0 && self.completed_loops >= self.loop_count {
                self.stop();
                return;
            }
            self.current_frame = 0;
        } else {
            self.current_frame = next;
        }
        if self.fps > 0 {
            self.current_time_ms = self.current_time_ms.saturating_add(1000 / self.fps);
        }
    }
}

/// Spinning VLC cone activity indicator (`SpinningIcon`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpinningIcon {
    animator: PixmapAnimator,
    pub scaled_contents: bool,
    pub fixed_size: WidgetSize,
}

impl Default for SpinningIcon {
    fn default() -> Self {
        Self::new()
    }
}

impl SpinningIcon {
    /// Constructs a `SpinningIcon` with the 4 standard wait frames and `16x16` fixed display size.
    pub fn new() -> Self {
        let frames = SPINNING_ICON_FRAMES.iter().map(|s| (*s).to_string()).collect();
        let mut animator = PixmapAnimator::new(frames, SPINNER_SIZE as i32, SPINNER_SIZE as i32);
        animator.set_current_time(0);
        Self {
            animator,
            scaled_contents: true,
            fixed_size: WidgetSize::new(
                SPINNING_ICON_DISPLAY_SIZE as i32,
                SPINNING_ICON_DISPLAY_SIZE as i32,
            ),
        }
    }

    /// Starts the spinner animation (`play(int loops = -1, int fps = 0)`).
    pub fn play(&mut self, loops: i32, fps: i32) {
        self.animator.set_loop_count(loops);
        if fps != 0 {
            self.animator.set_fps(fps);
        }
        self.animator.start();
    }

    /// Starts the spinner animation with C++ default parameters (`loops = -1, fps = 0`).
    pub fn play_default(&mut self) {
        self.play(-1, 0);
    }

    /// Stops the spinner animation.
    pub fn stop(&mut self) {
        self.animator.stop();
    }

    /// Returns `true` if the underlying `PixmapAnimator` is `Running`.
    pub fn is_playing(&self) -> bool {
        self.animator.state() == AnimatorState::Running
    }

    /// Borrows the underlying `PixmapAnimator`.
    pub const fn animator(&self) -> &PixmapAnimator {
        &self.animator
    }

    /// Mutably borrows the underlying `PixmapAnimator`.
    pub fn animator_mut(&mut self) -> &mut PixmapAnimator {
        &mut self.animator
    }
}

/// Read-only status checkbox showing valid/clear SVG indicators (`YesNoCheckBox`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct YesNoCheckBox {
    pub enabled: bool,
    pub checked: bool,
}

impl Default for YesNoCheckBox {
    fn default() -> Self {
        Self::new()
    }
}

impl YesNoCheckBox {
    /// Constructs a `YesNoCheckBox` (`setEnabled(false)` by default).
    pub const fn new() -> Self {
        Self {
            enabled: false,
            checked: false,
        }
    }

    /// Sets the check state programmatically.
    pub fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
    }

    /// Returns the indicator icon URI corresponding to `checked`.
    pub const fn indicator_icon(&self) -> &'static str {
        if self.checked {
            YES_NO_CHECKED_ICON
        } else {
            YES_NO_UNCHECKED_ICON
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_level_spinbox_clamps_and_is_readonly() {
        let spin = QVLCDebugLevelSpinBox::new();
        assert_eq!(spin.text_from_value(-5), "0 (errors and info)");
        assert_eq!(spin.text_from_value(0), "0 (errors and info)");
        assert_eq!(spin.text_from_value(1), "1 (warnings)");
        assert_eq!(spin.text_from_value(2), "2 (debug)");
        assert_eq!(spin.text_from_value(99), "2 (debug)");
        assert_eq!(spin.value_from_text("2 (debug)"), -1);
    }

    #[test]
    fn tool_button_ext_short_and_long_click_state_machine() {
        let mut btn = QToolButtonExt::new(0);
        assert_eq!(btn.auto_repeat_delay_ms, 2 * DEFAULT_DOUBLE_CLICK_INTERVAL_MS);
        assert_eq!(btn.auto_repeat_delay_ticks(), vlc_tick_from_ms(800));
        assert_eq!(btn.clicked_slot(), None);

        // Short click: released while not down -> clicked emits ShortClicked.
        btn.set_down(false);
        btn.released_slot();
        assert_eq!(btn.clicked_slot(), Some(ToolButtonClickSignal::ShortClicked));

        // Long click sequence: auto-repeat fires released/clicked while still down.
        let mut long_btn = QToolButtonExt::new(250);
        assert_eq!(long_btn.auto_repeat_delay_ms, 250);
        long_btn.set_down(true);
        long_btn.released_slot();
        assert_eq!(
            long_btn.clicked_slot(),
            Some(ToolButtonClickSignal::LongClicked)
        );

        // Release finishes long click without emitting a trailing short click.
        long_btn.set_down(false);
        long_btn.released_slot();
        assert_eq!(long_btn.clicked_slot(), None);
    }

    #[test]
    fn spinning_icon_playback_and_loop_bounds() {
        let mut icon = SpinningIcon::new();
        assert!(!icon.is_playing());
        assert_eq!(icon.fixed_size, WidgetSize::new(16, 16));
        assert_eq!(icon.animator().frame_size(), WidgetSize::new(32, 32));
        assert_eq!(icon.animator().current_frame_path(), Some(":/misc/wait1.svg"));

        icon.play(1, 20);
        assert!(icon.is_playing());
        icon.animator_mut().step_frame();
        assert_eq!(icon.animator().current_frame_path(), Some(":/misc/wait2.svg"));
        icon.animator_mut().step_frame();
        icon.animator_mut().step_frame();
        // 4th step completes 1 loop and stops since loop_count == 1.
        icon.animator_mut().step_frame();
        assert!(!icon.is_playing());

        icon.play_default();
        assert!(icon.is_playing());
        icon.stop();
        assert!(!icon.is_playing());
    }

    #[test]
    fn frameless_button_dial_and_yes_no_checkbox_contracts() {
        let mut btn = QFramelessButton::new();
        btn.set_icon_size(WidgetSize::new(24, 24));
        btn.set_size(WidgetSize::new(30, 30));
        assert_eq!(btn.size_hint(), WidgetSize::new(24, 24));
        assert_eq!(btn.paint_event_rect(), WidgetRect::new(0, 0, 30, 30));

        let mut dial = VLCQDial::new(0, 100, 150);
        assert_eq!(dial.value(), 100);
        dial.set_value(42);
        let overlay = dial.paint_overlay();
        assert_eq!(overlay.label, "42");
        assert!(overlay.text_rect.x > 32.0);

        let mut cb = YesNoCheckBox::new();
        assert!(!cb.enabled);
        assert_eq!(cb.indicator_icon(), YES_NO_UNCHECKED_ICON);
        cb.set_checked(true);
        assert_eq!(cb.indicator_icon(), YES_NO_CHECKED_ICON);
    }
}
