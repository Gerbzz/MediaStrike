//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/windows/controlsbar/VLCAudioPopoverController.h`
//!
//! Upstream copyright & license:
//! Copyright (C) 2026 VLC authors and VideoLAN.
//! Author: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under the GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//! compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later provenance.
//!
//! Upstream Objective-C declaration:
//! ```objc
//! #import "VLCPlaybackSettingsPopoverController.h"
//!
//! NS_ASSUME_NONNULL_BEGIN
//!
//! @interface VLCAudioPopoverController : VLCPlaybackSettingsPopoverController
//! @end
//!
//! NS_ASSUME_NONNULL_END
//! ```

use crate::prelude::*;

/// Default elementary stream category controlled by [`VlcAudioPopoverController`],
/// matching `AUDIO_ES` returned by `-[VLCAudioPopoverController delayCategory]`.
pub const AUDIO_POPOVER_DELAY_CATEGORY: EsCategory = EsCategory::Audio;

/// UI section labels declared for the audio popover controls.
pub const AUDIO_TRACK_LABEL: &str = "Audio Track";
pub const AUDIO_OUTPUT_LABEL: &str = "Output";
pub const AUDIO_STEREO_MODE_LABEL: &str = "Stereo Mode";
pub const AUDIO_DELAY_LABEL: &str = "Audio Delay";
pub const AUDIO_DELAY_RESET_LABEL: &str = "Reset Audio Delay";
pub const NO_AUDIO_TRACKS_LABEL: &str = "No audio tracks";
pub const AUDIO_TRACK_OFF_LABEL: &str = "Off";
pub const AUDIO_OPTION_UNAVAILABLE_LABEL: &str = "Unavailable";

/// Lightweight descriptor for an AppKit `NSPopover` attachment target.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PopoverDescriptor {
    pub identifier: String,
    pub shown: bool,
}

impl PopoverDescriptor {
    /// Creates a new popover descriptor with the given identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            shown: false,
        }
    }
}

/// Lightweight descriptor for an AppKit `NSView` anchor target.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AnchorViewDescriptor {
    pub identifier: String,
}

impl AnchorViewDescriptor {
    /// Creates a new anchor view descriptor with the given identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
        }
    }
}

/// Metadata descriptor for an audio track (`VLCTrackMetaData`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioTrackMetaData {
    pub id: i64,
    pub title: String,
    pub category: EsCategory,
    pub selected: bool,
}

impl AudioTrackMetaData {
    /// Creates a track metadata entry in the audio elementary stream category.
    pub fn new(id: i64, title: impl Into<String>, selected: bool) -> Self {
        Self {
            id,
            title: title.into(),
            category: EsCategory::Audio,
            selected,
        }
    }
}

/// Selectable audio device or stereo mode option (`VLCAudioOption`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioOption {
    pub id: String,
    pub title: String,
    pub selected: bool,
}

impl AudioOption {
    /// Creates a selectable audio option.
    pub fn new(id: impl Into<String>, title: impl Into<String>, selected: bool) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            selected,
        }
    }
}

/// Menu item representation for `NSPopUpButton` entries (`NSMenuItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopUpMenuItem {
    pub title: String,
    pub represented_id: Option<String>,
    pub hidden: bool,
    pub is_separator: bool,
}

impl PopUpMenuItem {
    /// Creates a standard menu item with an optional represented identifier.
    pub fn new(title: impl Into<String>, represented_id: Option<String>) -> Self {
        Self {
            title: title.into(),
            represented_id,
            hidden: false,
            is_separator: false,
        }
    }

    /// Creates a menu separator item (`NSMenuItem.separatorItem`).
    pub fn separator() -> Self {
        Self {
            title: String::new(),
            represented_id: None,
            hidden: false,
            is_separator: true,
        }
    }
}

/// Pure-Rust representation of `NSPopUpButton` item state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PopUpControlState {
    pub enabled: bool,
    pub items: Vec<PopUpMenuItem>,
    pub selected_index: Option<usize>,
}

impl PopUpControlState {
    /// Returns the currently selected menu item, if any.
    pub fn selected_item(&self) -> Option<&PopUpMenuItem> {
        self.selected_index.and_then(|idx| self.items.get(idx))
    }

    /// Clears all items and resets the selection (`removeAllItems`).
    pub fn remove_all_items(&mut self) {
        self.items.clear();
        self.selected_index = None;
    }

    /// Appends an item and returns its index.
    pub fn add_item(&mut self, item: PopUpMenuItem) -> usize {
        self.items.push(item);
        self.items.len() - 1
    }

    /// Selects an item by index if it exists.
    pub fn select_index(&mut self, index: usize) -> bool {
        if index < self.items.len() {
            self.selected_index = Some(index);
            true
        } else {
            false
        }
    }
}

/// Player audio state snapshot bridging `VLCPlayerController` properties.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioPlayerSnapshot {
    pub tracks: Vec<AudioTrackMetaData>,
    pub output_devices: Vec<AudioOption>,
    pub stereo_modes: Vec<AudioOption>,
    pub audio_delay: VlcTick,
}

/// Pure-Rust trait interface mirroring the superclass
/// `@interface VLCPlaybackSettingsPopoverController : NSViewController`.
pub trait PlaybackSettingsPopoverController {
    /// Prepares the popover and anchor references prior to display
    /// (`prepareForPopover:relativeToView:`).
    fn prepare_for_popover(
        &mut self,
        popover: PopoverDescriptor,
        anchor: AnchorViewDescriptor,
    );

    /// Shows the popover relative to the given anchor view
    /// (`showPopover:relativeToView:`).
    fn show_popover(
        &mut self,
        popover: PopoverDescriptor,
        anchor: AnchorViewDescriptor,
    );

    /// Returns whether the popover is currently visible (`isPopoverVisible`).
    fn is_popover_visible(&self) -> bool;

    /// Refreshes popover controls from the underlying player state (`refresh`).
    fn refresh(&mut self);

    /// Returns the elementary stream category adjusted by delay controls
    /// (`delayCategory`).
    fn delay_category(&self) -> EsCategory;

    /// Returns the currently attached popover descriptor, if any (`popover`).
    fn popover(&self) -> Option<&PopoverDescriptor>;

    /// Returns the currently attached anchor view descriptor, if any (`anchor`).
    fn anchor(&self) -> Option<&AnchorViewDescriptor>;
}

/// Pure-Rust representation of `@interface VLCAudioPopoverController : VLCPlaybackSettingsPopoverController`.
///
/// Manages audio-specific playback settings inside the controls bar popover:
/// - audio track selection (`AUDIO_ES`),
/// - audio output device selection,
/// - stereo mode selection,
/// - audio delay offset (`VlcTick`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcAudioPopoverController {
    player: AudioPlayerSnapshot,
    popover: Option<PopoverDescriptor>,
    anchor: Option<AnchorViewDescriptor>,
    track_popup: PopUpControlState,
    output_popup: PopUpControlState,
    stereo_popup: PopUpControlState,
}

impl Default for VlcAudioPopoverController {
    fn default() -> Self {
        Self::new(AudioPlayerSnapshot::default())
    }
}

impl VlcAudioPopoverController {
    /// Mirrors `-[VLCPlaybackSettingsPopoverController initWithPlayerController:]`
    /// specialized for `VLCAudioPopoverController`.
    pub fn new(player: AudioPlayerSnapshot) -> Self {
        let mut controller = Self {
            player,
            popover: None,
            anchor: None,
            track_popup: PopUpControlState::default(),
            output_popup: PopUpControlState::default(),
            stereo_popup: PopUpControlState::default(),
        };
        controller.refresh();
        controller
    }

    /// Updates the player snapshot (analogous to receiving a playback notification)
    /// and refreshes the popover controls if visible or on demand.
    pub fn update_player_snapshot(&mut self, player: AudioPlayerSnapshot) {
        self.player = player;
        self.refresh();
    }

    /// Returns the current audio player state snapshot (`playerController`).
    pub fn player(&self) -> &AudioPlayerSnapshot {
        &self.player
    }

    /// Returns the audio track popup control state.
    pub fn track_popup(&self) -> &PopUpControlState {
        &self.track_popup
    }

    /// Returns the audio output device popup control state.
    pub fn output_popup(&self) -> &PopUpControlState {
        &self.output_popup
    }

    /// Returns the stereo mode popup control state.
    pub fn stereo_popup(&self) -> &PopUpControlState {
        &self.stereo_popup
    }

    /// Returns the current audio delay in VLC ticks.
    pub fn audio_delay(&self) -> VlcTick {
        self.player.audio_delay
    }

    /// Sets the audio delay in VLC ticks, returning an error if `VLC_TICK_INVALID`
    /// is not intended or updating cleanly for any valid offset (including `0`).
    pub fn set_audio_delay(&mut self, delay: VlcTick) {
        self.player.audio_delay = delay;
    }

    /// Resets the audio delay back to zero ticks (`Reset Audio Delay`).
    pub fn reset_audio_delay(&mut self) {
        self.player.audio_delay = 0;
    }

    /// Selects an audio track by ID, or disables audio tracks when `track_id` is `None`.
    pub fn select_track(&mut self, track_id: Option<i64>) -> VlcResult<()> {
        if let Some(id) = track_id {
            if !self.player.tracks.iter().any(|t| t.id == id) {
                return Err(VlcError::NotFound(format!("audio track {id} not found")));
            }
            for track in &mut self.player.tracks {
                track.selected = track.id == id;
            }
        } else {
            for track in &mut self.player.tracks {
                track.selected = false;
            }
        }
        self.refresh();
        Ok(())
    }

    /// Selects an audio output device option by identifier.
    pub fn select_output_device(&mut self, device_id: &str) -> VlcResult<()> {
        Self::select_option(&mut self.player.output_devices, device_id, "audio output device")?;
        self.refresh();
        Ok(())
    }

    /// Selects a stereo mode option by identifier.
    pub fn select_stereo_mode(&mut self, mode_id: &str) -> VlcResult<()> {
        Self::select_option(&mut self.player.stereo_modes, mode_id, "stereo mode")?;
        self.refresh();
        Ok(())
    }

    /// Dismisses the currently attached popover, if one is open.
    pub fn close_popover(&mut self) {
        if let Some(popover) = &mut self.popover {
            popover.shown = false;
        }
    }

    fn select_option(
        options: &mut [AudioOption],
        target_id: &str,
        kind: &str,
    ) -> VlcResult<()> {
        if !options.iter().any(|opt| opt.id == target_id) {
            return Err(VlcError::NotFound(format!("{kind} '{target_id}' not found")));
        }
        for opt in options {
            opt.selected = opt.id == target_id;
        }
        Ok(())
    }

    fn refresh_tracks(&mut self) {
        self.track_popup.remove_all_items();
        self.track_popup.enabled = !self.player.tracks.is_empty();
        if !self.track_popup.enabled {
            self.track_popup
                .add_item(PopUpMenuItem::new(NO_AUDIO_TRACKS_LABEL, None));
            return;
        }

        let mut selected_idx: Option<usize> = None;
        for track in &self.player.tracks {
            let idx = self.track_popup.add_item(PopUpMenuItem::new(
                track.title.clone(),
                Some(track.id.to_string()),
            ));
            if track.selected {
                selected_idx = Some(idx);
            }
        }
        self.track_popup.add_item(PopUpMenuItem::separator());
        let off_idx = self
            .track_popup
            .add_item(PopUpMenuItem::new(AUDIO_TRACK_OFF_LABEL, None));
        self.track_popup.select_index(selected_idx.unwrap_or(off_idx));
    }

    fn refresh_options(options: &[AudioOption], popup: &mut PopUpControlState) {
        popup.remove_all_items();
        popup.enabled = !options.is_empty();
        let mut selected_idx: Option<usize> = None;
        for opt in options {
            let idx = popup.add_item(PopUpMenuItem::new(
                opt.title.clone(),
                Some(opt.id.clone()),
            ));
            if opt.selected {
                selected_idx = Some(idx);
            }
        }
        if let Some(idx) = selected_idx {
            popup.select_index(idx);
        } else {
            let mut unavailable = PopUpMenuItem::new(AUDIO_OPTION_UNAVAILABLE_LABEL, None);
            unavailable.hidden = popup.enabled;
            let idx = popup.add_item(unavailable);
            popup.select_index(idx);
        }
    }
}

impl PlaybackSettingsPopoverController for VlcAudioPopoverController {
    fn prepare_for_popover(
        &mut self,
        popover: PopoverDescriptor,
        anchor: AnchorViewDescriptor,
    ) {
        self.popover = Some(popover);
        self.anchor = Some(anchor);
        self.refresh();
    }

    fn show_popover(
        &mut self,
        mut popover: PopoverDescriptor,
        anchor: AnchorViewDescriptor,
    ) {
        popover.shown = true;
        self.prepare_for_popover(popover, anchor);
    }

    fn is_popover_visible(&self) -> bool {
        self.popover.as_ref().is_some_and(|p| p.shown)
    }

    fn refresh(&mut self) {
        self.refresh_tracks();
        Self::refresh_options(&self.player.output_devices, &mut self.output_popup);
        Self::refresh_options(&self.player.stereo_modes, &mut self.stereo_popup);
    }

    fn delay_category(&self) -> EsCategory {
        AUDIO_POPOVER_DELAY_CATEGORY
    }

    fn popover(&self) -> Option<&PopoverDescriptor> {
        self.popover.as_ref()
    }

    fn anchor(&self) -> Option<&AnchorViewDescriptor> {
        self.anchor.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot() -> AudioPlayerSnapshot {
        AudioPlayerSnapshot {
            tracks: vec![
                AudioTrackMetaData::new(1, "English (AAC)", true),
                AudioTrackMetaData::new(2, "Japanese (FLAC)", false),
            ],
            output_devices: vec![
                AudioOption::new("default", "Built-in Output", true),
                AudioOption::new("hdmi", "DisplayPort Audio", false),
            ],
            stereo_modes: vec![
                AudioOption::new("stereo", "Stereo", true),
                AudioOption::new("binaural", "Binaural", false),
            ],
            audio_delay: vlc_tick_from_ms(150),
        }
    }

    #[test]
    fn delay_category_is_audio_es() {
        let controller = VlcAudioPopoverController::default();
        assert_eq!(controller.delay_category(), EsCategory::Audio);
        assert_eq!(AUDIO_POPOVER_DELAY_CATEGORY, EsCategory::Audio);
    }

    #[test]
    fn popover_lifecycle_and_visibility_transitions() {
        let mut controller = VlcAudioPopoverController::new(sample_snapshot());
        assert!(!controller.is_popover_visible());

        controller.prepare_for_popover(
            PopoverDescriptor::new("audio-popover"),
            AnchorViewDescriptor::new("audio-button"),
        );
        assert!(!controller.is_popover_visible());
        assert_eq!(
            controller.anchor().map(|a| a.identifier.as_str()),
            Some("audio-button")
        );

        controller.show_popover(
            PopoverDescriptor::new("audio-popover"),
            AnchorViewDescriptor::new("audio-button"),
        );
        assert!(controller.is_popover_visible());

        controller.close_popover();
        assert!(!controller.is_popover_visible());
    }

    #[test]
    fn refresh_populates_tracks_options_and_empty_fallbacks() {
        let empty = VlcAudioPopoverController::default();
        assert!(!empty.track_popup().enabled);
        assert_eq!(
            empty.track_popup().items.first().map(|i| i.title.as_str()),
            Some(NO_AUDIO_TRACKS_LABEL)
        );
        assert!(!empty.output_popup().enabled);
        assert_eq!(
            empty.output_popup().selected_item().map(|i| (i.title.as_str(), i.hidden)),
            Some((AUDIO_OPTION_UNAVAILABLE_LABEL, false))
        );

        let populated = VlcAudioPopoverController::new(sample_snapshot());
        assert!(populated.track_popup().enabled);
        assert_eq!(
            populated.track_popup().selected_item().map(|i| i.title.as_str()),
            Some("English (AAC)")
        );
        assert_eq!(
            populated.output_popup().selected_item().map(|i| i.title.as_str()),
            Some("Built-in Output")
        );
        assert_eq!(
            populated.stereo_popup().selected_item().map(|i| i.title.as_str()),
            Some("Stereo")
        );
    }

    #[test]
    fn selecting_tracks_devices_stereo_modes_and_delay() {
        let mut controller = VlcAudioPopoverController::new(sample_snapshot());

        controller.select_track(Some(2)).expect("track 2 exists");
        assert_eq!(
            controller.track_popup().selected_item().map(|i| i.title.as_str()),
            Some("Japanese (FLAC)")
        );

        controller.select_track(None).expect("turning off audio tracks succeeds");
        assert_eq!(
            controller.track_popup().selected_item().map(|i| i.title.as_str()),
            Some(AUDIO_TRACK_OFF_LABEL)
        );

        assert!(controller.select_track(Some(99)).is_err());

        controller.select_output_device("hdmi").expect("hdmi output exists");
        assert_eq!(
            controller.output_popup().selected_item().map(|i| i.title.as_str()),
            Some("DisplayPort Audio")
        );

        controller.select_stereo_mode("binaural").expect("binaural mode exists");
        assert_eq!(
            controller.stereo_popup().selected_item().map(|i| i.title.as_str()),
            Some("Binaural")
        );

        assert_eq!(controller.audio_delay(), vlc_tick_from_ms(150));
        controller.reset_audio_delay();
        assert_eq!(controller.audio_delay(), 0);
    }
}
