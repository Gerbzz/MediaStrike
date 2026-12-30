//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/windows/controlsbar/VLCControlsBarCommon.m`
//! (and its companion interface `VLCControlsBarCommon.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/windows/controlsbar/VLCControlsBarCommon.m`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann, Maxime Chapelet
//! - License: GPL-2.0-or-later (and LGPL-2.1-or-later where core VLC primitives apply)
//!
//! Holds all outlets, actions, notification handlers, layout responsiveness,
//! and state synchronization logic common to the macOS main-window and
//! detached-window controls bars.

use std::collections::BTreeSet;

use crate::prelude::*;

/// Default playback volume (`VLCVolumeDefault`).
pub const VLC_VOLUME_DEFAULT: f32 = 1.0;

/// Maximum playback volume (`VLCVolumeMaximum`, 200%).
pub const VLC_VOLUME_MAXIMUM: f32 = 2.0;

/// Width threshold below which jump forward/backward buttons are collapsed
/// (`VLCUIUnits.libraryWindowControlsBarNarrowWidthThreshold`).
pub const CONTROLS_BAR_NARROW_WIDTH_THRESHOLD: f64 = 768.0;

/// Corner radius applied to the artwork image container (`VLCUIUnits.cornerRadius`).
pub const CONTROLS_BAR_ARTWORK_CORNER_RADIUS: f64 = 4.0;

/// Elapsed quiet interval (seconds) before a pending previous/next or skip
/// reset selector commits or clears skip state.
pub const SKIP_RESET_THRESHOLD_SECS: f64 = 0.35;

/// Delay (seconds) used when scheduling `resetPreviousButton`,
/// `resetBackwardSkip`, `resetNextButton`, and `resetForwardSkip`.
pub const SKIP_SELECTOR_DELAY_SECS: f64 = 0.40;

/// Minimum interval (seconds) between consecutive extra-short skip steps.
pub const SKIP_REPEAT_MIN_INTERVAL_SECS: f64 = 0.16;

/// Preference identifier for displaying elapsed time (`VLCTimeFieldDisplayTimeAsElapsed`).
pub const TIME_FIELD_DISPLAY_TIME_AS_ELAPSED: &str = "DisplayTimeAsTimeElapsed";

/// Preference identifier for displaying remaining time (`VLCTimeFieldDisplayTimeAsRemaining`).
pub const TIME_FIELD_DISPLAY_TIME_AS_REMAINING: &str = "DisplayTimeAsTimeRemaining";

/// Supported `short-jump-size` values that map to macOS SF Symbol badge icons.
pub const SUPPORTED_SHORT_JUMP_SIZES: &[i64] = &[90, 75, 60, 45, 30, 15, 10, 5];

/// Notification names registered in `awakeFromNib`.
pub const NOTIF_TIME_AND_POSITION_CHANGED: &str = "VLCPlayerTimeAndPositionChanged";
pub const NOTIF_VOLUME_CHANGED: &str = "VLCPlayerVolumeChanged";
pub const NOTIF_MUTE_CHANGED: &str = "VLCPlayerMuteChanged";
pub const NOTIF_STATE_CHANGED: &str = "VLCPlayerStateChanged";
pub const NOTIF_CURRENT_MEDIA_ITEM_CHANGED: &str = "VLCPlayerCurrentMediaItemChanged";
pub const NOTIF_METADATA_CHANGED_FOR_CURRENT_MEDIA: &str =
    "VLCPlayerMetadataChangedForCurrentMedia";
pub const NOTIF_FULLSCREEN_CHANGED: &str = "VLCPlayerFullscreenChanged";
pub const NOTIF_VIEW_FRAME_DID_CHANGE: &str = "NSViewFrameDidChangeNotification";

/// Mirror of `enum vlc_player_state` (`include/vlc_player.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// macOS availability tier controlling SF Symbol vs legacy template image selection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MacOsImageVariant {
    /// `@available(macOS 26.0, *)` (`play.fill`, `pause.fill`, etc.)
    MacOs26OrNewer,
    /// `@available(macOS 11.0, *)` (`play.circle.fill`, `pause.circle.fill`, etc.)
    #[default]
    MacOs11To25,
    /// Pre-macOS 11 template assets (`VLCPlayTemplateImage`, etc.)
    LegacyTemplate,
}

/// Descriptor for an `NSImage` template or SF Symbol image.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ImageDescriptor {
    pub name: String,
    pub accessibility_description: Option<String>,
    pub is_system_symbol: bool,
}

impl ImageDescriptor {
    pub fn system_symbol(name: impl Into<String>, accessibility_description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            accessibility_description: Some(accessibility_description.into()),
            is_system_symbol: true,
        }
    }

    pub fn template_image(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            accessibility_description: None,
            is_system_symbol: false,
        }
    }
}

/// Mirror of `VLCImageViewContentGravity`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ImageContentGravity {
    #[default]
    Resize,
    ResizeAspect,
    ResizeAspectFill,
}

/// State of a toolbar `NSButton` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ControlButtonState {
    pub image: Option<ImageDescriptor>,
    pub alternate_image: Option<ImageDescriptor>,
    pub tool_tip: String,
    pub accessibility_label: String,
    pub accessibility_title: String,
    pub action_selector: Option<String>,
    pub enabled: bool,
    pub hidden: bool,
    pub state: bool,
}

impl ControlButtonState {
    pub fn new_enabled() -> Self {
        Self {
            enabled: true,
            ..Self::default()
        }
    }
}

/// State of an `NSLayoutConstraint` outlet.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LayoutConstraint {
    pub constant: f64,
}

impl LayoutConstraint {
    pub const fn new(constant: f64) -> Self {
        Self { constant }
    }
}

/// State of `VLCPlaybackProgressSlider` (`timeSlider`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TimeSliderState {
    pub hidden: bool,
    pub enabled: bool,
    pub indefinite: bool,
    pub float_value: f32,
    pub media_duration: VlcTick,
    pub accessibility_label: String,
    pub accessibility_title: String,
}

/// State of `VLCVolumeSlider` (`volumeSlider`).
#[derive(Debug, Clone, PartialEq)]
pub struct VolumeSliderState {
    pub enabled: bool,
    pub float_value: f32,
    pub max_value: f32,
    pub default_value: f32,
    pub tool_tip: String,
    pub accessibility_label: String,
}

impl Default for VolumeSliderState {
    fn default() -> Self {
        Self {
            enabled: true,
            float_value: VLC_VOLUME_DEFAULT,
            max_value: VLC_VOLUME_MAXIMUM,
            default_value: VLC_VOLUME_DEFAULT,
            tool_tip: String::new(),
            accessibility_label: String::new(),
        }
    }
}

/// State of `VLCTimeField` (`timeField` / `trailingTimeField`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TimeFieldState {
    pub preferences_identifier: String,
    pub is_time_remaining: bool,
    pub needs_display: bool,
    pub accessibility_label: String,
    pub elapsed_time: String,
    pub remaining_time: String,
}

impl TimeFieldState {
    pub fn set_time(&mut self, time: &str, remaining_time: &str) {
        self.elapsed_time = time.to_owned();
        self.remaining_time = remaining_time.to_owned();
    }

    pub fn displayed_string(&self) -> &str {
        if self.is_time_remaining {
            &self.remaining_time
        } else {
            &self.elapsed_time
        }
    }
}

/// State of an `NSTextField` outlet (`playingItemDisplayField`, `detailLabel`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TextFieldState {
    pub string_value: String,
    pub hidden: bool,
}

/// State of `VLCImageView` (`artworkImageView`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ArtworkViewState {
    pub image: ImageDescriptor,
    pub crops_images_to_rounded_corners: bool,
    pub superview_corner_radius: f64,
    pub content_gravity: ImageContentGravity,
}

/// State of `VLCDragDropView` (`dropView`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DropViewState {
    pub draw_border: bool,
}

/// State of `VLCBottomBarView` (`bottomBarView`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct BottomBarViewState {
    pub present: bool,
    pub width: f64,
    pub height: f64,
    pub posts_frame_changed_notifications: bool,
}

impl Default for BottomBarViewState {
    fn default() -> Self {
        Self {
            present: true,
            width: 900.0,
            height: 48.0,
            posts_frame_changed_notifications: false,
        }
    }
}

/// Startup configuration read from VLC preferences / OS environment during `awakeFromNib`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ControlsBarInitConfig {
    pub native_fullscreen_mode: bool,
    pub short_jump_size: i64,
    pub pip_available: bool,
    pub os_variant: MacOsImageVariant,
}

impl Default for ControlsBarInitConfig {
    fn default() -> Self {
        Self {
            native_fullscreen_mode: false,
            short_jump_size: 10,
            pip_available: true,
            os_variant: MacOsImageVariant::MacOs11To25,
        }
    }
}

/// Snapshot of `VLCInputItem` fields used by `VLCControlsBarCommon`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItemSnapshot {
    pub id: u64,
    pub name: String,
    pub duration: VlcTick,
}

/// Snapshot of `VLCMediaLibraryMediaItem` fields used by `VLCControlsBarCommon`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MediaLibraryItemSnapshot {
    pub title: String,
    pub primary_detail_string: String,
    pub duration_string: String,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: String,
}

/// Mouse / scroll events handled by `timeSliderAction:`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum SliderMouseEvent {
    LeftMouseDown(f32),
    LeftMouseDragged(f32),
    ScrollWheel(f32),
    LeftMouseUp,
    Other,
}

/// Sender identity for `volumeAction:`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum VolumeActionSender {
    VolumeSlider(f32),
    MuteButton,
}

/// Deferred selectors scheduled via `performSelector:withObject:afterDelay:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DeferredSelector {
    ResetPreviousButton,
    ResetBackwardSkip,
    ResetNextButton,
    ResetForwardSkip,
}

/// Scheduled deferred selector with delay in seconds.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ScheduledSelector {
    pub selector: DeferredSelector,
    pub delay_secs: f64,
}

/// Notifications dispatched to `VLCControlsBarCommon`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum ControlsBarNotification {
    TimeAndPositionChanged,
    VolumeChanged,
    MuteChanged,
    PlayerStateChanged,
    CurrentMediaItemChanged,
    MetadataChangedForCurrentMedia,
    FullscreenChanged,
    BottomBarFrameChanged(f64),
}

/// Asynchronous thumbnail lookup kind triggered by `updateCurrentItemDisplayControls:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ThumbnailLookup {
    LibraryItem {
        input_item_id: u64,
        mrl: String,
    },
    InputItem {
        input_item_id: u64,
    },
}

/// Outbound commands emitted to `VLCPlayerController` / `VLCPlayQueueController`.
#[derive(Debug, Clone, PartialEq)]
pub enum ControlsBarCommand {
    TogglePlayPause,
    PlayPreviousItem,
    PlayNextItem,
    JumpBackwardExtraShort,
    JumpForwardExtraShort,
    JumpBackwardShort,
    JumpForwardShort,
    SetPositionFast(f32),
    SetVolume(f32),
    ToggleMute,
    ToggleFullscreen,
    TogglePictureInPicture,
    ScheduleSelector(ScheduledSelector),
    RequestThumbnail(ThumbnailLookup),
}

/// Read-only view of player and play-queue state needed to refresh the controls bar.
pub trait ControlsBarDataSource {
    fn player_state(&self) -> VlcPlayerState;
    fn current_media(&self) -> Option<InputItemSnapshot>;
    fn current_media_url(&self) -> Option<String>;
    fn media_library_item_for_url(&self, url: &str) -> Option<MediaLibraryItemSnapshot>;
    fn time(&self) -> VlcTick;
    fn position(&self) -> f32;
    fn seekable(&self) -> bool;
    fn volume(&self) -> f32;
    fn mute(&self) -> bool;
    fn fullscreen(&self) -> bool;
    fn number_of_chapters_for_current_title(&self) -> usize;
    fn has_next_play_queue_item(&self) -> bool;
    fn has_previous_play_queue_item(&self) -> bool;
}

/// Command sink receiving actions from `VLCControlsBarCommon`.
pub trait ControlsBarCommandSink {
    fn emit(&mut self, command: ControlsBarCommand);
}

/// Pure-Rust in-memory implementation of both `ControlsBarDataSource` and
/// `ControlsBarCommandSink` suitable for headless integration and unit tests.
#[derive(Debug, Clone, PartialEq)]
pub struct InMemoryPlaybackState {
    pub player_state: VlcPlayerState,
    pub current_media: Option<InputItemSnapshot>,
    pub current_media_url: Option<String>,
    pub library_item: Option<MediaLibraryItemSnapshot>,
    pub time: VlcTick,
    pub position: f32,
    pub seekable: bool,
    pub volume: f32,
    pub mute: bool,
    pub fullscreen: bool,
    pub chapters_count: usize,
    pub has_next_item: bool,
    pub has_previous_item: bool,
    pub commands: Vec<ControlsBarCommand>,
}

impl Default for InMemoryPlaybackState {
    fn default() -> Self {
        Self {
            player_state: VlcPlayerState::Stopped,
            current_media: None,
            current_media_url: None,
            library_item: None,
            time: 0,
            position: 0.0,
            seekable: false,
            volume: VLC_VOLUME_DEFAULT,
            mute: false,
            fullscreen: false,
            chapters_count: 0,
            has_next_item: false,
            has_previous_item: false,
            commands: Vec::new(),
        }
    }
}

impl ControlsBarDataSource for InMemoryPlaybackState {
    fn player_state(&self) -> VlcPlayerState {
        self.player_state
    }

    fn current_media(&self) -> Option<InputItemSnapshot> {
        self.current_media.clone()
    }

    fn current_media_url(&self) -> Option<String> {
        self.current_media_url.clone()
    }

    fn media_library_item_for_url(&self, _url: &str) -> Option<MediaLibraryItemSnapshot> {
        self.library_item.clone()
    }

    fn time(&self) -> VlcTick {
        self.time
    }

    fn position(&self) -> f32 {
        self.position
    }

    fn seekable(&self) -> bool {
        self.seekable
    }

    fn volume(&self) -> f32 {
        self.volume
    }

    fn mute(&self) -> bool {
        self.mute
    }

    fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    fn number_of_chapters_for_current_title(&self) -> usize {
        self.chapters_count
    }

    fn has_next_play_queue_item(&self) -> bool {
        self.has_next_item
    }

    fn has_previous_play_queue_item(&self) -> bool {
        self.has_previous_item
    }
}

impl ControlsBarCommandSink for InMemoryPlaybackState {
    fn emit(&mut self, command: ControlsBarCommand) {
        self.commands.push(command);
    }
}

/// Format a tick value as `h:mm:ss` or `mm:ss`, matching `vlc_tick_to_str` (`src/misc/mtime.c`).
pub fn vlc_tick_to_str(ticks: VlcTick) -> String {
    if ticks < 0 {
        let abs_ticks = ticks.unsigned_abs();
        let total_seconds = abs_ticks / (CLOCK_FREQ as u64);
        let seconds = total_seconds % 60;
        let total_minutes = total_seconds / 60;
        let minutes = total_minutes % 60;
        let hours = total_minutes / 60;
        return if hours > 0 {
            format!("-{hours}:{minutes:02}:{seconds:02}")
        } else {
            format!("-{minutes:02}:{seconds:02}")
        };
    }

    let total_seconds = sec_from_vlc_tick(ticks);
    let seconds = total_seconds % 60;
    let total_minutes = total_seconds / 60;
    let minutes = total_minutes % 60;
    let hours = total_minutes / 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// Format playback elapsed or remaining time, matching
/// `+[NSString stringWithDuration:currentTime:negative:]` (`NSString+Helpers.m`).
pub fn format_duration_time(duration: VlcTick, current_time: VlcTick, negative: bool) -> String {
    if negative && duration > 0 {
        let remaining = if duration > current_time {
            duration - current_time
        } else {
            0
        };
        format!("-{}", vlc_tick_to_str(remaining))
    } else {
        vlc_tick_to_str(current_time)
    }
}

/// Pure-Rust port of `VLCControlsBarCommon`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcControlsBarCommon {
    // Public outlets mirrored from `VLCControlsBarCommon.h`
    pub drop_view: DropViewState,

    pub play_button: ControlButtonState,
    pub backward_button: ControlButtonState,
    pub forward_button: ControlButtonState,
    pub jump_backward_button: ControlButtonState,
    pub jump_forward_button: ControlButtonState,

    pub jump_backward_button_width_constraint: LayoutConstraint,
    pub jump_forward_button_width_constraint: LayoutConstraint,
    pub jump_backward_button_spacing_constraint: LayoutConstraint,
    pub jump_forward_button_spacing_constraint: LayoutConstraint,

    pub time_slider: TimeSliderState,
    pub volume_slider: VolumeSliderState,
    pub mute_volume_button: ControlButtonState,

    pub artwork_image_view: ArtworkViewState,
    pub artwork_button: ControlButtonState,
    pub playing_item_display_field: TextFieldState,
    pub detail_label: TextFieldState,
    pub time_field: TimeFieldState,
    pub trailing_time_field: TimeFieldState,

    pub fullscreen_button: ControlButtonState,
    pub fullscreen_button_width_constraint: LayoutConstraint,

    pub pip_button: ControlButtonState,
    pub pip_button_width_constraint: LayoutConstraint,

    pub bottom_bar_view: BottomBarViewState,
    pub native_fullscreen_mode: bool,

    // Private cached images and state from `VLCControlsBarCommon.m`
    pause_image: ImageDescriptor,
    pressed_pause_image: ImageDescriptor,
    play_image: ImageDescriptor,
    pressed_play_image: ImageDescriptor,
    backward_image: ImageDescriptor,
    forward_image: ImageDescriptor,
    fullscreen_image: ImageDescriptor,
    muted_volume_image: ImageDescriptor,
    unmuted_volume_image: ImageDescriptor,

    last_fwd_event: f64,
    last_bwd_event: f64,
    just_triggered_next: bool,
    just_triggered_previous: bool,
    is_time_slider_being_dragged: bool,

    jump_buttons_hidden: bool,
    jump_backward_button_original_width: f64,
    jump_forward_button_original_width: f64,
    jump_backward_button_original_spacing: f64,
    jump_forward_button_original_spacing: f64,

    observed_notifications: BTreeSet<&'static str>,
}

impl Default for VlcControlsBarCommon {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcControlsBarCommon {
    /// Create a newly allocated `VLCControlsBarCommon` prior to `awake_from_nib`.
    pub fn new() -> Self {
        Self {
            drop_view: DropViewState::default(),
            play_button: ControlButtonState::new_enabled(),
            backward_button: ControlButtonState::new_enabled(),
            forward_button: ControlButtonState::new_enabled(),
            jump_backward_button: ControlButtonState::new_enabled(),
            jump_forward_button: ControlButtonState::new_enabled(),
            jump_backward_button_width_constraint: LayoutConstraint::new(28.0),
            jump_forward_button_width_constraint: LayoutConstraint::new(28.0),
            jump_backward_button_spacing_constraint: LayoutConstraint::new(4.0),
            jump_forward_button_spacing_constraint: LayoutConstraint::new(4.0),
            time_slider: TimeSliderState::default(),
            volume_slider: VolumeSliderState::default(),
            mute_volume_button: ControlButtonState::new_enabled(),
            artwork_image_view: ArtworkViewState::default(),
            artwork_button: ControlButtonState::new_enabled(),
            playing_item_display_field: TextFieldState::default(),
            detail_label: TextFieldState::default(),
            time_field: TimeFieldState::default(),
            trailing_time_field: TimeFieldState::default(),
            fullscreen_button: ControlButtonState::new_enabled(),
            fullscreen_button_width_constraint: LayoutConstraint::new(28.0),
            pip_button: ControlButtonState::new_enabled(),
            pip_button_width_constraint: LayoutConstraint::new(28.0),
            bottom_bar_view: BottomBarViewState::default(),
            native_fullscreen_mode: false,
            pause_image: ImageDescriptor::default(),
            pressed_pause_image: ImageDescriptor::default(),
            play_image: ImageDescriptor::default(),
            pressed_play_image: ImageDescriptor::default(),
            backward_image: ImageDescriptor::default(),
            forward_image: ImageDescriptor::default(),
            fullscreen_image: ImageDescriptor::default(),
            muted_volume_image: ImageDescriptor::default(),
            unmuted_volume_image: ImageDescriptor::default(),
            last_fwd_event: 0.0,
            last_bwd_event: 0.0,
            just_triggered_next: false,
            just_triggered_previous: false,
            is_time_slider_being_dragged: false,
            jump_buttons_hidden: false,
            jump_backward_button_original_width: 0.0,
            jump_forward_button_original_width: 0.0,
            jump_backward_button_original_spacing: 0.0,
            jump_forward_button_original_spacing: 0.0,
            observed_notifications: BTreeSet::new(),
        }
    }

    /// Port of `-[VLCControlsBarCommon awakeFromNib]`.
    pub fn awake_from_nib<B: ControlsBarDataSource + ControlsBarCommandSink>(
        &mut self,
        config: &ControlsBarInitConfig,
        backend: &mut B,
    ) {
        self.observed_notifications.insert(NOTIF_TIME_AND_POSITION_CHANGED);
        self.observed_notifications.insert(NOTIF_VOLUME_CHANGED);
        self.observed_notifications.insert(NOTIF_MUTE_CHANGED);
        self.observed_notifications.insert(NOTIF_STATE_CHANGED);
        self.observed_notifications.insert(NOTIF_CURRENT_MEDIA_ITEM_CHANGED);
        self.observed_notifications
            .insert(NOTIF_METADATA_CHANGED_FOR_CURRENT_MEDIA);
        self.observed_notifications.insert(NOTIF_FULLSCREEN_CHANGED);

        self.native_fullscreen_mode = config.native_fullscreen_mode;
        self.is_time_slider_being_dragged = false;

        self.drop_view.draw_border = false;

        self.play_button.tool_tip = "Play".to_owned();
        self.play_button.accessibility_label = self.play_button.tool_tip.clone();

        self.backward_button.tool_tip = "Backward".to_owned();
        self.backward_button.accessibility_label = "Seek backward".to_owned();
        self.backward_button.accessibility_title = self.backward_button.tool_tip.clone();

        self.forward_button.tool_tip = "Forward".to_owned();
        self.forward_button.accessibility_label = "Seek forward".to_owned();
        self.forward_button.accessibility_title = self.forward_button.tool_tip.clone();

        self.jump_backward_button.tool_tip = "Jump backwards".to_owned();
        self.jump_backward_button.accessibility_label = "Jump backwards in current item".to_owned();
        self.jump_backward_button.accessibility_title = self.jump_backward_button.tool_tip.clone();

        self.jump_forward_button.tool_tip = "Jump forwards".to_owned();
        self.jump_forward_button.accessibility_label = "Jump forwards in current item".to_owned();
        self.jump_forward_button.accessibility_title = self.jump_forward_button.tool_tip.clone();

        self.time_slider.accessibility_label = "Playback position".to_owned();
        self.time_slider.accessibility_title = "Position".to_owned();

        self.fullscreen_button.tool_tip = "Enter fullscreen".to_owned();
        self.fullscreen_button.accessibility_label = self.fullscreen_button.tool_tip.clone();

        self.configure_images_for_os(config.os_variant, config.short_jump_size);

        self.backward_button.image = Some(self.backward_image.clone());
        self.backward_button.alternate_image = Some(self.backward_image.clone());
        self.forward_button.image = Some(self.forward_image.clone());
        self.forward_button.alternate_image = Some(self.forward_image.clone());

        self.fullscreen_button.image = Some(self.fullscreen_image.clone());
        self.fullscreen_button.alternate_image = Some(self.fullscreen_image.clone());
        self.play_button.image = Some(self.play_image.clone());
        self.play_button.alternate_image = Some(self.pressed_play_image.clone());

        self.time_slider.hidden = false;

        self.volume_slider.tool_tip = "Volume: 100 %".to_owned();
        self.volume_slider.accessibility_label = "Volume".to_owned();
        self.volume_slider.max_value = VLC_VOLUME_MAXIMUM;
        self.volume_slider.default_value = VLC_VOLUME_DEFAULT;

        self.mute_volume_button.tool_tip = "Mute".to_owned();
        self.mute_volume_button.accessibility_label = self.mute_volume_button.tool_tip.clone();

        self.time_field.needs_display = true;
        self.time_field.preferences_identifier = TIME_FIELD_DISPLAY_TIME_AS_ELAPSED.to_owned();
        self.trailing_time_field.is_time_remaining = false;
        self.time_field.accessibility_label = "Playback time".to_owned();

        self.trailing_time_field.is_time_remaining = !self.time_field.is_time_remaining;
        self.trailing_time_field.needs_display = true;
        self.time_field.preferences_identifier = TIME_FIELD_DISPLAY_TIME_AS_REMAINING.to_owned();
        self.trailing_time_field.is_time_remaining = true;
        self.trailing_time_field.accessibility_label = "Playback time".to_owned();

        if self.native_fullscreen_mode {
            self.fullscreen_button_width_constraint.constant = 0.0;
            self.fullscreen_button.hidden = true;
        }

        self.backward_button.accessibility_title = "Previous".to_owned();
        self.backward_button.accessibility_label = "Go to previous item".to_owned();

        self.forward_button.accessibility_title = "Next".to_owned();
        self.forward_button.accessibility_label = "Go to next item".to_owned();

        self.forward_button.action_selector = Some("fwd:".to_owned());
        self.backward_button.action_selector = Some("bwd:".to_owned());

        self.artwork_image_view.superview_corner_radius = CONTROLS_BAR_ARTWORK_CORNER_RADIUS;
        self.artwork_image_view.crops_images_to_rounded_corners = true;
        self.artwork_image_view.image = ImageDescriptor::template_image("VLCNoArtImage");
        self.artwork_image_view.content_gravity = ImageContentGravity::Resize;

        if !config.pip_available {
            self.pip_button.enabled = false;
        }

        self.update(backend);

        if !self.bottom_bar_view.present {
            return;
        }

        self.jump_backward_button_original_width = self.jump_backward_button_width_constraint.constant;
        self.jump_forward_button_original_width = self.jump_forward_button_width_constraint.constant;
        self.jump_backward_button_original_spacing =
            self.jump_backward_button_spacing_constraint.constant;
        self.jump_forward_button_original_spacing =
            self.jump_forward_button_spacing_constraint.constant;

        self.bottom_bar_view.posts_frame_changed_notifications = true;
        self.observed_notifications.insert(NOTIF_VIEW_FRAME_DID_CHANGE);
        self.update_jump_button_visibility_for_width(self.bottom_bar_view.width);
    }

    fn configure_images_for_os(&mut self, os_variant: MacOsImageVariant, short_jump_size: i64) {
        match os_variant {
            MacOsImageVariant::MacOs26OrNewer => {
                self.play_image = ImageDescriptor::system_symbol("play.fill", "Play");
                self.pressed_play_image = ImageDescriptor::system_symbol("play.fill", "Play");
                self.pause_image = ImageDescriptor::system_symbol("pause.fill", "Pause");
                self.pressed_pause_image = ImageDescriptor::system_symbol("pause.fill", "Pause");
                self.configure_macos11_common_symbols(short_jump_size);
            }
            MacOsImageVariant::MacOs11To25 => {
                self.play_image = ImageDescriptor::system_symbol("play.circle.fill", "Play");
                self.pressed_play_image =
                    ImageDescriptor::system_symbol("play.circle.fill", "Play");
                self.pause_image = ImageDescriptor::system_symbol("pause.circle.fill", "Pause");
                self.pressed_pause_image =
                    ImageDescriptor::system_symbol("pause.circle.fill", "Pause");
                self.configure_macos11_common_symbols(short_jump_size);
            }
            MacOsImageVariant::LegacyTemplate => {
                self.play_image = ImageDescriptor::template_image("VLCPlayTemplateImage");
                self.pressed_play_image = ImageDescriptor::template_image("VLCPlayTemplateImage");
                self.pause_image = ImageDescriptor::template_image("VLCPauseTemplateImage");
                self.pressed_pause_image = ImageDescriptor::template_image("VLCPauseTemplateImage");
                self.backward_image = ImageDescriptor::template_image("VLCBackwardTemplateImage");
                self.forward_image = ImageDescriptor::template_image("VLCForwardTemplateImage");
                self.fullscreen_image =
                    ImageDescriptor::template_image("VLCFullscreenOffTemplateImage");
                self.muted_volume_image =
                    ImageDescriptor::template_image("VLCVolumeOffTemplateImage");
                self.unmuted_volume_image =
                    ImageDescriptor::template_image("VLCVolumeOnTemplateImage");
            }
        }
    }

    fn configure_macos11_common_symbols(&mut self, short_jump_size: i64) {
        self.backward_image = ImageDescriptor::system_symbol("backward.fill", "Previous");
        self.forward_image = ImageDescriptor::system_symbol("forward.fill", "Next");
        self.fullscreen_image = ImageDescriptor::system_symbol(
            "arrow.up.backward.and.arrow.down.forward",
            "Fullscreen",
        );
        self.muted_volume_image = ImageDescriptor::system_symbol("speaker.slash.fill", "Muted");
        self.unmuted_volume_image =
            ImageDescriptor::system_symbol("speaker.wave.3.fill", "Unmuted");

        if SUPPORTED_SHORT_JUMP_SIZES.contains(&short_jump_size) {
            self.jump_forward_button.image = Some(ImageDescriptor::system_symbol(
                format!("{short_jump_size}.arrow.trianglehead.clockwise"),
                "Jump forward",
            ));
            self.jump_backward_button.image = Some(ImageDescriptor::system_symbol(
                format!("{short_jump_size}.arrow.trianglehead.counterclockwise"),
                "Jump backward",
            ));
        }
    }

    /// Port of `-[VLCControlsBarCommon dealloc]` notification teardown.
    pub fn dealloc(&mut self) {
        self.observed_notifications.clear();
    }

    /// Returns the registered notification names.
    pub fn observed_notifications(&self) -> &BTreeSet<&'static str> {
        &self.observed_notifications
    }

    /// Port of `-[VLCControlsBarCommon bottomBarViewFrameChanged:]`.
    pub fn bottom_bar_view_frame_changed(&mut self, new_width: f64) {
        self.bottom_bar_view.width = new_width;
        self.update_jump_button_visibility_for_width(new_width);
    }

    /// Port of `-[VLCControlsBarCommon updateJumpButtonVisibilityForWidth:]`.
    pub fn update_jump_button_visibility_for_width(&mut self, width: f64) {
        let narrow_threshold = CONTROLS_BAR_NARROW_WIDTH_THRESHOLD;

        if !self.jump_buttons_hidden && width < narrow_threshold {
            self.jump_buttons_hidden = true;
            self.jump_backward_button.hidden = true;
            self.jump_forward_button.hidden = true;
            self.jump_backward_button_width_constraint.constant = 0.0;
            self.jump_forward_button_width_constraint.constant = 0.0;
            self.jump_backward_button_spacing_constraint.constant = 0.0;
            self.jump_forward_button_spacing_constraint.constant = 0.0;
        } else if self.jump_buttons_hidden && width >= narrow_threshold {
            self.jump_buttons_hidden = false;
            self.jump_backward_button.hidden = false;
            self.jump_forward_button.hidden = false;
            self.jump_backward_button_width_constraint.constant =
                self.jump_backward_button_original_width;
            self.jump_forward_button_width_constraint.constant =
                self.jump_forward_button_original_width;
            self.jump_backward_button_spacing_constraint.constant =
                self.jump_backward_button_original_spacing;
            self.jump_forward_button_spacing_constraint.constant =
                self.jump_forward_button_original_spacing;
        }
    }

    /// Returns whether jump buttons are currently collapsed due to narrow width.
    pub fn jump_buttons_hidden(&self) -> bool {
        self.jump_buttons_hidden
    }

    /// Port of `-[VLCControlsBarCommon height]`.
    pub fn height(&self) -> f64 {
        if self.bottom_bar_view.present {
            self.bottom_bar_view.height
        } else {
            0.0
        }
    }

    // -------------------------------------------------------------------------
    // Button Actions
    // -------------------------------------------------------------------------

    /// Port of `-[VLCControlsBarCommon play:]`.
    pub fn play<S: ControlsBarCommandSink>(&self, sink: &mut S) {
        sink.emit(ControlsBarCommand::TogglePlayPause);
    }

    /// Port of `-[VLCControlsBarCommon resetPreviousButton]`.
    pub fn reset_previous_button<S: ControlsBarCommandSink>(
        &mut self,
        now_secs: f64,
        sink: &mut S,
    ) {
        if (now_secs - self.last_bwd_event) >= SKIP_RESET_THRESHOLD_SECS {
            sink.emit(ControlsBarCommand::PlayPreviousItem);
            self.just_triggered_previous = false;
        }
    }

    /// Port of `-[VLCControlsBarCommon resetBackwardSkip]`.
    pub fn reset_backward_skip(&mut self, now_secs: f64) {
        if (now_secs - self.last_bwd_event) >= SKIP_RESET_THRESHOLD_SECS {
            self.just_triggered_previous = false;
        }
    }

    /// Port of `-[VLCControlsBarCommon bwd:]`.
    ///
    /// Note: Preserves the upstream repeat-interval check against `last_fwd_event`
    /// (`([NSDate timeIntervalSinceReferenceDate] - last_fwd_event) > 0.16`) while
    /// updating `last_bwd_event`.
    pub fn bwd<S: ControlsBarCommandSink>(&mut self, now_secs: f64, sink: &mut S) {
        if !self.just_triggered_previous {
            self.just_triggered_previous = true;
            sink.emit(ControlsBarCommand::ScheduleSelector(ScheduledSelector {
                selector: DeferredSelector::ResetPreviousButton,
                delay_secs: SKIP_SELECTOR_DELAY_SECS,
            }));
        } else if (now_secs - self.last_fwd_event) > SKIP_REPEAT_MIN_INTERVAL_SECS {
            sink.emit(ControlsBarCommand::JumpBackwardExtraShort);
            self.last_bwd_event = now_secs;
            sink.emit(ControlsBarCommand::ScheduleSelector(ScheduledSelector {
                selector: DeferredSelector::ResetBackwardSkip,
                delay_secs: SKIP_SELECTOR_DELAY_SECS,
            }));
        }
    }

    /// Port of `-[VLCControlsBarCommon resetNextButton]`.
    pub fn reset_next_button<S: ControlsBarCommandSink>(&mut self, now_secs: f64, sink: &mut S) {
        if (now_secs - self.last_fwd_event) >= SKIP_RESET_THRESHOLD_SECS {
            sink.emit(ControlsBarCommand::PlayNextItem);
            self.just_triggered_next = false;
        }
    }

    /// Port of `-[VLCControlsBarCommon resetForwardSkip]`.
    pub fn reset_forward_skip(&mut self, now_secs: f64) {
        if (now_secs - self.last_fwd_event) >= SKIP_RESET_THRESHOLD_SECS {
            self.just_triggered_next = false;
        }
    }

    /// Port of `-[VLCControlsBarCommon fwd:]`.
    pub fn fwd<S: ControlsBarCommandSink>(&mut self, now_secs: f64, sink: &mut S) {
        if !self.just_triggered_next {
            self.just_triggered_next = true;
            sink.emit(ControlsBarCommand::ScheduleSelector(ScheduledSelector {
                selector: DeferredSelector::ResetNextButton,
                delay_secs: SKIP_SELECTOR_DELAY_SECS,
            }));
        } else if (now_secs - self.last_fwd_event) > SKIP_REPEAT_MIN_INTERVAL_SECS {
            sink.emit(ControlsBarCommand::JumpForwardExtraShort);
            self.last_fwd_event = now_secs;
            sink.emit(ControlsBarCommand::ScheduleSelector(ScheduledSelector {
                selector: DeferredSelector::ResetForwardSkip,
                delay_secs: SKIP_SELECTOR_DELAY_SECS,
            }));
        }
    }

    /// Port of `-[VLCControlsBarCommon jumpBackward:]`.
    pub fn jump_backward<S: ControlsBarCommandSink>(&self, sink: &mut S) {
        sink.emit(ControlsBarCommand::JumpBackwardShort);
    }

    /// Port of `-[VLCControlsBarCommon jumpForward:]`.
    pub fn jump_forward<S: ControlsBarCommandSink>(&self, sink: &mut S) {
        sink.emit(ControlsBarCommand::JumpForwardShort);
    }

    /// Port of `-[VLCControlsBarCommon timeSliderAction:]`.
    pub fn time_slider_action<S: ControlsBarCommandSink>(
        &mut self,
        event: SliderMouseEvent,
        sink: &mut S,
    ) {
        match event {
            SliderMouseEvent::LeftMouseDown(new_position) => {
                self.is_time_slider_being_dragged = true;
                sink.emit(ControlsBarCommand::SetPositionFast(new_position));
            }
            SliderMouseEvent::LeftMouseDragged(new_position)
            | SliderMouseEvent::ScrollWheel(new_position) => {
                sink.emit(ControlsBarCommand::SetPositionFast(new_position));
                self.time_slider.float_value = new_position;
            }
            SliderMouseEvent::LeftMouseUp => {
                self.is_time_slider_being_dragged = false;
            }
            SliderMouseEvent::Other => {}
        }
    }

    /// Returns whether the time slider is currently being dragged.
    pub fn is_time_slider_being_dragged(&self) -> bool {
        self.is_time_slider_being_dragged
    }

    /// Port of `-[VLCControlsBarCommon volumeAction:]`.
    pub fn volume_action<S: ControlsBarCommandSink>(
        &self,
        sender: VolumeActionSender,
        sink: &mut S,
    ) {
        match sender {
            VolumeActionSender::VolumeSlider(volume) => {
                sink.emit(ControlsBarCommand::SetVolume(volume));
            }
            VolumeActionSender::MuteButton => {
                sink.emit(ControlsBarCommand::ToggleMute);
            }
        }
    }

    /// Port of `-[VLCControlsBarCommon fullscreen:]`.
    pub fn fullscreen<S: ControlsBarCommandSink>(&self, sink: &mut S) {
        sink.emit(ControlsBarCommand::ToggleFullscreen);
    }

    /// Port of `-[VLCControlsBarCommon onPipButtonClick:]`.
    pub fn on_pip_button_click<S: ControlsBarCommandSink>(&self, sink: &mut S) {
        sink.emit(ControlsBarCommand::TogglePictureInPicture);
    }

    // -------------------------------------------------------------------------
    // Updaters & Notification Dispatch
    // -------------------------------------------------------------------------

    /// Dispatch a registered notification to its corresponding updater method.
    pub fn handle_notification<B: ControlsBarDataSource + ControlsBarCommandSink>(
        &mut self,
        notification: ControlsBarNotification,
        backend: &mut B,
    ) {
        match notification {
            ControlsBarNotification::TimeAndPositionChanged => self.update_time_slider(backend),
            ControlsBarNotification::VolumeChanged => self.update_volume_slider(backend),
            ControlsBarNotification::MuteChanged => {
                self.update_volume_slider(backend);
                self.update_mute_volume_button(backend);
            }
            ControlsBarNotification::PlayerStateChanged => self.player_state_updated(backend),
            ControlsBarNotification::CurrentMediaItemChanged => {
                self.update_playback_controls(backend);
            }
            ControlsBarNotification::MetadataChangedForCurrentMedia => {
                self.update_current_item_display_controls(backend);
            }
            ControlsBarNotification::FullscreenChanged => self.fullscreen_state_updated(backend),
            ControlsBarNotification::BottomBarFrameChanged(width) => {
                self.bottom_bar_view_frame_changed(width);
            }
        }
    }

    /// Port of `-[VLCControlsBarCommon update]`.
    pub fn update<B: ControlsBarDataSource + ControlsBarCommandSink>(&mut self, backend: &mut B) {
        self.update_time_slider(backend);
        self.update_volume_slider(backend);
        self.update_mute_volume_button_image(backend);
        self.update_playback_controls(backend);
        self.update_current_item_display_controls(backend);
        self.player_state_updated(backend);
    }

    /// Port of `-[VLCControlsBarCommon updateTimeSlider:]`.
    pub fn update_time_slider<D: ControlsBarDataSource>(&mut self, data: &D) {
        if self.is_time_slider_being_dragged {
            return;
        }

        let input_item = data.current_media();
        let valid_input_item = input_item.is_some();
        let duration = input_item.as_ref().map_or(-1, |item| item.duration);
        let current_time = data.time();
        let time_string = format_duration_time(duration, current_time, false);
        let remaining_time = format_duration_time(duration, current_time, true);
        let buffering = data.player_state() == VlcPlayerState::Started;

        self.time_slider.hidden = !valid_input_item;
        self.time_slider.enabled = duration >= 0 && !buffering && data.seekable();
        self.time_slider.indefinite = buffering;
        self.time_slider.float_value = if valid_input_item { data.position() } else { 0.0 };
        self.time_slider.media_duration = duration;

        self.time_field.set_time(&time_string, &remaining_time);
        self.trailing_time_field
            .set_time(&time_string, &remaining_time);
    }

    /// Port of `-[VLCControlsBarCommon updateVolumeSlider:]`.
    pub fn update_volume_slider<D: ControlsBarDataSource>(&mut self, data: &D) {
        let muted = data.mute();
        let volume = if muted { 0.0 } else { data.volume() };

        self.volume_slider.enabled = !muted;
        self.volume_slider.float_value = volume;
        self.volume_slider.tool_tip = format!("Volume: {} %", (volume * 100.0) as i32);
    }

    /// Port of `-[VLCControlsBarCommon updateMuteVolumeButton:]`.
    pub fn update_mute_volume_button<D: ControlsBarDataSource>(&mut self, data: &D) {
        self.update_mute_volume_button_image(data);
    }

    /// Port of `-[VLCControlsBarCommon updateMuteVolumeButtonImage]`.
    pub fn update_mute_volume_button_image<D: ControlsBarDataSource>(&mut self, data: &D) {
        self.mute_volume_button.image = Some(if data.mute() {
            self.muted_volume_image.clone()
        } else {
            self.unmuted_volume_image.clone()
        });
    }

    /// Port of `-[VLCControlsBarCommon playerStateUpdated:]`.
    pub fn player_state_updated<D: ControlsBarDataSource>(&mut self, data: &D) {
        if data.player_state() == VlcPlayerState::Playing {
            self.update_play_button_with_pause_state();
        } else {
            self.update_play_button_with_play_state();
        }
    }

    /// Port of `-[VLCControlsBarCommon updatePlaybackControls:]`.
    pub fn update_playback_controls<B: ControlsBarDataSource + ControlsBarCommandSink>(
        &mut self,
        backend: &mut B,
    ) {
        let seekable = backend.seekable();
        let chapters = backend.number_of_chapters_for_current_title() > 0;

        self.time_slider.enabled = seekable;
        self.forward_button.enabled =
            seekable || backend.has_next_play_queue_item() || chapters;
        self.backward_button.enabled =
            seekable || backend.has_previous_play_queue_item() || chapters;

        self.update_current_item_display_controls(backend);
    }

    /// Port of `-[VLCControlsBarCommon updateCurrentItemDisplayControls:]`.
    pub fn update_current_item_display_controls<B: ControlsBarDataSource + ControlsBarCommandSink>(
        &mut self,
        backend: &mut B,
    ) {
        let input_item = backend.current_media();
        let media_item = backend
            .current_media_url()
            .and_then(|url| backend.media_library_item_for_url(&url));

        let display_title = match (&media_item, &input_item) {
            (Some(media), _) if !media.title.is_empty() => media.title.clone(),
            (_, Some(input)) if !input.name.is_empty() => input.name.clone(),
            _ => "No current item".to_owned(),
        };
        self.playing_item_display_field.string_value = display_title;

        match &media_item {
            None => {
                self.detail_label.hidden = true;
                self.detail_label.string_value.clear();
            }
            Some(media) => {
                self.detail_label.hidden = media.primary_detail_string.is_empty()
                    || media.primary_detail_string == media.duration_string;
                self.detail_label.string_value = media.primary_detail_string.clone();
            }
        }

        let placeholder_image = ImageDescriptor::template_image("VLCNoArtImage");
        self.artwork_image_view.image = placeholder_image;

        let Some(input) = input_item else {
            return;
        };

        let lookup = match media_item {
            Some(media)
                if media.small_artwork_generated && !media.small_artwork_mrl.is_empty() =>
            {
                ThumbnailLookup::LibraryItem {
                    input_item_id: input.id,
                    mrl: media.small_artwork_mrl,
                }
            }
            _ => ThumbnailLookup::InputItem {
                input_item_id: input.id,
            },
        };
        backend.emit(ControlsBarCommand::RequestThumbnail(lookup));
    }

    /// Completion callback for `VLCLibraryImageCache` thumbnail loading.
    ///
    /// Mirrors the weak-self + `inputItem == strongSelf->_playerController.currentMedia`
    /// stale-completion guard in `updateCurrentItemDisplayControls:`.
    pub fn apply_thumbnail_completion<D: ControlsBarDataSource>(
        &mut self,
        requested_input_item_id: u64,
        thumbnail: Option<ImageDescriptor>,
        data: &D,
    ) -> bool {
        let current_matches = data
            .current_media()
            .is_some_and(|current| current.id == requested_input_item_id);
        if !current_matches {
            return false;
        }

        self.artwork_image_view.image =
            thumbnail.unwrap_or_else(|| ImageDescriptor::template_image("VLCNoArtImage"));
        true
    }

    /// Port of `-[VLCControlsBarCommon updatePlayButtonWithPauseState]`.
    pub fn update_play_button_with_pause_state(&mut self) {
        self.play_button.image = Some(self.pause_image.clone());
        self.play_button.alternate_image = Some(self.pressed_pause_image.clone());
        self.play_button.tool_tip = "Pause".to_owned();
        self.play_button.accessibility_label = self.play_button.tool_tip.clone();
    }

    /// Port of `-[VLCControlsBarCommon updatePlayButtonWithPlayState]`.
    pub fn update_play_button_with_play_state(&mut self) {
        self.play_button.image = Some(self.play_image.clone());
        self.play_button.alternate_image = Some(self.pressed_play_image.clone());
        self.play_button.tool_tip = "Play".to_owned();
        self.play_button.accessibility_label = self.play_button.tool_tip.clone();
    }

    /// Port of `-[VLCControlsBarCommon fullscreenStateUpdated:]`.
    pub fn fullscreen_state_updated<D: ControlsBarDataSource>(&mut self, data: &D) {
        if !self.native_fullscreen_mode {
            self.fullscreen_button.state = data.fullscreen();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awake_from_nib_configures_outlets_symbols_and_narrow_jump_buttons() {
        let mut bar = VlcControlsBarCommon::new();
        bar.bottom_bar_view.width = 640.0;
        bar.bottom_bar_view.height = 48.0;

        let mut state = InMemoryPlaybackState::default();
        let config = ControlsBarInitConfig {
            native_fullscreen_mode: true,
            short_jump_size: 15,
            pip_available: false,
            os_variant: MacOsImageVariant::MacOs26OrNewer,
        };

        bar.awake_from_nib(&config, &mut state);

        assert_eq!(bar.observed_notifications().len(), 8);
        assert!(bar.native_fullscreen_mode);
        assert!(bar.fullscreen_button.hidden);
        assert_eq!(bar.fullscreen_button_width_constraint.constant, 0.0);
        assert!(!bar.pip_button.enabled);
        assert_eq!(bar.volume_slider.max_value, VLC_VOLUME_MAXIMUM);
        assert_eq!(bar.volume_slider.default_value, VLC_VOLUME_DEFAULT);
        assert_eq!(
            bar.jump_forward_button.image.as_ref().map(|i| i.name.as_str()),
            Some("15.arrow.trianglehead.clockwise")
        );
        assert_eq!(
            bar.jump_backward_button.image.as_ref().map(|i| i.name.as_str()),
            Some("15.arrow.trianglehead.counterclockwise")
        );
        assert_eq!(bar.play_button.tool_tip, "Play");
        assert_eq!(bar.backward_button.accessibility_title, "Previous");
        assert_eq!(bar.forward_button.accessibility_title, "Next");
        assert_eq!(bar.height(), 48.0);

        // Width 640 < 768 collapses jump buttons and constraints.
        assert!(bar.jump_buttons_hidden());
        assert!(bar.jump_backward_button.hidden);
        assert!(bar.jump_forward_button.hidden);
        assert_eq!(bar.jump_backward_button_width_constraint.constant, 0.0);

        // Widening back >= 768 restores original constraint values.
        bar.bottom_bar_view_frame_changed(800.0);
        assert!(!bar.jump_buttons_hidden());
        assert!(!bar.jump_backward_button.hidden);
        assert_eq!(bar.jump_backward_button_width_constraint.constant, 28.0);
        assert_eq!(bar.jump_forward_button_spacing_constraint.constant, 4.0);
    }

    #[test]
    fn fwd_and_bwd_skip_vs_item_change_state_machine() {
        let mut bar = VlcControlsBarCommon::new();
        let mut state = InMemoryPlaybackState::default();

        // Single tap fwd schedules ResetNextButton; after 0.40s with no skips, advances item.
        bar.fwd(10.0, &mut state);
        assert_eq!(
            state.commands,
            vec![ControlsBarCommand::ScheduleSelector(ScheduledSelector {
                selector: DeferredSelector::ResetNextButton,
                delay_secs: 0.40,
            })]
        );
        state.commands.clear();
        bar.reset_next_button(10.40, &mut state);
        assert_eq!(state.commands, vec![ControlsBarCommand::PlayNextItem]);

        // Continuous fwd presses: first arms, second (>= 0.16s) performs extra-short jump.
        state.commands.clear();
        bar.fwd(20.0, &mut state);
        bar.fwd(20.20, &mut state);
        assert!(state
            .commands
            .contains(&ControlsBarCommand::JumpForwardExtraShort));
        // ResetNextButton fires before 0.35s quiet threshold -> suppressed.
        state.commands.clear();
        bar.reset_next_button(20.40, &mut state);
        assert!(state.commands.is_empty());
        // After >= 0.35s quiet, reset_forward_skip re-arms for next item switch.
        bar.reset_forward_skip(20.60);
        bar.fwd(21.0, &mut state);
        assert_eq!(
            state.commands,
            vec![ControlsBarCommand::ScheduleSelector(ScheduledSelector {
                selector: DeferredSelector::ResetNextButton,
                delay_secs: 0.40,
            })]
        );
    }

    #[test]
    fn time_slider_drag_guard_and_duration_formatting() {
        let mut bar = VlcControlsBarCommon::new();
        let mut state = InMemoryPlaybackState {
            player_state: VlcPlayerState::Playing,
            current_media: Some(InputItemSnapshot {
                id: 42,
                name: "Movie.mkv".to_owned(),
                duration: vlc_tick_from_sec(3725), // 1:02:05
            }),
            time: vlc_tick_from_sec(65), // 01:05
            position: 65.0 / 3725.0,
            seekable: true,
            ..Default::default()
        };

        bar.awake_from_nib(&ControlsBarInitConfig::default(), &mut state);
        assert!(!bar.time_slider.hidden);
        assert!(bar.time_slider.enabled);
        assert_eq!(bar.time_field.elapsed_time, "01:05");
        assert_eq!(bar.time_field.remaining_time, "-1:01:00");
        assert_eq!(bar.trailing_time_field.displayed_string(), "-1:01:00");
        assert_eq!(bar.play_button.tool_tip, "Pause");

        // While dragging, update_time_slider is ignored.
        state.commands.clear();
        bar.time_slider_action(SliderMouseEvent::LeftMouseDown(0.5), &mut state);
        assert!(bar.is_time_slider_being_dragged());
        bar.time_slider_action(SliderMouseEvent::LeftMouseDragged(0.6), &mut state);
        assert_eq!(bar.time_slider.float_value, 0.6);

        state.position = 0.25;
        bar.update_time_slider(&state);
        assert_eq!(bar.time_slider.float_value, 0.6);

        bar.time_slider_action(SliderMouseEvent::LeftMouseUp, &mut state);
        assert!(!bar.is_time_slider_being_dragged());
        bar.update_time_slider(&state);
        assert_eq!(bar.time_slider.float_value, 0.25);
    }

    #[test]
    fn volume_controls_and_stale_thumbnail_guard() {
        let mut bar = VlcControlsBarCommon::new();
        let mut state = InMemoryPlaybackState {
            current_media: Some(InputItemSnapshot {
                id: 100,
                name: "Track 1".to_owned(),
                duration: vlc_tick_from_sec(180),
            }),
            current_media_url: Some("file:///music/track1.flac".to_owned()),
            library_item: Some(MediaLibraryItemSnapshot {
                title: "Track One".to_owned(),
                primary_detail_string: "Artist".to_owned(),
                duration_string: "03:00".to_owned(),
                small_artwork_generated: true,
                small_artwork_mrl: "file:///cache/art1.png".to_owned(),
            }),
            volume: 1.5,
            mute: false,
            ..Default::default()
        };

        bar.awake_from_nib(&ControlsBarInitConfig::default(), &mut state);
        assert_eq!(bar.volume_slider.tool_tip, "Volume: 150 %");
        assert!(bar.volume_slider.enabled);
        assert_eq!(bar.playing_item_display_field.string_value, "Track One");
        assert!(!bar.detail_label.hidden);

        // Stale completion for an old media item (id 99) must not overwrite current art.
        let applied_stale = bar.apply_thumbnail_completion(
            99,
            Some(ImageDescriptor::template_image("OldThumb")),
            &state,
        );
        assert!(!applied_stale);
        assert_eq!(bar.artwork_image_view.image.name, "VLCNoArtImage");

        let applied_fresh = bar.apply_thumbnail_completion(
            100,
            Some(ImageDescriptor::template_image("FreshThumb")),
            &state,
        );
        assert!(applied_fresh);
        assert_eq!(bar.artwork_image_view.image.name, "FreshThumb");

        // Muting disables slider and sets volume readout to 0 %.
        state.mute = true;
        bar.handle_notification(ControlsBarNotification::MuteChanged, &mut state);
        assert!(!bar.volume_slider.enabled);
        assert_eq!(bar.volume_slider.float_value, 0.0);
        assert_eq!(bar.volume_slider.tool_tip, "Volume: 0 %");
        assert_eq!(
            bar.mute_volume_button.image.as_ref().map(|i| i.name.as_str()),
            Some("speaker.slash.fill")
        );
    }
}
