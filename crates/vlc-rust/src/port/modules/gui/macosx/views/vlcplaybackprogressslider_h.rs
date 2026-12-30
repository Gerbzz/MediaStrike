//! Pure-Rust port of `videolan/vlc`: `modules/gui/macosx/views/VLCPlaybackProgressSlider.h`.
//!
//! Copyright (C) 2017 VLC authors and VideoLAN
//! Authors: Marvin Scholz <epirat07 at gmail dot com>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later).

use crate::prelude::*;

/// Interface state for `VLCPlaybackProgressSlider` (subclass of `NSSlider`).
///
/// Mirrors the `@interface VLCPlaybackProgressSlider : NSSlider` declaration in
/// `modules/gui/macosx/views/VLCPlaybackProgressSlider.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcPlaybackProgressSlider {
    /// Whether the slider represents an indefinite / indeterminate playback state.
    pub indefinite: bool,
    /// Whether the slider knob is currently hidden.
    pub knob_hidden: bool,
    /// Indicates if the slider is scrollable with the mouse or trackpad scrollwheel.
    pub scrollable: bool,
    /// Duration of the current item, used to compute the time shown on hover.
    pub media_duration: VlcTick,
}

impl Default for VlcPlaybackProgressSlider {
    fn default() -> Self {
        Self {
            indefinite: false,
            knob_hidden: false,
            scrollable: false,
            media_duration: VLC_TICK_INVALID,
        }
    }
}

impl VlcPlaybackProgressSlider {
    /// Creates a new `VlcPlaybackProgressSlider` with default property values.
    pub const fn new() -> Self {
        Self {
            indefinite: false,
            knob_hidden: false,
            scrollable: false,
            media_duration: VLC_TICK_INVALID,
        }
    }

    /// Returns whether the slider is in an indefinite state (`indefinite`).
    pub const fn is_indefinite(&self) -> bool {
        self.indefinite
    }

    /// Sets whether the slider is in an indefinite state (`setIndefinite:`).
    pub fn set_indefinite(&mut self, indefinite: bool) {
        self.indefinite = indefinite;
    }

    /// Returns whether the slider knob is hidden (`knobHidden`).
    pub const fn is_knob_hidden(&self) -> bool {
        self.knob_hidden
    }

    /// Sets whether the slider knob is hidden (`setKnobHidden:`).
    pub fn set_knob_hidden(&mut self, knob_hidden: bool) {
        self.knob_hidden = knob_hidden;
    }

    /// Returns whether the slider responds to mouse/trackpad scrolling (`scrollable`).
    pub const fn is_scrollable(&self) -> bool {
        self.scrollable
    }

    /// Sets whether the slider responds to mouse/trackpad scrolling (`setScrollable:`).
    pub fn set_scrollable(&mut self, scrollable: bool) {
        self.scrollable = scrollable;
    }

    /// Returns the media duration used to compute the hover time (`mediaDuration`).
    pub const fn media_duration(&self) -> VlcTick {
        self.media_duration
    }

    /// Sets the media duration used to compute the hover time (`setMediaDuration:`).
    pub fn set_media_duration(&mut self, media_duration: VlcTick) {
        self.media_duration = media_duration;
    }

    /// Computes the hover timestamp for a normalized slider position in `[0.0, 1.0]`.
    ///
    /// Returns `VLC_TICK_INVALID` when `indefinite` is set, `media_duration` is invalid
    /// or non-positive, or `progress_fraction` is not finite.
    pub fn hover_time_for_fraction(&self, progress_fraction: f64) -> VlcTick {
        if self.indefinite
            || self.media_duration <= VLC_TICK_INVALID
            || !progress_fraction.is_finite()
        {
            return VLC_TICK_INVALID;
        }
        let clamped = progress_fraction.clamp(0.0, 1.0);
        ((self.media_duration as f64) * clamped).round() as VlcTick
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_properties_match_zeroed_header_state() {
        let slider = VlcPlaybackProgressSlider::new();
        assert_eq!(slider, VlcPlaybackProgressSlider::default());
        assert!(!slider.is_indefinite());
        assert!(!slider.is_knob_hidden());
        assert!(!slider.is_scrollable());
        assert_eq!(slider.media_duration(), VLC_TICK_INVALID);
    }

    #[test]
    fn property_setters_update_state() {
        let mut slider = VlcPlaybackProgressSlider::new();
        slider.set_indefinite(true);
        slider.set_knob_hidden(true);
        slider.set_scrollable(true);
        slider.set_media_duration(vlc_tick_from_sec(120));

        assert!(slider.is_indefinite());
        assert!(slider.is_knob_hidden());
        assert!(slider.is_scrollable());
        assert_eq!(slider.media_duration(), 120 * CLOCK_FREQ);
    }

    #[test]
    fn hover_time_respects_duration_clamping_and_indefinite() {
        let mut slider = VlcPlaybackProgressSlider::new();
        slider.set_media_duration(vlc_tick_from_sec(100));

        assert_eq!(slider.hover_time_for_fraction(0.25), vlc_tick_from_sec(25));
        assert_eq!(slider.hover_time_for_fraction(-0.5), 0);
        assert_eq!(slider.hover_time_for_fraction(1.5), vlc_tick_from_sec(100));
        assert_eq!(slider.hover_time_for_fraction(f64::NAN), VLC_TICK_INVALID);

        slider.set_indefinite(true);
        assert_eq!(slider.hover_time_for_fraction(0.5), VLC_TICK_INVALID);
    }
}
