//! Pure-Rust port of `modules/gui/macosx/windows/controlsbar/VLCAudioPopoverController.m`
//! from `videolan/vlc`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - Licensed under the GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later) /
//!   LGPL-2.1-or-later compatible for MediaStrike's clean-room pure-Rust port.

use std::fmt;

use crate::prelude::*;

/// Localized UI label constants mirrored from `VLCAudioPopoverController.m`.
pub const LABEL_AUDIO_TRACK: &str = "Audio Track";
pub const LABEL_OUTPUT: &str = "Output";
pub const LABEL_STEREO_MODE: &str = "Stereo Mode";
pub const LABEL_AUDIO_DELAY: &str = "Audio Delay";
pub const LABEL_RESET_AUDIO_DELAY: &str = "Reset Audio Delay";
pub const LABEL_NO_AUDIO_TRACKS: &str = "No audio tracks";
pub const LABEL_OFF: &str = "Off";
pub const LABEL_UNAVAILABLE: &str = "Unavailable";

/// Action identifiers bound to popup buttons in `loadView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AudioPopoverAction {
    SelectTrack,
    SelectDevice,
    SelectStereoMode,
}

/// Metadata for an audio elementary stream track (`VLCTrackMetaData`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioTrackMetaData {
    pub id: String,
    pub name: String,
    pub language: Option<String>,
    pub category: EsCategory,
    pub selected: bool,
}

impl AudioTrackMetaData {
    pub fn new(id: impl Into<String>, name: impl Into<String>, selected: bool) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            language: None,
            category: EsCategory::Audio,
            selected,
        }
    }

    pub fn with_language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(language.into());
        self
    }

    /// Formats the menu title for `addTrack:category:toPopUp:`.
    pub fn display_title(&self) -> String {
        match &self.language {
            Some(lang) if !lang.is_empty() && lang != &self.name => {
                format!("{} ({})", self.name, lang)
            }
            _ => self.name.clone(),
        }
    }
}

/// Selectable audio output device or stereo mode option (`VLCAudioOption`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioOption {
    pub id: String,
    pub title: String,
    pub selected: bool,
}

impl AudioOption {
    pub fn new(id: impl Into<String>, title: impl Into<String>, selected: bool) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            selected,
        }
    }
}

/// Payload stored as a menu item's `representedObject`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MenuRepresentedObject {
    Track(AudioTrackMetaData),
    Option(AudioOption),
}

/// Menu item entry inside a popup button (`NSMenuItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopUpMenuItem {
    pub title: String,
    pub is_separator: bool,
    pub hidden: bool,
    pub represented_object: Option<MenuRepresentedObject>,
}

impl PopUpMenuItem {
    pub fn new(title: impl Into<String>, represented_object: Option<MenuRepresentedObject>) -> Self {
        Self {
            title: title.into(),
            is_separator: false,
            hidden: false,
            represented_object,
        }
    }

    pub fn separator() -> Self {
        Self {
            title: String::new(),
            is_separator: true,
            hidden: false,
            represented_object: None,
        }
    }
}

/// Model of an `NSPopUpButton` control.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopUpButtonModel {
    pub label: String,
    pub action: AudioPopoverAction,
    pub enabled: bool,
    pub items: Vec<PopUpMenuItem>,
    pub selected_index: Option<usize>,
}

impl PopUpButtonModel {
    pub fn new(label: impl Into<String>, action: AudioPopoverAction) -> Self {
        Self {
            label: label.into(),
            action,
            enabled: false,
            items: Vec::new(),
            selected_index: None,
        }
    }

    pub fn remove_all_items(&mut self) {
        self.items.clear();
        self.selected_index = None;
    }

    pub fn add_item(
        &mut self,
        title: impl Into<String>,
        represented_object: Option<MenuRepresentedObject>,
    ) -> usize {
        self.items.push(PopUpMenuItem::new(title, represented_object));
        self.items.len() - 1
    }

    pub fn add_separator(&mut self) -> usize {
        self.items.push(PopUpMenuItem::separator());
        self.items.len() - 1
    }

    pub fn select_item(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "popup item index {index} out of bounds ({})",
                self.items.len()
            )));
        }
        if self.items[index].is_separator {
            return Err(VlcError::InvalidArg(
                "cannot select a menu separator item".to_string(),
            ));
        }
        self.selected_index = Some(index);
        Ok(())
    }

    pub fn selected_item(&self) -> Option<&PopUpMenuItem> {
        self.selected_index.and_then(|idx| self.items.get(idx))
    }

    pub fn selected_represented_object(&self) -> Option<&MenuRepresentedObject> {
        self.selected_item()
            .and_then(|item| item.represented_object.as_ref())
    }
}

/// Delay adjustment control specification (`delayControlWithLabel:resetLabel:`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DelayControlModel {
    pub label: String,
    pub reset_label: String,
    pub category: EsCategory,
    pub delay: VlcTick,
}

impl DelayControlModel {
    pub fn new(
        label: impl Into<String>,
        reset_label: impl Into<String>,
        category: EsCategory,
    ) -> Self {
        Self {
            label: label.into(),
            reset_label: reset_label.into(),
            category,
            delay: 0,
        }
    }

    pub fn delay_ms(&self) -> i64 {
        ms_from_vlc_tick(self.delay)
    }
}

/// Row control kind inside the popover grid (`setUpRows:footerButton:`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PopoverControlKind {
    PopUp(AudioPopoverAction),
    DelayControl,
}

/// A two-column `[label, control]` row configured by `loadView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopoverRow {
    pub label: String,
    pub control: PopoverControlKind,
}

/// Abstract player backend matching the `VLCPlayerController` selectors used by
/// `VLCAudioPopoverController`.
pub trait AudioPlayerBackend {
    fn audio_tracks(&self) -> Vec<AudioTrackMetaData>;
    fn audio_output_devices(&self) -> Vec<AudioOption>;
    fn stereo_modes(&self) -> Vec<AudioOption>;
    fn audio_delay(&self) -> VlcTick;
    fn set_audio_delay(&mut self, delay: VlcTick) -> VlcResult<()>;
    fn select_track(&mut self, track: &AudioTrackMetaData, exclusively: bool) -> VlcResult<()>;
    fn unselect_tracks_from_category(&mut self, category: EsCategory) -> VlcResult<()>;
    fn select_audio_output_device(&mut self, device: Option<&AudioOption>) -> VlcResult<()>;
    fn select_stereo_mode(&mut self, mode: Option<&AudioOption>) -> VlcResult<()>;
}

/// In-memory `VLCPlayerController` model for headless testing and pure-Rust UI driving.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MockAudioPlayer {
    pub tracks: Vec<AudioTrackMetaData>,
    pub output_devices: Vec<AudioOption>,
    pub stereo_modes: Vec<AudioOption>,
    pub audio_delay: VlcTick,
}

impl AudioPlayerBackend for MockAudioPlayer {
    fn audio_tracks(&self) -> Vec<AudioTrackMetaData> {
        self.tracks.clone()
    }

    fn audio_output_devices(&self) -> Vec<AudioOption> {
        self.output_devices.clone()
    }

    fn stereo_modes(&self) -> Vec<AudioOption> {
        self.stereo_modes.clone()
    }

    fn audio_delay(&self) -> VlcTick {
        self.audio_delay
    }

    fn set_audio_delay(&mut self, delay: VlcTick) -> VlcResult<()> {
        self.audio_delay = delay;
        Ok(())
    }

    fn select_track(&mut self, track: &AudioTrackMetaData, exclusively: bool) -> VlcResult<()> {
        let mut found = false;
        for existing in &mut self.tracks {
            if existing.id == track.id {
                existing.selected = true;
                found = true;
            } else if exclusively && existing.category == track.category {
                existing.selected = false;
            }
        }
        if !found {
            return Err(VlcError::NotFound(format!("audio track '{}'", track.id)));
        }
        Ok(())
    }

    fn unselect_tracks_from_category(&mut self, category: EsCategory) -> VlcResult<()> {
        for track in &mut self.tracks {
            if track.category == category {
                track.selected = false;
            }
        }
        Ok(())
    }

    fn select_audio_output_device(&mut self, device: Option<&AudioOption>) -> VlcResult<()> {
        let target_id = match device {
            Some(opt) => opt.id.as_str(),
            None => return Err(VlcError::InvalidArg("missing audio output device".to_string())),
        };
        if !self.output_devices.iter().any(|d| d.id == target_id) {
            return Err(VlcError::NotFound(format!("audio output device '{target_id}'")));
        }
        for opt in &mut self.output_devices {
            opt.selected = opt.id == target_id;
        }
        Ok(())
    }

    fn select_stereo_mode(&mut self, mode: Option<&AudioOption>) -> VlcResult<()> {
        let target_id = match mode {
            Some(opt) => opt.id.as_str(),
            None => return Err(VlcError::InvalidArg("missing stereo mode".to_string())),
        };
        if !self.stereo_modes.iter().any(|m| m.id == target_id) {
            return Err(VlcError::NotFound(format!("stereo mode '{target_id}'")));
        }
        for opt in &mut self.stereo_modes {
            opt.selected = opt.id == target_id;
        }
        Ok(())
    }
}

/// Pure-Rust controller mirroring `VLCAudioPopoverController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcAudioPopoverController {
    track_popup: PopUpButtonModel,
    output_popup: PopUpButtonModel,
    stereo_popup: PopUpButtonModel,
    delay_control: DelayControlModel,
    rows: Vec<PopoverRow>,
    has_footer_button: bool,
    view_loaded: bool,
}

impl Default for VlcAudioPopoverController {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for VlcAudioPopoverController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcAudioPopoverController(loaded={}, tracks={}, outputs={}, stereo_modes={}, delay_ms={})",
            self.view_loaded,
            self.track_popup.items.len(),
            self.output_popup.items.len(),
            self.stereo_popup.items.len(),
            self.delay_control.delay_ms()
        )
    }
}

impl VlcAudioPopoverController {
    /// Creates an uninitialized controller prior to `load_view()`.
    pub fn new() -> Self {
        Self {
            track_popup: PopUpButtonModel::new(LABEL_AUDIO_TRACK, AudioPopoverAction::SelectTrack),
            output_popup: PopUpButtonModel::new(LABEL_OUTPUT, AudioPopoverAction::SelectDevice),
            stereo_popup: PopUpButtonModel::new(
                LABEL_STEREO_MODE,
                AudioPopoverAction::SelectStereoMode,
            ),
            delay_control: DelayControlModel::new(
                LABEL_AUDIO_DELAY,
                LABEL_RESET_AUDIO_DELAY,
                EsCategory::Audio,
            ),
            rows: Vec::new(),
            has_footer_button: false,
            view_loaded: false,
        }
    }

    /// `- (enum es_format_category_e)delayCategory` -> `AUDIO_ES`.
    pub const fn delay_category(&self) -> EsCategory {
        EsCategory::Audio
    }

    /// `- (void)loadView`: constructs labels, popups, delay control, and 4-row grid with no footer button.
    pub fn load_view(&mut self) {
        self.track_popup =
            PopUpButtonModel::new(LABEL_AUDIO_TRACK, AudioPopoverAction::SelectTrack);
        self.output_popup = PopUpButtonModel::new(LABEL_OUTPUT, AudioPopoverAction::SelectDevice);
        self.stereo_popup =
            PopUpButtonModel::new(LABEL_STEREO_MODE, AudioPopoverAction::SelectStereoMode);
        self.delay_control = DelayControlModel::new(
            LABEL_AUDIO_DELAY,
            LABEL_RESET_AUDIO_DELAY,
            self.delay_category(),
        );
        self.rows = vec![
            PopoverRow {
                label: LABEL_AUDIO_TRACK.to_string(),
                control: PopoverControlKind::PopUp(AudioPopoverAction::SelectTrack),
            },
            PopoverRow {
                label: LABEL_OUTPUT.to_string(),
                control: PopoverControlKind::PopUp(AudioPopoverAction::SelectDevice),
            },
            PopoverRow {
                label: LABEL_STEREO_MODE.to_string(),
                control: PopoverControlKind::PopUp(AudioPopoverAction::SelectStereoMode),
            },
            PopoverRow {
                label: LABEL_AUDIO_DELAY.to_string(),
                control: PopoverControlKind::DelayControl,
            },
        ];
        self.has_footer_button = false;
        self.view_loaded = true;
    }

    pub fn is_view_loaded(&self) -> bool {
        self.view_loaded
    }

    pub fn rows(&self) -> &[PopoverRow] {
        &self.rows
    }

    pub fn has_footer_button(&self) -> bool {
        self.has_footer_button
    }

    pub fn track_popup(&self) -> &PopUpButtonModel {
        &self.track_popup
    }

    pub fn output_popup(&self) -> &PopUpButtonModel {
        &self.output_popup
    }

    pub fn stereo_popup(&self) -> &PopUpButtonModel {
        &self.stereo_popup
    }

    pub fn delay_control(&self) -> &DelayControlModel {
        &self.delay_control
    }

    /// `- (void)refreshTracks`: populates `_trackPopup` from `playerController.audioTracks`.
    pub fn refresh_tracks<P: AudioPlayerBackend>(&mut self, player: &P) {
        let tracks = player.audio_tracks();
        self.track_popup.remove_all_items();
        self.track_popup.enabled = !tracks.is_empty();
        if !self.track_popup.enabled {
            let idx = self.track_popup.add_item(LABEL_NO_AUDIO_TRACKS, None);
            let _ = self.track_popup.select_item(idx);
            return;
        }

        let mut selected_idx: Option<usize> = None;
        for track in tracks {
            if track.category != EsCategory::Audio {
                continue;
            }
            let title = track.display_title();
            let is_selected = track.selected;
            let idx = self
                .track_popup
                .add_item(title, Some(MenuRepresentedObject::Track(track)));
            if is_selected {
                selected_idx = Some(idx);
            }
        }

        self.track_popup.add_separator();
        let off_idx = self.track_popup.add_item(LABEL_OFF, None);
        let _ = self.track_popup.select_item(selected_idx.unwrap_or(off_idx));
    }

    /// `- (void)refreshOptions:popUp:`: populates an output or stereo popup with `VLCAudioOption` items.
    pub fn refresh_options(options: &[AudioOption], popup: &mut PopUpButtonModel) {
        popup.remove_all_items();
        popup.enabled = !options.is_empty();

        let mut selected_idx: Option<usize> = None;
        for option in options {
            let idx = popup.add_item(
                option.title.clone(),
                Some(MenuRepresentedObject::Option(option.clone())),
            );
            if option.selected {
                selected_idx = Some(idx);
            }
        }

        let target_idx = match selected_idx {
            Some(idx) => idx,
            None => {
                let idx = popup.add_item(LABEL_UNAVAILABLE, None);
                if let Some(item) = popup.items.get_mut(idx) {
                    item.hidden = popup.enabled;
                }
                idx
            }
        };
        let _ = popup.select_item(target_idx);
    }

    /// `- (void)refresh`: refreshes base delay state, tracks, output devices, and stereo modes.
    pub fn refresh<P: AudioPlayerBackend>(&mut self, player: &P) {
        self.delay_control.category = self.delay_category();
        self.delay_control.delay = player.audio_delay();
        self.refresh_tracks(player);
        let devices = player.audio_output_devices();
        Self::refresh_options(&devices, &mut self.output_popup);
        let modes = player.stereo_modes();
        Self::refresh_options(&modes, &mut self.stereo_popup);
    }

    /// `- (void)selectTrack:` at `item_index` on `_trackPopup`.
    pub fn select_track_at<P: AudioPlayerBackend>(
        &mut self,
        player: &mut P,
        item_index: usize,
    ) -> VlcResult<()> {
        self.track_popup.select_item(item_index)?;
        self.select_track(player)
    }

    /// `- (void)selectTrack:`: applies the currently selected item in `_trackPopup`.
    pub fn select_track<P: AudioPlayerBackend>(&mut self, player: &mut P) -> VlcResult<()> {
        let selected_track = match self.track_popup.selected_represented_object() {
            Some(MenuRepresentedObject::Track(track)) => Some(track.clone()),
            _ => None,
        };
        match selected_track {
            Some(track) => player.select_track(&track, true),
            None => player.unselect_tracks_from_category(EsCategory::Audio),
        }
    }

    /// `- (void)selectDevice:` at `item_index` on `_outputPopup`, then refreshes.
    pub fn select_device_at<P: AudioPlayerBackend>(
        &mut self,
        player: &mut P,
        item_index: usize,
    ) -> VlcResult<()> {
        self.output_popup.select_item(item_index)?;
        self.select_device(player)
    }

    /// `- (void)selectDevice:`: selects the output device from `_outputPopup` and refreshes.
    pub fn select_device<P: AudioPlayerBackend>(&mut self, player: &mut P) -> VlcResult<()> {
        let selected_device = match self.output_popup.selected_represented_object() {
            Some(MenuRepresentedObject::Option(opt)) => Some(opt.clone()),
            _ => None,
        };
        player.select_audio_output_device(selected_device.as_ref())?;
        self.refresh(player);
        Ok(())
    }

    /// `- (void)selectStereoMode:` at `item_index` on `_stereoPopup`, then refreshes.
    pub fn select_stereo_mode_at<P: AudioPlayerBackend>(
        &mut self,
        player: &mut P,
        item_index: usize,
    ) -> VlcResult<()> {
        self.stereo_popup.select_item(item_index)?;
        self.select_stereo_mode(player)
    }

    /// `- (void)selectStereoMode:`: selects the stereo mode from `_stereoPopup` and refreshes.
    pub fn select_stereo_mode<P: AudioPlayerBackend>(&mut self, player: &mut P) -> VlcResult<()> {
        let selected_mode = match self.stereo_popup.selected_represented_object() {
            Some(MenuRepresentedObject::Option(opt)) => Some(opt.clone()),
            _ => None,
        };
        player.select_stereo_mode(selected_mode.as_ref())?;
        self.refresh(player);
        Ok(())
    }

    /// Convenience helper matching the inherited delay reset button in `VLCPlaybackSettingsPopoverController`.
    pub fn reset_delay<P: AudioPlayerBackend>(&mut self, player: &mut P) -> VlcResult<()> {
        player.set_audio_delay(0)?;
        self.delay_control.delay = player.audio_delay();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_view_configures_four_rows_and_audio_delay_category() {
        let mut controller = VlcAudioPopoverController::new();
        assert_eq!(controller.delay_category(), EsCategory::Audio);
        assert!(!controller.is_view_loaded());

        controller.load_view();
        assert!(controller.is_view_loaded());
        assert!(!controller.has_footer_button());
        assert_eq!(controller.rows().len(), 4);
        assert_eq!(controller.rows()[0].label, LABEL_AUDIO_TRACK);
        assert_eq!(controller.rows()[1].label, LABEL_OUTPUT);
        assert_eq!(controller.rows()[2].label, LABEL_STEREO_MODE);
        assert_eq!(controller.rows()[3].label, LABEL_AUDIO_DELAY);
        assert_eq!(
            controller.delay_control().reset_label,
            LABEL_RESET_AUDIO_DELAY
        );
    }

    #[test]
    fn refresh_empty_player_populates_disabled_placeholders() {
        let mut controller = VlcAudioPopoverController::new();
        controller.load_view();
        let player = MockAudioPlayer::default();

        controller.refresh(&player);

        assert!(!controller.track_popup().enabled);
        assert_eq!(controller.track_popup().items.len(), 1);
        assert_eq!(controller.track_popup().items[0].title, LABEL_NO_AUDIO_TRACKS);

        assert!(!controller.output_popup().enabled);
        assert_eq!(controller.output_popup().items.len(), 1);
        assert_eq!(controller.output_popup().items[0].title, LABEL_UNAVAILABLE);
        assert!(!controller.output_popup().items[0].hidden);

        assert!(!controller.stereo_popup().enabled);
        assert_eq!(controller.stereo_popup().items.len(), 1);
        assert_eq!(controller.stereo_popup().items[0].title, LABEL_UNAVAILABLE);
        assert!(!controller.stereo_popup().items[0].hidden);
    }

    #[test]
    fn refresh_tracks_selects_active_track_or_falls_back_to_off() {
        let mut controller = VlcAudioPopoverController::new();
        controller.load_view();

        let mut player = MockAudioPlayer {
            tracks: vec![
                AudioTrackMetaData::new("1", "English", false).with_language("en"),
                AudioTrackMetaData::new("2", "Japanese", true).with_language("ja"),
            ],
            ..Default::default()
        };

        controller.refresh(&player);
        assert!(controller.track_popup().enabled);
        // 2 tracks + separator + "Off"
        assert_eq!(controller.track_popup().items.len(), 4);
        assert!(controller.track_popup().items[2].is_separator);
        assert_eq!(controller.track_popup().items[3].title, LABEL_OFF);
        assert_eq!(controller.track_popup().selected_index, Some(1));

        // Selecting "Off" unselects all audio tracks.
        controller.select_track_at(&mut player, 3).unwrap();
        assert!(player.tracks.iter().all(|t| !t.selected));

        controller.refresh(&player);
        assert_eq!(controller.track_popup().selected_index, Some(3));
    }

    #[test]
    fn refresh_options_hides_unavailable_placeholder_when_enabled_and_switches_selections() {
        let mut controller = VlcAudioPopoverController::new();
        controller.load_view();

        let mut player = MockAudioPlayer {
            tracks: vec![AudioTrackMetaData::new("1", "Main", true)],
            output_devices: vec![
                AudioOption::new("built-in", "MacBook Speakers", false),
                AudioOption::new("hdmi", "External Display", false),
            ],
            stereo_modes: vec![
                AudioOption::new("stereo", "Stereo", true),
                AudioOption::new("binaural", "Binaural", false),
            ],
            audio_delay: vlc_tick_from_ms(150),
        };

        controller.refresh(&player);
        // No output selected initially -> hidden "Unavailable" fallback item appended and selected.
        assert!(controller.output_popup().enabled);
        assert_eq!(controller.output_popup().items.len(), 3);
        assert_eq!(controller.output_popup().items[2].title, LABEL_UNAVAILABLE);
        assert!(controller.output_popup().items[2].hidden);
        assert_eq!(controller.output_popup().selected_index, Some(2));
        assert_eq!(controller.delay_control().delay_ms(), 150);

        // Selecting device index 1 updates player and refreshes popup without "Unavailable".
        controller.select_device_at(&mut player, 1).unwrap();
        assert!(player.output_devices[1].selected);
        assert_eq!(controller.output_popup().items.len(), 2);
        assert_eq!(controller.output_popup().selected_index, Some(1));

        // Selecting stereo mode index 1 updates player and refreshes popup.
        controller.select_stereo_mode_at(&mut player, 1).unwrap();
        assert!(player.stereo_modes[1].selected);
        assert_eq!(controller.stereo_popup().selected_index, Some(1));

        controller.reset_delay(&mut player).unwrap();
        assert_eq!(controller.delay_control().delay, 0);
    }
}
