//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/windows/controlsbar/VLCMainWindowControlsBar.m`
//! (and its paired interface in `VLCMainWindowControlsBar.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/windows/controlsbar/VLCMainWindowControlsBar.m`
//! - Copyright (C) 2012-2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later terms.
//!
//! Holds all specific outlets, actions, notification handlers, KVO appearance
//! updates, and playback control state transitions for the macOS main window
//! controls bar.

use crate::prelude::*;

/// Maximum volume multiplier defined in `VLCPlayerController.m` (`VLCVolumeMaximum = 2.`).
pub const VLC_VOLUME_MAXIMUM: f64 = 2.0;

/// Default corner radius defined in `VLCUIUnits.m` (`VLCUIUnits.cornerRadius = 4.`).
pub const VLC_UI_CORNER_RADIUS: f64 = 4.0;

/// Default border thickness defined in `VLCUIUnits.m` (`VLCUIUnits.borderThickness = 1.`).
pub const VLC_UI_BORDER_THICKNESS: f64 = 1.0;

/// Bold system font size used for the playing item title (`[NSFont boldSystemFontOfSize:12.]`).
pub const DISPLAY_TITLE_FONT_SIZE: f64 = 12.0;

/// Separator placed between the track title and artist in the display field (`@" · "`).
pub const DISPLAY_TITLE_ARTIST_SEPARATOR: &str = " · ";

/// Notification name emitted when the player's current media item changes.
pub const VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED: &str = "VLCPlayerCurrentMediaItemChanged";

/// Notification name emitted when the player's playback state changes.
pub const VLC_PLAYER_STATE_CHANGED: &str = "VLCPlayerStateChanged";

/// AppKit KVO key path observed on `NSApplication.sharedApplication`.
pub const KVO_EFFECTIVE_APPEARANCE: &str = "effectiveAppearance";

/// SF Symbol names used on macOS 11.0+.
pub const SYMBOL_SPEAKER_MINUS_FILL: &str = "speaker.minus.fill";
pub const SYMBOL_STOP_FILL: &str = "stop.fill";
pub const SYMBOL_SPEAKER_PLUS_FILL: &str = "speaker.plus.fill";

/// Legacy template/asset image identifiers used on macOS < 11.0.
pub const IMG_VOLUME_OFF_TEMPLATE: &str = "VLCVolumeOffTemplateImage";
pub const IMG_STOP: &str = "VLCStopImage";
pub const IMG_STOP_PRESSED: &str = "VLCStopPressedImage";
pub const IMG_VOLUME_ON_TEMPLATE: &str = "VLCVolumeOnTemplateImage";

/// Localized UI strings used by `VLCMainWindowControlsBar`.
pub const TOOLTIP_STOP: &str = "Stop";
pub const TOOLTIP_FULL_VOLUME: &str = "Full Volume";
pub const TOOLTIP_MARK_FAVORITE: &str = "Mark as Favorite";
pub const TOOLTIP_UNMARK_FAVORITE: &str = "Unmark as Favorite";
pub const ACCESSIBILITY_MUTE: &str = "Mute";
pub const ACCESSIBILITY_VOLUME_UP: &str = "Volume up";

/// View identifier for the video-view overlay managed by `thumbnailTrackingView`.
pub const OPEN_MAIN_VIDEO_VIEW_BUTTON_OVERLAY_ID: &str = "openMainVideoViewButtonOverlay";

/// Mirrors `enum vlc_player_state` from `include/vlc_player.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Semantic macOS operating system version used for `@available(...)` gating.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct MacOsVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl MacOsVersion {
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self { major, minor, patch }
    }

    pub const fn at_least(self, major: u16, minor: u16) -> bool {
        if self.major != major {
            self.major > major
        } else {
            self.minor >= minor
        }
    }
}

impl Default for MacOsVersion {
    fn default() -> Self {
        Self::new(14, 0, 0)
    }
}

/// Mirrors AppKit `NSControlStateValue`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlStateValue {
    #[default]
    Off = 0,
    On = 1,
    Mixed = -1,
}

/// Mirrors `NSTextAlignment` values used by the time fields.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TextAlignment {
    #[default]
    Natural,
    Left,
    Center,
    Right,
}

/// Subtle border color variants from `NSColor+VLCAdditions`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SubtleBorderColor {
    #[default]
    VlcSubtleBorderColor,
    VlcDarkSubtleBorderColor,
    VlcLightSubtleBorderColor,
}

/// Image specification mirroring SF Symbol vs. named template image selection.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ImageSpec {
    SystemSymbol {
        name: &'static str,
        accessibility_description: &'static str,
    },
    NamedAsset(&'static str),
}

/// Identifies which control originated an action such as `volumeAction:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ControlId {
    StopButton,
    PrevButton,
    NextButton,
    VolumeUpButton,
    VolumeSlider,
    MuteVolumeButton,
    FavoriteButton,
    ArtworkButton,
}

/// Styled run within an `AttributedDisplayString`.
#[derive(Debug, Clone, PartialEq)]
pub struct StyledTextRun {
    pub text: String,
    pub bold: bool,
    pub font_size: Option<f64>,
}

/// Pure-Rust representation of `NSAttributedString` / `NSMutableAttributedString`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AttributedDisplayString {
    pub runs: Vec<StyledTextRun>,
}

impl AttributedDisplayString {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn append_run(&mut self, text: impl Into<String>, bold: bool, font_size: Option<f64>) {
        self.runs.push(StyledTextRun {
            text: text.into(),
            bold,
            font_size,
        });
    }

    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for run in &self.runs {
            out.push_str(&run.text);
        }
        out
    }
}

/// Outlet state for an `NSButton`.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonOutlet {
    pub enabled: bool,
    pub hidden: bool,
    pub state: ControlStateValue,
    pub tool_tip: Option<String>,
    pub accessibility_label: Option<String>,
    pub image: Option<ImageSpec>,
    pub alternate_image: Option<ImageSpec>,
}

impl Default for ButtonOutlet {
    fn default() -> Self {
        Self {
            enabled: true,
            hidden: false,
            state: ControlStateValue::Off,
            tool_tip: None,
            accessibility_label: None,
            image: None,
            alternate_image: None,
        }
    }
}

/// Outlet state for a `VLCTimeField`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TimeFieldOutlet {
    pub alignment: TextAlignment,
}

/// Outlet state for the playing item display `NSTextField`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DisplayFieldOutlet {
    pub attributed_string_value: AttributedDisplayString,
}

/// Outlet state for macOS 26+ `NSGlassEffectView`.
#[derive(Debug, Clone, PartialEq)]
pub struct GlassEffectViewState {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub fills_superview: bool,
    pub corner_radius: f64,
    pub wraps_drop_view: bool,
}

/// Outlet state for `VLCBottomBarView`.
#[derive(Debug, Clone, PartialEq)]
pub struct BottomBarViewOutlet {
    pub draw_border: bool,
    pub clips_to_bounds: bool,
    pub glass_effect_view: Option<GlassEffectViewState>,
}

impl Default for BottomBarViewOutlet {
    fn default() -> Self {
        Self {
            draw_border: true,
            clips_to_bounds: true,
            glass_effect_view: None,
        }
    }
}

/// Outlet state for `NSVisualEffectView` and its backing `CALayer`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VisualEffectViewOutlet {
    pub wants_layer: bool,
    pub corner_radius: f64,
    pub masks_to_bounds: bool,
    pub border_width: f64,
    pub border_color: Option<SubtleBorderColor>,
}

/// Outlet state for `VLCTrackingView`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackingViewOutlet {
    pub view_to_hide: Option<String>,
}

/// Snapshot of `VLCInputItem`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItem {
    pub name: String,
    pub artist: String,
}

/// Snapshot/model of `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaLibraryMediaItem {
    pub title: String,
    pub favorited: bool,
    pub toggle_should_fail: bool,
}

impl MediaLibraryMediaItem {
    /// Mirrors `-[VLCMediaLibraryMediaItem toggleFavorite]`, returning `Ok(())` (`VLC_SUCCESS`)
    /// or `Err(VlcError::Generic(...))` if the library update fails.
    pub fn toggle_favorite(&mut self) -> VlcResult<()> {
        if self.toggle_should_fail {
            return Err(VlcError::Generic(
                "failed to toggle media library favorite state".to_string(),
            ));
        }
        self.favorited = !self.favorited;
        Ok(())
    }
}

/// Snapshot/model of `VLCPlayerController` properties used by `VLCMainWindowControlsBar`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerController {
    pub player_state: VlcPlayerState,
    pub mute: bool,
    pub seekable: bool,
    pub volume: f64,
    pub current_media: Option<InputItem>,
    pub current_media_library_item: Option<MediaLibraryMediaItem>,
}

impl Default for PlayerController {
    fn default() -> Self {
        Self {
            player_state: VlcPlayerState::Stopped,
            mute: false,
            seekable: false,
            volume: 1.0,
            current_media: None,
            current_media_library_item: None,
        }
    }
}

impl PlayerController {
    pub fn set_volume(&mut self, volume: f64) {
        self.volume = volume.clamp(0.0, VLC_VOLUME_MAXIMUM);
    }
}

/// Snapshot/model of `VLCPlayQueueController` state used by `VLCMainWindowControlsBar`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayQueueController {
    pub has_previous_play_queue_item: bool,
    pub has_next_play_queue_item: bool,
}

/// Registered notification or KVO observer recorded by `VLCMainWindowControlsBar`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisteredObserver {
    Notification {
        name: &'static str,
        selector: &'static str,
    },
    KeyValueObserver {
        key_path: &'static str,
    },
}

/// Events emitted to superclass / controller collaborators.
#[derive(Debug, Clone, PartialEq)]
pub enum ControlsBarAction {
    SuperAwakeFromNib,
    StopPlayback,
    PlayPreviousItem,
    PlayNextItem,
    SetVolume(f64),
    SuperVolumeAction(ControlId),
    EnableVideoPlaybackAppearance,
    SuperUpdateVolumeSlider,
    SuperUpdateCurrentItemDisplayControls,
}

/// Pure-Rust port of `VLCMainWindowControlsBar`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMainWindowControlsBar {
    pub stop_button: ButtonOutlet,
    pub prev_button: ButtonOutlet,
    pub next_button: ButtonOutlet,
    pub volume_up_button: ButtonOutlet,
    pub mute_volume_button: ButtonOutlet,
    pub favorite_button: ButtonOutlet,

    pub time_field: TimeFieldOutlet,
    pub trailing_time_field: TimeFieldOutlet,
    pub playing_item_display_field: DisplayFieldOutlet,

    pub thumbnail_tracking_view: TrackingViewOutlet,
    pub visual_effect_view: VisualEffectViewOutlet,
    pub bottom_bar_view: BottomBarViewOutlet,

    always_mute_image: Option<ImageSpec>,
    observers: Vec<RegisteredObserver>,
    dispatched_actions: Vec<ControlsBarAction>,
}

impl Default for VlcMainWindowControlsBar {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMainWindowControlsBar {
    /// Creates an uninitialized `VlcMainWindowControlsBar` ready for `awake_from_nib`.
    pub fn new() -> Self {
        Self {
            stop_button: ButtonOutlet::default(),
            prev_button: ButtonOutlet::default(),
            next_button: ButtonOutlet::default(),
            volume_up_button: ButtonOutlet::default(),
            mute_volume_button: ButtonOutlet::default(),
            favorite_button: ButtonOutlet::default(),
            time_field: TimeFieldOutlet::default(),
            trailing_time_field: TimeFieldOutlet::default(),
            playing_item_display_field: DisplayFieldOutlet::default(),
            thumbnail_tracking_view: TrackingViewOutlet::default(),
            visual_effect_view: VisualEffectViewOutlet::default(),
            bottom_bar_view: BottomBarViewOutlet::default(),
            always_mute_image: None,
            observers: Vec::new(),
            dispatched_actions: Vec::new(),
        }
    }

    /// Returns the registered notification and KVO observers.
    pub fn observers(&self) -> &[RegisteredObserver] {
        &self.observers
    }

    /// Returns all actions dispatched to controllers or superclass hooks.
    pub fn dispatched_actions(&self) -> &[ControlsBarAction] {
        &self.dispatched_actions
    }

    /// Clears the recorded dispatched action log.
    pub fn clear_dispatched_actions(&mut self) {
        self.dispatched_actions.clear();
    }

    /// Mirrors `-[VLCMainWindowControlsBar awakeFromNib]`.
    pub fn awake_from_nib(&mut self, os_version: MacOsVersion, player: &PlayerController) {
        self.dispatched_actions
            .push(ControlsBarAction::SuperAwakeFromNib);

        if os_version.at_least(26, 0) {
            self.bottom_bar_view.glass_effect_view = Some(GlassEffectViewState {
                translates_autoresizing_mask_into_constraints: false,
                fills_superview: true,
                corner_radius: f64::MAX,
                wraps_drop_view: true,
            });
            self.bottom_bar_view.draw_border = false;
            self.bottom_bar_view.clips_to_bounds = false;
        } else {
            self.visual_effect_view.wants_layer = true;
            self.visual_effect_view.corner_radius = VLC_UI_CORNER_RADIUS;
            self.visual_effect_view.masks_to_bounds = true;
            self.visual_effect_view.border_width = VLC_UI_BORDER_THICKNESS;
            self.visual_effect_view.border_color = Some(SubtleBorderColor::VlcSubtleBorderColor);
        }

        self.observers.push(RegisteredObserver::Notification {
            name: VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED,
            selector: "updatePlaybackControls:",
        });
        self.observers.push(RegisteredObserver::Notification {
            name: VLC_PLAYER_STATE_CHANGED,
            selector: "playbackStateChanged:",
        });

        self.stop_button.tool_tip = Some(TOOLTIP_STOP.to_string());
        self.stop_button.accessibility_label = self.stop_button.tool_tip.clone();

        self.volume_up_button.tool_tip = Some(TOOLTIP_FULL_VOLUME.to_string());
        self.volume_up_button.accessibility_label = self.volume_up_button.tool_tip.clone();

        if os_version.at_least(11, 0) {
            self.always_mute_image = Some(ImageSpec::SystemSymbol {
                name: SYMBOL_SPEAKER_MINUS_FILL,
                accessibility_description: ACCESSIBILITY_MUTE,
            });
            self.stop_button.image = Some(ImageSpec::SystemSymbol {
                name: SYMBOL_STOP_FILL,
                accessibility_description: TOOLTIP_STOP,
            });
            self.volume_up_button.image = Some(ImageSpec::SystemSymbol {
                name: SYMBOL_SPEAKER_PLUS_FILL,
                accessibility_description: ACCESSIBILITY_VOLUME_UP,
            });
        } else {
            self.always_mute_image = Some(ImageSpec::NamedAsset(IMG_VOLUME_OFF_TEMPLATE));
            self.stop_button.image = Some(ImageSpec::NamedAsset(IMG_STOP));
            self.stop_button.alternate_image = Some(ImageSpec::NamedAsset(IMG_STOP_PRESSED));
            self.volume_up_button.image = Some(ImageSpec::NamedAsset(IMG_VOLUME_ON_TEMPLATE));
        }

        self.update_mute_volume_button_image();

        self.playback_state_changed(player);
        self.stop_button.hidden = true;

        self.time_field.alignment = TextAlignment::Center;
        self.trailing_time_field.alignment = TextAlignment::Center;

        self.thumbnail_tracking_view.view_to_hide =
            Some(OPEN_MAIN_VIDEO_VIEW_BUTTON_OVERLAY_ID.to_string());

        if os_version.at_least(10, 14) {
            self.observers.push(RegisteredObserver::KeyValueObserver {
                key_path: KVO_EFFECTIVE_APPEARANCE,
            });
        }
    }

    /// Mirrors `-[VLCMainWindowControlsBar observeValueForKeyPath:ofObject:change:context:]`.
    pub fn observe_effective_appearance(
        &mut self,
        os_version: MacOsVersion,
        key_path: &str,
        is_dark_appearance: bool,
    ) {
        if os_version.at_least(26, 0) {
            return;
        }
        if os_version.at_least(10, 14) && key_path == KVO_EFFECTIVE_APPEARANCE {
            self.visual_effect_view.border_color = Some(if is_dark_appearance {
                SubtleBorderColor::VlcDarkSubtleBorderColor
            } else {
                SubtleBorderColor::VlcLightSubtleBorderColor
            });
        }
    }

    /// Mirrors `-[VLCMainWindowControlsBar stop:]`.
    pub fn stop(&mut self) {
        self.dispatched_actions
            .push(ControlsBarAction::StopPlayback);
    }

    /// Mirrors `-[VLCMainWindowControlsBar prev:]`.
    pub fn prev(&mut self) {
        self.dispatched_actions
            .push(ControlsBarAction::PlayPreviousItem);
    }

    /// Mirrors `-[VLCMainWindowControlsBar next:]`.
    pub fn next(&mut self) {
        self.dispatched_actions
            .push(ControlsBarAction::PlayNextItem);
    }

    /// Mirrors `-[VLCMainWindowControlsBar volumeAction:]`.
    pub fn volume_action(&mut self, sender: ControlId, player: &mut PlayerController) {
        if sender == ControlId::VolumeUpButton {
            player.set_volume(VLC_VOLUME_MAXIMUM);
            self.dispatched_actions
                .push(ControlsBarAction::SetVolume(VLC_VOLUME_MAXIMUM));
        } else {
            self.dispatched_actions
                .push(ControlsBarAction::SuperVolumeAction(sender));
        }
    }

    /// Mirrors `-[VLCMainWindowControlsBar artworkButtonAction:]`.
    pub fn artwork_button_action(&mut self) {
        self.dispatched_actions
            .push(ControlsBarAction::EnableVideoPlaybackAppearance);
    }

    /// Mirrors `-[VLCMainWindowControlsBar updateVolumeSlider:]`.
    pub fn update_volume_slider(&mut self, player: &PlayerController) {
        self.dispatched_actions
            .push(ControlsBarAction::SuperUpdateVolumeSlider);
        self.volume_up_button.enabled = !player.mute;
    }

    /// Mirrors `-[VLCMainWindowControlsBar updateCurrentItemDisplayControls:]`.
    pub fn update_current_item_display_controls(&mut self, player: &PlayerController) {
        self.dispatched_actions
            .push(ControlsBarAction::SuperUpdateCurrentItemDisplayControls);

        let Some(input_item) = player.current_media.as_ref() else {
            return;
        };

        let display_title = match player.current_media_library_item.as_ref() {
            Some(media_item) if !media_item.title.is_empty() => media_item.title.as_str(),
            _ => input_item.name.as_str(),
        };

        let mut display_string = AttributedDisplayString::new();
        display_string.append_run(display_title, true, Some(DISPLAY_TITLE_FONT_SIZE));

        if !input_item.artist.is_empty() {
            display_string.append_run(
                DISPLAY_TITLE_ARTIST_SEPARATOR,
                true,
                Some(DISPLAY_TITLE_FONT_SIZE),
            );
            display_string.append_run(&input_item.artist, false, None);
        }

        self.playing_item_display_field.attributed_string_value = display_string;
    }

    /// Mirrors `-[VLCMainWindowControlsBar updateMuteVolumeButtonImage]`.
    pub fn update_mute_volume_button_image(&mut self) {
        self.mute_volume_button.image = self.always_mute_image.clone();
    }

    /// Mirrors `-[VLCMainWindowControlsBar playbackStateChanged:]`.
    pub fn playback_state_changed(&mut self, player: &PlayerController) {
        match player.player_state {
            VlcPlayerState::Stopping | VlcPlayerState::Stopped => {
                self.stop_button.enabled = false;
            }
            VlcPlayerState::Started | VlcPlayerState::Playing | VlcPlayerState::Paused => {
                self.stop_button.enabled = true;
            }
        }
    }

    /// Mirrors `-[VLCMainWindowControlsBar updatePlaybackControls:]`.
    pub fn update_playback_controls(
        &mut self,
        player: &PlayerController,
        queue: &PlayQueueController,
    ) {
        let seekable = player.seekable;
        self.prev_button.enabled = seekable || queue.has_previous_play_queue_item;
        self.next_button.enabled = seekable || queue.has_next_play_queue_item;
        self.update_current_item_display_controls(player);

        let current_ml_item = player.current_media_library_item.as_ref();
        self.favorite_button.hidden = current_ml_item.is_none();
        let favorited = current_ml_item.map_or(false, |item| item.favorited);
        self.favorite_button.state = if favorited {
            ControlStateValue::On
        } else {
            ControlStateValue::Off
        };
        self.favorite_button.tool_tip = Some(
            if favorited {
                TOOLTIP_UNMARK_FAVORITE
            } else {
                TOOLTIP_MARK_FAVORITE
            }
            .to_string(),
        );
    }

    /// Mirrors `-[VLCMainWindowControlsBar toggleFavorite:]`.
    pub fn toggle_favorite(&mut self, player: &mut PlayerController) -> VlcResult<()> {
        let button_start_state = self.favorite_button.state;
        let Some(media_item) = player.current_media_library_item.as_mut() else {
            self.favorite_button.state = button_start_state;
            return Err(VlcError::NoObj);
        };

        if let Err(err) = media_item.toggle_favorite() {
            self.favorite_button.state = button_start_state;
            return Err(err);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awake_from_nib_configures_version_gated_appearance_and_outlets() {
        let player = PlayerController::default();

        // Pre-11.0 legacy macOS path (10.15)
        let mut legacy = VlcMainWindowControlsBar::new();
        legacy.awake_from_nib(MacOsVersion::new(10, 15, 0), &player);
        assert!(legacy.visual_effect_view.wants_layer);
        assert_eq!(legacy.visual_effect_view.corner_radius, VLC_UI_CORNER_RADIUS);
        assert_eq!(legacy.visual_effect_view.border_width, VLC_UI_BORDER_THICKNESS);
        assert_eq!(
            legacy.visual_effect_view.border_color,
            Some(SubtleBorderColor::VlcSubtleBorderColor)
        );
        assert_eq!(
            legacy.mute_volume_button.image,
            Some(ImageSpec::NamedAsset(IMG_VOLUME_OFF_TEMPLATE))
        );
        assert!(legacy.stop_button.hidden);
        assert!(!legacy.stop_button.enabled);
        assert_eq!(legacy.time_field.alignment, TextAlignment::Center);
        assert_eq!(legacy.trailing_time_field.alignment, TextAlignment::Center);

        legacy.observe_effective_appearance(
            MacOsVersion::new(10, 15, 0),
            KVO_EFFECTIVE_APPEARANCE,
            true,
        );
        assert_eq!(
            legacy.visual_effect_view.border_color,
            Some(SubtleBorderColor::VlcDarkSubtleBorderColor)
        );

        // macOS 26+ glass effect path
        let mut modern = VlcMainWindowControlsBar::new();
        modern.awake_from_nib(MacOsVersion::new(26, 0, 0), &player);
        assert!(!modern.bottom_bar_view.draw_border);
        assert!(!modern.bottom_bar_view.clips_to_bounds);
        assert!(modern.bottom_bar_view.glass_effect_view.is_some());
        assert_eq!(
            modern.mute_volume_button.image,
            Some(ImageSpec::SystemSymbol {
                name: SYMBOL_SPEAKER_MINUS_FILL,
                accessibility_description: ACCESSIBILITY_MUTE,
            })
        );
    }

    #[test]
    fn playback_state_and_controls_update_navigation_and_favorite_state() {
        let mut bar = VlcMainWindowControlsBar::new();
        let mut player = PlayerController {
            player_state: VlcPlayerState::Playing,
            seekable: false,
            mute: true,
            volume: 0.5,
            current_media: Some(InputItem {
                name: "Fallback Title".to_string(),
                artist: "Artist Name".to_string(),
            }),
            current_media_library_item: Some(MediaLibraryMediaItem {
                title: "Library Title".to_string(),
                favorited: true,
                toggle_should_fail: false,
            }),
        };
        let queue = PlayQueueController {
            has_previous_play_queue_item: true,
            has_next_play_queue_item: false,
        };

        bar.playback_state_changed(&player);
        assert!(bar.stop_button.enabled);

        bar.update_volume_slider(&player);
        assert!(!bar.volume_up_button.enabled);

        bar.update_playback_controls(&player, &queue);
        assert!(bar.prev_button.enabled);
        assert!(!bar.next_button.enabled);
        assert!(!bar.favorite_button.hidden);
        assert_eq!(bar.favorite_button.state, ControlStateValue::On);
        assert_eq!(
            bar.favorite_button.tool_tip.as_deref(),
            Some(TOOLTIP_UNMARK_FAVORITE)
        );
        assert_eq!(
            bar.playing_item_display_field
                .attributed_string_value
                .plain_text(),
            "Library Title · Artist Name"
        );

        player.player_state = VlcPlayerState::Stopping;
        bar.playback_state_changed(&player);
        assert!(!bar.stop_button.enabled);
    }

    #[test]
    fn actions_and_favorite_toggle_revert_on_failure() {
        let mut bar = VlcMainWindowControlsBar::new();
        let mut player = PlayerController {
            current_media_library_item: Some(MediaLibraryMediaItem {
                title: "Track".to_string(),
                favorited: false,
                toggle_should_fail: true,
            }),
            ..PlayerController::default()
        };

        bar.volume_action(ControlId::VolumeUpButton, &mut player);
        assert_eq!(player.volume, VLC_VOLUME_MAXIMUM);

        bar.favorite_button.state = ControlStateValue::On;
        let res = bar.toggle_favorite(&mut player);
        assert!(res.is_err());
        assert_eq!(bar.favorite_button.state, ControlStateValue::On);

        if let Some(item) = player.current_media_library_item.as_mut() {
            item.toggle_should_fail = false;
        }
        assert!(bar.toggle_favorite(&mut player).is_ok());
        assert!(
            player
                .current_media_library_item
                .as_ref()
                .expect("item present")
                .favorited
        );
    }
}
