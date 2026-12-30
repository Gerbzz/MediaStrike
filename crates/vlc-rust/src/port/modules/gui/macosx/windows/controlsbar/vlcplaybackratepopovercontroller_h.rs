//! Pure-Rust port of `videolan/vlc` header
//! `modules/gui/macosx/windows/controlsbar/VLCPlaybackRatePopoverController.h`.
//!
//! Upstream copyright (C) 2026 VLC authors and VideoLAN, Claudio Cambra.
//! Licensed under GPL-2.0-or-later (matching upstream provenance).

use crate::prelude::*;

/// Scaling factor used to round playback rates to hundredths for display.
pub const PLAYBACK_RATE_HUNDREDTHS_PER_UNIT: f64 = 100.0;

/// Default normal playback rate (`1.0×`).
pub const DEFAULT_PLAYBACK_RATE: f32 = 1.0;

/// Base controller contract mirroring `VLCPlaybackSettingsPopoverController`.
pub trait PlaybackSettingsPopover {
    /// Returns whether the popover is currently visible.
    fn is_popover_visible(&self) -> bool;

    /// Refreshes popover UI state from the underlying playback state.
    fn refresh(&mut self);

    /// Returns the elementary-stream category associated with delay controls, if any.
    fn delay_category(&self) -> EsCategory;
}

/// Controller for the macOS playback rate popover
/// (`VLCPlaybackRatePopoverController : VLCPlaybackSettingsPopoverController`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlaybackRatePopoverController {
    popover_visible: bool,
    playback_rate: f32,
    rate_changeable: bool,
    display_string: String,
}

impl Default for VlcPlaybackRatePopoverController {
    fn default() -> Self {
        Self::new(DEFAULT_PLAYBACK_RATE, true)
    }
}

impl VlcPlaybackRatePopoverController {
    /// Creates a new playback rate popover controller initialized with `playback_rate`.
    pub fn new(playback_rate: f32, rate_changeable: bool) -> Self {
        let display_string = Self::display_string_for_rate(playback_rate);
        Self {
            popover_visible: false,
            playback_rate,
            rate_changeable,
            display_string,
        }
    }

    /// Formats a playback rate into a user-facing string (e.g. `1×`, `1.25×`, `0.5×`).
    ///
    /// Mirrors `+[VLCPlaybackRatePopoverController displayStringForRate:]`,
    /// rounding `rate` to the nearest hundredth and appending `×` without
    /// superfluous trailing fractional zeroes.
    pub fn display_string_for_rate(rate: f32) -> String {
        let rate_f64 = f64::from(rate);
        if !rate_f64.is_finite() {
            return format!("{rate_f64}×");
        }

        let hundredths = (rate_f64 * PLAYBACK_RATE_HUNDREDTHS_PER_UNIT).round();
        let rounded = if hundredths == 0.0 {
            0.0
        } else {
            hundredths / PLAYBACK_RATE_HUNDREDTHS_PER_UNIT
        };

        if rounded.abs() >= 1.0e12 {
            return format!("{rounded}×");
        }

        let mut formatted = format!("{rounded:.2}");
        if formatted.contains('.') {
            while formatted.ends_with('0') {
                formatted.pop();
            }
            if formatted.ends_with('.') {
                formatted.pop();
            }
        }
        formatted.push('×');
        formatted
    }

    /// Returns the current playback rate.
    pub fn playback_rate(&self) -> f32 {
        self.playback_rate
    }

    /// Returns whether the playback rate can currently be changed.
    pub fn is_rate_changeable(&self) -> bool {
        self.rate_changeable
    }

    /// Returns the cached formatted display string for the current playback rate.
    pub fn rate_display_string(&self) -> &str {
        &self.display_string
    }

    /// Updates popover visibility state.
    pub fn set_popover_visible(&mut self, visible: bool) {
        self.popover_visible = visible;
    }

    /// Sets whether rate changes are enabled.
    pub fn set_rate_changeable(&mut self, changeable: bool) {
        self.rate_changeable = changeable;
    }

    /// Updates the playback rate if `rate_changeable` is enabled and `rate` is finite and positive.
    pub fn set_playback_rate(&mut self, rate: f32) -> VlcResult<()> {
        if !self.rate_changeable {
            return Err(VlcError::Unsupported(
                "playback rate cannot be changed for current media".to_string(),
            ));
        }
        if !rate.is_finite() || rate <= 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid playback rate: {rate}"
            )));
        }
        self.playback_rate = rate;
        self.display_string = Self::display_string_for_rate(rate);
        Ok(())
    }
}

impl PlaybackSettingsPopover for VlcPlaybackRatePopoverController {
    fn is_popover_visible(&self) -> bool {
        self.popover_visible
    }

    fn refresh(&mut self) {
        self.display_string = Self::display_string_for_rate(self.playback_rate);
    }

    fn delay_category(&self) -> EsCategory {
        EsCategory::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_standard_and_rounded_rates() {
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(1.0), "1×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(0.5), "0.5×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(1.25), "1.25×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(1.5), "1.5×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(2.0), "2×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(1.236), "1.24×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(1.004), "1×");
    }

    #[test]
    fn normalizes_negative_zero_and_handles_non_finite_rates() {
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(-0.001), "0×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(0.0), "0×");
        assert_eq!(VlcPlaybackRatePopoverController::display_string_for_rate(f32::NAN), "NaN×");
        assert_eq!(
            VlcPlaybackRatePopoverController::display_string_for_rate(f32::INFINITY),
            "inf×"
        );
    }

    #[test]
    fn updates_and_validates_controller_state() {
        let mut controller = VlcPlaybackRatePopoverController::default();
        assert!(!controller.is_popover_visible());
        assert_eq!(controller.playback_rate(), DEFAULT_PLAYBACK_RATE);
        assert_eq!(controller.rate_display_string(), "1×");
        assert_eq!(controller.delay_category(), EsCategory::Unknown);

        controller.set_popover_visible(true);
        assert!(controller.is_popover_visible());

        assert!(controller.set_playback_rate(1.75).is_ok());
        assert_eq!(controller.playback_rate(), 1.75);
        assert_eq!(controller.rate_display_string(), "1.75×");

        assert!(matches!(
            controller.set_playback_rate(0.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            controller.set_playback_rate(f32::NAN),
            Err(VlcError::InvalidArg(_))
        ));

        controller.set_rate_changeable(false);
        assert!(matches!(
            controller.set_playback_rate(1.5),
            Err(VlcError::Unsupported(_))
        ));
    }
}
