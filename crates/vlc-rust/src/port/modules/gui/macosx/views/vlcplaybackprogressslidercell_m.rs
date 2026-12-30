//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCPlaybackProgressSliderCell.m`
//! (and its companion header `VLCPlaybackProgressSliderCell.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2017 VLC authors and VideoLAN
//! - Authors: Marvin Scholz `<epirat07 at gmail dot com>`
//! - Licensed under the GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later version
//!   (GPL-2.0-or-later / compatible with LGPL-2.1-or-later workspace policy).

#[allow(unused_imports)]
use crate::prelude::*;

/// Track corner radius used in `drawBarInside:flipped:`.
pub const TRACK_BORDER_RADIUS: f64 = 1.0;

/// Inset applied to the bounds before clipping in `drawAnimationInRect:`.
pub const INDEFINITE_CLIP_INSET: f64 = 1.0;

/// Corner radius of the clipping path in `drawAnimationInRect:`.
pub const INDEFINITE_CLIP_CORNER_RADIUS: f64 = 2.0;

/// Thickness of A-to-B loop tick marks (`VLCUIUnits.sliderTickThickness`).
pub const SLIDER_TICK_THICKNESS: f64 = 1.0;

/// CoreVideo return status mirroring `CVReturn`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CvReturn {
    Success,
    Error,
}

/// CoreVideo timestamp mirroring `CVTimeStamp` fields used by the display link callback.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CvTimeStamp {
    pub video_time: i64,
    pub video_time_scale: i32,
}

impl CvTimeStamp {
    pub const fn new(video_time: i64, video_time_scale: i32) -> Self {
        Self {
            video_time,
            video_time_scale,
        }
    }
}

/// A-to-B loop state mirroring `enum vlc_player_abloop` from `include/vlc_player.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerAbLoop {
    #[default]
    None = 0,
    A = 1,
    B = 2,
}

/// Slider appearance preset matching `setSliderStyleLight` / `setSliderStyleDark`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SliderStyle {
    #[default]
    Light,
    Dark,
}

/// RGBA color value in calibrated/sRGB `[0.0, 1.0]` space.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct RgbaColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl RgbaColor {
    pub const fn new(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }

    /// `NSColor.VLCSliderLightBackgroundColor`: `[NSColor colorWithCalibratedWhite:0.5 alpha:0.5]`.
    pub const SLIDER_LIGHT_BACKGROUND: Self = Self::new(0.5, 0.5, 0.5, 0.5);

    /// `NSColor.VLCSliderDarkBackgroundColor`: `[NSColor colorWithCalibratedWhite:1 alpha:0.2]`.
    pub const SLIDER_DARK_BACKGROUND: Self = Self::new(1.0, 1.0, 1.0, 0.2);

    /// `NSColor.VLCOrangeElementColor` / fallback `VLCAccentColor`: `(1.0, 0.38, 0.04, 1.0)`.
    pub const VLC_ACCENT: Self = Self::new(1.0, 0.38, 0.04, 1.0);
}

/// 2D point mirroring `NSPoint` / `CGPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size mirroring `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle mirroring `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    /// Equivalent to `NSInsetRect(self, dx, dy)`.
    pub fn inset(self, dx: f64, dy: f64) -> Self {
        Self {
            origin: Point::new(self.origin.x + dx, self.origin.y + dy),
            size: Size::new(
                (self.size.width - 2.0 * dx).max(0.0),
                (self.size.height - 2.0 * dy).max(0.0),
            ),
        }
    }

    /// Outward pixel alignment mirroring `NSView::backingAlignedRect:options:` with
    /// `NSAlignMinXOutward | NSAlignMinYOutward | NSAlignWidthOutward | NSAlignMaxYOutward`.
    pub fn backing_aligned_outward(self, backing_scale: f64) -> Self {
        let scale = if backing_scale > 0.0 && backing_scale.is_finite() {
            backing_scale
        } else {
            1.0
        };
        let min_x = (self.origin.x * scale).floor() / scale;
        let min_y = (self.origin.y * scale).floor() / scale;
        let max_x = ((self.origin.x + self.size.width) * scale).ceil() / scale;
        let max_y = ((self.origin.y + self.size.height) * scale).ceil() / scale;
        Self::new(min_x, min_y, (max_x - min_x).max(0.0), (max_y - min_y).max(0.0))
    }
}

/// Drawing primitives emitted by `VLCPlaybackProgressSliderCell`.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawCommand {
    SaveGraphicsState,
    RestoreGraphicsState,
    ClipRoundedRect {
        rect: Rect,
        x_radius: f64,
        y_radius: f64,
    },
    FillRoundedRect {
        rect: Rect,
        x_radius: f64,
        y_radius: f64,
        color: RgbaColor,
    },
    FillRect {
        rect: Rect,
        color: RgbaColor,
    },
    DrawKnob {
        knob_rect: Rect,
    },
}

/// Pure-Rust representation of a `CVDisplayLinkRef` lifecycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayLink {
    initialized: bool,
    running: bool,
    released: bool,
}

impl Default for DisplayLink {
    fn default() -> Self {
        Self::new()
    }
}

impl DisplayLink {
    pub const fn new() -> Self {
        Self {
            initialized: false,
            running: false,
            released: false,
        }
    }

    pub fn create_with_active_displays(&mut self) -> VlcResult<CvReturn> {
        self.initialized = true;
        self.released = false;
        Ok(CvReturn::Success)
    }

    pub fn start(&mut self) -> VlcResult<CvReturn> {
        if !self.initialized || self.released {
            return Err(VlcError::InvalidArg(
                "display link must be initialized before starting".to_string(),
            ));
        }
        self.running = true;
        Ok(CvReturn::Success)
    }

    pub fn stop(&mut self) -> CvReturn {
        self.running = false;
        CvReturn::Success
    }

    pub fn release(&mut self) {
        self.running = false;
        self.released = true;
    }

    pub const fn is_initialized(&self) -> bool {
        self.initialized && !self.released
    }

    pub const fn is_running(&self) -> bool {
        self.running
    }

    pub const fn is_released(&self) -> bool {
        self.released
    }
}

impl Drop for DisplayLink {
    fn drop(&mut self) {
        self.release();
    }
}

/// Snapshot of player A-to-B loop state queried from `VLCPlayerController`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct AbLoopSnapshot {
    pub state: VlcPlayerAbLoop,
    /// Position of the A loop mark as a fraction of slider width (`< 0.0` if unset).
    pub a_mark_position: f64,
    /// Position of the B loop mark as a fraction of slider width (`< 0.0` if unset).
    pub b_mark_position: f64,
}

impl Default for AbLoopSnapshot {
    fn default() -> Self {
        Self {
            state: VlcPlayerAbLoop::None,
            a_mark_position: -1.0,
            b_mark_position: -1.0,
        }
    }
}

/// Pure-Rust port of `VLCPlaybackProgressSliderCell` (`NSSliderCell` subclass).
#[derive(Debug)]
pub struct VlcPlaybackProgressSliderCell {
    // Public properties from VLCPlaybackProgressSliderCell.h / NSSliderCell
    pub indefinite: bool,
    pub knob_hidden: bool,
    pub enabled: bool,
    pub is_vertical: bool,
    pub min_value: f64,
    pub max_value: f64,
    pub double_value: f64,
    pub knob_thickness: f64,
    pub control_bounds: Rect,
    pub backing_scale_factor: f64,
    pub needs_display: bool,
    pub accent_color: RgbaColor,

    // Private ivars from VLCPlaybackProgressSliderCell.m
    animation_width: i64,
    animation_position: i64,
    last_time: f64,
    delta_to_last_frame: f64,
    display_link: DisplayLink,
    empty_slider_background_color: RgbaColor,
    ab_loop_state: VlcPlayerAbLoop,
    a_to_b_loop_a_mark_position: f64,
    a_to_b_loop_b_mark_position: f64,
}

impl VlcPlaybackProgressSliderCell {
    /// Port of `initWithCoder:`: initializes geometry, light style, A-B loop state,
    /// and the CoreVideo display link.
    pub fn new(control_bounds: Rect) -> VlcResult<Self> {
        let mut cell = Self {
            indefinite: false,
            knob_hidden: false,
            enabled: true,
            is_vertical: false,
            min_value: 0.0,
            max_value: 1.0,
            double_value: 0.0,
            knob_thickness: 12.0,
            control_bounds,
            backing_scale_factor: 1.0,
            needs_display: false,
            accent_color: RgbaColor::VLC_ACCENT,
            animation_width: control_bounds.size.width as i64,
            animation_position: 0,
            last_time: 0.0,
            delta_to_last_frame: 0.0,
            display_link: DisplayLink::new(),
            empty_slider_background_color: RgbaColor::SLIDER_LIGHT_BACKGROUND,
            ab_loop_state: VlcPlayerAbLoop::None,
            a_to_b_loop_a_mark_position: -1.0,
            a_to_b_loop_b_mark_position: -1.0,
        };

        cell.set_slider_style_light();
        cell.update_a_to_b_loop_state(AbLoopSnapshot::default());
        cell.init_display_link()?;
        Ok(cell)
    }

    /// Port of `initDisplayLink`.
    pub fn init_display_link(&mut self) -> VlcResult<()> {
        let ret = self.display_link.create_with_active_displays()?;
        if ret != CvReturn::Success || !self.display_link.is_initialized() {
            return Err(VlcError::Generic("Could not init displaylink".to_string()));
        }
        Ok(())
    }

    /// Port of `setSliderStyleLight`.
    pub fn set_slider_style_light(&mut self) {
        self.empty_slider_background_color = RgbaColor::SLIDER_LIGHT_BACKGROUND;
    }

    /// Port of `setSliderStyleDark`.
    pub fn set_slider_style_dark(&mut self) {
        self.empty_slider_background_color = RgbaColor::SLIDER_DARK_BACKGROUND;
    }

    /// Convenience helper applying a `SliderStyle`.
    pub fn set_slider_style(&mut self, style: SliderStyle) {
        match style {
            SliderStyle::Light => self.set_slider_style_light(),
            SliderStyle::Dark => self.set_slider_style_dark(),
        }
    }

    /// Port of `abLoopStateChanged:`.
    pub fn ab_loop_state_changed(&mut self, snapshot: AbLoopSnapshot) {
        self.update_a_to_b_loop_state(snapshot);
    }

    /// Port of `updateAtoBLoopState`.
    pub fn update_a_to_b_loop_state(&mut self, snapshot: AbLoopSnapshot) {
        self.ab_loop_state = snapshot.state;
        self.a_to_b_loop_a_mark_position = snapshot.a_mark_position;
        self.a_to_b_loop_b_mark_position = snapshot.b_mark_position;
    }

    /// Port of `displayLink:tickWithTime:`.
    pub fn display_link_tick_with_time(&mut self, in_now: &CvTimeStamp) {
        if self.last_time == 0.0 || in_now.video_time_scale <= 0 {
            self.delta_to_last_frame = 0.0;
        } else {
            self.delta_to_last_frame =
                (in_now.video_time as f64 - self.last_time) / (in_now.video_time_scale as f64);
        }
        self.last_time = in_now.video_time as f64;
        self.needs_display = true;
    }

    /// Computes normalized slider progress in `[0.0, 1.0]`.
    pub fn normalized_progress(&self) -> f64 {
        let span = self.max_value - self.min_value;
        if span <= 0.0 || !span.is_finite() {
            return 0.0;
        }
        ((self.double_value - self.min_value) / span).clamp(0.0, 1.0)
    }

    /// Computes the knob rectangle for `control_bounds` (`[self knobRectFlipped:flipped]`).
    pub fn knob_rect_flipped(&self, flipped: bool) -> Rect {
        let progress = self.normalized_progress();
        if self.is_vertical {
            let travel = (self.control_bounds.size.height - self.knob_thickness).max(0.0);
            let p = if flipped { 1.0 - progress } else { progress };
            let y = self.control_bounds.origin.y + travel * p;
            Rect::new(
                self.control_bounds.origin.x,
                y,
                self.control_bounds.size.width,
                self.knob_thickness,
            )
        } else {
            let travel = (self.control_bounds.size.width - self.knob_thickness).max(0.0);
            let x = self.control_bounds.origin.x + travel * progress;
            Rect::new(
                x,
                self.control_bounds.origin.y,
                self.knob_thickness,
                self.control_bounds.size.height,
            )
        }
    }

    /// Port of `drawKnob:`.
    pub fn draw_knob(&self, knob_rect: Rect, commands: &mut Vec<DrawCommand>) {
        if self.knob_hidden {
            return;
        }
        commands.push(DrawCommand::DrawKnob { knob_rect });
    }

    /// Port of `drawBarInside:flipped:`.
    pub fn draw_bar_inside(&self, rect: Rect, _flipped: bool, commands: &mut Vec<DrawCommand>) {
        // Empty Track Drawing
        commands.push(DrawCommand::FillRoundedRect {
            rect,
            x_radius: TRACK_BORDER_RADIUS,
            y_radius: TRACK_BORDER_RADIUS,
            color: self.empty_slider_background_color,
        });

        if self.knob_hidden {
            return;
        }

        // Calculate filled track
        let mut filled_track_rect = rect;
        let knob_rect = self.knob_rect_flipped(false);
        filled_track_rect.size.width = knob_rect.origin.x + (knob_rect.size.width / 2.0);

        // Filled Track Drawing
        commands.push(DrawCommand::FillRoundedRect {
            rect: filled_track_rect,
            x_radius: TRACK_BORDER_RADIUS,
            y_radius: TRACK_BORDER_RADIUS,
            color: self.accent_color,
        });
    }

    /// Port of `drawAnimationInRect:`.
    pub fn draw_animation_in_rect(&mut self, mut rect: Rect, commands: &mut Vec<DrawCommand>) {
        commands.push(DrawCommand::SaveGraphicsState);
        rect = rect.inset(INDEFINITE_CLIP_INSET, INDEFINITE_CLIP_INSET);
        commands.push(DrawCommand::ClipRoundedRect {
            rect,
            x_radius: INDEFINITE_CLIP_CORNER_RADIUS,
            y_radius: INDEFINITE_CLIP_CORNER_RADIUS,
        });

        // Use previously calculated position
        rect.origin.x = self.animation_position as f64;

        // Calculate new position for next frame
        let total_span = rect.size.width + (self.animation_width as f64);
        if (self.animation_position as f64) < total_span {
            let delta = (total_span * self.delta_to_last_frame) as i64;
            self.animation_position = self.animation_position.saturating_add(delta);
        } else {
            self.animation_position = -self.animation_width;
        }

        rect.size.width = self.animation_width as f64;

        commands.push(DrawCommand::RestoreGraphicsState);
        self.delta_to_last_frame = 0.0;
    }

    /// Port of `drawCustomTickMarkAtPosition:inCellFrame:withColor:`.
    pub fn draw_custom_tick_mark_at_position(
        &self,
        position: f64,
        cell_frame: Rect,
        color: RgbaColor,
        commands: &mut Vec<DrawCommand>,
    ) {
        let tick_thickness = SLIDER_TICK_THICKNESS;
        let cell_size = cell_frame.size;

        let tick_frame = if self.is_vertical {
            let tick_y = cell_size.height * position;
            Rect::new(cell_frame.origin.x, tick_y, cell_size.width, tick_thickness)
        } else {
            let tick_x = cell_size.width * position;
            Rect::new(tick_x, cell_frame.origin.y, tick_thickness, cell_size.height)
        };

        let final_tick_rect = tick_frame.backing_aligned_outward(self.backing_scale_factor);
        commands.push(DrawCommand::FillRect {
            rect: final_tick_rect,
            color,
        });
    }

    /// Port of `drawWithFrame:inView:`.
    pub fn draw_with_frame(&mut self, cell_frame: Rect, commands: &mut Vec<DrawCommand>) {
        if self.indefinite {
            self.draw_animation_in_rect(cell_frame, commands);
            return;
        }

        // Mirrors `[super drawWithFrame:cellFrame inView:controlView]`
        let knob_rect = self.knob_rect_flipped(false);
        self.draw_bar_inside(cell_frame, false, commands);
        self.draw_knob(knob_rect, commands);

        if self.ab_loop_state == VlcPlayerAbLoop::None {
            return;
        }

        if self.a_to_b_loop_a_mark_position >= 0.0 {
            self.draw_custom_tick_mark_at_position(
                self.a_to_b_loop_a_mark_position,
                cell_frame,
                self.empty_slider_background_color,
                commands,
            );
        }

        if self.a_to_b_loop_b_mark_position >= 0.0 {
            self.draw_custom_tick_mark_at_position(
                self.a_to_b_loop_b_mark_position,
                cell_frame,
                self.empty_slider_background_color,
                commands,
            );
        }

        // Redraw knob
        self.draw_knob(knob_rect, commands);
    }

    /// Port of `beginAnimating`.
    pub fn begin_animating(&mut self) -> VlcResult<()> {
        let err = self.display_link.start()?;
        if err != CvReturn::Success {
            return Err(VlcError::Generic(
                "Display link animation start should not return error!".to_string(),
            ));
        }
        self.animation_position = -self.animation_width;
        self.enabled = false;
        Ok(())
    }

    /// Port of `endAnimating`.
    pub fn end_animating(&mut self) {
        self.display_link.stop();
        self.enabled = true;
    }

    /// Port of `setIndefinite:`.
    pub fn set_indefinite(&mut self, indefinite: bool) -> VlcResult<()> {
        if self.indefinite == indefinite {
            return Ok(());
        }

        self.indefinite = indefinite;
        if indefinite {
            self.begin_animating()?;
        } else {
            self.end_animating();
        }
        Ok(())
    }

    /// Port of `setKnobHidden:`.
    pub fn set_knob_hidden(&mut self, knob_hidden: bool) {
        self.knob_hidden = knob_hidden;
        self.needs_display = true;
    }

    pub const fn empty_slider_background_color(&self) -> RgbaColor {
        self.empty_slider_background_color
    }

    pub const fn ab_loop_state(&self) -> VlcPlayerAbLoop {
        self.ab_loop_state
    }

    pub const fn a_mark_position(&self) -> f64 {
        self.a_to_b_loop_a_mark_position
    }

    pub const fn b_mark_position(&self) -> f64 {
        self.a_to_b_loop_b_mark_position
    }

    pub const fn animation_width(&self) -> i64 {
        self.animation_width
    }

    pub const fn animation_position(&self) -> i64 {
        self.animation_position
    }

    pub const fn delta_to_last_frame(&self) -> f64 {
        self.delta_to_last_frame
    }

    pub const fn display_link(&self) -> &DisplayLink {
        &self.display_link
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_and_knob_hidden_update_state() {
        let bounds = Rect::new(0.0, 0.0, 200.0, 16.0);
        let mut cell = VlcPlaybackProgressSliderCell::new(bounds).expect("cell init");

        assert_eq!(
            cell.empty_slider_background_color(),
            RgbaColor::SLIDER_LIGHT_BACKGROUND
        );
        assert!(!cell.needs_display);

        cell.set_slider_style_dark();
        assert_eq!(
            cell.empty_slider_background_color(),
            RgbaColor::SLIDER_DARK_BACKGROUND
        );

        cell.set_knob_hidden(true);
        assert!(cell.knob_hidden);
        assert!(cell.needs_display);
    }

    #[test]
    fn indefinite_animation_toggles_display_link_and_enabled() {
        let bounds = Rect::new(0.0, 0.0, 300.0, 14.0);
        let mut cell = VlcPlaybackProgressSliderCell::new(bounds).expect("cell init");

        assert!(cell.enabled);
        assert!(!cell.display_link().is_running());

        cell.set_indefinite(true).expect("begin animating");
        assert!(cell.indefinite);
        assert!(!cell.enabled);
        assert!(cell.display_link().is_running());
        assert_eq!(cell.animation_position(), -300);

        // Idempotent call must not reset state
        cell.display_link_tick_with_time(&CvTimeStamp::new(1000, 1000));
        cell.display_link_tick_with_time(&CvTimeStamp::new(1500, 1000));
        let mut cmds = Vec::new();
        cell.draw_with_frame(bounds, &mut cmds);
        assert_ne!(cell.animation_position(), -300);

        cell.set_indefinite(true).expect("idempotent indefinite");
        assert!(cell.display_link().is_running());

        cell.set_indefinite(false).expect("end animating");
        assert!(!cell.indefinite);
        assert!(cell.enabled);
        assert!(!cell.display_link().is_running());
    }

    #[test]
    fn display_link_tick_and_animation_wraparound() {
        let bounds = Rect::new(0.0, 0.0, 100.0, 10.0);
        let mut cell = VlcPlaybackProgressSliderCell::new(bounds).expect("cell init");
        cell.set_indefinite(true).expect("begin animating");

        // First tick sets last_time with delta = 0
        cell.display_link_tick_with_time(&CvTimeStamp::new(6000, 6000));
        assert_eq!(cell.delta_to_last_frame(), 0.0);
        assert!(cell.needs_display);

        // Advance by 2.5 seconds -> advances past (width + animation_width) and wraps on next draw
        cell.display_link_tick_with_time(&CvTimeStamp::new(21000, 6000));
        assert!((cell.delta_to_last_frame() - 2.5).abs() < 1e-9);

        let mut cmds = Vec::new();
        cell.draw_animation_in_rect(bounds, &mut cmds);
        assert_eq!(cell.delta_to_last_frame(), 0.0);
        assert!(cell.animation_position() > 198);
        assert!(matches!(cmds.first(), Some(DrawCommand::SaveGraphicsState)));
        assert!(matches!(cmds.last(), Some(DrawCommand::RestoreGraphicsState)));

        // Once >= rect.size.width + animation_width, next draw wraps back to -animation_width
        cell.draw_animation_in_rect(bounds, &mut cmds);
        assert_eq!(cell.animation_position(), -100);
    }

    #[test]
    fn draw_bar_inside_respects_knob_hidden_and_progress() {
        let bounds = Rect::new(0.0, 0.0, 212.0, 16.0);
        let mut cell = VlcPlaybackProgressSliderCell::new(bounds).expect("cell init");
        cell.knob_thickness = 12.0;
        cell.double_value = 0.5;

        let mut cmds = Vec::new();
        cell.draw_bar_inside(bounds, false, &mut cmds);
        assert_eq!(cmds.len(), 2);
        match &cmds[1] {
            DrawCommand::FillRoundedRect { rect, color, .. } => {
                // travel = 212 - 12 = 200; at 0.5 knob.x = 100, center = 106
                assert!((rect.size.width - 106.0).abs() < 1e-9);
                assert_eq!(*color, RgbaColor::VLC_ACCENT);
            }
            other => panic!("unexpected command: {other:?}"),
        }

        cmds.clear();
        cell.set_knob_hidden(true);
        cell.draw_bar_inside(bounds, false, &mut cmds);
        assert_eq!(cmds.len(), 1);
    }

    #[test]
    fn draw_with_frame_renders_ab_loop_ticks_and_redraws_knob() {
        let bounds = Rect::new(0.0, 0.0, 200.0, 12.0);
        let mut cell = VlcPlaybackProgressSliderCell::new(bounds).expect("cell init");
        cell.ab_loop_state_changed(AbLoopSnapshot {
            state: VlcPlayerAbLoop::B,
            a_mark_position: 0.25,
            b_mark_position: 0.75,
        });

        let mut cmds = Vec::new();
        cell.draw_with_frame(bounds, &mut cmds);

        // Expect: empty bar, filled bar, knob, tick A, tick B, redrawn knob
        assert_eq!(cmds.len(), 6);
        assert_eq!(
            cmds[3],
            DrawCommand::FillRect {
                rect: Rect::new(50.0, 0.0, 1.0, 12.0),
                color: RgbaColor::SLIDER_LIGHT_BACKGROUND,
            }
        );
        assert_eq!(
            cmds[4],
            DrawCommand::FillRect {
                rect: Rect::new(150.0, 0.0, 1.0, 12.0),
                color: RgbaColor::SLIDER_LIGHT_BACKGROUND,
            }
        );
        assert!(matches!(cmds[5], DrawCommand::DrawKnob { .. }));
    }
}
