//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/os-integration/VLCRemoteControlService.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/os-integration/VLCRemoteControlService.m` (and `VLCRemoteControlService.h`)
//! - Copyright (C) 2017-2021 VLC authors and VideoLAN
//! - Authors: Carola Nitz, Felix Paul Kühne
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)
//!
//! Provides macOS `MPNowPlayingInfoCenter` and `MPRemoteCommandCenter` state-machine
//! integration for playback metadata, timing, playback rate, artwork updates, and
//! media remote control command dispatch.

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::*;

/// Default forward skip interval in seconds (`kVLCSettingPlaybackForwardSkipLength`).
pub const K_VLC_SETTING_PLAYBACK_FORWARD_SKIP_LENGTH: i64 = 60;

/// Default backward skip interval in seconds (`kVLCSettingPlaybackBackwardSkipLength`).
pub const K_VLC_SETTING_PLAYBACK_BACKWARD_SKIP_LENGTH: i64 = 60;

/// `MPMediaItemProperty` and `MPNowPlayingInfoProperty` dictionary key constants.
pub const MP_MEDIA_ITEM_PROPERTY_TITLE: &str = "MPMediaItemPropertyTitle";
pub const MP_MEDIA_ITEM_PROPERTY_ARTIST: &str = "MPMediaItemPropertyArtist";
pub const MP_MEDIA_ITEM_PROPERTY_ALBUM_TITLE: &str = "MPMediaItemPropertyAlbumTitle";
pub const MP_MEDIA_ITEM_PROPERTY_ALBUM_TRACK_NUMBER: &str = "MPMediaItemPropertyAlbumTrackNumber";
pub const MP_MEDIA_ITEM_PROPERTY_PLAYBACK_DURATION: &str = "MPMediaItemPropertyPlaybackDuration";
pub const MP_MEDIA_ITEM_PROPERTY_ARTWORK: &str = "MPMediaItemPropertyArtwork";
pub const MP_NOW_PLAYING_INFO_PROPERTY_IS_LIVE_STREAM: &str = "MPNowPlayingInfoPropertyIsLiveStream";
pub const MP_NOW_PLAYING_INFO_PROPERTY_ELAPSED_PLAYBACK_TIME: &str =
    "MPNowPlayingInfoPropertyElapsedPlaybackTime";
pub const MP_NOW_PLAYING_INFO_PROPERTY_PLAYBACK_PROGRESS: &str =
    "MPNowPlayingInfoPropertyPlaybackProgress";
pub const MP_NOW_PLAYING_INFO_PROPERTY_PLAYBACK_RATE: &str =
    "MPNowPlayingInfoPropertyPlaybackRate";

/// Player notification names observed by `VLCRemoteControlService`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum PlayerNotification {
    /// `VLCPlayerTimeAndPositionChanged`
    TimeAndPositionChanged,
    /// `VLCPlayerMetadataChangedForCurrentMedia`
    MetadataChangedForCurrentMedia,
    /// `VLCPlayerRateChanged`
    RateChanged,
    /// `VLCPlayerCurrentMediaItemChanged`
    CurrentMediaItemChanged,
    /// `VLCPlayerStateChanged`
    StateChanged,
}

impl PlayerNotification {
    /// All notifications subscribed in `-[VLCRemoteControlService init]`.
    pub const ALL_OBSERVED: [Self; 5] = [
        Self::TimeAndPositionChanged,
        Self::MetadataChangedForCurrentMedia,
        Self::RateChanged,
        Self::CurrentMediaItemChanged,
        Self::StateChanged,
    ];

    /// Upstream Objective-C notification identifier string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TimeAndPositionChanged => "VLCPlayerTimeAndPositionChanged",
            Self::MetadataChangedForCurrentMedia => "VLCPlayerMetadataChangedForCurrentMedia",
            Self::RateChanged => "VLCPlayerRateChanged",
            Self::CurrentMediaItemChanged => "VLCPlayerCurrentMediaItemChanged",
            Self::StateChanged => "VLCPlayerStateChanged",
        }
    }
}

/// Core VLC player state (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// MediaPlayer `MPNowPlayingPlaybackState` values.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MpNowPlayingPlaybackState {
    #[default]
    Unknown,
    Playing,
    Paused,
    Stopped,
    Interrupted,
}

/// Playlist repeat modes (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// MediaPlayer `MPRepeatType` values.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MpRepeatType {
    #[default]
    Off,
    One,
    All,
}

/// MediaPlayer `MPRemoteCommandHandlerStatus` values.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MpRemoteCommandHandlerStatus {
    Success,
    NoSuchContent,
    NoActionableNowPlayingItem,
    DeviceNotFound,
    CommandFailed,
}

/// Commands exposed by `MPRemoteCommandCenter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum MpRemoteCommandKind {
    Play,
    Pause,
    Stop,
    TogglePlayPause,
    NextTrack,
    PreviousTrack,
    SkipForward,
    SkipBackward,
    ChangePlaybackPosition,
    ChangeRepeatMode,
    ChangeShuffleMode,
    Rating,
    Like,
    Dislike,
    Bookmark,
    EnableLanguageOption,
    DisableLanguageOption,
    SeekForward,
    SeekBackward,
}

/// Returns the exact list of remote commands handled by `VLCRemoteControlService`,
/// matching `RemoteCommandCenterCommandsToHandle()` in `VLCRemoteControlService.m`.
pub fn remote_command_center_commands_to_handle() -> Vec<MpRemoteCommandKind> {
    vec![
        MpRemoteCommandKind::Play,
        MpRemoteCommandKind::Pause,
        MpRemoteCommandKind::Stop,
        MpRemoteCommandKind::TogglePlayPause,
        MpRemoteCommandKind::NextTrack,
        MpRemoteCommandKind::PreviousTrack,
        MpRemoteCommandKind::SkipForward,
        MpRemoteCommandKind::SkipBackward,
        MpRemoteCommandKind::ChangePlaybackPosition,
    ]
}

/// Event delivered by `MPRemoteCommandCenter` to `remoteCommandEvent:`.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteCommandEvent {
    pub command: MpRemoteCommandKind,
    pub position_time_sec: Option<f64>,
    pub repeat_type: Option<MpRepeatType>,
    pub description: String,
}

impl RemoteCommandEvent {
    pub fn simple(command: MpRemoteCommandKind) -> Self {
        Self {
            command,
            position_time_sec: None,
            repeat_type: None,
            description: format!("{command:?}"),
        }
    }

    pub fn change_playback_position(position_time_sec: f64) -> Self {
        Self {
            command: MpRemoteCommandKind::ChangePlaybackPosition,
            position_time_sec: Some(position_time_sec),
            repeat_type: None,
            description: format!("ChangePlaybackPosition({position_time_sec})"),
        }
    }

    pub fn change_repeat_mode(repeat_type: MpRepeatType) -> Self {
        Self {
            command: MpRemoteCommandKind::ChangeRepeatMode,
            position_time_sec: None,
            repeat_type: Some(repeat_type),
            description: format!("ChangeRepeatMode({repeat_type:?})"),
        }
    }
}

/// Representation of `MPMediaItemArtwork` / `NSImage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaArtwork {
    pub width: u32,
    pub height: u32,
    pub is_placeholder: bool,
    pub label: String,
}

impl MediaArtwork {
    pub fn placeholder(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            is_placeholder: true,
            label: "VLCNoArtImage".to_owned(),
        }
    }

    pub fn thumbnail(width: u32, height: u32, label: impl Into<String>) -> Self {
        Self {
            width,
            height,
            is_placeholder: false,
            label: label.into(),
        }
    }
}

/// Typed value stored in the `MPNowPlayingInfoCenter.nowPlayingInfo` dictionary.
#[derive(Debug, Clone, PartialEq)]
pub enum NowPlayingValue {
    Vlc(VlcValue),
    Double(f64),
    Artwork(MediaArtwork),
}

/// Metadata snapshot of a `VLCInputItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItem {
    /// Identity handle used to match async thumbnail completion against `currentMedia`.
    pub item_id: u64,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// Numeric string or integer parsed like `[inputItem.trackNumber intValue]`.
    pub track_number: Option<String>,
    pub duration: VlcTick,
}

impl Default for VlcInputItem {
    fn default() -> Self {
        Self {
            item_id: 0,
            title: None,
            artist: None,
            album: None,
            track_number: None,
            duration: VLC_TICK_INVALID,
        }
    }
}

impl VlcInputItem {
    /// Parses `track_number` following Objective-C `-[NSString intValue]` semantics
    /// (leading whitespace + optional sign + decimal digits; `0` if absent or invalid).
    pub fn track_number_int_value(&self) -> i32 {
        let Some(raw) = self.track_number.as_deref() else {
            return 0;
        };
        let s = raw.trim_start();
        let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
            (true, r)
        } else if let Some(r) = s.strip_prefix('+') {
            (false, r)
        } else {
            (false, s)
        };
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return 0;
        }
        let mag = digits.parse::<i64>().unwrap_or(0);
        let signed = if neg { -mag } else { mag };
        signed.clamp(i32::MIN as i64, i32::MAX as i64) as i32
    }
}

/// Representation of `MPNowPlayingInfoCenter`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MpNowPlayingInfoCenter {
    pub playback_state: MpNowPlayingPlaybackState,
    pub now_playing_info: Option<BTreeMap<String, NowPlayingValue>>,
}

impl MpNowPlayingInfoCenter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads an existing dictionary or initializes an empty one if `now_playing_info` was `None`,
    /// mirroring `[nowPlayingInfoCenter.nowPlayingInfo mutableCopy]` followed by dictionary updates.
    fn edit_or_create_info(&mut self, edit: impl FnOnce(&mut BTreeMap<String, NowPlayingValue>)) {
        let mut dict = self.now_playing_info.clone().unwrap_or_default();
        edit(&mut dict);
        self.now_playing_info = Some(dict);
    }
}

/// State of an individual `MPRemoteCommand`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteCommandState {
    pub enabled: bool,
    pub subscribed: bool,
    pub preferred_intervals: Vec<i64>,
}

impl Default for RemoteCommandState {
    fn default() -> Self {
        Self {
            enabled: true,
            subscribed: false,
            preferred_intervals: Vec::new(),
        }
    }
}

/// Representation of `MPRemoteCommandCenter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpRemoteCommandCenter {
    pub commands: BTreeMap<MpRemoteCommandKind, RemoteCommandState>,
}

impl Default for MpRemoteCommandCenter {
    fn default() -> Self {
        Self::new()
    }
}

impl MpRemoteCommandCenter {
    pub fn new() -> Self {
        let all = [
            MpRemoteCommandKind::Play,
            MpRemoteCommandKind::Pause,
            MpRemoteCommandKind::Stop,
            MpRemoteCommandKind::TogglePlayPause,
            MpRemoteCommandKind::NextTrack,
            MpRemoteCommandKind::PreviousTrack,
            MpRemoteCommandKind::SkipForward,
            MpRemoteCommandKind::SkipBackward,
            MpRemoteCommandKind::ChangePlaybackPosition,
            MpRemoteCommandKind::ChangeRepeatMode,
            MpRemoteCommandKind::ChangeShuffleMode,
            MpRemoteCommandKind::Rating,
            MpRemoteCommandKind::Like,
            MpRemoteCommandKind::Dislike,
            MpRemoteCommandKind::Bookmark,
            MpRemoteCommandKind::EnableLanguageOption,
            MpRemoteCommandKind::DisableLanguageOption,
            MpRemoteCommandKind::SeekForward,
            MpRemoteCommandKind::SeekBackward,
        ];
        let mut commands = BTreeMap::new();
        for cmd in all {
            commands.insert(cmd, RemoteCommandState::default());
        }
        Self { commands }
    }

    pub fn set_enabled(&mut self, cmd: MpRemoteCommandKind, enabled: bool) {
        self.commands.entry(cmd).or_default().enabled = enabled;
    }

    pub fn set_subscribed(&mut self, cmd: MpRemoteCommandKind, subscribed: bool) {
        self.commands.entry(cmd).or_default().subscribed = subscribed;
    }

    pub fn set_preferred_intervals(&mut self, cmd: MpRemoteCommandKind, intervals: Vec<i64>) {
        self.commands.entry(cmd).or_default().preferred_intervals = intervals;
    }

    pub fn get(&self, cmd: MpRemoteCommandKind) -> Option<&RemoteCommandState> {
        self.commands.get(&cmd)
    }
}

/// Abstract interface for `VLCPlayerController`.
pub trait PlayerController {
    fn player_state(&self) -> VlcPlayerState;
    fn current_media(&self) -> Option<&VlcInputItem>;
    fn time(&self) -> VlcTick;
    fn position(&self) -> f64;
    fn playback_rate(&self) -> f64;
    fn toggle_play_pause(&mut self);
    fn jump_forward_medium(&mut self);
    fn jump_backward_medium(&mut self);
    fn set_time_fast(&mut self, time: VlcTick);
}

/// Abstract interface for `VLCPlayQueueController`.
pub trait PlayQueueController {
    fn resume_playback(&mut self);
    fn start_play_queue(&mut self) -> VlcResult<()>;
    fn pause_playback(&mut self);
    fn stop_playback(&mut self);
    fn play_next_item(&mut self) -> VlcResult<()>;
    fn play_previous_item(&mut self) -> VlcResult<()>;
    fn set_playback_repeat(&mut self, repeat: VlcPlaylistPlaybackRepeat);
    fn playback_order(&self) -> VlcPlaylistPlaybackOrder;
    fn set_playback_order(&mut self, order: VlcPlaylistPlaybackOrder);
}

/// Default in-memory `VLCPlayerController` model for pure-Rust hosts and tests.
#[derive(Debug, Clone, PartialEq)]
pub struct DefaultPlayerController {
    pub state: VlcPlayerState,
    pub current_media: Option<VlcInputItem>,
    pub time: VlcTick,
    pub position: f64,
    pub playback_rate: f64,
    pub medium_jump_step: VlcTick,
}

impl Default for DefaultPlayerController {
    fn default() -> Self {
        Self {
            state: VlcPlayerState::Stopped,
            current_media: None,
            time: VLC_TICK_INVALID,
            position: 0.0,
            playback_rate: 1.0,
            medium_jump_step: vlc_tick_from_sec(K_VLC_SETTING_PLAYBACK_FORWARD_SKIP_LENGTH),
        }
    }
}

impl PlayerController for DefaultPlayerController {
    fn player_state(&self) -> VlcPlayerState {
        self.state
    }

    fn current_media(&self) -> Option<&VlcInputItem> {
        self.current_media.as_ref()
    }

    fn time(&self) -> VlcTick {
        self.time
    }

    fn position(&self) -> f64 {
        self.position
    }

    fn playback_rate(&self) -> f64 {
        self.playback_rate
    }

    fn toggle_play_pause(&mut self) {
        self.state = match self.state {
            VlcPlayerState::Playing => VlcPlayerState::Paused,
            VlcPlayerState::Paused | VlcPlayerState::Stopped | VlcPlayerState::Started => {
                VlcPlayerState::Playing
            }
            VlcPlayerState::Stopping => VlcPlayerState::Stopping,
        };
    }

    fn jump_forward_medium(&mut self) {
        self.time = self.time.saturating_add(self.medium_jump_step);
    }

    fn jump_backward_medium(&mut self) {
        self.time = self.time.saturating_sub(self.medium_jump_step).max(0);
    }

    fn set_time_fast(&mut self, time: VlcTick) {
        self.time = time.max(0);
    }
}

/// Default in-memory `VLCPlayQueueController` model for pure-Rust hosts and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultPlayQueueController {
    pub has_items: bool,
    pub active: bool,
    pub paused: bool,
    pub current_index: usize,
    pub item_count: usize,
    pub repeat: VlcPlaylistPlaybackRepeat,
    pub order: VlcPlaylistPlaybackOrder,
}

impl Default for DefaultPlayQueueController {
    fn default() -> Self {
        Self {
            has_items: false,
            active: false,
            paused: false,
            current_index: 0,
            item_count: 0,
            repeat: VlcPlaylistPlaybackRepeat::None,
            order: VlcPlaylistPlaybackOrder::Normal,
        }
    }
}

impl PlayQueueController for DefaultPlayQueueController {
    fn resume_playback(&mut self) {
        self.active = true;
        self.paused = false;
    }

    fn start_play_queue(&mut self) -> VlcResult<()> {
        if !self.has_items || self.item_count == 0 {
            return Err(VlcError::NotFound("no playable item in queue".to_owned()));
        }
        self.active = true;
        self.paused = false;
        Ok(())
    }

    fn pause_playback(&mut self) {
        self.paused = true;
    }

    fn stop_playback(&mut self) {
        self.active = false;
        self.paused = false;
    }

    fn play_next_item(&mut self) -> VlcResult<()> {
        if self.item_count == 0 || self.current_index + 1 >= self.item_count {
            return Err(VlcError::Eof);
        }
        self.current_index += 1;
        Ok(())
    }

    fn play_previous_item(&mut self) -> VlcResult<()> {
        if self.item_count == 0 || self.current_index == 0 {
            return Err(VlcError::Eof);
        }
        self.current_index -= 1;
        Ok(())
    }

    fn set_playback_repeat(&mut self, repeat: VlcPlaylistPlaybackRepeat) {
        self.repeat = repeat;
    }

    fn playback_order(&self) -> VlcPlaylistPlaybackOrder {
        self.order
    }

    fn set_playback_order(&mut self, order: VlcPlaylistPlaybackOrder) {
        self.order = order;
    }
}

/// Converts floating-point seconds (e.g. `MPChangePlaybackPositionCommandEvent.positionTime`)
/// into `VlcTick`, preserving sub-second precision when finite.
fn vlc_tick_from_sec_f64(sec: f64) -> VlcTick {
    if !sec.is_finite() {
        return VLC_TICK_INVALID;
    }
    let scaled = sec * (CLOCK_FREQ as f64);
    if scaled >= (i64::MAX as f64) {
        i64::MAX
    } else if scaled <= (i64::MIN as f64) {
        i64::MIN
    } else {
        scaled.round() as VlcTick
    }
}

/// Pure-Rust port of `VLCRemoteControlService`.
pub struct VlcRemoteControlService<P, Q> {
    pub player_controller: P,
    pub play_queue_controller: Q,
    pub now_playing_info_center: MpNowPlayingInfoCenter,
    pub command_center: MpRemoteCommandCenter,
    pub default_no_art_image: Option<MediaArtwork>,
    observed_notifications: Vec<PlayerNotification>,
    pending_thumbnail_item_id: Option<u64>,
    unhandled_event_logs: Vec<String>,
}

impl<P, Q> fmt::Debug for VlcRemoteControlService<P, Q>
where
    P: fmt::Debug,
    Q: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcRemoteControlService")
            .field("player_controller", &self.player_controller)
            .field("play_queue_controller", &self.play_queue_controller)
            .field("now_playing_info_center", &self.now_playing_info_center)
            .field("command_center", &self.command_center)
            .field("default_no_art_image", &self.default_no_art_image)
            .field("observed_notifications", &self.observed_notifications)
            .field("pending_thumbnail_item_id", &self.pending_thumbnail_item_id)
            .field("unhandled_event_logs", &self.unhandled_event_logs)
            .finish()
    }
}

impl<P, Q> VlcRemoteControlService<P, Q>
where
    P: PlayerController,
    Q: PlayQueueController,
{
    /// Equivalent to `-[VLCRemoteControlService init]`.
    pub fn new(player_controller: P, play_queue_controller: Q) -> Self {
        Self {
            player_controller,
            play_queue_controller,
            now_playing_info_center: MpNowPlayingInfoCenter::new(),
            command_center: MpRemoteCommandCenter::new(),
            default_no_art_image: Some(MediaArtwork::placeholder(512, 512)),
            observed_notifications: PlayerNotification::ALL_OBSERVED.to_vec(),
            pending_thumbnail_item_id: None,
            unhandled_event_logs: Vec::new(),
        }
    }

    /// Returns the notifications currently observed by this service instance.
    pub fn observed_notifications(&self) -> &[PlayerNotification] {
        &self.observed_notifications
    }

    /// Returns the item ID for which an asynchronous thumbnail lookup was initiated, if any.
    pub fn pending_thumbnail_item_id(&self) -> Option<u64> {
        self.pending_thumbnail_item_id
    }

    /// Returns debug log entries recorded for unhandled remote control events.
    pub fn unhandled_event_logs(&self) -> &[String] {
        &self.unhandled_event_logs
    }

    /// Dispatches a player notification to the corresponding handler method.
    pub fn handle_notification(&mut self, notification: PlayerNotification) {
        if !self.observed_notifications.contains(&notification) {
            return;
        }
        match notification {
            PlayerNotification::TimeAndPositionChanged => self.playback_position_updated(),
            PlayerNotification::MetadataChangedForCurrentMedia
            | PlayerNotification::CurrentMediaItemChanged => {
                self.meta_data_changed_for_current_media()
            }
            PlayerNotification::RateChanged => self.playback_rate_changed(),
            PlayerNotification::StateChanged => self.playback_state_changed(),
        }
    }

    /// Equivalent to `-[VLCRemoteControlService playbackStateChanged:]`.
    pub fn playback_state_changed(&mut self) {
        let player_state = self.player_controller.player_state();
        self.now_playing_info_center.playback_state = match player_state {
            VlcPlayerState::Playing => MpNowPlayingPlaybackState::Playing,
            VlcPlayerState::Paused => MpNowPlayingPlaybackState::Paused,
            VlcPlayerState::Stopped | VlcPlayerState::Stopping => MpNowPlayingPlaybackState::Stopped,
            VlcPlayerState::Started => MpNowPlayingPlaybackState::Unknown,
        };
    }

    /// Equivalent to `-[VLCRemoteControlService playbackPositionUpdated:]`.
    pub fn playback_position_updated(&mut self) {
        let time = self.player_controller.time();
        let position = self.player_controller.position();
        self.now_playing_info_center.edit_or_create_info(|dict| {
            Self::set_time_information_for_dictionary(dict, time, position);
        });
    }

    /// Equivalent to `-[VLCRemoteControlService playbackRateChanged:]`.
    pub fn playback_rate_changed(&mut self) {
        let rate = self.player_controller.playback_rate();
        self.now_playing_info_center.edit_or_create_info(|dict| {
            Self::set_rate_information_for_dictionary(dict, rate);
        });
    }

    /// Equivalent to `-[VLCRemoteControlService metaDataChangedForCurrentMedia:]`.
    pub fn meta_data_changed_for_current_media(&mut self) {
        let time = self.player_controller.time();
        let position = self.player_controller.position();
        let rate = self.player_controller.playback_rate();
        let input_item = self.player_controller.current_media().cloned();

        let mut track_info = BTreeMap::new();
        Self::set_time_information_for_dictionary(&mut track_info, time, position);
        Self::set_rate_information_for_dictionary(&mut track_info, rate);

        if let Some(ref item) = input_item {
            if let Some(ref title) = item.title {
                track_info.insert(
                    MP_MEDIA_ITEM_PROPERTY_TITLE.to_owned(),
                    NowPlayingValue::Vlc(VlcValue::String(title.clone())),
                );
            }
            if let Some(ref artist) = item.artist {
                track_info.insert(
                    MP_MEDIA_ITEM_PROPERTY_ARTIST.to_owned(),
                    NowPlayingValue::Vlc(VlcValue::String(artist.clone())),
                );
            }
            if let Some(ref album) = item.album {
                track_info.insert(
                    MP_MEDIA_ITEM_PROPERTY_ALBUM_TITLE.to_owned(),
                    NowPlayingValue::Vlc(VlcValue::String(album.clone())),
                );
            }
            track_info.insert(
                MP_MEDIA_ITEM_PROPERTY_ALBUM_TRACK_NUMBER.to_owned(),
                NowPlayingValue::Vlc(VlcValue::Int(item.track_number_int_value() as i64)),
            );

            let duration = item.duration;
            track_info.insert(
                MP_MEDIA_ITEM_PROPERTY_PLAYBACK_DURATION.to_owned(),
                NowPlayingValue::Vlc(VlcValue::Int(sec_from_vlc_tick(duration))),
            );
            track_info.insert(
                MP_NOW_PLAYING_INFO_PROPERTY_IS_LIVE_STREAM.to_owned(),
                NowPlayingValue::Vlc(VlcValue::Bool(duration <= 0)),
            );

            if let Some(ref cover_art) = self.default_no_art_image {
                track_info.insert(
                    MP_MEDIA_ITEM_PROPERTY_ARTWORK.to_owned(),
                    NowPlayingValue::Artwork(cover_art.clone()),
                );
            }

            self.pending_thumbnail_item_id = Some(item.item_id);
        } else {
            // Mirrors ObjC nil-messaging on `inputItem`: duration evaluates to 0,
            // trackNumber intValue evaluates to 0, and `duration <= 0` is true.
            track_info.insert(
                MP_MEDIA_ITEM_PROPERTY_ALBUM_TRACK_NUMBER.to_owned(),
                NowPlayingValue::Vlc(VlcValue::Int(0)),
            );
            track_info.insert(
                MP_MEDIA_ITEM_PROPERTY_PLAYBACK_DURATION.to_owned(),
                NowPlayingValue::Vlc(VlcValue::Int(sec_from_vlc_tick(0))),
            );
            track_info.insert(
                MP_NOW_PLAYING_INFO_PROPERTY_IS_LIVE_STREAM.to_owned(),
                NowPlayingValue::Vlc(VlcValue::Bool(true)),
            );
            self.pending_thumbnail_item_id = None;
        }

        self.now_playing_info_center.now_playing_info = Some(track_info);
    }

    /// Completion callback for `VLCLibraryImageCache thumbnailForInputItem:withCompletion:`.
    /// Updates `MPMediaItemPropertyArtwork` only if `item_id` still matches `currentMedia`.
    pub fn complete_thumbnail_fetch(&mut self, item_id: u64, cover_art: MediaArtwork) -> bool {
        let matches_current = self
            .player_controller
            .current_media()
            .is_some_and(|item| item.item_id == item_id);
        if !matches_current {
            return false;
        }

        if let Some(ref mut info) = self.now_playing_info_center.now_playing_info {
            info.insert(
                MP_MEDIA_ITEM_PROPERTY_ARTWORK.to_owned(),
                NowPlayingValue::Artwork(cover_art),
            );
        }
        if self.pending_thumbnail_item_id == Some(item_id) {
            self.pending_thumbnail_item_id = None;
        }
        true
    }

    /// Equivalent to `-[VLCRemoteControlService setTimeInformationForDictionary:]`.
    pub fn set_time_information_for_dictionary(
        dictionary: &mut BTreeMap<String, NowPlayingValue>,
        time: VlcTick,
        position: f64,
    ) {
        dictionary.insert(
            MP_NOW_PLAYING_INFO_PROPERTY_ELAPSED_PLAYBACK_TIME.to_owned(),
            NowPlayingValue::Vlc(VlcValue::Int(sec_from_vlc_tick(time))),
        );
        dictionary.insert(
            MP_NOW_PLAYING_INFO_PROPERTY_PLAYBACK_PROGRESS.to_owned(),
            NowPlayingValue::Double(position),
        );
    }

    /// Equivalent to `-[VLCRemoteControlService setRateInformationForDictionary:]`.
    pub fn set_rate_information_for_dictionary(
        dictionary: &mut BTreeMap<String, NowPlayingValue>,
        playback_rate: f64,
    ) {
        dictionary.insert(
            MP_NOW_PLAYING_INFO_PROPERTY_PLAYBACK_RATE.to_owned(),
            NowPlayingValue::Double(playback_rate),
        );
    }

    /// Equivalent to `-[VLCRemoteControlService subscribeToRemoteCommands]`.
    pub fn subscribe_to_remote_commands(&mut self) {
        let disabled_commands = [
            MpRemoteCommandKind::Rating,
            MpRemoteCommandKind::Like,
            MpRemoteCommandKind::Dislike,
            MpRemoteCommandKind::Bookmark,
            MpRemoteCommandKind::EnableLanguageOption,
            MpRemoteCommandKind::DisableLanguageOption,
            MpRemoteCommandKind::SeekForward,
            MpRemoteCommandKind::SeekBackward,
        ];
        for cmd in disabled_commands {
            self.command_center.set_enabled(cmd, false);
        }

        self.command_center.set_preferred_intervals(
            MpRemoteCommandKind::SkipForward,
            vec![K_VLC_SETTING_PLAYBACK_FORWARD_SKIP_LENGTH],
        );
        self.command_center.set_preferred_intervals(
            MpRemoteCommandKind::SkipBackward,
            vec![K_VLC_SETTING_PLAYBACK_BACKWARD_SKIP_LENGTH],
        );

        for cmd in remote_command_center_commands_to_handle() {
            self.command_center.set_subscribed(cmd, true);
        }
    }

    /// Equivalent to `-[VLCRemoteControlService unsubscribeFromRemoteCommands]`.
    pub fn unsubscribe_from_remote_commands(&mut self) {
        self.now_playing_info_center.now_playing_info = None;

        for cmd in remote_command_center_commands_to_handle() {
            self.command_center.set_subscribed(cmd, false);
        }
    }

    /// Equivalent to `-[VLCRemoteControlService remoteCommandEvent:]`.
    pub fn remote_command_event(
        &mut self,
        event: &RemoteCommandEvent,
    ) -> MpRemoteCommandHandlerStatus {
        match event.command {
            MpRemoteCommandKind::Play => {
                if self.player_controller.player_state() == VlcPlayerState::Paused {
                    self.play_queue_controller.resume_playback();
                    return MpRemoteCommandHandlerStatus::Success;
                }
                if self.play_queue_controller.start_play_queue().is_ok() {
                    MpRemoteCommandHandlerStatus::Success
                } else {
                    MpRemoteCommandHandlerStatus::NoActionableNowPlayingItem
                }
            }
            MpRemoteCommandKind::Pause => {
                self.play_queue_controller.pause_playback();
                MpRemoteCommandHandlerStatus::Success
            }
            MpRemoteCommandKind::Stop => {
                self.play_queue_controller.stop_playback();
                MpRemoteCommandHandlerStatus::Success
            }
            MpRemoteCommandKind::TogglePlayPause => {
                self.player_controller.toggle_play_pause();
                MpRemoteCommandHandlerStatus::Success
            }
            MpRemoteCommandKind::NextTrack => {
                if self.play_queue_controller.play_next_item().is_ok() {
                    MpRemoteCommandHandlerStatus::Success
                } else {
                    MpRemoteCommandHandlerStatus::CommandFailed
                }
            }
            MpRemoteCommandKind::PreviousTrack => {
                if self.play_queue_controller.play_previous_item().is_ok() {
                    MpRemoteCommandHandlerStatus::Success
                } else {
                    MpRemoteCommandHandlerStatus::CommandFailed
                }
            }
            MpRemoteCommandKind::SkipForward => {
                self.player_controller.jump_forward_medium();
                MpRemoteCommandHandlerStatus::Success
            }
            MpRemoteCommandKind::SkipBackward => {
                self.player_controller.jump_backward_medium();
                MpRemoteCommandHandlerStatus::Success
            }
            MpRemoteCommandKind::ChangePlaybackPosition => {
                let pos_sec = event.position_time_sec.unwrap_or(0.0);
                self.player_controller
                    .set_time_fast(vlc_tick_from_sec_f64(pos_sec));
                MpRemoteCommandHandlerStatus::Success
            }
            MpRemoteCommandKind::ChangeRepeatMode => {
                let repeat_type = event.repeat_type.unwrap_or(MpRepeatType::Off);
                let repeat = match repeat_type {
                    MpRepeatType::All => VlcPlaylistPlaybackRepeat::All,
                    MpRepeatType::One => VlcPlaylistPlaybackRepeat::Current,
                    MpRepeatType::Off => VlcPlaylistPlaybackRepeat::None,
                };
                self.play_queue_controller.set_playback_repeat(repeat);
                MpRemoteCommandHandlerStatus::Success
            }
            MpRemoteCommandKind::ChangeShuffleMode => {
                let next_order = match self.play_queue_controller.playback_order() {
                    VlcPlaylistPlaybackOrder::Normal => VlcPlaylistPlaybackOrder::Random,
                    VlcPlaylistPlaybackOrder::Random => VlcPlaylistPlaybackOrder::Normal,
                };
                self.play_queue_controller.set_playback_order(next_order);
                MpRemoteCommandHandlerStatus::Success
            }
            _ => {
                self.unhandled_event_logs.push(format!(
                    "remoteCommandEvent: Wasn't able to handle remote control event: {}",
                    event.description
                ));
                MpRemoteCommandHandlerStatus::CommandFailed
            }
        }
    }
}

impl<P, Q> Drop for VlcRemoteControlService<P, Q> {
    /// Equivalent to `-[VLCRemoteControlService dealloc]`.
    fn drop(&mut self) {
        self.observed_notifications.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_service() -> VlcRemoteControlService<DefaultPlayerController, DefaultPlayQueueController>
    {
        VlcRemoteControlService::new(
            DefaultPlayerController::default(),
            DefaultPlayQueueController::default(),
        )
    }

    #[test]
    fn subscribe_and_unsubscribe_configure_commands_and_clear_now_playing() {
        let mut svc = make_service();
        assert_eq!(svc.observed_notifications().len(), 5);

        svc.subscribe_to_remote_commands();

        for disabled in [
            MpRemoteCommandKind::Rating,
            MpRemoteCommandKind::Like,
            MpRemoteCommandKind::Dislike,
            MpRemoteCommandKind::Bookmark,
            MpRemoteCommandKind::EnableLanguageOption,
            MpRemoteCommandKind::DisableLanguageOption,
            MpRemoteCommandKind::SeekForward,
            MpRemoteCommandKind::SeekBackward,
        ] {
            assert!(!svc.command_center.get(disabled).unwrap().enabled);
        }

        assert_eq!(
            svc.command_center
                .get(MpRemoteCommandKind::SkipForward)
                .unwrap()
                .preferred_intervals,
            vec![60]
        );
        assert_eq!(
            svc.command_center
                .get(MpRemoteCommandKind::SkipBackward)
                .unwrap()
                .preferred_intervals,
            vec![60]
        );

        let handled = remote_command_center_commands_to_handle();
        assert_eq!(handled.len(), 9);
        for cmd in &handled {
            assert!(svc.command_center.get(*cmd).unwrap().subscribed);
        }

        svc.meta_data_changed_for_current_media();
        assert!(svc.now_playing_info_center.now_playing_info.is_some());

        svc.unsubscribe_from_remote_commands();
        assert!(svc.now_playing_info_center.now_playing_info.is_none());
        for cmd in &handled {
            assert!(!svc.command_center.get(*cmd).unwrap().subscribed);
        }
    }

    #[test]
    fn metadata_and_thumbnail_completion_respect_current_media_identity() {
        let mut svc = make_service();
        svc.player_controller.time = vlc_tick_from_sec(42);
        svc.player_controller.position = 0.25;
        svc.player_controller.playback_rate = 1.5;
        svc.player_controller.current_media = Some(VlcInputItem {
            item_id: 101,
            title: Some("Track One".to_owned()),
            artist: Some("Artist A".to_owned()),
            album: Some("Album X".to_owned()),
            track_number: Some(" 07".to_owned()),
            duration: vlc_tick_from_sec(180),
        });

        svc.handle_notification(PlayerNotification::MetadataChangedForCurrentMedia);
        let info = svc
            .now_playing_info_center
            .now_playing_info
            .as_ref()
            .unwrap();
        assert_eq!(
            info.get(MP_MEDIA_ITEM_PROPERTY_TITLE),
            Some(&NowPlayingValue::Vlc(VlcValue::String(
                "Track One".to_owned()
            )))
        );
        assert_eq!(
            info.get(MP_MEDIA_ITEM_PROPERTY_ALBUM_TRACK_NUMBER),
            Some(&NowPlayingValue::Vlc(VlcValue::Int(7)))
        );
        assert_eq!(
            info.get(MP_MEDIA_ITEM_PROPERTY_PLAYBACK_DURATION),
            Some(&NowPlayingValue::Vlc(VlcValue::Int(180)))
        );
        assert_eq!(
            info.get(MP_NOW_PLAYING_INFO_PROPERTY_IS_LIVE_STREAM),
            Some(&NowPlayingValue::Vlc(VlcValue::Bool(false)))
        );
        assert_eq!(
            info.get(MP_NOW_PLAYING_INFO_PROPERTY_ELAPSED_PLAYBACK_TIME),
            Some(&NowPlayingValue::Vlc(VlcValue::Int(42)))
        );
        assert_eq!(
            info.get(MP_NOW_PLAYING_INFO_PROPERTY_PLAYBACK_RATE),
            Some(&NowPlayingValue::Double(1.5))
        );

        // Stale completion from a previous item is ignored.
        let stale = MediaArtwork::thumbnail(256, 256, "stale");
        assert!(!svc.complete_thumbnail_fetch(99, stale));

        // Matching completion replaces the placeholder artwork.
        let fresh = MediaArtwork::thumbnail(512, 512, "cover-101");
        assert!(svc.complete_thumbnail_fetch(101, fresh.clone()));
        assert_eq!(
            svc.now_playing_info_center
                .now_playing_info
                .as_ref()
                .unwrap()
                .get(MP_MEDIA_ITEM_PROPERTY_ARTWORK),
            Some(&NowPlayingValue::Artwork(fresh))
        );
    }

    #[test]
    fn playback_state_transitions_and_remote_commands() {
        let mut svc = make_service();
        svc.player_controller.state = VlcPlayerState::Playing;
        svc.handle_notification(PlayerNotification::StateChanged);
        assert_eq!(
            svc.now_playing_info_center.playback_state,
            MpNowPlayingPlaybackState::Playing
        );

        svc.player_controller.state = VlcPlayerState::Stopping;
        svc.handle_notification(PlayerNotification::StateChanged);
        assert_eq!(
            svc.now_playing_info_center.playback_state,
            MpNowPlayingPlaybackState::Stopped
        );

        // Play when not paused and queue empty -> NoActionableNowPlayingItem.
        svc.player_controller.state = VlcPlayerState::Stopped;
        assert_eq!(
            svc.remote_command_event(&RemoteCommandEvent::simple(MpRemoteCommandKind::Play)),
            MpRemoteCommandHandlerStatus::NoActionableNowPlayingItem
        );

        // Play when paused -> resumes playback.
        svc.player_controller.state = VlcPlayerState::Paused;
        assert_eq!(
            svc.remote_command_event(&RemoteCommandEvent::simple(MpRemoteCommandKind::Play)),
            MpRemoteCommandHandlerStatus::Success
        );
        assert!(svc.play_queue_controller.active);
        assert!(!svc.play_queue_controller.paused);

        // Seek, skip, repeat, and shuffle commands.
        assert_eq!(
            svc.remote_command_event(&RemoteCommandEvent::change_playback_position(12.5)),
            MpRemoteCommandHandlerStatus::Success
        );
        assert_eq!(svc.player_controller.time, vlc_tick_from_ms(12_500));

        assert_eq!(
            svc.remote_command_event(&RemoteCommandEvent::change_repeat_mode(MpRepeatType::One)),
            MpRemoteCommandHandlerStatus::Success
        );
        assert_eq!(
            svc.play_queue_controller.repeat,
            VlcPlaylistPlaybackRepeat::Current
        );

        assert_eq!(
            svc.remote_command_event(&RemoteCommandEvent::simple(
                MpRemoteCommandKind::ChangeShuffleMode
            )),
            MpRemoteCommandHandlerStatus::Success
        );
        assert_eq!(
            svc.play_queue_controller.order,
            VlcPlaylistPlaybackOrder::Random
        );

        // Unhandled command logs and fails.
        assert_eq!(
            svc.remote_command_event(&RemoteCommandEvent::simple(MpRemoteCommandKind::Bookmark)),
            MpRemoteCommandHandlerStatus::CommandFailed
        );
        assert_eq!(svc.unhandled_event_logs().len(), 1);
    }
}
