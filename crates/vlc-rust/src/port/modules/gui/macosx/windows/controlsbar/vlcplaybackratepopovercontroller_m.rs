//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/controlsbar/VLCPlaybackRatePopoverController.m`
//! (and its companion interface `VLCPlaybackRatePopoverController.h`).
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - Licensed under the GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later version
//!   (GPL-2.0-or-later / compatible with MediaStrike's LGPL-2.1-or-later crate boundary).
//!
//! Manages the macOS playback-rate popover state machine: logarithmic octave-stepped
//! slider conversion (`17` steps per octave over `[-2, +2]` octaves, i.e. `0.25×`–`4×`),
//! discrete preset rate selection (`0.5×`, `1×`, `1.25×`, `1.5×`, `2×`), formatted rate
//! display strings rounded to hundredths, and reactive UI state synchronization with
//! player capabilities and rate-change notifications.

use std::fmt;

use crate::prelude::*;

/// Number of discrete slider steps per octave (`PlaybackRateStepsPerOctave` in upstream).
pub const PLAYBACK_RATE_STEPS_PER_OCTAVE: f64 = 17.0;

/// Symmetric octave limit around `1.0×` (`PlaybackRateSliderOctaveLimit` in upstream).
/// `2.0` octaves gives a `[0.25×, 4.0×]` playback rate span.
pub const PLAYBACK_RATE_SLIDER_OCTAVE_LIMIT: f64 = 2.0;

/// Minimum slider step value (`-PlaybackRateSliderOctaveLimit * PlaybackRateStepsPerOctave`).
pub const PLAYBACK_RATE_SLIDER_MIN: f64 =
    -PLAYBACK_RATE_SLIDER_OCTAVE_LIMIT * PLAYBACK_RATE_STEPS_PER_OCTAVE;

/// Maximum slider step value (`PlaybackRateSliderOctaveLimit * PlaybackRateStepsPerOctave`).
pub const PLAYBACK_RATE_SLIDER_MAX: f64 =
    PLAYBACK_RATE_SLIDER_OCTAVE_LIMIT * PLAYBACK_RATE_STEPS_PER_OCTAVE;

/// Default quick-select preset rates (`@[@0.5f, @1.f, @1.25f, @1.5f, @2.f]`).
pub const DEFAULT_PRESET_RATES: [f32; 5] = [0.5, 1.0, 1.25, 1.5, 2.0];

/// Localized popover header title (`_NS("Playback Speed")`).
pub const PLAYBACK_SPEED_TITLE: &str = "Playback Speed";

/// Notification names observed by `VLCPlaybackRatePopoverController`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum PlaybackRateNotification {
    /// Mirrors `VLCPlayerRateChanged`.
    PlayerRateChanged,
    /// Mirrors `VLCPlayerCapabilitiesChanged`.
    PlayerCapabilitiesChanged,
}

impl PlaybackRateNotification {
    /// Returns the upstream Objective-C notification identifier string.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::PlayerRateChanged => "VLCPlayerRateChanged",
            Self::PlayerCapabilitiesChanged => "VLCPlayerCapabilitiesChanged",
        }
    }
}

impl fmt::Display for PlaybackRateNotification {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Notifications registered during `initWithPlayerController:`.
pub const OBSERVED_NOTIFICATIONS: [PlaybackRateNotification; 2] = [
    PlaybackRateNotification::PlayerRateChanged,
    PlaybackRateNotification::PlayerCapabilitiesChanged,
];

/// Abstract player-controller contract consumed by [`VlcPlaybackRatePopoverController`].
pub trait PlaybackRatePlayer {
    /// Current playback rate (`playerController.playbackRate`).
    fn playback_rate(&self) -> f32;
    /// Sets playback rate (`playerController.playbackRate = ...`).
    fn set_playback_rate(&mut self, rate: f32);
    /// Whether playback rate changes are currently permitted (`playerController.rateChangable`).
    fn is_rate_changeable(&self) -> bool;
}

/// Standalone in-memory player-controller state implementing [`PlaybackRatePlayer`].
#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackRatePlayerState {
    pub playback_rate: f32,
    pub rate_changeable: bool,
}

impl Default for PlaybackRatePlayerState {
    fn default() -> Self {
        Self {
            playback_rate: 1.0,
            rate_changeable: true,
        }
    }
}

impl PlaybackRatePlayerState {
    /// Creates a new player state with the specified rate and capability flag.
    pub const fn new(playback_rate: f32, rate_changeable: bool) -> Self {
        Self {
            playback_rate,
            rate_changeable,
        }
    }
}

impl PlaybackRatePlayer for PlaybackRatePlayerState {
    fn playback_rate(&self) -> f32 {
        self.playback_rate
    }

    fn set_playback_rate(&mut self, rate: f32) {
        self.playback_rate = rate;
    }

    fn is_rate_changeable(&self) -> bool {
        self.rate_changeable
    }
}

/// Representation of an `NSTextField` label in the popover header.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RateTextField {
    pub string_value: String,
    pub monospaced_digits: bool,
    pub uses_secondary_label_color: bool,
}

impl Default for RateTextField {
    fn default() -> Self {
        Self {
            string_value: String::new(),
            monospaced_digits: false,
            uses_secondary_label_color: false,
        }
    }
}

/// Representation of the logarithmic `NSSlider` controlling playback rate.
#[derive(Debug, Clone, PartialEq)]
pub struct RateSliderState {
    pub double_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub enabled: bool,
    pub accessibility_label: String,
    pub accessibility_value_description: String,
}

impl Default for RateSliderState {
    fn default() -> Self {
        Self {
            double_value: 0.0,
            min_value: PLAYBACK_RATE_SLIDER_MIN,
            max_value: PLAYBACK_RATE_SLIDER_MAX,
            enabled: false,
            accessibility_label: PLAYBACK_SPEED_TITLE.to_owned(),
            accessibility_value_description: String::new(),
        }
    }
}

/// Representation of the `NSSegmentedControl` preset selector.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct RatePresetsControlState {
    pub labels: Vec<String>,
    pub selected_segment: Option<usize>,
    pub enabled: bool,
    pub fill_equally: bool,
    pub select_one_tracking: bool,
}

/// Stack orientation mirroring `NSUserInterfaceLayoutOrientation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StackOrientation {
    Horizontal,
    Vertical,
}

/// Layout alignment mirroring `NSLayoutAttribute`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StackAlignment {
    Leading,
    CenterY,
}

/// Structural layout metadata produced by `loadView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopoverStackLayout {
    pub orientation: StackOrientation,
    pub alignment: StackAlignment,
    pub header_alignment: StackAlignment,
    pub header_orientation: StackOrientation,
    pub stretches_header_to_width: bool,
    pub stretches_slider_to_width: bool,
    pub stretches_presets_to_width: bool,
}

impl Default for PopoverStackLayout {
    fn default() -> Self {
        Self {
            orientation: StackOrientation::Vertical,
            alignment: StackAlignment::Leading,
            header_alignment: StackAlignment::CenterY,
            header_orientation: StackOrientation::Horizontal,
            stretches_header_to_width: true,
            stretches_slider_to_width: true,
            stretches_presets_to_width: true,
        }
    }
}

/// Pure-Rust port of `VLCPlaybackRatePopoverController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlaybackRatePopoverController {
    title_label: RateTextField,
    rate_value: RateTextField,
    rate_slider: RateSliderState,
    rate_presets: RatePresetsControlState,
    preset_rates: Vec<f32>,
    layout: PopoverStackLayout,
    view_loaded: bool,
    popover_visible: bool,
}

impl Default for VlcPlaybackRatePopoverController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlaybackRatePopoverController {
    /// Creates a new controller (`initWithPlayerController:` equivalent).
    ///
    /// Notification subscriptions correspond to [`OBSERVED_NOTIFICATIONS`].
    pub fn new() -> Self {
        let mut controller = Self {
            title_label: RateTextField::default(),
            rate_value: RateTextField::default(),
            rate_slider: RateSliderState::default(),
            rate_presets: RatePresetsControlState::default(),
            preset_rates: DEFAULT_PRESET_RATES.to_vec(),
            layout: PopoverStackLayout::default(),
            view_loaded: false,
            popover_visible: false,
        };
        controller.load_view();
        controller
    }

    /// Formats a playback rate as a localized compact string with a trailing multiplication sign
    /// (`+ (NSString *)displayStringForRate:(float)rate`).
    ///
    /// Upstream computes `round(rate * 100.) / 100.` and formats with `%g×`.
    pub fn display_string_for_rate(rate: f32) -> String {
        const HUNDREDTHS_PER_UNIT: f64 = 100.0;
        let rounded = ((rate as f64) * HUNDREDTHS_PER_UNIT).round() / HUNDREDTHS_PER_UNIT;
        let formatted = format_compact_hundredths(rounded);
        format!("{formatted}×")
    }

    /// Converts a playback rate to its logarithmic slider position:
    /// `rate > 0. && isfinite(rate) ? log2(rate) * PlaybackRateStepsPerOctave : 0.`.
    pub fn slider_value_for_rate(rate: f32) -> f64 {
        let r = rate as f64;
        if r > 0.0 && r.is_finite() {
            r.log2() * PLAYBACK_RATE_STEPS_PER_OCTAVE
        } else {
            0.0
        }
    }

    /// Converts a slider position to a snapped playback rate:
    /// `exp2(lround(sliderValue) / PlaybackRateStepsPerOctave)`.
    pub fn rate_for_slider_value(slider_value: f64) -> f32 {
        if !slider_value.is_finite() {
            return 1.0;
        }
        let snapped_step = slider_value.round();
        (snapped_step / PLAYBACK_RATE_STEPS_PER_OCTAVE).exp2() as f32
    }

    /// Validates that a playback rate is finite and strictly positive.
    pub fn validate_rate(rate: f32) -> VlcResult<f32> {
        if rate.is_finite() && rate > 0.0 {
            Ok(rate)
        } else {
            Err(VlcError::InvalidArg(format!(
                "playback rate must be finite and > 0, got {rate}"
            )))
        }
    }

    /// Returns the notifications observed by this controller.
    pub const fn observed_notifications(&self) -> &'static [PlaybackRateNotification] {
        &OBSERVED_NOTIFICATIONS
    }

    /// Initializes the view hierarchy and control states (`- (void)loadView`).
    pub fn load_view(&mut self) {
        self.title_label = RateTextField {
            string_value: PLAYBACK_SPEED_TITLE.to_owned(),
            monospaced_digits: false,
            uses_secondary_label_color: true,
        };

        self.rate_value = RateTextField {
            string_value: String::new(),
            monospaced_digits: true,
            uses_secondary_label_color: false,
        };

        self.rate_slider = RateSliderState {
            double_value: 0.0,
            min_value: PLAYBACK_RATE_SLIDER_MIN,
            max_value: PLAYBACK_RATE_SLIDER_MAX,
            enabled: false,
            accessibility_label: self.title_label.string_value.clone(),
            accessibility_value_description: String::new(),
        };

        self.preset_rates = DEFAULT_PRESET_RATES.to_vec();
        let labels = self
            .preset_rates
            .iter()
            .copied()
            .map(Self::display_string_for_rate)
            .collect();

        self.rate_presets = RatePresetsControlState {
            labels,
            selected_segment: None,
            enabled: false,
            fill_equally: true,
            select_one_tracking: true,
        };

        self.layout = PopoverStackLayout::default();
        self.view_loaded = true;
    }

    /// Synchronizes UI widgets with the current player state (`- (void)refresh`).
    pub fn refresh(&mut self, player: &dyn PlaybackRatePlayer) {
        if !self.view_loaded {
            self.load_view();
        }

        let rate = player.playback_rate();
        let enabled = player.is_rate_changeable();

        let display = Self::display_string_for_rate(rate);
        self.rate_value.string_value = display.clone();
        self.rate_slider.double_value = Self::slider_value_for_rate(rate);
        self.rate_slider.accessibility_value_description = display;
        self.rate_slider.enabled = enabled;
        self.rate_presets.enabled = enabled;

        self.rate_presets.selected_segment = self.preset_rates.iter().position(|&r| r == rate);
    }

    /// Handles a player notification (`- (void)playbackChanged:`), refreshing only while visible.
    pub fn playback_changed(
        &mut self,
        _notification: PlaybackRateNotification,
        player: &dyn PlaybackRatePlayer,
    ) {
        if self.popover_visible {
            self.refresh(player);
        }
    }

    /// Prepares the popover for presentation and immediately refreshes its controls.
    pub fn prepare_for_popover(&mut self, player: &dyn PlaybackRatePlayer) {
        self.popover_visible = true;
        self.refresh(player);
    }

    /// Updates popover visibility state.
    pub fn set_popover_visible(&mut self, visible: bool) {
        self.popover_visible = visible;
    }

    /// Returns whether the popover is currently visible.
    pub const fn is_popover_visible(&self) -> bool {
        self.popover_visible
    }

    /// Applies a slider drag interaction (`- (void)changeRate:(NSSlider *)sender`).
    pub fn change_rate(&self, slider_value: f64, player: &mut dyn PlaybackRatePlayer) -> f32 {
        let new_rate = Self::rate_for_slider_value(slider_value);
        player.set_playback_rate(new_rate);
        new_rate
    }

    /// Applies a segmented-control preset selection (`- (void)selectPreset:(NSSegmentedControl *)sender`).
    ///
    /// Negative or out-of-range segment indices are ignored, matching `if (segment >= 0)`.
    pub fn select_preset(
        &self,
        segment: isize,
        player: &mut dyn PlaybackRatePlayer,
    ) -> Option<f32> {
        if segment < 0 {
            return None;
        }
        let idx = segment as usize;
        let &rate = self.preset_rates.get(idx)?;
        player.set_playback_rate(rate);
        Some(rate)
    }

    /// Returns whether `load_view` has initialized the view state.
    pub const fn is_view_loaded(&self) -> bool {
        self.view_loaded
    }

    /// Returns the title label state.
    pub const fn title_label(&self) -> &RateTextField {
        &self.title_label
    }

    /// Returns the rate value label state.
    pub const fn rate_value(&self) -> &RateTextField {
        &self.rate_value
    }

    /// Returns the slider control state.
    pub const fn rate_slider(&self) -> &RateSliderState {
        &self.rate_slider
    }

    /// Returns the preset segmented control state.
    pub const fn rate_presets(&self) -> &RatePresetsControlState {
        &self.rate_presets
    }

    /// Returns the configured preset rates.
    pub fn preset_rates(&self) -> &[f32] {
        &self.preset_rates
    }

    /// Returns the stack layout configuration built by `load_view`.
    pub const fn layout(&self) -> &PopoverStackLayout {
        &self.layout
    }
}

/// Formats a hundredths-rounded `f64` cleanly in `%g` style without trailing zeros or `-0`.
fn format_compact_hundredths(value: f64) -> String {
    if !value.is_finite() {
        return format!("{value}");
    }
    let normalized = if value == 0.0 { 0.0 } else { value };
    if normalized.abs() >= 1_000_000.0 {
        return format!("{normalized:e}");
    }
    let s = format!("{normalized:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_string_for_rate_matches_hundredths_g_format() {
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(0.5), "0.5×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(1.0), "1×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(1.25), "1.25×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(1.5), "1.5×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(2.0), "2×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(1.004), "1×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(1.006), "1.01×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(-0.001), "0×");
    }

    #[test]
    fn slider_and_rate_octave_conversions_round_trip() {
        assert_eq!(PLAYBACK_RATE_SLIDER_MIN, -34.0);
        assert_eq!(PLAYBACK_RATE_SLIDER_MAX, 34.0);

        assert!((VlcPlaybackRatePopoverController::slider_value_for_rate(0.25) + 34.0).abs() < 1e-12);
        assert!((VlcPlaybackRatePopoverController::slider_value_for_rate(0.5) + 17.0).abs() < 1e-12);
        assert_eq!(VlcPlaybackRatePopoverController::slider_value_for_rate(1.0), 0.0);
        assert!((VlcPlaybackRatePopoverController::slider_value_for_rate(2.0) - 17.0).abs() < 1e-12);
        assert!((VlcPlaybackRatePopoverController::slider_value_for_rate(4.0) - 34.0).abs() < 1e-12);

        // Non-positive or non-finite rates fall back to 0.0 on the slider.
        assert_eq!(VlcPlaybackRatePopoverController::slider_value_for_rate(0.0), 0.0);
        assert_eq!(VlcPlaybackRatePopoverController::slider_value_for_rate(-1.5), 0.0);
        assert_eq!(VlcPlaybackRatePopoverController::slider_value_for_rate(f32::NAN), 0.0);
        assert_eq!(VlcPlaybackRatePopoverController::slider_value_for_rate(f32::INFINITY), 0.0);

        // Slider steps snap to integer steps via round() before exp2(step / 17.0).
        let rate_snapped = VlcPlaybackRatePopoverController::rate_for_slider_value(17.4);
        assert_eq!(rate_snapped, 2.0);
        let half_snapped = VlcPlaybackRatePopoverController::rate_for_slider_value(-16.6);
        assert_eq!(half_snapped, 0.5);
    }

    #[test]
    fn refresh_updates_controls_and_preset_selection() {
        let mut controller = VlcPlaybackRatePopoverController::new();
        assert!(controller.is_view_loaded());
        assert_eq!(
            controller.rate_presets().labels,
            vec!["0.5×", "1×", "1.25×", "1.5×", "2×"]
        );

        let mut player = PlaybackRatePlayerState::new(1.25, true);
        controller.refresh(&player);
        assert_eq!(controller.rate_value().string_value, "1.25×");
        assert_eq!(controller.rate_slider().accessibility_value_description, "1.25×");
        assert!(controller.rate_slider().enabled);
        assert!(controller.rate_presets().enabled);
        assert_eq!(controller.rate_presets().selected_segment, Some(2));

        // Non-preset rate clears segment selection and disabled capability disables controls.
        player.playback_rate = 1.33;
        player.rate_changeable = false;
        controller.refresh(&player);
        assert_eq!(controller.rate_value().string_value, "1.33×");
        assert!(!controller.rate_slider().enabled);
        assert!(!controller.rate_presets().enabled);
        assert_eq!(controller.rate_presets().selected_segment, None);
    }

    #[test]
    fn actions_and_visibility_gated_notifications_behave_as_upstream() {
        let mut controller = VlcPlaybackRatePopoverController::new();
        let mut player = PlaybackRatePlayerState::new(1.0, true);

        // Hidden popover ignores playback_changed notifications.
        controller.set_popover_visible(false);
        player.playback_rate = 2.0;
        controller.playback_changed(PlaybackRateNotification::PlayerRateChanged, &player);
        assert_eq!(controller.rate_value().string_value, "");

        // Preparing for popover makes it visible and refreshes immediately.
        controller.prepare_for_popover(&player);
        assert!(controller.is_popover_visible());
        assert_eq!(controller.rate_value().string_value, "2×");
        assert_eq!(controller.rate_presets().selected_segment, Some(4));

        // Select preset ignores negative / out-of-bounds segments and applies valid ones.
        assert_eq!(controller.select_preset(-1, &mut player), None);
        assert_eq!(controller.select_preset(99, &mut player), None);
        assert_eq!(controller.select_preset(0, &mut player), Some(0.5));
        assert_eq!(player.playback_rate, 0.5);

        // Dragging slider to -34 steps yields 0.25x.
        let new_rate = controller.change_rate(-34.0, &mut player);
        assert_eq!(new_rate, 0.25);
        assert_eq!(player.playback_rate, 0.25);
        assert!(VlcPlaybackRatePopoverController::validate_rate(new_rate).is_ok());
        assert!(VlcPlaybackRatePopoverController::validate_rate(0.0).is_err());
    }
}
