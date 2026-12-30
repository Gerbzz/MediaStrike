//! Pure-Rust port of `modules/gui/macosx/windows/controlsbar/VLCPlaybackSettingsPopoverController.m`
//! (and its interface `VLCPlaybackSettingsPopoverController.h`) from `videolan/vlc`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use crate::prelude::*;

/// Step increment in milliseconds for playback delay adjustments (`PlaybackDelayStepMilliseconds`).
pub const PLAYBACK_DELAY_STEP_MILLISECONDS: f64 = 50.0;

/// Number of fractional digits displayed by the delay adjustment control (`PlaybackDelayFractionDigits`).
pub const PLAYBACK_DELAY_FRACTION_DIGITS: usize = 3;

/// Computes the maximum allowable delay magnitude in milliseconds (`MS_FROM_VLC_TICK(INT64_MAX) - 1`).
pub fn playback_delay_limit_ms() -> f64 {
    ms_from_vlc_tick(i64::MAX) as f64 - 1.0
}

/// Converts a floating-point millisecond value to `VlcTick` with `llround(VLC_TICK_FROM_MS(value))` semantics.
pub fn vlc_tick_from_ms_f64(ms: f64) -> VlcTick {
    if !ms.is_finite() {
        return if ms.is_sign_negative() { i64::MIN } else { i64::MAX };
    }
    let ticks_per_ms = vlc_tick_from_ms(1) as f64;
    let rounded = (ms * ticks_per_ms).round();
    if rounded >= i64::MAX as f64 {
        i64::MAX
    } else if rounded <= i64::MIN as f64 {
        i64::MIN
    } else {
        rounded as VlcTick
    }
}

/// Converts a `VlcTick` to floating-point milliseconds (`(double)delay / VLC_TICK_FROM_MS(1)`).
pub fn ms_f64_from_vlc_tick(tick: VlcTick) -> f64 {
    tick as f64 / vlc_tick_from_ms(1) as f64
}

/// Notification names observed by `VLCPlaybackSettingsPopoverController`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum PlayerNotificationName {
    TrackListChanged,
    TrackSelectionChanged,
    StateChanged,
    CurrentMediaItemChanged,
    AudioOutputDeviceChanged,
    ListOfVideoOutputThreadsChanged,
    AudioDelayChanged,
    SubtitlesDelayChanged,
}

impl PlayerNotificationName {
    /// Returns the upstream macOS `NSNotificationName` string constant.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TrackListChanged => "VLCPlayerTrackListChanged",
            Self::TrackSelectionChanged => "VLCPlayerTrackSelectionChanged",
            Self::StateChanged => "VLCPlayerStateChanged",
            Self::CurrentMediaItemChanged => "VLCPlayerCurrentMediaItemChanged",
            Self::AudioOutputDeviceChanged => "VLCPlayerAudioOutputDeviceChanged",
            Self::ListOfVideoOutputThreadsChanged => "VLCPlayerListOfVideoOutputThreadsChanged",
            Self::AudioDelayChanged => "VLCPlayerAudioDelayChanged",
            Self::SubtitlesDelayChanged => "VLCPlayerSubtitlesDelayChanged",
        }
    }
}

/// Selector target for registered player notifications.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum ObserverSelector {
    PlaybackChanged,
    DelayChanged,
}

impl ObserverSelector {
    /// Returns the Objective-C selector name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PlaybackChanged => "playbackChanged:",
            Self::DelayChanged => "delayChanged:",
        }
    }
}

/// Notification observer entry registered against `NSNotificationCenter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NotificationObserver {
    pub name: PlayerNotificationName,
    pub selector: ObserverSelector,
    pub object_id: u64,
}

/// Builds the list of player notifications observed for a given `delay_category`.
pub fn build_player_notifications(
    delay_category: EsCategory,
    player_id: u64,
) -> Vec<NotificationObserver> {
    let audio = delay_category == EsCategory::Audio;
    let mut observers = vec![
        NotificationObserver {
            name: PlayerNotificationName::TrackListChanged,
            selector: ObserverSelector::PlaybackChanged,
            object_id: player_id,
        },
        NotificationObserver {
            name: PlayerNotificationName::TrackSelectionChanged,
            selector: ObserverSelector::PlaybackChanged,
            object_id: player_id,
        },
        NotificationObserver {
            name: PlayerNotificationName::StateChanged,
            selector: ObserverSelector::PlaybackChanged,
            object_id: player_id,
        },
        NotificationObserver {
            name: PlayerNotificationName::CurrentMediaItemChanged,
            selector: ObserverSelector::PlaybackChanged,
            object_id: player_id,
        },
        NotificationObserver {
            name: if audio {
                PlayerNotificationName::AudioOutputDeviceChanged
            } else {
                PlayerNotificationName::ListOfVideoOutputThreadsChanged
            },
            selector: ObserverSelector::PlaybackChanged,
            object_id: player_id,
        },
    ];

    if delay_category != EsCategory::Unknown {
        observers.push(NotificationObserver {
            name: if audio {
                PlayerNotificationName::AudioDelayChanged
            } else {
                PlayerNotificationName::SubtitlesDelayChanged
            },
            selector: ObserverSelector::DelayChanged,
            object_id: player_id,
        });
    }

    observers
}

/// Looks up a human-readable codec description for `(category, fourcc)` (`vlc_fourcc_GetDescription`).
pub fn vlc_fourcc_get_description(category: EsCategory, fourcc: VlcFourcc) -> &'static str {
    let bytes = fourcc.to_bytes();
    match (category, &bytes) {
        (EsCategory::Video, b"h264") | (EsCategory::Video, b"avc1") | (EsCategory::Video, b"H264") => {
            "H264 - MPEG-4 AVC (part 10)"
        }
        (EsCategory::Video, b"hevc") | (EsCategory::Video, b"hvc1") | (EsCategory::Video, b"hev1") => {
            "MPEG-H Part2/HEVC (H.265)"
        }
        (EsCategory::Video, b"av01") => "AOMedia's AV1 Video",
        (EsCategory::Video, b"VP90") | (EsCategory::Video, b"vp09") => "Google VP9 Video",
        (EsCategory::Video, b"VP80") | (EsCategory::Video, b"vp08") => "Google VP8 Video",
        (EsCategory::Video, b"mp4v") => "MPEG-4 Video",
        (EsCategory::Video, b"mpgv") => "MPEG-1/2 Video",
        (EsCategory::Audio, b"mp4a") => "MPEG AAC Audio",
        (EsCategory::Audio, b"mpga") => "MPEG Audio layer 1/2",
        (EsCategory::Audio, b"mp3 ") => "MPEG Audio layer 3",
        (EsCategory::Audio, b"a52 ") | (EsCategory::Audio, b"ac-3") => "A52 Audio (aka AC3)",
        (EsCategory::Audio, b"eac3") => "A/52 B Audio (aka E-AC3)",
        (EsCategory::Audio, b"dts ") => "DTS Audio",
        (EsCategory::Audio, b"Opus") => "Opus Audio",
        (EsCategory::Audio, b"vorb") => "Vorbis Audio",
        (EsCategory::Audio, b"flac") => "FLAC (Free Lossless Audio Codec)",
        (EsCategory::Audio, b"alac") => "Apple Lossless Audio Codec",
        (EsCategory::Audio, b"s16l") => "PCM S16 LE",
        (EsCategory::Audio, b"f32l") => "32 bits float LE",
        (EsCategory::Spu, b"subt") => "Text subtitles with various tags",
        (EsCategory::Spu, b"tx3g") => "3GPP Timed Text",
        (EsCategory::Spu, b"ssa ") => "SubStation Alpha subtitles",
        (EsCategory::Spu, b"ass ") => "Advanced SubStation Alpha subtitles",
        (EsCategory::Spu, b"spu ") => "DVD Subtitles",
        (EsCategory::Spu, b"dvbs") => "DVB Subtitles",
        (EsCategory::Spu, b"webv") => "WebVTT subtitles",
        _ => "",
    }
}

/// Representation of a video output thread (`vout_thread_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoutThread {
    pub id: u64,
    pub name: String,
}

/// Track metadata (`VLCTrackMetaData`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackMetaData {
    pub es_id: String,
    pub name: String,
    pub codec: VlcFourcc,
    pub selected: bool,
}

/// Player controller state mirrored from `VLCPlayerController`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerControllerState {
    pub id: u64,
    pub has_current_media: bool,
    pub active_video_playback: bool,
    pub audio_delay: VlcTick,
    pub subtitles_delay: VlcTick,
    pub main_video_output_thread: Option<VoutThread>,
}

impl Default for PlayerControllerState {
    fn default() -> Self {
        Self {
            id: 1,
            has_current_media: false,
            active_video_playback: false,
            audio_delay: 0,
            subtitles_delay: 0,
            main_video_output_thread: None,
        }
    }
}

/// Layout unit constants mirroring `VLCUIUnits`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VlcUiUnits {
    pub medium_spacing: f64,
    pub large_spacing: f64,
    pub playback_settings_popover_control_column_width: f64,
}

impl Default for VlcUiUnits {
    fn default() -> Self {
        Self {
            medium_spacing: 8.0,
            large_spacing: 16.0,
            playback_settings_popover_control_column_width: 220.0,
        }
    }
}

/// 2D rectangle (`NSRect`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// 2D size (`NSSize`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

/// Preferred edge for popover attachment (`NSRectEdge`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum RectEdge {
    MinX,
    MinY,
    MaxX,
    MaxY,
}

/// Object associated with an `NSMenuItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum RepresentedObject {
    #[default]
    None,
    Track(TrackMetaData),
    Tag(i64),
    Label(String),
}

/// Menu item (`NSMenuItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub title: String,
    pub subtitle: Option<String>,
    pub action: Option<String>,
    pub key_equivalent: String,
    pub represented_object: RepresentedObject,
}

/// Pop-up button (`NSPopUpButton`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopUpButton {
    pub target_controller_id: u64,
    pub action: String,
    pub accessibility_label: String,
    pub pulls_down: bool,
    pub items: Vec<MenuItem>,
}

/// Adjustment control (`VLCPlaybackAdjustmentControl`) used for audio/subtitle delays.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackAdjustmentControl {
    pub label: String,
    pub unit: String,
    pub reset_label: String,
    pub limit: f64,
    pub fraction_digits: usize,
    pub increment: f64,
    pub value_ms: f64,
    pub enabled: bool,
    pub preserving_edit: bool,
}

impl PlaybackAdjustmentControl {
    /// Updates the control display value, enabled state, and edit-preservation flag.
    pub fn update_value(&mut self, value_ms: f64, enabled: bool, preserving_edit: bool) {
        self.value_ms = value_ms;
        self.enabled = enabled;
        self.preserving_edit = preserving_edit;
    }

    /// Computes the rounded `VlcTick` passed to `apply_delay` when the control value changes.
    pub fn tick_for_value(value_ms: f64) -> VlcTick {
        vlc_tick_from_ms_f64(value_ms)
    }
}

/// Horizontal placement within an `NSGridView` column (`NSGridCellPlacement`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum GridCellPlacement {
    Leading,
    Trailing,
    Center,
    Fill,
}

/// Column configuration in `NSGridView`.
#[derive(Debug, Clone, PartialEq)]
pub struct GridColumn {
    pub x_placement: GridCellPlacement,
    pub width: Option<f64>,
}

/// Stack layout orientation (`NSUserInterfaceLayoutOrientation`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum LayoutOrientation {
    Horizontal,
    Vertical,
}

/// Auto Layout constraint attribute (`NSLayoutAttribute`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum LayoutAttribute {
    Leading,
    Trailing,
    Top,
    Bottom,
    Width,
}

/// Simplified Auto Layout constraint (`NSLayoutConstraint`).
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub item: String,
    pub attribute: LayoutAttribute,
    pub target: String,
    pub target_attribute: LayoutAttribute,
    pub constant: f64,
}

/// Grid layout view (`NSGridView`).
#[derive(Debug, Clone, PartialEq)]
pub struct GridView {
    pub columns: Vec<GridColumn>,
    pub rows: Vec<Vec<ViewElement>>,
    pub fitting_size: Size,
}

/// Stack layout view (`NSStackView`).
#[derive(Debug, Clone, PartialEq)]
pub struct StackView {
    pub orientation: LayoutOrientation,
    pub spacing: f64,
    pub views: Vec<ViewElement>,
    pub constraints: Vec<LayoutConstraint>,
    pub fitting_size: Size,
}

/// View tree node used to construct popover layouts without AppKit FFI.
#[derive(Debug, Clone, PartialEq)]
pub enum ViewElement {
    Label {
        text: String,
    },
    PopUp(PopUpButton),
    Button {
        title: String,
        action: String,
        translates_autoresizing_mask_into_constraints: bool,
    },
    DelayControl,
    Custom {
        kind: String,
        fitting_size: Size,
    },
    Separator,
    Grid(GridView),
    Stack(StackView),
    Container {
        id: String,
        translates_autoresizing_mask_into_constraints: bool,
        subviews: Vec<ViewElement>,
        constraints: Vec<LayoutConstraint>,
        fitting_size: Size,
    },
}

impl ViewElement {
    /// Returns the estimated `fittingSize` of this view element.
    pub fn fitting_size(&self) -> Size {
        match self {
            Self::Label { text } => Size {
                width: (text.chars().count() as f64) * 7.0,
                height: 17.0,
            },
            Self::PopUp(_) => Size {
                width: 140.0,
                height: 24.0,
            },
            Self::Button { title, .. } => Size {
                width: ((title.chars().count() as f64) * 7.5).max(60.0),
                height: 24.0,
            },
            Self::DelayControl => Size {
                width: 200.0,
                height: 24.0,
            },
            Self::Custom { fitting_size, .. } => *fitting_size,
            Self::Separator => Size {
                width: 200.0,
                height: 1.0,
            },
            Self::Grid(grid) => grid.fitting_size,
            Self::Stack(stack) => stack.fitting_size,
            Self::Container { fitting_size, .. } => *fitting_size,
        }
    }
}

/// Window metadata associated with an anchor `NSView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorWindow {
    pub is_video_window: bool,
    pub vout_thread: Option<VoutThread>,
}

/// Anchor view (`NSView`) relative to which the popover is shown.
#[derive(Debug, Clone, PartialEq)]
pub struct AnchorView {
    pub id: u64,
    pub bounds: Rect,
    pub is_flipped: bool,
    pub window: Option<AnchorWindow>,
}

/// Popover presentation state (`NSPopover`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Popover {
    pub shown: bool,
    pub content_view_controller_id: Option<u64>,
    pub content_size: Size,
    pub shown_rect: Option<Rect>,
    pub shown_anchor_id: Option<u64>,
    pub preferred_edge: Option<RectEdge>,
}

impl Popover {
    /// Presents the popover relative to `anchor_bounds` on `anchor_id`.
    pub fn show_relative_to_rect(
        &mut self,
        anchor_bounds: Rect,
        anchor_id: u64,
        preferred_edge: RectEdge,
        controller_id: u64,
    ) {
        self.shown = true;
        self.content_view_controller_id = Some(controller_id);
        self.shown_rect = Some(anchor_bounds);
        self.shown_anchor_id = Some(anchor_id);
        self.preferred_edge = Some(preferred_edge);
    }
}

/// Pure-Rust port of `VLCPlaybackSettingsPopoverController`.
#[derive(Debug, Clone)]
pub struct VlcPlaybackSettingsPopoverController {
    pub controller_id: u64,
    pub player_controller: PlayerControllerState,
    pub delay_category: EsCategory,
    pub notifications: Vec<NotificationObserver>,
    pub delay_control: Option<PlaybackAdjustmentControl>,
    pub view: Option<ViewElement>,
    pub popover: Option<Weak<RefCell<Popover>>>,
    pub anchor: Option<Weak<RefCell<AnchorView>>>,
    pub ui_units: VlcUiUnits,
    /// Mirrors `@available(macOS 14.4, *)` menu item subtitle support.
    pub supports_menu_item_subtitle: bool,
}

impl VlcPlaybackSettingsPopoverController {
    /// Creates a new controller (`initWithPlayerController:`) with `delayCategory == UNKNOWN_ES`.
    pub fn new(controller_id: u64, player_controller: PlayerControllerState) -> Self {
        Self::with_delay_category(controller_id, player_controller, EsCategory::Unknown)
    }

    /// Creates a new controller for a specific subclass `delayCategory` (e.g. `Audio` or `Spu`).
    pub fn with_delay_category(
        controller_id: u64,
        player_controller: PlayerControllerState,
        delay_category: EsCategory,
    ) -> Self {
        let notifications = build_player_notifications(delay_category, player_controller.id);
        Self {
            controller_id,
            player_controller,
            delay_category,
            notifications,
            delay_control: None,
            view: None,
            popover: None,
            anchor: None,
            ui_units: VlcUiUnits::default(),
            supports_menu_item_subtitle: true,
        }
    }

    /// Returns the delay category (`-delayCategory`), defaulting to `EsCategory::Unknown`.
    pub const fn delay_category(&self) -> EsCategory {
        self.delay_category
    }

    /// Creates a configured pop-up button (`-popUpWithLabel:action:`).
    pub fn pop_up_with_label(&self, label: &str, action: &str) -> PopUpButton {
        PopUpButton {
            target_controller_id: self.controller_id,
            action: action.to_string(),
            accessibility_label: label.to_string(),
            pulls_down: false,
            items: Vec::new(),
        }
    }

    /// Appends an item to a pop-up menu (`-addItemToPopUp:title:representedObject:`).
    pub fn add_item_to_pop_up<'a>(
        &self,
        popup: &'a mut PopUpButton,
        title: &str,
        represented_object: RepresentedObject,
    ) -> &'a mut MenuItem {
        popup.items.push(MenuItem {
            title: title.to_string(),
            subtitle: None,
            action: None,
            key_equivalent: String::new(),
            represented_object,
        });
        let idx = popup.items.len() - 1;
        &mut popup.items[idx]
    }

    /// Appends a media track entry to a pop-up menu (`-addTrack:category:toPopUp:`),
    /// attaching the codec description as a subtitle (macOS 14.4+) or parenthesized title suffix.
    pub fn add_track<'a>(
        &self,
        track: TrackMetaData,
        category: EsCategory,
        popup: &'a mut PopUpButton,
    ) -> &'a mut MenuItem {
        let track_name = track.name.clone();
        let codec_fourcc = track.codec;
        let item = self.add_item_to_pop_up(
            popup,
            &track_name,
            RepresentedObject::Track(track),
        );
        let codec = vlc_fourcc_get_description(category, codec_fourcc);
        if !codec.is_empty() {
            if self.supports_menu_item_subtitle {
                item.subtitle = Some(codec.to_string());
            } else {
                item.title = format!("{track_name} ({codec})");
            }
        }
        item
    }

    /// Initializes and returns the delay adjustment control (`-delayControlWithLabel:resetLabel:`).
    pub fn delay_control_with_label(
        &mut self,
        label: &str,
        reset_label: &str,
    ) -> &PlaybackAdjustmentControl {
        let control = PlaybackAdjustmentControl {
            label: label.to_string(),
            unit: "ms".to_string(),
            reset_label: reset_label.to_string(),
            limit: playback_delay_limit_ms(),
            fraction_digits: PLAYBACK_DELAY_FRACTION_DIGITS,
            increment: PLAYBACK_DELAY_STEP_MILLISECONDS,
            value_ms: 0.0,
            enabled: false,
            preserving_edit: true,
        };
        self.delay_control = Some(control);
        self.delay_control.as_ref().expect("just inserted")
    }

    /// Handles a user edit from the delay control, converting ms to `VlcTick` via `llround`
    /// and forwarding to `apply_delay`.
    pub fn handle_delay_control_change(&mut self, value_ms: f64) {
        let delay = PlaybackAdjustmentControl::tick_for_value(value_ms);
        self.apply_delay(delay);
    }

    /// Applies a new delay in ticks to the player controller if it changed (`-applyDelay:`).
    pub fn apply_delay(&mut self, delay: VlcTick) {
        if self.delay_category() == EsCategory::Audio {
            if delay != self.player_controller.audio_delay {
                self.player_controller.audio_delay = delay;
            }
        } else if delay != self.player_controller.subtitles_delay {
            self.player_controller.subtitles_delay = delay;
        }
    }

    /// Builds the 2-column grid layout with an optional separator + footer button (`-setUpRows:footerButton:`).
    pub fn set_up_rows(
        &mut self,
        rows: Vec<Vec<ViewElement>>,
        footer_button: Option<ViewElement>,
    ) -> VlcResult<GridView> {
        let control_width = self.ui_units.playback_settings_popover_control_column_width;
        let columns = vec![
            GridColumn {
                x_placement: GridCellPlacement::Trailing,
                width: None,
            },
            GridColumn {
                x_placement: GridCellPlacement::Fill,
                width: Some(control_width),
            },
        ];

        let max_label_w = rows
            .iter()
            .filter_map(|r| r.first())
            .map(|v| v.fitting_size().width)
            .fold(0.0_f64, f64::max);
        let total_row_h: f64 = rows
            .iter()
            .map(|r| {
                r.iter()
                    .map(|v| v.fitting_size().height)
                    .fold(0.0_f64, f64::max)
            })
            .sum();
        let grid_size = Size {
            width: max_label_w + control_width,
            height: total_row_h,
        };

        let grid = GridView {
            columns,
            rows,
            fitting_size: grid_size,
        };

        let content = if let Some(mut button) = footer_button {
            let btn_size = button.fitting_size();
            if let ViewElement::Button {
                translates_autoresizing_mask_into_constraints,
                ..
            } = &mut button
            {
                *translates_autoresizing_mask_into_constraints = false;
            }

            let footer = ViewElement::Container {
                id: "footer".to_string(),
                translates_autoresizing_mask_into_constraints: true,
                subviews: vec![button],
                constraints: Vec::new(),
                fitting_size: Size {
                    width: grid_size.width,
                    height: btn_size.height,
                },
            };

            let stack_constraints = vec![
                LayoutConstraint {
                    item: "separator".to_string(),
                    attribute: LayoutAttribute::Width,
                    target: "grid".to_string(),
                    target_attribute: LayoutAttribute::Width,
                    constant: 0.0,
                },
                LayoutConstraint {
                    item: "footer".to_string(),
                    attribute: LayoutAttribute::Width,
                    target: "grid".to_string(),
                    target_attribute: LayoutAttribute::Width,
                    constant: 0.0,
                },
                LayoutConstraint {
                    item: "footerButton".to_string(),
                    attribute: LayoutAttribute::Trailing,
                    target: "footer".to_string(),
                    target_attribute: LayoutAttribute::Trailing,
                    constant: 0.0,
                },
                LayoutConstraint {
                    item: "footerButton".to_string(),
                    attribute: LayoutAttribute::Top,
                    target: "footer".to_string(),
                    target_attribute: LayoutAttribute::Top,
                    constant: 0.0,
                },
                LayoutConstraint {
                    item: "footerButton".to_string(),
                    attribute: LayoutAttribute::Bottom,
                    target: "footer".to_string(),
                    target_attribute: LayoutAttribute::Bottom,
                    constant: 0.0,
                },
            ];

            let spacing = self.ui_units.medium_spacing;
            let stack_size = Size {
                width: grid_size.width,
                height: grid_size.height + 1.0 + btn_size.height + spacing * 2.0,
            };

            ViewElement::Stack(StackView {
                orientation: LayoutOrientation::Vertical,
                spacing,
                views: vec![
                    ViewElement::Grid(grid.clone()),
                    ViewElement::Separator,
                    footer,
                ],
                constraints: stack_constraints,
                fitting_size: stack_size,
            })
        } else {
            ViewElement::Grid(grid.clone())
        };

        self.install_popover_content(content);
        Ok(grid)
    }

    /// Wraps `content` inside the controller's root view with `largeSpacing` edge insets (`-installPopoverContent:`).
    pub fn install_popover_content(&mut self, content: ViewElement) {
        let content_size = content.fitting_size();
        let inset = self.ui_units.large_spacing;
        let constraints = vec![
            LayoutConstraint {
                item: "content".to_string(),
                attribute: LayoutAttribute::Leading,
                target: "rootView".to_string(),
                target_attribute: LayoutAttribute::Leading,
                constant: inset,
            },
            LayoutConstraint {
                item: "content".to_string(),
                attribute: LayoutAttribute::Trailing,
                target: "rootView".to_string(),
                target_attribute: LayoutAttribute::Trailing,
                constant: -inset,
            },
            LayoutConstraint {
                item: "content".to_string(),
                attribute: LayoutAttribute::Top,
                target: "rootView".to_string(),
                target_attribute: LayoutAttribute::Top,
                constant: inset,
            },
            LayoutConstraint {
                item: "content".to_string(),
                attribute: LayoutAttribute::Bottom,
                target: "rootView".to_string(),
                target_attribute: LayoutAttribute::Bottom,
                constant: -inset,
            },
        ];

        self.view = Some(ViewElement::Container {
            id: "rootView".to_string(),
            translates_autoresizing_mask_into_constraints: true,
            subviews: vec![content],
            constraints,
            fitting_size: Size {
                width: content_size.width + inset * 2.0,
                height: content_size.height + inset * 2.0,
            },
        });
    }

    /// Stores weak references to `popover` and `anchor`, then refreshes state (`-prepareForPopover:relativeToView:`).
    pub fn prepare_for_popover(
        &mut self,
        popover: &Rc<RefCell<Popover>>,
        anchor: &Rc<RefCell<AnchorView>>,
    ) {
        self.popover = Some(Rc::downgrade(popover));
        self.anchor = Some(Rc::downgrade(anchor));
        self.refresh();
    }

    /// Prepares and displays `popover` relative to `anchor` (`-showPopover:relativeToView:`).
    pub fn show_popover(
        &mut self,
        popover: &Rc<RefCell<Popover>>,
        anchor: &Rc<RefCell<AnchorView>>,
    ) {
        let content_size = self
            .view
            .as_ref()
            .map(ViewElement::fitting_size)
            .unwrap_or_default();
        self.prepare_for_popover(popover, anchor);

        let (anchor_bounds, anchor_id, edge) = {
            let a = anchor.borrow();
            let edge = if a.is_flipped {
                RectEdge::MinY
            } else {
                RectEdge::MaxY
            };
            (a.bounds, a.id, edge)
        };

        let mut p = popover.borrow_mut();
        p.content_size = content_size;
        p.show_relative_to_rect(anchor_bounds, anchor_id, edge, self.controller_id);
    }

    /// Handles playback notifications by refreshing when the popover is visible (`-playbackChanged:`).
    pub fn playback_changed(&mut self, _notification: Option<PlayerNotificationName>) {
        if self.is_popover_visible() {
            self.refresh();
        }
    }

    /// Returns `true` if `popover` is currently shown and owned by this controller (`-isPopoverVisible`).
    pub fn is_popover_visible(&self) -> bool {
        let Some(weak_popover) = &self.popover else {
            return false;
        };
        let Some(popover_rc) = weak_popover.upgrade() else {
            return false;
        };
        let p = popover_rc.borrow();
        p.shown && p.content_view_controller_id == Some(self.controller_id)
    }

    /// Resolves the active video output thread from the anchor's `VLCVideoWindowCommon`
    /// or falls back to `playerController.mainVideoOutputThread` (`-videoOutput`).
    pub fn video_output(&self) -> Option<VoutThread> {
        if let Some(weak_anchor) = &self.anchor {
            if let Some(anchor_rc) = weak_anchor.upgrade() {
                let anchor = anchor_rc.borrow();
                if let Some(window) = &anchor.window {
                    if window.is_video_window {
                        if let Some(vout) = &window.vout_thread {
                            return Some(vout.clone());
                        }
                    }
                }
            }
        }
        self.player_controller.main_video_output_thread.clone()
    }

    /// Refreshes popover controls (`-refresh`).
    pub fn refresh(&mut self) {
        self.delay_changed(None);
    }

    /// Synchronizes the delay control from the player controller (`-delayChanged:`).
    /// When `notification` is `None`, `preserving_edit` is `true`.
    pub fn delay_changed(&mut self, notification: Option<PlayerNotificationName>) {
        let audio = self.delay_category() == EsCategory::Audio;
        let delay = if audio {
            self.player_controller.audio_delay
        } else {
            self.player_controller.subtitles_delay
        };
        let enabled = self.player_controller.has_current_media
            && (audio || self.player_controller.active_video_playback);
        let value_ms = ms_f64_from_vlc_tick(delay);
        let preserving_edit = notification.is_none();

        if let Some(control) = &mut self.delay_control {
            control.update_value(value_ms, enabled, preserving_edit);
        }
    }

    /// Dispatches a player notification to the registered handler if this controller observes it.
    pub fn dispatch_notification(&mut self, name: PlayerNotificationName) {
        let selector = self
            .notifications
            .iter()
            .find(|obs| obs.name == name && obs.object_id == self.player_controller.id)
            .map(|obs| obs.selector);

        match selector {
            Some(ObserverSelector::PlaybackChanged) => self.playback_changed(Some(name)),
            Some(ObserverSelector::DelayChanged) => self.delay_changed(Some(name)),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_notification_registration_by_category() {
        let unknown_obs = build_player_notifications(EsCategory::Unknown, 7);
        assert_eq!(unknown_obs.len(), 5);
        assert!(unknown_obs
            .iter()
            .any(|o| o.name == PlayerNotificationName::ListOfVideoOutputThreadsChanged));
        assert!(!unknown_obs
            .iter()
            .any(|o| o.selector == ObserverSelector::DelayChanged));

        let audio_obs = build_player_notifications(EsCategory::Audio, 7);
        assert_eq!(audio_obs.len(), 6);
        assert!(audio_obs
            .iter()
            .any(|o| o.name == PlayerNotificationName::AudioOutputDeviceChanged));
        assert!(audio_obs.iter().any(|o| {
            o.name == PlayerNotificationName::AudioDelayChanged
                && o.selector == ObserverSelector::DelayChanged
        }));

        let spu_obs = build_player_notifications(EsCategory::Spu, 7);
        assert_eq!(spu_obs.len(), 6);
        assert!(spu_obs.iter().any(|o| {
            o.name == PlayerNotificationName::SubtitlesDelayChanged
                && o.selector == ObserverSelector::DelayChanged
        }));
    }

    #[test]
    fn test_delay_control_conversions_and_apply() {
        let player = PlayerControllerState {
            id: 42,
            has_current_media: true,
            active_video_playback: false,
            audio_delay: vlc_tick_from_ms(150),
            subtitles_delay: vlc_tick_from_ms(-200),
            main_video_output_thread: None,
        };

        let mut audio_ctrl =
            VlcPlaybackSettingsPopoverController::with_delay_category(1, player.clone(), EsCategory::Audio);
        let cfg = audio_ctrl.delay_control_with_label("Audio delay", "Reset");
        assert_eq!(cfg.increment, PLAYBACK_DELAY_STEP_MILLISECONDS);
        assert_eq!(cfg.fraction_digits, PLAYBACK_DELAY_FRACTION_DIGITS);
        assert_eq!(cfg.unit, "ms");

        audio_ctrl.refresh();
        let dc = audio_ctrl.delay_control.as_ref().unwrap();
        assert!((dc.value_ms - 150.0).abs() < 1e-9);
        assert!(dc.enabled);
        assert!(dc.preserving_edit);

        audio_ctrl.handle_delay_control_change(250.4);
        assert_eq!(audio_ctrl.player_controller.audio_delay, vlc_tick_from_ms(250) + 400);

        // Subtitle controller requires active_video_playback to be enabled.
        let mut sub_ctrl =
            VlcPlaybackSettingsPopoverController::with_delay_category(2, player, EsCategory::Spu);
        sub_ctrl.delay_control_with_label("Subtitle delay", "Reset");
        sub_ctrl.delay_changed(Some(PlayerNotificationName::SubtitlesDelayChanged));
        let sdc = sub_ctrl.delay_control.as_ref().unwrap();
        assert!(!sdc.enabled);
        assert!(!sdc.preserving_edit);
        assert!((sdc.value_ms + 200.0).abs() < 1e-9);
    }

    #[test]
    fn test_add_track_formatting_with_and_without_subtitle_support() {
        let mut ctrl = VlcPlaybackSettingsPopoverController::new(10, PlayerControllerState::default());
        let mut popup = ctrl.pop_up_with_label("Audio Track", "selectAudioTrack:");
        let track = TrackMetaData {
            es_id: "aud/1".to_string(),
            name: "English".to_string(),
            codec: VlcFourcc::from_bytes(*b"mp4a"),
            selected: true,
        };

        ctrl.supports_menu_item_subtitle = true;
        let item_modern = ctrl.add_track(track.clone(), EsCategory::Audio, &mut popup);
        assert_eq!(item_modern.title, "English");
        assert_eq!(item_modern.subtitle.as_deref(), Some("MPEG AAC Audio"));

        ctrl.supports_menu_item_subtitle = false;
        let item_legacy = ctrl.add_track(track, EsCategory::Audio, &mut popup);
        assert_eq!(item_legacy.title, "English (MPEG AAC Audio)");
        assert_eq!(item_legacy.subtitle, None);
    }

    #[test]
    fn test_popover_show_visibility_and_video_output_resolution() {
        let main_vout = VoutThread {
            id: 100,
            name: "main_vout".to_string(),
        };
        let win_vout = VoutThread {
            id: 200,
            name: "window_vout".to_string(),
        };
        let player = PlayerControllerState {
            id: 5,
            has_current_media: true,
            active_video_playback: true,
            audio_delay: 0,
            subtitles_delay: 0,
            main_video_output_thread: Some(main_vout.clone()),
        };

        let mut ctrl =
            VlcPlaybackSettingsPopoverController::with_delay_category(99, player, EsCategory::Audio);
        ctrl.delay_control_with_label("Delay", "Reset");
        ctrl.set_up_rows(
            vec![vec![
                ViewElement::Label {
                    text: "Delay:".to_string(),
                },
                ViewElement::DelayControl,
            ]],
            Some(ViewElement::Button {
                title: "Reset".to_string(),
                action: "reset:".to_string(),
                translates_autoresizing_mask_into_constraints: true,
            }),
        )
        .unwrap();

        let popover = Rc::new(RefCell::new(Popover::default()));
        let anchor = Rc::new(RefCell::new(AnchorView {
            id: 3,
            bounds: Rect {
                x: 0.0,
                y: 0.0,
                width: 32.0,
                height: 24.0,
            },
            is_flipped: true,
            window: Some(AnchorWindow {
                is_video_window: true,
                vout_thread: Some(win_vout.clone()),
            }),
        }));

        assert!(!ctrl.is_popover_visible());
        ctrl.show_popover(&popover, &anchor);
        assert!(ctrl.is_popover_visible());
        assert_eq!(popover.borrow().preferred_edge, Some(RectEdge::MinY));
        assert_eq!(ctrl.video_output(), Some(win_vout));

        // Dropping window vout falls back to playerController.mainVideoOutputThread.
        anchor.borrow_mut().window = None;
        assert_eq!(ctrl.video_output(), Some(main_vout));

        // Notification triggers refresh when visible.
        ctrl.player_controller.audio_delay = vlc_tick_from_ms(300);
        ctrl.dispatch_notification(PlayerNotificationName::StateChanged);
        assert!((ctrl.delay_control.as_ref().unwrap().value_ms - 300.0).abs() < 1e-9);
    }
}
