//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/controlsbar/VLCSubtitlesPopoverController.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/windows/controlsbar/VLCSubtitlesPopoverController.m`
//! - Companion header: `modules/gui/macosx/windows/controlsbar/VLCSubtitlesPopoverController.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN (Claudio Cambra)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)
//!
//! Implements the subtitles settings popover controller state machine:
//! primary and secondary subtitle track popups (mutually excluding each other's
//! active selection), subtitle delay adjustment control, subtitle text scaling
//! slider (`10%`..`500%`, default `100%`), vertical subtitle margin (`"sub-margin"`)
//! adjustment control (`±1024 px`), and "Add Subtitle File..." action dispatch.

use std::collections::HashMap;

use crate::prelude::*;

/// Normal subtitle text scaling percentage (`SubtitleNormalScalePercent` in upstream).
pub const SUBTITLE_NORMAL_SCALE_PERCENT: f64 = 100.0;

/// Minimum subtitle text scaling percentage (`SubtitleMinimumScalePercent` in upstream).
pub const SUBTITLE_MINIMUM_SCALE_PERCENT: f64 = 10.0;

/// Maximum subtitle text scaling percentage (`SubtitleMaximumScalePercent` in upstream).
pub const SUBTITLE_MAXIMUM_SCALE_PERCENT: f64 = 500.0;

/// Maximum subtitle vertical position offset in pixels (`SubtitlePositionLimitPixels` in upstream).
pub const SUBTITLE_POSITION_LIMIT_PIXELS: f64 = 1024.0;

/// Step increment in milliseconds for subtitle delay adjustment (`PlaybackDelayStepMilliseconds`).
pub const SUBTITLE_DELAY_STEP_MILLISECONDS: f64 = 50.0;

/// Number of fractional digits displayed for subtitle delay (`PlaybackDelayFractionDigits`).
pub const SUBTITLE_DELAY_FRACTION_DIGITS: usize = 3;

/// Video output variable name controlling subtitle vertical margin (`"sub-margin"`).
pub const SUB_MARGIN_VAR: &str = "sub-margin";

/// Video output ordering for dual-subtitle tracks (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    Primary,
    Secondary,
}

/// Subtitle track metadata (`VLCTrackMetaData`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubtitleTrackMetaData {
    pub id: u64,
    pub name: String,
    pub codec: VlcFourcc,
    pub codec_description: Option<String>,
    pub selected: bool,
    pub vout_order: VlcVoutOrder,
}

impl SubtitleTrackMetaData {
    /// Creates a new subtitle track metadata entry.
    pub fn new(
        id: u64,
        name: impl Into<String>,
        codec: VlcFourcc,
        codec_description: Option<String>,
        selected: bool,
        vout_order: VlcVoutOrder,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            codec,
            codec_description,
            selected,
            vout_order,
        }
    }
}

/// Menu item inside a track selection popup (`NSMenuItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopupMenuItem {
    pub title: String,
    pub subtitle: Option<String>,
    pub represented_track: Option<SubtitleTrackMetaData>,
}

/// Popup button state for selecting primary or secondary subtitle tracks (`NSPopUpButton`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PopUpButtonState {
    pub accessibility_label: String,
    pub items: Vec<PopupMenuItem>,
    pub selected_index: usize,
    pub enabled: bool,
    /// Mirrors macOS 14.4+ `NSMenuItem.subtitle` vs legacy `"Name (Codec)"` title formatting.
    pub supports_item_subtitle: bool,
}

impl PopUpButtonState {
    /// Creates a popup button state with the given accessibility label.
    pub fn with_label(accessibility_label: impl Into<String>) -> Self {
        Self {
            accessibility_label: accessibility_label.into(),
            items: Vec::new(),
            selected_index: 0,
            enabled: false,
            supports_item_subtitle: true,
        }
    }

    /// Removes all menu items and resets selection index.
    pub fn remove_all_items(&mut self) {
        self.items.clear();
        self.selected_index = 0;
    }

    /// Appends a menu item and returns its index (`addItemToPopUp:title:representedObject:`).
    pub fn add_item(
        &mut self,
        title: impl Into<String>,
        represented_track: Option<SubtitleTrackMetaData>,
    ) -> usize {
        let idx = self.items.len();
        self.items.push(PopupMenuItem {
            title: title.into(),
            subtitle: None,
            represented_track,
        });
        idx
    }

    /// Appends a track item formatted with codec metadata (`addTrack:category:toPopUp:`).
    pub fn add_track(&mut self, track: &SubtitleTrackMetaData, category: EsCategory) -> usize {
        let idx = self.add_item(track.name.clone(), Some(track.clone()));
        let codec_desc = track
            .codec_description
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| default_codec_description(category, track.codec));
        if let Some(codec) = codec_desc {
            if self.supports_item_subtitle {
                self.items[idx].subtitle = Some(codec.to_string());
            } else {
                self.items[idx].title = format!("{} ({})", track.name, codec);
            }
        }
        idx
    }

    /// Returns the number of items in the popup menu.
    pub fn number_of_items(&self) -> usize {
        self.items.len()
    }

    /// Selects the item at `index` if valid.
    pub fn select_index(&mut self, index: usize) -> bool {
        if index < self.items.len() {
            self.selected_index = index;
            true
        } else {
            false
        }
    }

    /// Returns the currently selected item.
    pub fn selected_item(&self) -> Option<&PopupMenuItem> {
        self.items.get(self.selected_index)
    }

    /// Returns the represented track of the currently selected item (`None` for `"Off"`).
    pub fn selected_track(&self) -> Option<&SubtitleTrackMetaData> {
        self.selected_item()
            .and_then(|item| item.represented_track.as_ref())
    }
}

/// Slider control state (`NSSlider`) for subtitle text scaling.
#[derive(Debug, Clone, PartialEq)]
pub struct SliderState {
    pub value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub continuous: bool,
    pub enabled: bool,
    pub accessibility_label: String,
}

impl Default for SliderState {
    fn default() -> Self {
        Self {
            value: SUBTITLE_NORMAL_SCALE_PERCENT,
            min_value: SUBTITLE_MINIMUM_SCALE_PERCENT,
            max_value: SUBTITLE_MAXIMUM_SCALE_PERCENT,
            continuous: true,
            enabled: false,
            accessibility_label: String::new(),
        }
    }
}

impl SliderState {
    /// Returns the rounded integer slider value matching AppKit `integerValue`.
    pub fn integer_value(&self) -> i64 {
        self.value.round() as i64
    }

    /// Sets the integer value clamped to `[min_value, max_value]`.
    pub fn set_integer_value(&mut self, value: u32) {
        self.value = (value as f64).clamp(self.min_value, self.max_value);
    }
}

/// Stepper/numeric adjustment control (`VLCPlaybackAdjustmentControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct AdjustmentControlState {
    pub label: String,
    pub unit: String,
    pub reset_label: String,
    pub tool_tip: Option<String>,
    pub limit: f64,
    pub fraction_digits: usize,
    pub increment: f64,
    pub value: f64,
    pub enabled: bool,
    pub preserving_edit: bool,
}

impl AdjustmentControlState {
    /// Creates a new adjustment control descriptor.
    pub fn new(
        label: impl Into<String>,
        unit: impl Into<String>,
        reset_label: impl Into<String>,
        limit: f64,
        fraction_digits: usize,
        increment: f64,
    ) -> Self {
        Self {
            label: label.into(),
            unit: unit.into(),
            reset_label: reset_label.into(),
            tool_tip: None,
            limit,
            fraction_digits,
            increment,
            value: 0.0,
            enabled: false,
            preserving_edit: true,
        }
    }

    /// Updates displayed value, enabled state, and edit-preservation flag (`updateValue:enabled:preservingEdit:`).
    pub fn update_value(&mut self, value: f64, enabled: bool, preserving_edit: bool) {
        self.value = value;
        self.enabled = enabled;
        self.preserving_edit = preserving_edit;
    }
}

/// Action button state (`NSButton`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ButtonState {
    pub title: String,
    pub enabled: bool,
}

/// Row descriptors built in `loadView` (`rows` + `footerButton`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopoverRow {
    pub label: String,
    pub control_id: &'static str,
}

/// Video output variable store (`vout_thread_t` subset).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VoutState {
    vars: HashMap<String, VlcValue>,
}

impl VoutState {
    /// Creates a new video output state with default `"sub-margin"` = `0`.
    pub fn new() -> Self {
        let mut vars = HashMap::new();
        vars.insert(SUB_MARGIN_VAR.to_string(), VlcValue::Int(0));
        Self { vars }
    }

    /// Reads an integer variable (`var_GetInteger`), defaulting to `0` if absent or non-int.
    pub fn get_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }

    /// Sets an integer variable (`var_SetInteger`).
    pub fn set_integer(&mut self, name: &str, value: i64) {
        self.vars.insert(name.to_string(), VlcValue::Int(value));
    }
}

/// Backend interface bridging `VLCPlayerController`, `vout_thread_t`, and `VLCMainMenu`.
pub trait SubtitlesPlayerBackend {
    fn has_current_media(&self) -> bool;
    fn active_video_playback(&self) -> bool;
    fn subtitle_tracks(&self) -> Vec<SubtitleTrackMetaData>;
    fn select_subtitle_track(&mut self, track_id: Option<u64>, secondary: bool);
    fn subtitle_text_scaling_factor(&self) -> u32;
    fn set_subtitle_text_scaling_factor(&mut self, factor: u32);
    fn subtitles_delay(&self) -> VlcTick;
    fn set_subtitles_delay(&mut self, delay: VlcTick);
    fn video_output(&mut self) -> Option<&mut VoutState>;
    fn video_output_ref(&self) -> Option<&VoutState>;
    fn trigger_add_subtitle_file(&mut self);
}

/// In-memory player backend for deterministic UI/controller driving and unit tests.
#[derive(Debug, Clone, PartialEq)]
pub struct MockSubtitlePlayer {
    pub current_media_present: bool,
    pub active_video: bool,
    pub tracks: Vec<SubtitleTrackMetaData>,
    pub scaling_factor: u32,
    pub delay: VlcTick,
    pub vout: Option<VoutState>,
    pub add_subtitle_file_calls: usize,
}

impl Default for MockSubtitlePlayer {
    fn default() -> Self {
        Self {
            current_media_present: false,
            active_video: false,
            tracks: Vec::new(),
            scaling_factor: SUBTITLE_NORMAL_SCALE_PERCENT as u32,
            delay: 0,
            vout: None,
            add_subtitle_file_calls: 0,
        }
    }
}

impl SubtitlesPlayerBackend for MockSubtitlePlayer {
    fn has_current_media(&self) -> bool {
        self.current_media_present
    }

    fn active_video_playback(&self) -> bool {
        self.active_video
    }

    fn subtitle_tracks(&self) -> Vec<SubtitleTrackMetaData> {
        self.tracks.clone()
    }

    fn select_subtitle_track(&mut self, track_id: Option<u64>, secondary: bool) {
        let target_order = if secondary {
            VlcVoutOrder::Secondary
        } else {
            VlcVoutOrder::Primary
        };
        for track in &mut self.tracks {
            if track.selected && track.vout_order == target_order {
                track.selected = false;
            }
            if Some(track.id) == track_id {
                track.selected = true;
                track.vout_order = target_order;
            }
        }
    }

    fn subtitle_text_scaling_factor(&self) -> u32 {
        self.scaling_factor
    }

    fn set_subtitle_text_scaling_factor(&mut self, factor: u32) {
        self.scaling_factor = factor;
    }

    fn subtitles_delay(&self) -> VlcTick {
        self.delay
    }

    fn set_subtitles_delay(&mut self, delay: VlcTick) {
        self.delay = delay;
    }

    fn video_output(&mut self) -> Option<&mut VoutState> {
        self.vout.as_mut()
    }

    fn video_output_ref(&self) -> Option<&VoutState> {
        self.vout.as_ref()
    }

    fn trigger_add_subtitle_file(&mut self) {
        self.add_subtitle_file_calls += 1;
    }
}

/// Pure-Rust port of `VLCSubtitlesPopoverController`.
#[derive(Debug, Clone)]
pub struct VlcSubtitlesPopoverController<B: SubtitlesPlayerBackend = MockSubtitlePlayer> {
    pub player: B,
    pub track_popup: PopUpButtonState,
    pub secondary_popup: PopUpButtonState,
    pub delay_control: Option<AdjustmentControlState>,
    pub size_slider: SliderState,
    pub size_value: String,
    pub position_control: Option<AdjustmentControlState>,
    pub add_file_button: ButtonState,
    pub rows: Vec<PopoverRow>,
    pub popover_shown: bool,
    pub view_loaded: bool,
}

impl<B: SubtitlesPlayerBackend> VlcSubtitlesPopoverController<B> {
    /// Creates a new `VlcSubtitlesPopoverController` bound to `player` (`initWithPlayerController:`).
    pub fn new(player: B) -> Self {
        Self {
            player,
            track_popup: PopUpButtonState::default(),
            secondary_popup: PopUpButtonState::default(),
            delay_control: None,
            size_slider: SliderState::default(),
            size_value: String::new(),
            position_control: None,
            add_file_button: ButtonState::default(),
            rows: Vec::new(),
            popover_shown: false,
            view_loaded: false,
        }
    }

    /// Returns the elementary stream category for delay notifications and adjustments (`delayCategory`).
    pub const fn delay_category(&self) -> EsCategory {
        EsCategory::Spu
    }

    /// Builds the popover controls and row hierarchy (`loadView`).
    pub fn load_view(&mut self) {
        let track_label = "Subtitles";
        let secondary_label = "Secondary Subtitles";
        let delay_label = "Subtitle Delay";
        let size_label = "Size";
        let position_label = "Position";

        self.track_popup = PopUpButtonState::with_label(track_label);
        self.secondary_popup = PopUpButtonState::with_label(secondary_label);

        let delay_limit = (ms_from_vlc_tick(i64::MAX) - 1) as f64;
        self.delay_control = Some(AdjustmentControlState::new(
            delay_label,
            "ms",
            "Reset Subtitle Delay",
            delay_limit,
            SUBTITLE_DELAY_FRACTION_DIGITS,
            SUBTITLE_DELAY_STEP_MILLISECONDS,
        ));

        self.size_slider = SliderState {
            value: SUBTITLE_NORMAL_SCALE_PERCENT,
            min_value: SUBTITLE_MINIMUM_SCALE_PERCENT,
            max_value: SUBTITLE_MAXIMUM_SCALE_PERCENT,
            continuous: true,
            enabled: false,
            accessibility_label: "Subtitle Size".to_string(),
        };
        self.size_value.clear();

        let mut position_control = AdjustmentControlState::new(
            "Subtitle Position",
            "px",
            "Reset Subtitle Position",
            SUBTITLE_POSITION_LIMIT_PIXELS,
            0,
            1.0,
        );
        position_control.tool_tip = Some("Positive values move subtitles up".to_string());
        self.position_control = Some(position_control);

        self.add_file_button = ButtonState {
            title: "Add Subtitle File...".to_string(),
            enabled: false,
        };

        self.rows = vec![
            PopoverRow {
                label: track_label.to_string(),
                control_id: "track_popup",
            },
            PopoverRow {
                label: secondary_label.to_string(),
                control_id: "secondary_popup",
            },
            PopoverRow {
                label: delay_label.to_string(),
                control_id: "delay_control",
            },
            PopoverRow {
                label: size_label.to_string(),
                control_id: "size_control",
            },
            PopoverRow {
                label: position_label.to_string(),
                control_id: "position_control",
            },
        ];
        self.view_loaded = true;
    }

    /// Rebuilds a popup menu from `tracks`, excluding `other` and selecting `selected`
    /// (`refreshTrackPopup:tracks:selected:excluding:enabled:`).
    pub fn refresh_track_popup(
        popup: &mut PopUpButtonState,
        tracks: &[SubtitleTrackMetaData],
        selected: Option<&SubtitleTrackMetaData>,
        other: Option<&SubtitleTrackMetaData>,
        enabled: bool,
    ) {
        popup.remove_all_items();

        let off_idx = popup.add_item("Off", None);
        let mut selection_idx = off_idx;

        for track in tracks {
            if other.is_some_and(|ex| ex.id == track.id) {
                continue;
            }
            let item_idx = popup.add_track(track, EsCategory::Spu);
            if selected.is_some_and(|sel| sel.id == track.id) {
                selection_idx = item_idx;
            }
        }

        popup.enabled = enabled && (popup.number_of_items() > 1 || selected.is_some());
        popup.select_index(selection_idx);
    }

    /// Refreshes all controls from the player controller and active video output (`refresh`).
    pub fn refresh(&mut self) {
        if !self.view_loaded {
            self.load_view();
        }
        self.delay_changed(true);

        let has_video = self.player.has_current_media() && self.player.active_video_playback();
        let tracks = self.player.subtitle_tracks();

        let mut primary: Option<SubtitleTrackMetaData> = None;
        let mut secondary: Option<SubtitleTrackMetaData> = None;
        for track in &tracks {
            if !track.selected {
                continue;
            }
            if track.vout_order == VlcVoutOrder::Secondary {
                secondary = Some(track.clone());
            } else if primary.is_none() {
                primary = Some(track.clone());
            }
        }

        Self::refresh_track_popup(
            &mut self.track_popup,
            &tracks,
            primary.as_ref(),
            secondary.as_ref(),
            has_video,
        );
        Self::refresh_track_popup(
            &mut self.secondary_popup,
            &tracks,
            secondary.as_ref(),
            primary.as_ref(),
            has_video && (primary.is_some() || secondary.is_some()),
        );

        self.size_slider.enabled = has_video;
        self.update_size();
        self.update_position_preserving_edit(true);
        self.add_file_button.enabled = has_video;
    }

    /// Prepares and displays the popover (`prepareForPopover:` / `showPopover:`).
    pub fn show_popover(&mut self) {
        if !self.view_loaded {
            self.load_view();
        }
        self.popover_shown = true;
        self.refresh();
    }

    /// Returns whether the popover is currently visible (`isPopoverVisible`).
    pub fn is_popover_visible(&self) -> bool {
        self.popover_shown
    }

    /// Refreshes only when the popover is currently visible (`playbackChanged:`).
    pub fn playback_changed(&mut self) {
        if self.is_popover_visible() {
            self.refresh();
        }
    }

    /// Updates subtitle delay control from player state (`delayChanged:`).
    pub fn delay_changed(&mut self, preserving_edit: bool) {
        if let Some(delay_control) = &mut self.delay_control {
            let delay = self.player.subtitles_delay();
            let enabled = self.player.has_current_media() && self.player.active_video_playback();
            let ms_divisor = vlc_tick_from_ms(1) as f64;
            delay_control.update_value(delay as f64 / ms_divisor, enabled, preserving_edit);
        }
    }

    /// Applies a subtitle delay in ticks (`applyDelay:`).
    pub fn apply_delay(&mut self, delay: VlcTick) {
        if delay != self.player.subtitles_delay() {
            self.player.set_subtitles_delay(delay);
        }
    }

    /// Applies a subtitle delay expressed in milliseconds, matching `llround(VLC_TICK_FROM_MS(value))`.
    pub fn apply_delay_ms(&mut self, delay_ms: f64) {
        let ticks = (delay_ms * (CLOCK_FREQ as f64 / 1000.0)).round() as VlcTick;
        self.apply_delay(ticks);
    }

    /// Updates the position control from the active vout `"sub-margin"` (`updatePositionPreservingEdit:`).
    pub fn update_position_preserving_edit(&mut self, preserving_edit: bool) {
        let active_video = self.player.active_video_playback();
        let vout = self.player.video_output_ref();
        let enabled = vout.is_some() && active_video;
        let position = if enabled {
            vout.map_or(0, |v| v.get_integer(SUB_MARGIN_VAR))
        } else {
            0
        };
        if let Some(control) = &mut self.position_control {
            control.update_value(position as f64, enabled, preserving_edit);
        }
    }

    /// Sets `"sub-margin"` on the active video output and updates the control (`setPosition:`).
    pub fn set_position(&mut self, position: i64) {
        let active_video = self.player.active_video_playback();
        if active_video {
            if let Some(vout) = self.player.video_output() {
                vout.set_integer(SUB_MARGIN_VAR, position);
            }
        }
        self.update_position_preserving_edit(false);
    }

    /// Handles adjustment callbacks from `_positionControl`, rounding with `lround` semantics.
    pub fn apply_position_adjustment(&mut self, value: f64) {
        self.set_position(value.round() as i64);
    }

    /// Selects a primary subtitle track by popup index (`selectPrimary:`).
    pub fn select_primary(&mut self, index: usize) -> bool {
        if !self.track_popup.select_index(index) {
            return false;
        }
        let track_id = self.track_popup.selected_track().map(|t| t.id);
        self.player.select_subtitle_track(track_id, false);
        true
    }

    /// Selects a secondary subtitle track by popup index (`selectSecondary:`).
    pub fn select_secondary(&mut self, index: usize) -> bool {
        if !self.secondary_popup.select_index(index) {
            return false;
        }
        let track_id = self.secondary_popup.selected_track().map(|t| t.id);
        self.player.select_subtitle_track(track_id, true);
        true
    }

    /// Synchronizes the size slider and formatted label from the player (`updateSize`).
    pub fn update_size(&mut self) {
        let size = self.player.subtitle_text_scaling_factor();
        self.size_slider.set_integer_value(size);
        self.size_value = format!("{:.2}×", size as f64 / SUBTITLE_NORMAL_SCALE_PERCENT);
    }

    /// Applies a new subtitle size from the slider and refreshes the formatted readout (`changeSize:`).
    pub fn change_size(&mut self, slider_value: f64) {
        let clamped = slider_value
            .round()
            .clamp(SUBTITLE_MINIMUM_SCALE_PERCENT, SUBTITLE_MAXIMUM_SCALE_PERCENT)
            as u32;
        self.player.set_subtitle_text_scaling_factor(clamped);
        self.update_size();
    }

    /// Closes the popover and triggers the main menu "Add Subtitle File..." action (`addFile:`).
    /// Returns `false` if video playback is inactive or no media is loaded.
    pub fn add_file(&mut self) -> bool {
        if !self.player.active_video_playback() || !self.player.has_current_media() {
            return false;
        }
        self.popover_shown = false;
        self.player.trigger_add_subtitle_file();
        true
    }
}

impl Default for VlcSubtitlesPopoverController<MockSubtitlePlayer> {
    fn default() -> Self {
        Self::new(MockSubtitlePlayer::default())
    }
}

/// Provides fallback human-readable descriptions for common subtitle fourccs (`vlc_fourcc_GetDescription`).
fn default_codec_description(category: EsCategory, codec: VlcFourcc) -> Option<&'static str> {
    if category != EsCategory::Spu {
        return None;
    }
    match &codec.to_bytes() {
        b"subt" => Some("Text subtitles"),
        b"ssa " => Some("SubStation Alpha subtitles"),
        b"ass " => Some("Advanced SubStation Alpha subtitles"),
        b"spu " => Some("DVD Subtitles"),
        b"dvbs" => Some("DVB Subtitles"),
        b"tx3g" => Some("MPEG-4 Timed Text"),
        b"webv" => Some("WebVTT subtitles"),
        b"pgs " | b"bdpg" => Some("BD PGS subtitles"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tracks() -> Vec<SubtitleTrackMetaData> {
        vec![
            SubtitleTrackMetaData::new(
                1,
                "English",
                VlcFourcc::from_bytes(*b"subt"),
                None,
                true,
                VlcVoutOrder::Primary,
            ),
            SubtitleTrackMetaData::new(
                2,
                "Japanese",
                VlcFourcc::from_bytes(*b"ass "),
                None,
                true,
                VlcVoutOrder::Secondary,
            ),
            SubtitleTrackMetaData::new(
                3,
                "French",
                VlcFourcc::from_bytes(*b"webv"),
                Some("WebVTT".to_string()),
                false,
                VlcVoutOrder::Primary,
            ),
        ]
    }

    #[test]
    fn load_view_initializes_controls_and_constants() {
        let mut ctrl = VlcSubtitlesPopoverController::default();
        assert_eq!(ctrl.delay_category(), EsCategory::Spu);

        ctrl.load_view();
        assert!(ctrl.view_loaded);
        assert_eq!(ctrl.rows.len(), 5);
        assert_eq!(ctrl.size_slider.value, SUBTITLE_NORMAL_SCALE_PERCENT);
        assert_eq!(ctrl.size_slider.min_value, SUBTITLE_MINIMUM_SCALE_PERCENT);
        assert_eq!(ctrl.size_slider.max_value, SUBTITLE_MAXIMUM_SCALE_PERCENT);
        assert!(ctrl.size_slider.continuous);
        assert_eq!(ctrl.add_file_button.title, "Add Subtitle File...");

        let pos = ctrl.position_control.as_ref().expect("position control");
        assert_eq!(pos.limit, SUBTITLE_POSITION_LIMIT_PIXELS);
        assert_eq!(pos.unit, "px");
        assert_eq!(pos.fraction_digits, 0);
        assert_eq!(pos.increment, 1.0);
        assert_eq!(
            pos.tool_tip.as_deref(),
            Some("Positive values move subtitles up")
        );
    }

    #[test]
    fn refresh_excludes_opposite_active_tracks_and_selects_items() {
        let player = MockSubtitlePlayer {
            current_media_present: true,
            active_video: true,
            tracks: sample_tracks(),
            scaling_factor: 150,
            delay: vlc_tick_from_ms(250),
            vout: Some(VoutState::new()),
            add_subtitle_file_calls: 0,
        };
        let mut ctrl = VlcSubtitlesPopoverController::new(player);
        ctrl.show_popover();

        assert!(ctrl.track_popup.enabled);
        assert!(ctrl.secondary_popup.enabled);
        assert!(ctrl.add_file_button.enabled);
        assert!(ctrl.size_slider.enabled);
        assert_eq!(ctrl.size_value, "1.50×");

        // Primary popup has Off, English, French (excludes Japanese which is secondary).
        assert_eq!(ctrl.track_popup.number_of_items(), 3);
        assert_eq!(
            ctrl.track_popup.selected_track().map(|t| t.id),
            Some(1)
        );
        assert_eq!(
            ctrl.track_popup.items[1].subtitle.as_deref(),
            Some("Text subtitles")
        );

        // Secondary popup has Off, Japanese, French (excludes English which is primary).
        assert_eq!(ctrl.secondary_popup.number_of_items(), 3);
        assert_eq!(
            ctrl.secondary_popup.selected_track().map(|t| t.id),
            Some(2)
        );

        // Delay control reflects 250 ms.
        let delay = ctrl.delay_control.as_ref().expect("delay control");
        assert!(delay.enabled);
        assert!((delay.value - 250.0).abs() < 1e-9);
    }

    #[test]
    fn secondary_popup_disabled_when_no_track_selected_and_off_only() {
        let mut tracks = sample_tracks();
        for t in &mut tracks {
            t.selected = false;
        }
        let player = MockSubtitlePlayer {
            current_media_present: true,
            active_video: true,
            tracks,
            ..Default::default()
        };
        let mut ctrl = VlcSubtitlesPopoverController::new(player);
        ctrl.refresh();

        assert!(ctrl.track_popup.enabled);
        assert!(!ctrl.secondary_popup.enabled);
        assert_eq!(ctrl.track_popup.selected_index, 0);
        assert_eq!(ctrl.track_popup.items[0].title, "Off");
    }

    #[test]
    fn position_size_and_add_file_actions_update_backend() {
        let player = MockSubtitlePlayer {
            current_media_present: true,
            active_video: true,
            tracks: sample_tracks(),
            scaling_factor: 100,
            delay: 0,
            vout: Some(VoutState::new()),
            add_subtitle_file_calls: 0,
        };
        let mut ctrl = VlcSubtitlesPopoverController::new(player);
        ctrl.show_popover();

        ctrl.apply_position_adjustment(42.6);
        assert_eq!(
            ctrl.player
                .video_output_ref()
                .map(|v| v.get_integer(SUB_MARGIN_VAR)),
            Some(43)
        );
        let pos = ctrl.position_control.as_ref().expect("position control");
        assert_eq!(pos.value, 43.0);
        assert!(!pos.preserving_edit);

        ctrl.change_size(225.4);
        assert_eq!(ctrl.player.subtitle_text_scaling_factor(), 225);
        assert_eq!(ctrl.size_value, "2.25×");

        assert!(ctrl.add_file());
        assert!(!ctrl.is_popover_visible());
        assert_eq!(ctrl.player.add_subtitle_file_calls, 1);

        // Inactive video blocks add_file.
        ctrl.player.active_video = false;
        ctrl.popover_shown = true;
        assert!(!ctrl.add_file());
        assert!(ctrl.is_popover_visible());
        assert_eq!(ctrl.player.add_subtitle_file_calls, 1);
    }
}
