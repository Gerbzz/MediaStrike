//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/customwidgets.cpp`.
//!
//! Upstream source: `modules/gui/qt/widgets/native/customwidgets.cpp`
//! Upstream copyright: (C) 2006-2011 the VideoLAN team (Clément Stenac <zorglub@videolan.org>)
//! License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream COPYING / LICENSE).

use std::fmt;

use crate::prelude::*;

/// Spinner icon pixel dimension (`SPINNER_SIZE` in `customwidgets.cpp`).
pub const SPINNER_SIZE: u32 = 32;

/// Fixed display size (width and height in logical pixels) of `SpinningIcon`.
pub const SPINNING_ICON_DISPLAY_SIZE: u32 = 16;

/// Default auto-repeat interval in milliseconds for `QToolButtonExt`.
pub const DEFAULT_AUTO_REPEAT_INTERVAL_MS: i32 = 100;

/// Default Qt double-click interval fallback in milliseconds when deriving
/// the default `QToolButtonExt` auto-repeat delay (`2 * doubleClickInterval()`).
pub const DEFAULT_DOUBLE_CLICK_INTERVAL_MS: i32 = 400;

/// Multiplier `0.5 * 0.707106` (`0.5 / sqrt(2)`) used by `VLCQDial::paintEvent`.
pub const DIAL_TEXT_RADIUS_FACTOR: f32 = 0.5 * 0.707106;

/// Resource paths for the four frames of `SpinningIcon`.
pub const SPINNING_ICON_FRAMES: [&str; 4] = [
    ":/misc/wait1.svg",
    ":/misc/wait2.svg",
    ":/misc/wait3.svg",
    ":/misc/wait4.svg",
];

/// Localized-equivalent debug level strings for `QVLCDebugLevelSpinBox::textFromValue`.
pub const DEBUG_LEVEL_TEXTS: [&str; 3] = ["errors and info", "warnings", "debug"];

/// Qt stylesheet applied to `YesNoCheckBox`.
pub const YES_NO_CHECKBOX_STYLESHEET: &str = "\
QCheckBox::indicator:unchecked:hover,\
QCheckBox::indicator:unchecked {\
    image: url(:/menu/clear.svg);\
}\
QCheckBox::indicator:checked:hover,\
QCheckBox::indicator:checked {\
    image: url(:/menu/valid.svg);\
}";

/// Minimal integer 2D size mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WidgetSize {
    pub width: i32,
    pub height: i32,
}

impl WidgetSize {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// Minimal integer rectangle mirroring `QRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

    /// Integer center matching `QRect::center()` (`x + (width - 1) / 2`, `y + (height - 1) / 2`
    /// for non-empty rects, or `x + width / 2` when using exact division for even dimensions).
    pub const fn center(&self) -> (i32, i32) {
        let cx = self.x + (self.width - 1) / 2;
        let cy = self.y + (self.height - 1) / 2;
        (cx, cy)
    }
}

/// Minimal floating-point rectangle mirroring `QRectF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct WidgetRectF {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl WidgetRectF {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }
}

/// Size policy axis mode mirroring `QSizePolicy::Policy`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum SizePolicyMode {
    Fixed,
    Minimum,
    Maximum,
    #[default]
    Preferred,
    Expanding,
}

/// Horizontal and vertical widget size policy mirroring `QSizePolicy`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WidgetSizePolicy {
    pub horizontal: SizePolicyMode,
    pub vertical: SizePolicyMode,
}

impl WidgetSizePolicy {
    pub const fn new(horizontal: SizePolicyMode, vertical: SizePolicyMode) -> Self {
        Self { horizontal, vertical }
    }
}

/// RGB/RGBA color mirroring `QColor` for widget palette entries.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WidgetColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl WidgetColor {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// Paint operation recorded during widget `paintEvent` execution.
#[derive(Debug, Clone, PartialEq)]
pub enum PaintOp {
    /// Icon painted into `target` (`QFramelessButton::paintEvent`).
    PaintIcon {
        icon_name: String,
        target: WidgetRect,
    },
    /// Base dial primitive painted (`QDial::paintEvent`).
    PaintDialBase {
        bounds: WidgetRect,
        value: i32,
    },
    /// Text drawn with a specific pen color into `target` (`VLCQDial::paintEvent`).
    DrawText {
        rect: WidgetRectF,
        flags: i32,
        text: String,
        color: WidgetColor,
    },
}

/// Frameless push button painting only its icon (`QFramelessButton`).
#[derive(Debug, Clone, PartialEq)]
pub struct QFramelessButton {
    pub size_policy: WidgetSizePolicy,
    pub size: WidgetSize,
    pub icon_size: WidgetSize,
    pub icon_name: String,
}

impl Default for QFramelessButton {
    fn default() -> Self {
        Self::new()
    }
}

impl QFramelessButton {
    /// Mirrors `QFramelessButton::QFramelessButton(QWidget *parent)`.
    pub fn new() -> Self {
        Self {
            size_policy: WidgetSizePolicy::new(
                SizePolicyMode::Preferred,
                SizePolicyMode::Preferred,
            ),
            size: WidgetSize::default(),
            icon_size: WidgetSize::default(),
            icon_name: String::new(),
        }
    }

    /// Mirrors `QFramelessButton::sizeHint() const`.
    pub const fn size_hint(&self) -> WidgetSize {
        self.icon_size
    }

    /// Mirrors `QFramelessButton::paintEvent(QPaintEvent *)`.
    pub fn paint_event(&self) -> Vec<PaintOp> {
        vec![PaintOp::PaintIcon {
            icon_name: self.icon_name.clone(),
            target: WidgetRect::new(0, 0, self.size.width, self.size.height),
        }]
    }
}

/// Read-only spin box displaying VLC verbosity levels (`QVLCDebugLevelSpinBox`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QVLCDebugLevelSpinBox {
    pub value: i32,
}

impl QVLCDebugLevelSpinBox {
    pub const fn new() -> Self {
        Self { value: 0 }
    }

    /// Mirrors `QVLCDebugLevelSpinBox::textFromValue(int v) const`.
    ///
    /// Clamps `v` into `[0, 2]` and formats `"<v> (<label>)"`.
    pub fn text_from_value(&self, v: i32) -> String {
        let clamped = v.clamp(0, 2);
        let label = DEBUG_LEVEL_TEXTS[clamped as usize];
        format!("{clamped} ({label})")
    }

    /// Mirrors `QVLCDebugLevelSpinBox::valueFromText(const QString&) const` (read-only).
    pub const fn value_from_text(&self, _text: &str) -> i32 {
        -1
    }
}

/// Dial widget that overlays its numeric value in the lower-right quadrant (`VLCQDial`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcQDial {
    pub rect: WidgetRect,
    pub value: i32,
    pub window_text_color: WidgetColor,
}

impl Default for VlcQDial {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcQDial {
    /// Mirrors `VLCQDial::VLCQDial(QWidget *parent)`.
    pub const fn new() -> Self {
        Self {
            rect: WidgetRect::new(0, 0, 0, 0),
            value: 0,
            window_text_color: WidgetColor::rgba(0, 0, 0, 255),
        }
    }

    /// Computes the text rectangle used in `VLCQDial::paintEvent`.
    pub fn text_rect(&self) -> WidgetRectF {
        let min_dim = self.rect.width.min(self.rect.height) as f32;
        let radius = DIAL_TEXT_RADIUS_FACTOR * min_dim;
        let (cx, cy) = self.rect.center();
        WidgetRectF::new(
            cx as f32 + radius,
            cy as f32 + radius,
            self.rect.width as f32,
            self.rect.height as f32,
        )
    }

    /// Mirrors `VLCQDial::paintEvent(QPaintEvent *event)`.
    pub fn paint_event(&self) -> Vec<PaintOp> {
        vec![
            PaintOp::PaintDialBase {
                bounds: self.rect,
                value: self.value,
            },
            PaintOp::DrawText {
                rect: self.text_rect(),
                flags: 0,
                text: self.value.to_string(),
                color: self.window_text_color,
            },
        ]
    }
}

/// Animation playback state matching `PixmapAnimator::State`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum AnimatorState {
    #[default]
    Stopped,
    Running,
}

/// Frame-by-frame pixmap animator backing `SpinningIcon`.
#[derive(Debug, Clone, PartialEq)]
pub struct PixmapAnimator {
    pub frames: Vec<String>,
    pub width: u32,
    pub height: u32,
    pub loop_count: i32,
    pub fps: u32,
    pub current_time_ms: u32,
    pub current_frame: usize,
    pub state: AnimatorState,
}

impl PixmapAnimator {
    pub fn new(frames: Vec<String>, width: u32, height: u32) -> Self {
        Self {
            frames,
            width,
            height,
            loop_count: -1,
            fps: 10,
            current_time_ms: 0,
            current_frame: 0,
            state: AnimatorState::Stopped,
        }
    }

    pub fn set_loop_count(&mut self, loops: i32) {
        self.loop_count = loops;
    }

    pub fn set_fps(&mut self, fps: u32) {
        self.fps = fps;
    }

    pub fn start(&mut self) {
        self.state = AnimatorState::Running;
    }

    pub fn stop(&mut self) {
        self.state = AnimatorState::Stopped;
    }

    pub fn set_current_time(&mut self, ms: u32) -> Option<&str> {
        self.current_time_ms = ms;
        if self.frames.is_empty() {
            self.current_frame = 0;
            return None;
        }
        let fps = self.fps.max(1);
        let frame_duration_ms = (1000 / fps).max(1);
        let total_frames = self.frames.len();
        let step = (ms / frame_duration_ms) as usize;
        self.current_frame = if self.loop_count == 0 {
            step.min(total_frames - 1)
        } else {
            step % total_frames
        };
        Some(self.frames[self.current_frame].as_str())
    }

    /// Sets current animation time from a `VlcTick` offset.
    pub fn set_current_tick(&mut self, tick: VlcTick) -> Option<&str> {
        let ms = ms_from_vlc_tick(tick).max(0) as u32;
        self.set_current_time(ms)
    }

    pub fn current_pixmap(&self) -> Option<&str> {
        self.frames.get(self.current_frame).map(|s| s.as_str())
    }
}

/// Animated spinner label (`SpinningIcon`).
#[derive(Debug, Clone, PartialEq)]
pub struct SpinningIcon {
    pub animator: PixmapAnimator,
    pub scaled_contents: bool,
    pub fixed_size: WidgetSize,
    pub current_pixmap: Option<String>,
    pub repaint_count: u64,
}

impl Default for SpinningIcon {
    fn default() -> Self {
        Self::new()
    }
}

impl SpinningIcon {
    /// Mirrors `SpinningIcon::SpinningIcon(QWidget *parent)`.
    pub fn new() -> Self {
        let frames = SPINNING_ICON_FRAMES.iter().map(|s| (*s).to_string()).collect();
        let mut animator = PixmapAnimator::new(frames, SPINNER_SIZE, SPINNER_SIZE);
        let initial_pixmap = animator.set_current_time(0).map(str::to_string);
        Self {
            animator,
            scaled_contents: true,
            fixed_size: WidgetSize::new(
                SPINNING_ICON_DISPLAY_SIZE as i32,
                SPINNING_ICON_DISPLAY_SIZE as i32,
            ),
            current_pixmap: initial_pixmap,
            repaint_count: 0,
        }
    }

    /// Mirrors `SpinningIcon::play(int loops = -1, int fps = 0)`.
    pub fn play(&mut self, loops: i32, fps: u32) {
        self.animator.set_loop_count(loops);
        if fps != 0 {
            self.animator.set_fps(fps);
        }
        self.animator.start();
    }

    /// Mirrors `SpinningIcon::stop()`.
    pub fn stop(&mut self) {
        self.animator.stop();
    }

    /// Mirrors `SpinningIcon::isPlaying()`.
    pub fn is_playing(&self) -> bool {
        self.animator.state == AnimatorState::Running
    }

    /// Delivers `PixmapAnimator::pixmapReady` to the label (`setPixmap` + `repaint`).
    pub fn step_time_ms(&mut self, ms: u32) {
        if let Some(pixmap) = self.animator.set_current_time(ms).map(str::to_string) {
            self.current_pixmap = Some(pixmap);
            self.repaint_count = self.repaint_count.saturating_add(1);
        }
    }
}

/// Signal emitted by `QToolButtonExt::clickedSlot()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ToolButtonClickSignal {
    ShortClicked,
    LongClicked,
}

/// Extended tool button distinguishing short clicks from long auto-repeated presses (`QToolButtonExt`).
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
    /// Mirrors `QToolButtonExt::QToolButtonExt(QWidget *parent, int ms)`.
    pub fn new(ms: i32) -> Self {
        Self::with_double_click_interval(ms, DEFAULT_DOUBLE_CLICK_INTERVAL_MS)
    }

    /// Constructor accepting an explicit platform double-click interval in ms.
    pub fn with_double_click_interval(ms: i32, double_click_interval_ms: i32) -> Self {
        let delay = if ms > 0 {
            ms
        } else {
            2_i32.saturating_mul(double_click_interval_ms)
        };
        Self {
            short_click: false,
            long_click: false,
            down: false,
            auto_repeat: true,
            auto_repeat_delay_ms: delay,
            auto_repeat_interval_ms: DEFAULT_AUTO_REPEAT_INTERVAL_MS,
        }
    }

    /// Returns the configured auto-repeat delay as a `VlcTick`.
    pub const fn auto_repeat_delay_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.auto_repeat_delay_ms as i64)
    }

    /// Sets the button's current pressed (`isDown()`) state.
    pub fn set_down(&mut self, down: bool) {
        self.down = down;
    }

    pub const fn is_down(&self) -> bool {
        self.down
    }

    pub const fn is_short_click(&self) -> bool {
        self.short_click
    }

    pub const fn is_long_click(&self) -> bool {
        self.long_click
    }

    /// Mirrors `QToolButtonExt::releasedSlot()`.
    pub fn released_slot(&mut self) {
        if self.down {
            // beginning a long click
            self.long_click = true;
            self.short_click = false;
        } else if self.long_click {
            // stopping a long click
            self.long_click = false;
            self.short_click = false;
        } else {
            // generating a short click
            self.long_click = false;
            self.short_click = true;
        }
    }

    /// Mirrors `QToolButtonExt::clickedSlot()`.
    pub fn clicked_slot(&self) -> Option<ToolButtonClickSignal> {
        if self.long_click {
            Some(ToolButtonClickSignal::LongClicked)
        } else if self.short_click {
            Some(ToolButtonClickSignal::ShortClicked)
        } else {
            None
        }
    }
}

/// Read-only check box rendering pass/fail SVG indicators (`YesNoCheckBox`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct YesNoCheckBox {
    pub enabled: bool,
    pub checked: bool,
    pub style_sheet: &'static str,
}

impl Default for YesNoCheckBox {
    fn default() -> Self {
        Self::new()
    }
}

impl YesNoCheckBox {
    /// Mirrors `YesNoCheckBox::YesNoCheckBox(QWidget *parent)`.
    pub const fn new() -> Self {
        Self {
            enabled: false,
            checked: false,
            style_sheet: YES_NO_CHECKBOX_STYLESHEET,
        }
    }

    /// Returns the active indicator SVG resource path for the current checked state.
    pub const fn indicator_icon(&self) -> &'static str {
        if self.checked {
            ":/menu/valid.svg"
        } else {
            ":/menu/clear.svg"
        }
    }
}

impl fmt::Display for YesNoCheckBox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "YesNoCheckBox(enabled={}, checked={}, icon={})",
            self.enabled,
            self.checked,
            self.indicator_icon()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_level_spinbox_clamps_and_formats() {
        let spin = QVLCDebugLevelSpinBox::new();
        assert_eq!(spin.text_from_value(-5), "0 (errors and info)");
        assert_eq!(spin.text_from_value(0), "0 (errors and info)");
        assert_eq!(spin.text_from_value(1), "1 (warnings)");
        assert_eq!(spin.text_from_value(2), "2 (debug)");
        assert_eq!(spin.text_from_value(42), "2 (debug)");
        assert_eq!(spin.value_from_text("2 (debug)"), -1);
    }

    #[test]
    fn tool_button_ext_click_state_machine() {
        let mut default_btn = QToolButtonExt::new(0);
        assert!(default_btn.auto_repeat);
        assert_eq!(default_btn.auto_repeat_delay_ms, 800);
        assert_eq!(default_btn.auto_repeat_interval_ms, 100);
        assert_eq!(default_btn.auto_repeat_delay_tick(), vlc_tick_from_ms(800));

        // Short click: released(down=false) then clicked()
        default_btn.set_down(false);
        default_btn.released_slot();
        assert_eq!(default_btn.clicked_slot(), Some(ToolButtonClickSignal::ShortClicked));

        // Long click: released(down=true) + repeated clicked(), then released(down=false) stops it
        let mut custom_btn = QToolButtonExt::new(250);
        assert_eq!(custom_btn.auto_repeat_delay_ms, 250);
        custom_btn.set_down(true);
        custom_btn.released_slot();
        assert_eq!(custom_btn.clicked_slot(), Some(ToolButtonClickSignal::LongClicked));
        assert_eq!(custom_btn.clicked_slot(), Some(ToolButtonClickSignal::LongClicked));

        // Stop long click: subsequent clicked() emits nothing
        custom_btn.set_down(false);
        custom_btn.released_slot();
        assert_eq!(custom_btn.clicked_slot(), None);
    }

    #[test]
    fn spinning_icon_and_dial_geometry() {
        let mut spinner = SpinningIcon::new();
        assert!(spinner.scaled_contents);
        assert_eq!(spinner.fixed_size, WidgetSize::new(16, 16));
        assert_eq!(spinner.animator.width, SPINNER_SIZE);
        assert_eq!(spinner.animator.height, SPINNER_SIZE);
        assert_eq!(spinner.current_pixmap.as_deref(), Some(":/misc/wait1.svg"));
        assert!(!spinner.is_playing());

        spinner.play(-1, 10);
        assert!(spinner.is_playing());
        spinner.step_time_ms(100);
        assert_eq!(spinner.current_pixmap.as_deref(), Some(":/misc/wait2.svg"));
        assert_eq!(spinner.repaint_count, 1);
        spinner.stop();
        assert!(!spinner.is_playing());

        let mut dial = VlcQDial::new();
        dial.rect = WidgetRect::new(0, 0, 101, 101);
        dial.value = 75;
        let ops = dial.paint_event();
        assert_eq!(ops.len(), 2);
        let text_rect = dial.text_rect();
        assert!((text_rect.x - (50.0 + DIAL_TEXT_RADIUS_FACTOR * 101.0)).abs() < 1e-4);
    }

    #[test]
    fn frameless_button_and_yes_no_checkbox_defaults() {
        let mut btn = QFramelessButton::new();
        btn.size = WidgetSize::new(24, 24);
        btn.icon_size = WidgetSize::new(16, 16);
        btn.icon_name = "play".to_string();
        assert_eq!(btn.size_hint(), WidgetSize::new(16, 16));
        assert_eq!(
            btn.paint_event(),
            vec![PaintOp::PaintIcon {
                icon_name: "play".to_string(),
                target: WidgetRect::new(0, 0, 24, 24),
            }]
        );

        let mut cb = YesNoCheckBox::new();
        assert!(!cb.enabled);
        assert_eq!(cb.indicator_icon(), ":/menu/clear.svg");
        cb.checked = true;
        assert_eq!(cb.indicator_icon(), ":/menu/valid.svg");
    }
}
