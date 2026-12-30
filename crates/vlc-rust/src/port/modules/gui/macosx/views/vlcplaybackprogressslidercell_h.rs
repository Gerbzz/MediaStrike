//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCPlaybackProgressSliderCell.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCPlaybackProgressSliderCell.h`
//! - Copyright (C) 2017 VLC authors and VideoLAN
//! - Authors: Marvin Scholz <epirat07 at gmail dot com>
//! - License: GPL-2.0-or-later (GNU General Public License, version 2 or later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Visual appearance style of [`VLCPlaybackProgressSliderCell`], controlled via
/// `setSliderStyleLight` / `setSliderStyleDark` in upstream Cocoa UI.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCPlaybackProgressSliderStyle {
    #[default]
    Light,
    Dark,
}

/// Interface contract corresponding to `@interface VLCPlaybackProgressSliderCell : NSSliderCell`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCPlaybackProgressSliderCell {
    /// `@property (readwrite, nonatomic) BOOL indefinite;`
    pub indefinite: bool,
    /// `@property (readwrite, nonatomic) BOOL knobHidden;`
    pub knob_hidden: bool,
    /// Active light/dark slider visual style.
    pub style: VLCPlaybackProgressSliderStyle,
}

impl Default for VLCPlaybackProgressSliderCell {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCPlaybackProgressSliderCell {
    /// Creates a new `VLCPlaybackProgressSliderCell` with default non-indefinite,
    /// visible-knob, light-style state.
    pub const fn new() -> Self {
        Self {
            indefinite: false,
            knob_hidden: false,
            style: VLCPlaybackProgressSliderStyle::Light,
        }
    }

    /// Returns whether the progress slider is in indefinite mode (`indefinite`).
    pub const fn indefinite(&self) -> bool {
        self.indefinite
    }

    /// Sets whether the progress slider is in indefinite mode (`setIndefinite:`).
    pub fn set_indefinite(&mut self, indefinite: bool) {
        self.indefinite = indefinite;
    }

    /// Returns whether the slider knob is hidden (`knobHidden`).
    pub const fn knob_hidden(&self) -> bool {
        self.knob_hidden
    }

    /// Sets whether the slider knob is hidden (`setKnobHidden:`).
    pub fn set_knob_hidden(&mut self, knob_hidden: bool) {
        self.knob_hidden = knob_hidden;
    }

    /// Returns the currently configured slider appearance style.
    pub const fn style(&self) -> VLCPlaybackProgressSliderStyle {
        self.style
    }

    /// Switches the slider cell to the light appearance (`- (void)setSliderStyleLight`).
    pub fn set_slider_style_light(&mut self) {
        self.style = VLCPlaybackProgressSliderStyle::Light;
    }

    /// Switches the slider cell to the dark appearance (`- (void)setSliderStyleDark`).
    pub fn set_slider_style_dark(&mut self) {
        self.style = VLCPlaybackProgressSliderStyle::Dark;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_matches_initial_properties() {
        let cell = VLCPlaybackProgressSliderCell::new();
        assert!(!cell.indefinite());
        assert!(!cell.knob_hidden());
        assert_eq!(cell.style(), VLCPlaybackProgressSliderStyle::Light);
        assert_eq!(cell, VLCPlaybackProgressSliderCell::default());
    }

    #[test]
    fn property_setters_update_indefinite_and_knob_hidden() {
        let mut cell = VLCPlaybackProgressSliderCell::new();

        cell.set_indefinite(true);
        assert!(cell.indefinite());
        cell.set_indefinite(false);
        assert!(!cell.indefinite());

        cell.set_knob_hidden(true);
        assert!(cell.knob_hidden());
        cell.set_knob_hidden(false);
        assert!(!cell.knob_hidden());
    }

    #[test]
    fn style_switch_toggles_between_light_and_dark() {
        let mut cell = VLCPlaybackProgressSliderCell::new();
        assert_eq!(cell.style(), VLCPlaybackProgressSliderStyle::Light);

        cell.set_slider_style_dark();
        assert_eq!(cell.style(), VLCPlaybackProgressSliderStyle::Dark);

        cell.set_slider_style_light();
        assert_eq!(cell.style(), VLCPlaybackProgressSliderStyle::Light);
    }
}
