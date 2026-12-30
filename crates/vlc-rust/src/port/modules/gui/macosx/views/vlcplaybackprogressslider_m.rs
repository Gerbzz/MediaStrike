//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCPlaybackProgressSlider.m`
//! (and its paired interface `modules/gui/macosx/views/VLCPlaybackProgressSlider.h`).
//!
//! Copyright (C) 2017 VLC authors and VideoLAN
//! Authors: Marvin Scholz <epirat07 at gmail dot com>
//!
//! Upstream license provenance: GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`; compatible with `LGPL-2.1-or-later` / `GPL-2.0-or-later`
//! distribution terms in `videolan/vlc`).

use std::fmt;

use crate::prelude::*;

/// Scroll scaling factor used for high-precision trackpad/touch scrolling events.
pub const PRECISE_SCROLL_FACTOR: f64 = 0.002;
/// Scroll scaling factor used for discrete mouse-wheel scrolling events.
pub const COARSE_SCROLL_FACTOR: f64 = 0.01;

/// Horizontal padding inside the hover time tooltip window (in points).
pub const HOVER_HORIZONTAL_PADDING: f64 = 6.0;
/// Vertical padding inside the hover time tooltip window (in points).
pub const HOVER_VERTICAL_PADDING: f64 = 2.0;
/// Vertical gap between the top of the slider and the hover tooltip window (in points).
pub const HOVER_VERTICAL_GAP: f64 = 6.0;
/// Border width of the hover tooltip window content layer.
pub const HOVER_BORDER_WIDTH: f64 = 0.5;
/// Corner radius of the hover tooltip window content layer.
pub const HOVER_CORNER_RADIUS: f64 = 3.0;
/// Background opacity of the hover tooltip window content layer.
pub const HOVER_BACKGROUND_ALPHA: f64 = 0.95;
/// Initial hover tooltip window width before sizing to text.
pub const HOVER_INITIAL_WIDTH: f64 = 60.0;
/// Initial hover tooltip window height before sizing to text.
pub const HOVER_INITIAL_HEIGHT: f64 = 20.0;

/// 2D point in view or screen coordinates (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const ZERO: Self = Self {
        origin: Point::ZERO,
        size: Size::ZERO,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    pub const fn min_x(self) -> f64 {
        self.origin.x
    }

    pub fn max_x(self) -> f64 {
        self.origin.x + self.size.width
    }

    pub const fn min_y(self) -> f64 {
        self.origin.y
    }

    pub fn max_y(self) -> f64 {
        self.origin.y + self.size.height
    }

    pub const fn width(self) -> f64 {
        self.size.width
    }

    pub const fn height(self) -> f64 {
        self.size.height
    }
}

/// Slider appearance mode corresponding to macOS effective appearance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SliderAppearance {
    #[default]
    Light,
    Dark,
}

/// Tracking options configured on the slider's hover `NSTrackingArea`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct HoverTrackingArea {
    pub rect: Rect,
    pub mouse_entered_and_exited: bool,
    pub mouse_moved: bool,
    pub in_visible_rect: bool,
    pub active_in_key_window: bool,
}

impl Default for HoverTrackingArea {
    fn default() -> Self {
        Self {
            rect: Rect::ZERO,
            mouse_entered_and_exited: true,
            mouse_moved: true,
            in_visible_rect: true,
            active_in_key_window: true,
        }
    }
}

/// Scroll-wheel input event (`NSEvent` subset used by `scrollWheel:`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ScrollEvent {
    pub delta_y: f64,
    pub has_precise_scrolling_deltas: bool,
    pub is_direction_inverted_from_device: bool,
}

/// Outcome of handling a scroll-wheel event.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum ScrollOutcome {
    /// `scrollable` is `false`; event was forwarded to the superclass.
    ForwardedToSuper,
    /// Non-precise scroll event had `delta_y == 0.0` and was ignored.
    IgnoredZeroDelta,
    /// Slider value was updated and the target action was triggered.
    Updated { new_value: f64 },
}

/// State mirroring `VLCPlaybackProgressSliderCell` properties used by the slider.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackProgressSliderCell {
    pub indefinite: bool,
    pub knob_hidden: bool,
    pub style: SliderAppearance,
    /// Track bar rectangle in slider coordinates (`barRectFlipped:NO`).
    pub bar_rect: Rect,
}

impl Default for PlaybackProgressSliderCell {
    fn default() -> Self {
        Self {
            indefinite: false,
            knob_hidden: false,
            style: SliderAppearance::Light,
            bar_rect: Rect::new(0.0, 0.0, 200.0, 4.0),
        }
    }
}

impl PlaybackProgressSliderCell {
    pub fn set_slider_style_light(&mut self) {
        self.style = SliderAppearance::Light;
    }

    pub fn set_slider_style_dark(&mut self) {
        self.style = SliderAppearance::Dark;
    }
}

/// Floating hover-time tooltip window and label state (`_hoverWindow` / `_hoverLabel`).
#[derive(Debug, Clone, PartialEq)]
pub struct HoverWindowState {
    pub frame: Rect,
    pub label_text: String,
    pub label_frame: Rect,
    pub appearance: SliderAppearance,
    pub background_alpha: f64,
    pub border_width: f64,
    pub corner_radius: f64,
    pub opaque: bool,
    pub has_shadow: bool,
    pub ignores_mouse_events: bool,
    pub released_when_closed: bool,
    pub visible: bool,
    pub attached_to_parent: bool,
}

impl Default for HoverWindowState {
    fn default() -> Self {
        Self {
            frame: Rect::new(0.0, 0.0, HOVER_INITIAL_WIDTH, HOVER_INITIAL_HEIGHT),
            label_text: String::new(),
            label_frame: Rect::ZERO,
            appearance: SliderAppearance::Light,
            background_alpha: HOVER_BACKGROUND_ALPHA,
            border_width: HOVER_BORDER_WIDTH,
            corner_radius: HOVER_CORNER_RADIUS,
            opaque: false,
            has_shadow: true,
            ignores_mouse_events: true,
            released_when_closed: false,
            visible: false,
            attached_to_parent: false,
        }
    }
}

/// Format a `VlcTick` duration/position as a clock string (`MM:SS` or `HH:MM:SS`),
/// mirroring `[NSString stringWithTimeFromTicks:]`.
pub fn format_time_from_ticks(ticks: VlcTick) -> String {
    let total_seconds = sec_from_vlc_tick(ticks);
    let negative = total_seconds < 0;
    let abs_seconds = total_seconds.unsigned_abs();
    let hours = abs_seconds / 3600;
    let minutes = (abs_seconds % 3600) / 60;
    let seconds = abs_seconds % 60;

    let prefix = if negative { "-" } else { "" };
    if hours > 0 {
        format!("{prefix}{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{prefix}{minutes:02}:{seconds:02}")
    }
}

/// Pure-Rust representation of `VLCPlaybackProgressSlider`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlaybackProgressSlider {
    pub cell: PlaybackProgressSliderCell,
    pub min_value: f64,
    pub max_value: f64,
    pub double_value: f64,
    pub enabled: bool,
    pub scrollable: bool,
    pub clips_to_bounds: bool,
    pub should_show_dark_appearance: bool,
    pub media_duration: VlcTick,
    pub bounds: Rect,
    /// Slider rectangle mapped into screen coordinates (`convertRectToScreen:`).
    pub screen_frame: Rect,
    pub has_window: bool,
    pub action_dispatch_count: u64,
    hover_tracking_area: Option<HoverTrackingArea>,
    hover_window: Option<HoverWindowState>,
}

impl Default for VlcPlaybackProgressSlider {
    fn default() -> Self {
        Self::new(false)
    }
}

impl fmt::Display for VlcPlaybackProgressSlider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcPlaybackProgressSlider(value={:.3}/[{:.3}..{:.3}], duration={}s, hover_visible={})",
            self.double_value,
            self.min_value,
            self.max_value,
            sec_from_vlc_tick(self.media_duration),
            self.hover_window.as_ref().is_some_and(|w| w.visible),
        )
    }
}

impl Drop for VlcPlaybackProgressSlider {
    fn drop(&mut self) {
        self.hide_hover_window();
    }
}

impl VlcPlaybackProgressSlider {
    /// Initializes a new slider matching `initWithCoder:`.
    pub fn new(should_show_dark_appearance: bool) -> Self {
        let mut slider = Self {
            cell: PlaybackProgressSliderCell::default(),
            min_value: 0.0,
            max_value: 1.0,
            double_value: 0.0,
            enabled: true,
            scrollable: true,
            clips_to_bounds: true,
            should_show_dark_appearance,
            media_duration: 0,
            bounds: Rect::new(0.0, 0.0, 200.0, 20.0),
            screen_frame: Rect::new(0.0, 0.0, 200.0, 20.0),
            has_window: false,
            action_dispatch_count: 0,
            hover_tracking_area: None,
            hover_window: None,
        };
        slider.view_did_change_effective_appearance(should_show_dark_appearance);
        slider
    }

    /// Mirrors `- (void)scrollWheel:(NSEvent *)event`.
    pub fn scroll_wheel(&mut self, event: ScrollEvent) -> ScrollOutcome {
        if !self.scrollable {
            return ScrollOutcome::ForwardedToSuper;
        }

        let range = self.max_value - self.min_value;
        let mut increment = if event.has_precise_scrolling_deltas {
            (range * PRECISE_SCROLL_FACTOR) * event.delta_y
        } else {
            if event.delta_y == 0.0 {
                return ScrollOutcome::IgnoredZeroDelta;
            }
            range * COARSE_SCROLL_FACTOR * event.delta_y
        };

        // If scrolling is not inverted from device, negate the increment so
        // subtracting it moves in the expected natural direction.
        if !event.is_direction_inverted_from_device {
            increment = -increment;
        }

        let raw_next = self.double_value - increment;
        self.double_value = if self.max_value >= self.min_value {
            raw_next.clamp(self.min_value, self.max_value)
        } else {
            raw_next
        };
        self.action_dispatch_count = self.action_dispatch_count.saturating_add(1);

        ScrollOutcome::Updated {
            new_value: self.double_value,
        }
    }

    /// Mirrors `- (void)setNeedsDisplayInRect:(NSRect)invalidRect`:
    /// always invalidates `self.bounds` as a workaround for custom `NSSliderCell`.
    pub fn set_needs_display_in_rect(&self, _invalid_rect: Rect) -> Rect {
        self.bounds
    }

    pub fn indefinite(&self) -> bool {
        self.cell.indefinite
    }

    pub fn set_indefinite(&mut self, indefinite: bool) {
        self.cell.indefinite = indefinite;
    }

    pub fn knob_hidden(&self) -> bool {
        self.cell.knob_hidden
    }

    pub fn set_knob_hidden(&mut self, knob_hidden: bool) {
        self.cell.knob_hidden = knob_hidden;
    }

    /// Mirrors `- (BOOL)isFlipped`.
    pub const fn is_flipped(&self) -> bool {
        false
    }

    /// Mirrors `- (void)viewDidChangeEffectiveAppearance`.
    pub fn view_did_change_effective_appearance(&mut self, should_show_dark_appearance: bool) {
        self.should_show_dark_appearance = should_show_dark_appearance;
        if should_show_dark_appearance {
            self.cell.set_slider_style_dark();
        } else {
            self.cell.set_slider_style_light();
        }
        self.apply_hover_appearance();
    }

    /// Mirrors `- (void)installHoverTrackingAreaIfNeeded`.
    pub fn install_hover_tracking_area_if_needed(&mut self) {
        if self.hover_tracking_area.is_some() {
            return;
        }
        self.hover_tracking_area = Some(HoverTrackingArea::default());
    }

    /// Mirrors `- (void)updateTrackingAreas`.
    pub fn update_tracking_areas(&mut self) {
        self.install_hover_tracking_area_if_needed();
    }

    /// Mirrors `- (void)viewDidMoveToWindow`.
    pub fn view_did_move_to_window(&mut self, has_window: bool) {
        self.has_window = has_window;
        if !has_window {
            self.hide_hover_window();
            return;
        }
        self.install_hover_tracking_area_if_needed();
    }

    /// Returns the installed hover tracking area, if any.
    pub fn hover_tracking_area(&self) -> Option<&HoverTrackingArea> {
        self.hover_tracking_area.as_ref()
    }

    /// Returns the current hover tooltip window state, if created.
    pub fn hover_window(&self) -> Option<&HoverWindowState> {
        self.hover_window.as_ref()
    }

    /// Mirrors `- (BOOL)hoverIsAvailable`.
    pub fn hover_is_available(&self) -> bool {
        self.enabled && !self.indefinite() && self.media_duration > 0
    }

    /// Mirrors `- (void)createHoverWindowIfNeeded`.
    pub fn create_hover_window_if_needed(&mut self) {
        if self.hover_window.is_some() {
            return;
        }
        self.hover_window = Some(HoverWindowState::default());
        self.apply_hover_appearance();
    }

    /// Mirrors `- (void)applyHoverAppearance`.
    pub fn apply_hover_appearance(&mut self) {
        let appearance = if self.should_show_dark_appearance {
            SliderAppearance::Dark
        } else {
            SliderAppearance::Light
        };
        if let Some(hover) = &mut self.hover_window {
            hover.appearance = appearance;
            hover.background_alpha = HOVER_BACKGROUND_ALPHA;
        }
    }

    /// Mirrors `- (void)hideHoverWindow`.
    pub fn hide_hover_window(&mut self) {
        if let Some(hover) = &mut self.hover_window {
            hover.attached_to_parent = false;
            hover.visible = false;
        }
    }

    /// Mirrors `- (void)showHoverAtSliderX:(CGFloat)xInSlider time:(vlc_tick_t)time`.
    ///
    /// `text_size` supplies the measured size of `_hoverLabel` after `sizeToFit`.
    pub fn show_hover_at_slider_x(
        &mut self,
        x_in_slider: f64,
        time: VlcTick,
        text_size: Size,
    ) {
        if !self.has_window {
            return;
        }

        self.create_hover_window_if_needed();

        let label_text = format_time_from_ticks(time);
        let window_size = Size::new(
            text_size.width + HOVER_HORIZONTAL_PADDING * 2.0,
            text_size.height + HOVER_VERTICAL_PADDING * 2.0,
        );
        let label_frame = Rect::new(
            HOVER_HORIZONTAL_PADDING,
            HOVER_VERTICAL_PADDING,
            text_size.width,
            text_size.height,
        );

        let slider_on_screen = self.screen_frame;
        let anchor_screen_x = slider_on_screen.min_x() + x_in_slider;

        let unclamped_x = anchor_screen_x - window_size.width / 2.0;
        let clamped_right = unclamped_x.min(slider_on_screen.max_x() - window_size.width);
        let origin_x = slider_on_screen.min_x().max(clamped_right);
        let origin_y = slider_on_screen.max_y() + HOVER_VERTICAL_GAP;

        if let Some(hover) = &mut self.hover_window {
            hover.label_text = label_text;
            hover.label_frame = label_frame;
            hover.frame = Rect::new(origin_x, origin_y, window_size.width, window_size.height);
            hover.attached_to_parent = true;
            hover.visible = true;
        }
    }

    /// Mirrors `- (void)reportHoverAtPoint:(NSPoint)locationInSelf`.
    pub fn report_hover_at_point(
        &mut self,
        location_in_self: Point,
        text_size: Size,
    ) -> Option<VlcTick> {
        if !self.hover_is_available() {
            self.hide_hover_window();
            return None;
        }

        let track_rect = self.cell.bar_rect;
        if track_rect.width() <= 0.0 {
            self.hide_hover_window();
            return None;
        }

        let mut fraction = (location_in_self.x - track_rect.min_x()) / track_rect.width();
        if fraction.is_nan() {
            self.hide_hover_window();
            return None;
        }
        fraction = fraction.clamp(0.0, 1.0);

        let time = (fraction * self.media_duration as f64) as VlcTick;
        self.show_hover_at_slider_x(location_in_self.x, time, text_size);
        Some(time)
    }

    /// Mirrors `- (void)mouseEntered:(NSEvent *)event`.
    pub fn mouse_entered(&mut self, location_in_self: Point, text_size: Size) -> Option<VlcTick> {
        self.report_hover_at_point(location_in_self, text_size)
    }

    /// Mirrors `- (void)mouseMoved:(NSEvent *)event`.
    pub fn mouse_moved(&mut self, location_in_self: Point, text_size: Size) -> Option<VlcTick> {
        self.report_hover_at_point(location_in_self, text_size)
    }

    /// Mirrors `- (void)mouseExited:(NSEvent *)event`.
    pub fn mouse_exited(&mut self) {
        self.hide_hover_window();
    }

    /// Mirrors `- (void)mouseDown:(NSEvent *)event`.
    pub fn mouse_down(&mut self) {
        self.hide_hover_window();
    }

    /// Mirrors `- (void)setMediaDuration:(vlc_tick_t)mediaDuration`.
    pub fn set_media_duration(&mut self, media_duration: VlcTick) {
        self.media_duration = media_duration;
        if !self.hover_is_available() {
            self.hide_hover_window();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_wheel_respects_scrollable_precision_and_inversion() {
        let mut slider = VlcPlaybackProgressSlider::new(false);
        slider.min_value = 0.0;
        slider.max_value = 100.0;
        slider.double_value = 50.0;

        // Precise, non-inverted: increment = 100 * 0.002 * 10 = 2.0, negated => -2.0;
        // doubleValue = 50.0 - (-2.0) = 52.0.
        let outcome = slider.scroll_wheel(ScrollEvent {
            delta_y: 10.0,
            has_precise_scrolling_deltas: true,
            is_direction_inverted_from_device: false,
        });
        assert_eq!(outcome, ScrollOutcome::Updated { new_value: 52.0 });
        assert_eq!(slider.action_dispatch_count, 1);

        // Coarse with zero delta does nothing.
        let ignored = slider.scroll_wheel(ScrollEvent {
            delta_y: 0.0,
            has_precise_scrolling_deltas: false,
            is_direction_inverted_from_device: true,
        });
        assert_eq!(ignored, ScrollOutcome::IgnoredZeroDelta);
        assert_eq!(slider.action_dispatch_count, 1);

        // Non-scrollable forwards to super.
        slider.scrollable = false;
        let forwarded = slider.scroll_wheel(ScrollEvent {
            delta_y: 5.0,
            has_precise_scrolling_deltas: false,
            is_direction_inverted_from_device: true,
        });
        assert_eq!(forwarded, ScrollOutcome::ForwardedToSuper);
        assert_eq!(slider.double_value, 52.0);
    }

    #[test]
    fn hover_clamping_and_time_computation() {
        let mut slider = VlcPlaybackProgressSlider::new(true);
        slider.bounds = Rect::new(0.0, 0.0, 200.0, 20.0);
        slider.screen_frame = Rect::new(100.0, 50.0, 200.0, 20.0);
        slider.cell.bar_rect = Rect::new(0.0, 8.0, 200.0, 4.0);
        slider.set_media_duration(vlc_tick_from_sec(120));
        slider.view_did_move_to_window(true);

        assert!(slider.hover_tracking_area().is_some());
        assert!(slider.hover_is_available());

        // Hover at midpoint -> 60s ("01:00").
        let text_size = Size::new(36.0, 14.0);
        let hovered_tick = slider.mouse_moved(Point::new(100.0, 10.0), text_size);
        assert_eq!(hovered_tick, Some(vlc_tick_from_sec(60)));

        let hover = slider.hover_window().expect("hover window created");
        assert!(hover.visible);
        assert!(hover.attached_to_parent);
        assert_eq!(hover.appearance, SliderAppearance::Dark);
        assert_eq!(hover.label_text, "01:00");
        // Window size = (36 + 12, 14 + 4) = (48, 18); centered at 200 => originX = 176.
        assert_eq!(hover.frame, Rect::new(176.0, 76.0, 48.0, 18.0));

        // Hover near left edge clamps originX to slider_on_screen.min_x() (100.0).
        let start_tick = slider.mouse_entered(Point::new(-10.0, 10.0), text_size);
        assert_eq!(start_tick, Some(0));
        let hover = slider.hover_window().expect("hover window exists");
        assert_eq!(hover.frame.min_x(), 100.0);
        assert_eq!(hover.label_text, "00:00");

        // mouseDown hides the hover window.
        slider.mouse_down();
        assert!(!slider.hover_window().expect("hover exists").visible);
    }

    #[test]
    fn indefinite_and_duration_disable_hover() {
        let mut slider = VlcPlaybackProgressSlider::new(false);
        slider.view_did_move_to_window(true);
        slider.set_media_duration(vlc_tick_from_sec(3725));
        assert_eq!(format_time_from_ticks(slider.media_duration), "01:02:05");

        let _ = slider.mouse_moved(Point::new(50.0, 10.0), Size::new(48.0, 14.0));
        assert!(slider.hover_window().is_some_and(|w| w.visible));

        // Clearing media duration hides hover immediately.
        slider.set_media_duration(0);
        assert!(!slider.hover_is_available());
        assert!(!slider.hover_window().is_some_and(|w| w.visible));

        // Indefinite slider disables hover even with positive duration.
        slider.set_media_duration(vlc_tick_from_sec(60));
        slider.set_indefinite(true);
        assert!(!slider.hover_is_available());
        assert_eq!(
            slider.report_hover_at_point(Point::new(50.0, 10.0), Size::new(36.0, 14.0)),
            None
        );
    }

    #[test]
    fn appearance_and_bounds_invalidation_match_upstream() {
        let mut slider = VlcPlaybackProgressSlider::new(false);
        assert!(!slider.is_flipped());
        assert_eq!(slider.cell.style, SliderAppearance::Light);
        assert_eq!(
            slider.set_needs_display_in_rect(Rect::new(5.0, 5.0, 10.0, 10.0)),
            slider.bounds
        );

        slider.set_knob_hidden(true);
        assert!(slider.knob_hidden());

        slider.view_did_change_effective_appearance(true);
        assert_eq!(slider.cell.style, SliderAppearance::Dark);
    }
}
