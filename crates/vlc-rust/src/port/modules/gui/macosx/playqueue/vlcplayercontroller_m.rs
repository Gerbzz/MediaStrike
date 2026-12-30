//! Pure-Rust port of `modules/gui/macosx/playqueue/VLCPlayerController.m`.
//!
//! Upstream source: `videolan/vlc` — `modules/gui/macosx/playqueue/VLCPlayerController.m`
//! (and companion header `modules/gui/macosx/playqueue/VLCPlayerController.h`).
//! Copyright (C) 2019 VLC authors and VideoLAN.
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later), compatible with LGPL-2.1-or-later core player definitions.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Notification keys & constants (VLCPlayerController.m lines 55-101)
// ---------------------------------------------------------------------------

pub const VLC_PLAYER_ELEMENTARY_STREAM_ID: &str = "VLCPlayerElementaryStreamID";
pub const VLC_TICK_KEY: &str = "VLCTick";
pub const VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED: &str = "VLCPlayerCurrentMediaItemChanged";
pub const VLC_PLAYER_METADATA_CHANGED_FOR_CURRENT_MEDIA: &str =
    "VLCPlayerMetadataChangedForCurrentMedia";
pub const VLC_PLAYER_STATE_CHANGED: &str = "VLCPlayerStateChanged";
pub const VLC_PLAYER_STATE_DID_CHANGE_DISTRIBUTED: &str = "VLCPlayerStateDidChange";
pub const VLC_PLAYER_ERROR_CHANGED: &str = "VLCPlayerErrorChanged";
pub const VLC_PLAYER_BUFFER_FILL: &str = "VLCPlayerBufferFill";
pub const VLC_PLAYER_BUFFER_CHANGED: &str = "VLCPlayerBufferChanged";
pub const VLC_PLAYER_RATE_CHANGED: &str = "VLCPlayerRateChanged";
pub const VLC_PLAYER_CAPABILITIES_CHANGED: &str = "VLCPlayerCapabilitiesChanged";
pub const VLC_PLAYER_TIME_AND_POSITION_CHANGED: &str = "VLCPlayerTimeAndPositionChanged";
pub const VLC_PLAYER_LENGTH_CHANGED: &str = "VLCPlayerLengthChanged";
pub const VLC_PLAYER_TITLE_SELECTION_CHANGED: &str = "VLCPlayerTitleSelectionChanged";
pub const VLC_PLAYER_TITLE_LIST_CHANGED: &str = "VLCPlayerTitleListChanged";
pub const VLC_PLAYER_CHAPTER_SELECTION_CHANGED: &str = "VLCPlayerChapterSelectionChanged";
pub const VLC_PLAYER_PROGRAM_SELECTION_CHANGED: &str = "VLCPlayerProgramSelectionChanged";
pub const VLC_PLAYER_PROGRAM_LIST_CHANGED: &str = "VLCPlayerProgramListChanged";
pub const VLC_PLAYER_AB_LOOP_STATE_CHANGED: &str = "VLCPlayerABLoopStateChanged";
pub const VLC_PLAYER_TELETEXT_MENU_AVAILABLE: &str = "VLCPlayerTeletextMenuAvailable";
pub const VLC_PLAYER_TELETEXT_ENABLED: &str = "VLCPlayerTeletextEnabled";
pub const VLC_PLAYER_TELETEXT_PAGE_CHANGED: &str = "VLCPlayerTeletextPageChanged";
pub const VLC_PLAYER_TELETEXT_TRANSPARENCY_CHANGED: &str =
    "VLCPlayerTeletextTransparencyChanged";
pub const VLC_PLAYER_AUDIO_DELAY_CHANGED: &str = "VLCPlayerAudioDelayChanged";
pub const VLC_PLAYER_SUBTITLES_DELAY_CHANGED: &str = "VLCPlayerSubtitlesDelayChanged";
pub const VLC_PLAYER_DELAY_CHANGED_FOR_SPECIFIC_ELEMENTARY_STREAM: &str =
    "VLCPlayerDelayChangedForSpecificElementaryStream";
pub const VLC_PLAYER_SUBTITLES_FPS_CHANGED: &str = "VLCPlayerSubtitlesFPSChanged";
pub const VLC_PLAYER_SUBTITLE_TEXT_SCALING_FACTOR_CHANGED: &str =
    "VLCPlayerSubtitleTextScalingFactorChanged";
pub const VLC_PLAYER_RECORDING_CHANGED: &str = "VLCPlayerRecordingChanged";
pub const VLC_PLAYER_RENDERER_CHANGED: &str = "VLCPlayerRendererChanged";
pub const VLC_PLAYER_INPUT_STATS: &str = "VLCPlayerInputStats";
pub const VLC_PLAYER_STATISTICS_UPDATED: &str = "VLCPlayerStatisticsUpdated";
pub const VLC_PLAYER_TRACK_LIST_CHANGED: &str = "VLCPlayerTrackListChanged";
pub const VLC_PLAYER_TRACK_SELECTION_CHANGED: &str = "VLCPlayerTrackSelectionChanged";
pub const VLC_PLAYER_FULLSCREEN_CHANGED: &str = "VLCPlayerFullscreenChanged";
pub const VLC_PLAYER_PICTURE_IN_PICTURE_CHANGED: &str = "VLCPlayerPictureInPictureChanged";
pub const VLC_PLAYER_WALLPAPER_MODE_CHANGED: &str = "VLCPlayerWallpaperModeChanged";
pub const VLC_PLAYER_LIST_OF_VIDEO_OUTPUT_THREADS_CHANGED: &str =
    "VLCPlayerListOfVideoOutputThreadsChanged";
pub const VLC_PLAYER_VOLUME_CHANGED: &str = "VLCPlayerVolumeChanged";
pub const VLC_PLAYER_MUTE_CHANGED: &str = "VLCPlayerMuteChanged";
pub const VLC_PLAYER_AUDIO_OUTPUT_DEVICE_CHANGED: &str = "VLCPlayerAudioOutputDeviceChanged";
pub const VLC_PLAYER_LYRICS_AVAILABLE_CHANGED: &str = "VLCPlayerLyricsAvailableChanged";
pub const VLC_PLAYER_SHOW_LYRICS_CHANGED: &str = "VLCPlayerShowLyricsChanged";

pub const VLC_PLAYER_SHOW_LYRICS_KEY: &str = "VLCPlayerShowLyricsKey";

pub const VLC_VOLUME_MAXIMUM: f64 = 2.0;
pub const VLC_VOLUME_DEFAULT: f64 = 1.0;

// Player capability bitmasks (`vlc_player.h`)
pub const VLC_PLAYER_CAP_SEEK: i32 = 1 << 0;
pub const VLC_PLAYER_CAP_PAUSE: i32 = 1 << 1;
pub const VLC_PLAYER_CAP_CHANGE_RATE: i32 = 1 << 2;
pub const VLC_PLAYER_CAP_REWIND: i32 = 1 << 3;

// Subtitle scaling bounds (lines 1589-1592)
pub const SUBTITLE_TEXT_SCALE_MIN: u32 = 10;
pub const SUBTITLE_TEXT_SCALE_MAX: u32 = 500;
pub const SUBTITLE_TEXT_SCALE_DEFAULT: u32 = 100;

// Timer intervals
pub const PLAYER_TIMER_MIN_PERIOD: VlcTick = vlc_tick_from_ms(500);
pub const POSITION_MIN_UPDATE_INTERVAL: VlcTick = vlc_tick_from_ms(15);
pub const TIME_TIMER_IMPRECISION_DELAY_SEC: f64 = 0.03;
pub const PLAYBACK_ENDED_TIMER_DELAY_SEC: f64 = 0.5;

// Config / variable names
pub const CFG_LOCK_ASPECT_RATIO: &str = "macosx-lock-aspect-ratio";
pub const CFG_CONTROL_ITUNES: &str = "macosx-control-itunes";
pub const JUMP_EXTRA_SHORT_VAR: &str = "extrashort-jump-size";
pub const JUMP_SHORT_VAR: &str = "short-jump-size";
pub const JUMP_MEDIUM_VAR: &str = "medium-jump-size";
pub const JUMP_LONG_VAR: &str = "long-jump-size";

// ---------------------------------------------------------------------------
// Core Player Enums & Value Types
// ---------------------------------------------------------------------------

/// Mirrors `enum vlc_player_state`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Mirrors `enum vlc_player_error`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerError {
    #[default]
    None,
    Generic,
}

/// Mirrors `enum vlc_player_seek_speed`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerSeekSpeed {
    Precise,
    Fast,
}

/// Mirrors `enum vlc_player_whence`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerWhence {
    Absolute,
    Relative,
}

/// Mirrors `enum vlc_player_nav`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerNav {
    Activate,
    Up,
    Down,
    Left,
    Right,
    Popup,
    Menu,
}

/// Mirrors `enum vlc_player_abloop`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerAbLoop {
    #[default]
    None,
    A,
    B,
}

/// Mirrors `enum vlc_vout_order`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    None,
    Primary,
    Secondary,
}

/// Mirrors `enum vlc_player_select_policy`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerSelectPolicy {
    Exclusive,
    Simultaneous,
}

/// Mirrors `vlc_ml_media_type_t` subset used by `currentMediaIsAudioOnly`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Video filter module capability class mapped to vout string variable names.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoFilterType {
    VideoSplitter,
    VideoFilter,
    SubSource,
    SubFilter,
}

impl VideoFilterType {
    pub const fn var_name(self) -> &'static str {
        match self {
            Self::VideoSplitter => "video-splitter",
            Self::VideoFilter => "video-filter",
            Self::SubSource => "sub-source",
            Self::SubFilter => "sub-filter",
        }
    }
}

/// Mirrors `struct vlc_player_timer_point`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcPlayerTimerPoint {
    pub position: f64,
    pub rate: f64,
    pub ts: VlcTick,
    pub length: VlcTick,
    pub live: bool,
    pub system_date: VlcTick,
}

impl Default for VlcPlayerTimerPoint {
    fn default() -> Self {
        Self {
            position: -1.0,
            rate: 1.0,
            ts: VLC_TICK_INVALID,
            length: VLC_TICK_INVALID,
            live: false,
            system_date: i64::MAX,
        }
    }
}

impl VlcPlayerTimerPoint {
    /// Mirrors `vlc_player_timer_point_Interpolate`.
    pub fn interpolate(&self, system_now: VlcTick) -> VlcResult<(VlcTick, f64)> {
        if self.ts == VLC_TICK_INVALID {
            return Err(VlcError::Generic(
                "timer point does not hold a valid timestamp".to_owned(),
            ));
        }

        // `INT64_MAX` signals the clock was paused when this point was recorded.
        let drift = if self.system_date == i64::MAX {
            0
        } else {
            let elapsed = system_now.saturating_sub(self.system_date);
            ((elapsed as f64) * self.rate).round() as VlcTick
        };

        let ts = self.ts.saturating_add(drift);
        if ts < VLC_TICK_0 {
            return Err(VlcError::Generic("interpolated ts is negative".to_owned()));
        }

        let pos = if self.length >= VLC_TICK_0 && self.length > 0 {
            let raw_pos = (ts - VLC_TICK_0) as f64 / self.length as f64;
            raw_pos.clamp(0.0, 1.0)
        } else {
            self.position
        };

        Ok((ts, pos))
    }

    /// Mirrors `vlc_player_timer_point_GetNextIntervalDate`.
    pub fn next_interval_date(
        &self,
        system_now: VlcTick,
        interpolated_ts: VlcTick,
        next_interval: VlcTick,
    ) -> VlcTick {
        if next_interval <= 0 || self.rate <= 0.0 {
            return system_now;
        }
        let remainder = interpolated_ts.rem_euclid(next_interval);
        let media_delta = next_interval - remainder;
        let system_delta = ((media_delta as f64) / self.rate).ceil() as VlcTick;
        system_now.saturating_add(system_delta.max(1))
    }
}

/// Mirrors `VLCInputStats` (`VLCPlayerController.h` / `.m` lines 2360-2389).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcInputStats {
    pub input_read_packets: i64,
    pub input_read_bytes: i64,
    pub input_bitrate: f32,
    pub demux_read_packets: i64,
    pub demux_read_bytes: i64,
    pub demux_bitrate: f32,
    pub demux_corrupted: i64,
    pub demux_discontinuity: i64,
    pub decoded_audio: i64,
    pub decoded_video: i64,
    pub displayed_pictures: i64,
    pub late_pictures: i64,
    pub lost_pictures: i64,
    pub played_audio_buffers: i64,
    pub lost_audio_buffers: i64,
}

/// Mirrors `VLCTrackMetaData` (`VLCPlayerController.m` lines 2391-2417).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcTrackMetaData {
    pub es_id: u64,
    pub category: EsCategory,
    pub name: String,
    pub codec: VlcFourcc,
    pub selected: bool,
    pub vout_order: VlcVoutOrder,
}

impl fmt::Display for VlcTrackMetaData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCTrackMetaData: name: {}, selected: {}",
            self.name, i32::from(self.selected)
        )
    }
}

/// Identifier used by `VLCAudioOption` (`NSString` for devices, `NSNumber` for stereo modes).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum VlcAudioOptionId {
    Str(String),
    Int(i64),
}

/// Mirrors `VLCAudioOption` (`VLCPlayerController.m` lines 2419-2434).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcAudioOption {
    pub title: String,
    pub identifier: VlcAudioOptionId,
    pub selected: bool,
}

impl VlcAudioOption {
    pub fn new(title: impl Into<String>, identifier: VlcAudioOptionId, selected: bool) -> Self {
        Self {
            title: title.into(),
            identifier,
            selected,
        }
    }
}

/// Mirrors `VLCProgramMetaData` (`VLCPlayerController.m` lines 2436-2455).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcProgramMetaData {
    pub group_id: i32,
    pub name: String,
    pub selected: bool,
    pub scrambled: bool,
}

impl fmt::Display for VlcProgramMetaData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VLCProgramMetaData: name: {}", self.name)
    }
}

/// Mirrors `struct vlc_player_chapter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerChapter {
    pub name: String,
    pub time: VlcTick,
}

/// Mirrors `struct vlc_player_title` / `VLCPlayerTitle`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerTitle {
    pub index: usize,
    pub name: String,
    pub length: VlcTick,
    pub flags: u32,
    pub chapters: Vec<VlcPlayerChapter>,
}

/// Mirrors `VLCInputItem` / `input_item_t` fields accessed by `VLCPlayerController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaItem {
    pub mrl: String,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub has_synchronized_lyrics: bool,
    pub media_library_type: Option<VlcMediaLibraryType>,
    pub meta: VlcMeta,
}

/// Opaque handle representing a renderer item (`vlc_renderer_item_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcRendererItem {
    pub id: u64,
    pub name: String,
}

/// External audio playback apps managed in `stopOtherAudioPlaybackApps` / `resumeOtherAudioPlaybackApps`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ExternalAppState {
    #[default]
    NotRunning,
    Playing,
    Paused,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ExternalAudioApps {
    pub apple_music: ExternalAppState,
    pub itunes: ExternalAppState,
    pub spotify: ExternalAppState,
    /// Mirrors `@available(macOS 10.15, *)` branch selection.
    pub use_apple_music: bool,
}

/// Notification userInfo payload variants matching `NSNotificationCenter` events.
#[derive(Debug, Clone, PartialEq)]
pub enum NotificationPayload {
    Float(f32),
    Tick(VlcTick),
    EsId(u64),
    Stats(VlcInputStats),
}

/// Emitted notification record from `VlcPlayerController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcNotification {
    pub name: &'static str,
    pub distributed: bool,
    pub user_info: HashMap<String, NotificationPayload>,
}

impl VlcNotification {
    fn simple(name: &'static str) -> Self {
        Self {
            name,
            distributed: false,
            user_info: HashMap::new(),
        }
    }

    fn distributed(name: &'static str) -> Self {
        Self {
            name,
            distributed: true,
            user_info: HashMap::new(),
        }
    }

    fn with_info(name: &'static str, user_info: HashMap<String, NotificationPayload>) -> Self {
        Self {
            name,
            distributed: false,
            user_info,
        }
    }
}

/// Timer scheduling requests corresponding to `NSTimer` setup in `VLCPlayerController.m`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ControllerTimers {
    pub position_timer_interval_sec: Option<f64>,
    pub time_timer_delay_sec: Option<f64>,
    pub playback_ended_timer_sec: Option<f64>,
}

// ---------------------------------------------------------------------------
// Video filter string manipulation helpers (lines 2282-2332)
// ---------------------------------------------------------------------------

/// Updates a colon-separated VLC filter list string (`"mod1:mod2"`) faithfully matching
/// `enableVideoFilterWithName:state:` in `VLCPlayerController.m`.
pub fn update_filter_list_string(
    current: Option<&str>,
    filter_name: &str,
    enable: bool,
) -> VlcResult<Option<String>> {
    if filter_name.is_empty() {
        return Err(VlcError::InvalidArg(
            "filter name must not be empty".to_owned(),
        ));
    }

    if enable {
        match current {
            None => Ok(Some(filter_name.to_owned())),
            Some(existing) if existing.split(':').any(|tok| tok == filter_name) => {
                Ok(Some(existing.to_owned()))
            }
            Some("") => Ok(Some(filter_name.to_owned())),
            Some(existing) => Ok(Some(format!("{existing}:{filter_name}"))),
        }
    } else {
        let Some(existing) = current else {
            return Ok(None);
        };

        let mut tokens: Vec<&str> = existing.split(':').collect();
        let orig_len = tokens.len();
        tokens.retain(|&tok| tok != filter_name && !tok.is_empty());
        if tokens.len() == orig_len {
            // Filter was not enabled; leave untouched.
            return Ok(None);
        }
        Ok(Some(tokens.join(":")))
    }
}

// ---------------------------------------------------------------------------
// Player backend abstraction & in-memory backend implementation
// ---------------------------------------------------------------------------

/// Backend interface abstracting `vlc_player_t`, `audio_output_t`, `vout_thread_t`,
/// module registry, and configuration/preference storage.
pub trait VlcPlayerBackend {
    fn current_media(&self) -> Option<VlcMediaItem>;
    fn start(&mut self) -> VlcResult<()>;
    fn set_start_paused(&mut self, start_paused: bool);
    fn pause(&mut self);
    fn resume(&mut self);
    fn stop(&mut self) -> VlcResult<()>;
    fn next_video_frame(&mut self);

    fn change_rate(&mut self, rate: f32);
    fn increment_rate(&mut self);
    fn decrement_rate(&mut self);

    fn seek_by_time(&mut self, time: VlcTick, speed: VlcPlayerSeekSpeed, whence: VlcPlayerWhence);
    fn seek_by_pos(&mut self, position: f64, speed: VlcPlayerSeekSpeed, whence: VlcPlayerWhence);
    fn display_position(&mut self);

    fn select_title_idx(&mut self, index: usize);
    fn select_chapter_idx(&mut self, index: usize);
    fn select_next_chapter(&mut self);
    fn select_prev_chapter(&mut self);

    fn set_teletext_enabled(&mut self, enabled: bool);
    fn select_teletext_page(&mut self, page: u32);
    fn set_teletext_transparency(&mut self, transparent: bool);

    fn set_audio_delay(&mut self, delay: VlcTick, whence: VlcPlayerWhence);
    fn get_subtitle_delay(&self) -> VlcTick;
    fn set_subtitle_delay(&mut self, delay: VlcTick, whence: VlcPlayerWhence);
    fn get_es_id_delay(&self, es_id: u64) -> VlcTick;
    fn set_es_id_delay(&mut self, es_id: u64, delay: VlcTick, whence: VlcPlayerWhence) -> VlcResult<()>;
    fn set_associated_subs_fps(&mut self, fps: f32);
    fn get_subtitle_text_scale(&self) -> u32;
    fn set_subtitle_text_scale(&mut self, scale: u32);

    fn add_associated_media(
        &mut self,
        url: &str,
        category: EsCategory,
        select_track: bool,
        show_osd: bool,
        verify_extension: bool,
    ) -> VlcResult<()>;

    fn set_renderer(&mut self, renderer: Option<VlcRendererItem>);
    fn navigate(&mut self, action: VlcPlayerNav);

    fn get_track(&self, es_id: u64) -> Option<VlcTrackMetaData>;
    fn get_tracks(&self, category: EsCategory) -> Vec<VlcTrackMetaData>;
    fn get_selected_track(&self, category: EsCategory) -> Option<VlcTrackMetaData>;
    fn get_es_id_vout(&self, es_id: u64) -> VlcVoutOrder;
    fn select_es_id(&mut self, es_id: u64, policy: VlcPlayerSelectPolicy);
    fn select_es_id_list(&mut self, category: EsCategory, es_ids: &[u64]);
    fn unselect_es_id(&mut self, es_id: u64);
    fn unselect_track_category(&mut self, category: EsCategory);
    fn select_prev_track(&mut self, category: EsCategory, vout_order: VlcVoutOrder);
    fn select_next_track(&mut self, category: EsCategory, vout_order: VlcVoutOrder);
    fn is_video_enabled(&self) -> bool;
    fn is_audio_enabled(&self) -> bool;

    fn select_program(&mut self, group_id: i32);
    fn program_count(&self) -> usize;
    fn program_at(&self, index: usize) -> Option<VlcProgramMetaData>;
    fn program_for_id(&self, program_id: i32) -> Option<VlcProgramMetaData>;

    fn get_ab_loop(&self) -> (VlcTick, f64, VlcTick, f64);
    fn set_ab_loop(&mut self, state: VlcPlayerAbLoop) -> VlcResult<()>;
    fn set_recording_enabled(&mut self, enabled: bool, dir: Option<&str>);

    fn vout_count(&self) -> usize;
    fn has_main_vout(&self) -> bool;
    fn set_vout_fullscreen(&mut self, fullscreen: bool);
    fn set_vout_wallpaper_mode(&mut self, enabled: bool);
    fn take_vout_snapshot(&mut self);
    fn osd_message(&mut self, message: &str);

    fn aout_get_volume(&self) -> f32;
    fn aout_set_volume(&mut self, volume: f32);
    fn aout_increment_volume(&mut self, steps: i32);
    fn aout_decrement_volume(&mut self, steps: i32);
    fn aout_is_muted(&self) -> Option<bool>;
    fn aout_set_muted(&mut self, muted: bool);
    fn aout_toggle_mute(&mut self);
    fn aout_devices(&self) -> Vec<(String, String)>;
    fn aout_current_device(&self) -> Option<String>;
    fn aout_set_device(&mut self, device_id: &str) -> VlcResult<()>;
    fn aout_stereo_modes(&self) -> (Vec<(i64, String)>, i64);
    fn aout_set_stereo_mode(&mut self, mode: i64);
    fn aout_enable_filter(&mut self, name: &str, enable: bool) -> VlcResult<()>;

    fn find_video_filter_type(&self, module_name: &str) -> Option<VideoFilterType>;
    fn get_vout_var_string(&self, var_name: &str) -> Option<String>;
    fn set_vout_var_string(&mut self, var_name: &str, value: &str);
    fn set_vout_filter_property(&mut self, property: &str, value: VlcValue) -> VlcResult<()>;

    fn config_get_int(&self, key: &str) -> i64;
    fn config_put_int(&mut self, key: &str, value: i64);
    fn user_default_bool(&self, key: &str) -> bool;
    fn set_user_default_bool(&mut self, key: &str, value: bool);
}

/// Complete deterministic in-memory backend mirroring `vlc_player_t` state for pure-Rust
/// execution and unit testing.
#[derive(Debug, Clone)]
pub struct MemoryPlayerBackend {
    pub media: Option<VlcMediaItem>,
    pub state: VlcPlayerState,
    pub start_paused: bool,
    pub rate: f32,
    pub time: VlcTick,
    pub position: f64,
    pub length: VlcTick,
    pub tracks: Vec<VlcTrackMetaData>,
    pub programs: Vec<VlcProgramMetaData>,
    pub ab_loop_state: VlcPlayerAbLoop,
    pub a_time: VlcTick,
    pub a_pos: f64,
    pub b_time: VlcTick,
    pub b_pos: f64,
    pub recording: bool,
    pub renderer: Option<VlcRendererItem>,
    pub teletext_enabled: bool,
    pub teletext_page: u32,
    pub teletext_transparent: bool,
    pub audio_delay: VlcTick,
    pub subtitle_delay: VlcTick,
    pub es_delays: HashMap<u64, VlcTick>,
    pub subs_fps: f32,
    pub subtitle_text_scale: u32,
    pub vout_ids: Vec<u64>,
    pub fullscreen: bool,
    pub wallpaper_mode: bool,
    pub snapshot_count: u32,
    pub osd_messages: Vec<String>,
    pub aout_available: bool,
    pub volume: f32,
    pub muted: bool,
    pub audio_devices: Vec<(String, String)>,
    pub current_audio_device: Option<String>,
    pub stereo_modes: Vec<(i64, String)>,
    pub current_stereo_mode: i64,
    pub audio_filters: HashMap<String, bool>,
    pub video_filter_modules: HashMap<String, VideoFilterType>,
    pub vout_string_vars: HashMap<String, String>,
    pub vout_props: HashMap<String, VlcValue>,
    pub config_ints: HashMap<String, i64>,
    pub user_defaults: HashMap<String, bool>,
    pub last_nav: Option<VlcPlayerNav>,
    pub selected_title_idx: usize,
    pub selected_chapter_idx: usize,
    pub next_frame_count: u32,
}

impl Default for MemoryPlayerBackend {
    fn default() -> Self {
        let mut config_ints = HashMap::new();
        config_ints.insert(JUMP_EXTRA_SHORT_VAR.to_owned(), 3);
        config_ints.insert(JUMP_SHORT_VAR.to_owned(), 10);
        config_ints.insert(JUMP_MEDIUM_VAR.to_owned(), 60);
        config_ints.insert(JUMP_LONG_VAR.to_owned(), 300);

        Self {
            media: None,
            state: VlcPlayerState::Stopped,
            start_paused: false,
            rate: 1.0,
            time: VLC_TICK_INVALID,
            position: -1.0,
            length: VLC_TICK_INVALID,
            tracks: Vec::new(),
            programs: Vec::new(),
            ab_loop_state: VlcPlayerAbLoop::None,
            a_time: -1,
            a_pos: -1.0,
            b_time: -1,
            b_pos: -1.0,
            recording: false,
            renderer: None,
            teletext_enabled: false,
            teletext_page: 100,
            teletext_transparent: false,
            audio_delay: 0,
            subtitle_delay: 0,
            es_delays: HashMap::new(),
            subs_fps: 1.0,
            subtitle_text_scale: SUBTITLE_TEXT_SCALE_DEFAULT,
            vout_ids: vec![1],
            fullscreen: false,
            wallpaper_mode: false,
            snapshot_count: 0,
            osd_messages: Vec::new(),
            aout_available: true,
            volume: VLC_VOLUME_DEFAULT as f32,
            muted: false,
            audio_devices: vec![
                ("0".to_owned(), "System Sound Output Device".to_owned()),
                ("built-in".to_owned(), "Built-in Output".to_owned()),
            ],
            current_audio_device: None,
            stereo_modes: vec![(0, "Unset".to_owned()), (1, "Stereo".to_owned())],
            current_stereo_mode: 0,
            audio_filters: HashMap::new(),
            video_filter_modules: HashMap::new(),
            vout_string_vars: HashMap::new(),
            vout_props: HashMap::new(),
            config_ints,
            user_defaults: HashMap::new(),
            last_nav: None,
            selected_title_idx: 0,
            selected_chapter_idx: 0,
            next_frame_count: 0,
        }
    }
}

impl VlcPlayerBackend for MemoryPlayerBackend {
    fn current_media(&self) -> Option<VlcMediaItem> {
        self.media.clone()
    }

    fn start(&mut self) -> VlcResult<()> {
        if self.media.is_none() {
            return Err(VlcError::Generic("no current media".to_owned()));
        }
        self.state = if self.start_paused {
            VlcPlayerState::Paused
        } else {
            VlcPlayerState::Started
        };
        Ok(())
    }

    fn set_start_paused(&mut self, start_paused: bool) {
        self.start_paused = start_paused;
    }

    fn pause(&mut self) {
        if self.state == VlcPlayerState::Playing || self.state == VlcPlayerState::Started {
            self.state = VlcPlayerState::Paused;
        }
    }

    fn resume(&mut self) {
        if self.state == VlcPlayerState::Paused {
            self.state = VlcPlayerState::Playing;
        }
    }

    fn stop(&mut self) -> VlcResult<()> {
        if self.state == VlcPlayerState::Stopped {
            return Err(VlcError::Generic("already stopped".to_owned()));
        }
        self.state = VlcPlayerState::Stopped;
        Ok(())
    }

    fn next_video_frame(&mut self) {
        self.next_frame_count = self.next_frame_count.saturating_add(1);
    }

    fn change_rate(&mut self, rate: f32) {
        if rate > 0.0 {
            self.rate = rate;
        }
    }

    fn increment_rate(&mut self) {
        self.rate *= 1.5;
    }

    fn decrement_rate(&mut self) {
        self.rate = (self.rate / 1.5).max(0.25);
    }

    fn seek_by_time(&mut self, time: VlcTick, _speed: VlcPlayerSeekSpeed, whence: VlcPlayerWhence) {
        let target = match whence {
            VlcPlayerWhence::Absolute => time,
            VlcPlayerWhence::Relative => self.time.saturating_add(time),
        };
        self.time = if self.length > 0 {
            target.clamp(0, self.length)
        } else {
            target.max(0)
        };
        if self.length > 0 {
            self.position = self.time as f64 / self.length as f64;
        }
    }

    fn seek_by_pos(&mut self, position: f64, _speed: VlcPlayerSeekSpeed, whence: VlcPlayerWhence) {
        let target = match whence {
            VlcPlayerWhence::Absolute => position,
            VlcPlayerWhence::Relative => self.position + position,
        };
        self.position = target.clamp(0.0, 1.0);
        if self.length > 0 {
            self.time = ((self.length as f64) * self.position).round() as VlcTick;
        }
    }

    fn display_position(&mut self) {
        self.osd_messages.push(format!("{:.1}%", self.position * 100.0));
    }

    fn select_title_idx(&mut self, index: usize) {
        self.selected_title_idx = index;
    }

    fn select_chapter_idx(&mut self, index: usize) {
        self.selected_chapter_idx = index;
    }

    fn select_next_chapter(&mut self) {
        self.selected_chapter_idx = self.selected_chapter_idx.saturating_add(1);
    }

    fn select_prev_chapter(&mut self) {
        self.selected_chapter_idx = self.selected_chapter_idx.saturating_sub(1);
    }

    fn set_teletext_enabled(&mut self, enabled: bool) {
        self.teletext_enabled = enabled;
    }

    fn select_teletext_page(&mut self, page: u32) {
        self.teletext_page = page;
    }

    fn set_teletext_transparency(&mut self, transparent: bool) {
        self.teletext_transparent = transparent;
    }

    fn set_audio_delay(&mut self, delay: VlcTick, whence: VlcPlayerWhence) {
        self.audio_delay = match whence {
            VlcPlayerWhence::Absolute => delay,
            VlcPlayerWhence::Relative => self.audio_delay.saturating_add(delay),
        };
    }

    fn get_subtitle_delay(&self) -> VlcTick {
        self.subtitle_delay
    }

    fn set_subtitle_delay(&mut self, delay: VlcTick, whence: VlcPlayerWhence) {
        self.subtitle_delay = match whence {
            VlcPlayerWhence::Absolute => delay,
            VlcPlayerWhence::Relative => self.subtitle_delay.saturating_add(delay),
        };
    }

    fn get_es_id_delay(&self, es_id: u64) -> VlcTick {
        self.es_delays.get(&es_id).copied().unwrap_or(i64::MAX)
    }

    fn set_es_id_delay(&mut self, es_id: u64, delay: VlcTick, whence: VlcPlayerWhence) -> VlcResult<()> {
        if delay == i64::MAX {
            self.es_delays.remove(&es_id);
            return Ok(());
        }
        let current = self.es_delays.get(&es_id).copied().unwrap_or(0);
        let new_delay = match whence {
            VlcPlayerWhence::Absolute => delay,
            VlcPlayerWhence::Relative => current.saturating_add(delay),
        };
        self.es_delays.insert(es_id, new_delay);
        Ok(())
    }

    fn set_associated_subs_fps(&mut self, fps: f32) {
        self.subs_fps = fps;
    }

    fn get_subtitle_text_scale(&self) -> u32 {
        self.subtitle_text_scale
    }

    fn set_subtitle_text_scale(&mut self, scale: u32) {
        self.subtitle_text_scale = scale;
    }

    fn add_associated_media(
        &mut self,
        url: &str,
        category: EsCategory,
        select_track: bool,
        _show_osd: bool,
        _verify_extension: bool,
    ) -> VlcResult<()> {
        if url.is_empty() {
            return Err(VlcError::InvalidArg("empty URL".to_owned()));
        }
        let next_id = self.tracks.iter().map(|t| t.es_id).max().unwrap_or(0) + 1;
        if select_track {
            for t in &mut self.tracks {
                if t.category == category {
                    t.selected = false;
                    t.vout_order = VlcVoutOrder::None;
                }
            }
        }
        self.tracks.push(VlcTrackMetaData {
            es_id: next_id,
            category,
            name: url.to_owned(),
            codec: VlcFourcc::default(),
            selected: select_track,
            vout_order: if select_track {
                VlcVoutOrder::Primary
            } else {
                VlcVoutOrder::None
            },
        });
        Ok(())
    }

    fn set_renderer(&mut self, renderer: Option<VlcRendererItem>) {
        self.renderer = renderer;
    }

    fn navigate(&mut self, action: VlcPlayerNav) {
        self.last_nav = Some(action);
    }

    fn get_track(&self, es_id: u64) -> Option<VlcTrackMetaData> {
        self.tracks.iter().find(|t| t.es_id == es_id).cloned()
    }

    fn get_tracks(&self, category: EsCategory) -> Vec<VlcTrackMetaData> {
        self.tracks
            .iter()
            .filter(|t| t.category == category)
            .cloned()
            .collect()
    }

    fn get_selected_track(&self, category: EsCategory) -> Option<VlcTrackMetaData> {
        self.tracks
            .iter()
            .find(|t| t.category == category && t.selected)
            .cloned()
    }

    fn get_es_id_vout(&self, es_id: u64) -> VlcVoutOrder {
        self.tracks
            .iter()
            .find(|t| t.es_id == es_id && t.selected)
            .map(|t| t.vout_order)
            .unwrap_or(VlcVoutOrder::None)
    }

    fn select_es_id(&mut self, es_id: u64, policy: VlcPlayerSelectPolicy) {
        let Some(cat) = self.tracks.iter().find(|t| t.es_id == es_id).map(|t| t.category) else {
            return;
        };
        if policy == VlcPlayerSelectPolicy::Exclusive || cat == EsCategory::Audio {
            for t in &mut self.tracks {
                if t.category == cat {
                    t.selected = t.es_id == es_id;
                    t.vout_order = if t.selected {
                        VlcVoutOrder::Primary
                    } else {
                        VlcVoutOrder::None
                    };
                }
            }
        } else if let Some(t) = self.tracks.iter_mut().find(|t| t.es_id == es_id) {
            t.selected = true;
            if t.vout_order == VlcVoutOrder::None {
                t.vout_order = VlcVoutOrder::Secondary;
            }
        }
    }

    fn select_es_id_list(&mut self, category: EsCategory, es_ids: &[u64]) {
        for t in &mut self.tracks {
            if t.category == category {
                if let Some(pos) = es_ids.iter().position(|&id| id == t.es_id) {
                    t.selected = true;
                    t.vout_order = if pos == 0 {
                        VlcVoutOrder::Primary
                    } else {
                        VlcVoutOrder::Secondary
                    };
                } else {
                    t.selected = false;
                    t.vout_order = VlcVoutOrder::None;
                }
            }
        }
    }

    fn unselect_es_id(&mut self, es_id: u64) {
        if let Some(t) = self.tracks.iter_mut().find(|t| t.es_id == es_id) {
            t.selected = false;
            t.vout_order = VlcVoutOrder::None;
        }
    }

    fn unselect_track_category(&mut self, category: EsCategory) {
        for t in &mut self.tracks {
            if t.category == category {
                t.selected = false;
                t.vout_order = VlcVoutOrder::None;
            }
        }
    }

    fn select_prev_track(&mut self, category: EsCategory, _vout_order: VlcVoutOrder) {
        let indices: Vec<usize> = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.category == category)
            .map(|(i, _)| i)
            .collect();
        if indices.is_empty() {
            return;
        }
        let cur = indices.iter().position(|&i| self.tracks[i].selected);
        let next = match cur {
            Some(0) | None => indices[indices.len() - 1],
            Some(pos) => indices[pos - 1],
        };
        let target_id = self.tracks[next].es_id;
        self.select_es_id(target_id, VlcPlayerSelectPolicy::Exclusive);
    }

    fn select_next_track(&mut self, category: EsCategory, _vout_order: VlcVoutOrder) {
        let indices: Vec<usize> = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.category == category)
            .map(|(i, _)| i)
            .collect();
        if indices.is_empty() {
            return;
        }
        let cur = indices.iter().position(|&i| self.tracks[i].selected);
        let next = match cur {
            None => indices[0],
            Some(pos) => indices[(pos + 1) % indices.len()],
        };
        let target_id = self.tracks[next].es_id;
        self.select_es_id(target_id, VlcPlayerSelectPolicy::Exclusive);
    }

    fn is_video_enabled(&self) -> bool {
        self.tracks
            .iter()
            .any(|t| t.category == EsCategory::Video && t.selected)
    }

    fn is_audio_enabled(&self) -> bool {
        self.tracks
            .iter()
            .any(|t| t.category == EsCategory::Audio && t.selected)
    }

    fn select_program(&mut self, group_id: i32) {
        for p in &mut self.programs {
            p.selected = p.group_id == group_id;
        }
    }

    fn program_count(&self) -> usize {
        self.programs.len()
    }

    fn program_at(&self, index: usize) -> Option<VlcProgramMetaData> {
        self.programs.get(index).cloned()
    }

    fn program_for_id(&self, program_id: i32) -> Option<VlcProgramMetaData> {
        self.programs
            .iter()
            .find(|p| p.group_id == program_id)
            .cloned()
    }

    fn get_ab_loop(&self) -> (VlcTick, f64, VlcTick, f64) {
        (self.a_time, self.a_pos, self.b_time, self.b_pos)
    }

    fn set_ab_loop(&mut self, state: VlcPlayerAbLoop) -> VlcResult<()> {
        self.ab_loop_state = state;
        match state {
            VlcPlayerAbLoop::None => {
                self.a_time = -1;
                self.a_pos = -1.0;
                self.b_time = -1;
                self.b_pos = -1.0;
            }
            VlcPlayerAbLoop::A => {
                self.a_time = self.time;
                self.a_pos = self.position;
                self.b_time = -1;
                self.b_pos = -1.0;
            }
            VlcPlayerAbLoop::B => {
                self.b_time = self.time;
                self.b_pos = self.position;
            }
        }
        Ok(())
    }

    fn set_recording_enabled(&mut self, enabled: bool, _dir: Option<&str>) {
        self.recording = enabled;
    }

    fn vout_count(&self) -> usize {
        self.vout_ids.len()
    }

    fn has_main_vout(&self) -> bool {
        !self.vout_ids.is_empty()
    }

    fn set_vout_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }

    fn set_vout_wallpaper_mode(&mut self, enabled: bool) {
        self.wallpaper_mode = enabled;
    }

    fn take_vout_snapshot(&mut self) {
        self.snapshot_count = self.snapshot_count.saturating_add(1);
    }

    fn osd_message(&mut self, message: &str) {
        self.osd_messages.push(message.to_owned());
    }

    fn aout_get_volume(&self) -> f32 {
        if self.aout_available {
            self.volume
        } else {
            -1.0
        }
    }

    fn aout_set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, VLC_VOLUME_MAXIMUM as f32);
    }

    fn aout_increment_volume(&mut self, steps: i32) {
        let step = 0.05 * (steps as f32);
        self.volume = (self.volume + step).clamp(0.0, VLC_VOLUME_MAXIMUM as f32);
    }

    fn aout_decrement_volume(&mut self, steps: i32) {
        let step = 0.05 * (steps as f32);
        self.volume = (self.volume - step).clamp(0.0, VLC_VOLUME_MAXIMUM as f32);
    }

    fn aout_is_muted(&self) -> Option<bool> {
        if self.aout_available {
            Some(self.muted)
        } else {
            None
        }
    }

    fn aout_set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    fn aout_toggle_mute(&mut self) {
        self.muted = !self.muted;
    }

    fn aout_devices(&self) -> Vec<(String, String)> {
        self.audio_devices.clone()
    }

    fn aout_current_device(&self) -> Option<String> {
        self.current_audio_device.clone()
    }

    fn aout_set_device(&mut self, device_id: &str) -> VlcResult<()> {
        if self.audio_devices.iter().any(|(id, _)| id == device_id) {
            self.current_audio_device = Some(device_id.to_owned());
            Ok(())
        } else {
            Err(VlcError::NotFound(format!(
                "unknown audio device: {device_id}"
            )))
        }
    }

    fn aout_stereo_modes(&self) -> (Vec<(i64, String)>, i64) {
        (self.stereo_modes.clone(), self.current_stereo_mode)
    }

    fn aout_set_stereo_mode(&mut self, mode: i64) {
        self.current_stereo_mode = mode;
    }

    fn aout_enable_filter(&mut self, name: &str, enable: bool) -> VlcResult<()> {
        self.audio_filters.insert(name.to_owned(), enable);
        Ok(())
    }

    fn find_video_filter_type(&self, module_name: &str) -> Option<VideoFilterType> {
        self.video_filter_modules.get(module_name).copied()
    }

    fn get_vout_var_string(&self, var_name: &str) -> Option<String> {
        self.vout_string_vars.get(var_name).cloned()
    }

    fn set_vout_var_string(&mut self, var_name: &str, value: &str) {
        self.vout_string_vars
            .insert(var_name.to_owned(), value.to_owned());
    }

    fn set_vout_filter_property(&mut self, property: &str, value: VlcValue) -> VlcResult<()> {
        self.vout_props.insert(property.to_owned(), value);
        Ok(())
    }

    fn config_get_int(&self, key: &str) -> i64 {
        self.config_ints.get(key).copied().unwrap_or(0)
    }

    fn config_put_int(&mut self, key: &str, value: i64) {
        self.config_ints.insert(key.to_owned(), value);
    }

    fn user_default_bool(&self, key: &str) -> bool {
        self.user_defaults.get(key).copied().unwrap_or(false)
    }

    fn set_user_default_bool(&mut self, key: &str, value: bool) {
        self.user_defaults.insert(key.to_owned(), value);
    }
}

// ---------------------------------------------------------------------------
// VLCPlayerController
// ---------------------------------------------------------------------------

/// Pure-Rust port of `VLCPlayerController` (`modules/gui/macosx/playqueue/VLCPlayerController.m`).
pub struct VlcPlayerController<B: VlcPlayerBackend> {
    backend: B,

    // Cached observable properties (mirroring VLCPlayerController.h / .m)
    current_media: Option<VlcMediaItem>,
    current_title_list: Vec<VlcPlayerTitle>,
    selected_title_index: usize,
    selected_chapter_index: usize,
    selected_program_id: i32,

    player_state: VlcPlayerState,
    error: VlcPlayerError,
    buffer_fill: f32,
    playback_rate: f32,
    seekable: bool,
    rewindable: bool,
    pausable: bool,
    recordable: bool,
    rate_changable: bool,

    time: VlcTick,
    position: f64,
    length: VlcTick,
    player_time: VlcPlayerTimerPoint,
    timers: ControllerTimers,

    ab_loop_state: VlcPlayerAbLoop,
    a_loop_time: VlcTick,
    b_loop_time: VlcTick,
    a_loop_position: f64,
    b_loop_position: f64,

    teletext_menu_available: bool,
    teletext_enabled: bool,
    teletext_page: u32,
    teletext_transparent: bool,

    audio_delay: VlcTick,
    subtitles_fps: f32,
    enable_recording: bool,
    renderer_item: Option<VlcRendererItem>,
    statistics: VlcInputStats,

    fullscreen: bool,
    active_video_playback: bool,
    wallpaper_mode: bool,

    volume: f32,
    mute: bool,

    show_lyrics: bool,
    lyrics_available: bool,

    // External media player integration state
    external_apps: ExternalAudioApps,
    itunes_playback_was_paused: bool,
    apple_music_playback_was_paused: bool,
    spotify_playback_was_paused: bool,

    // Remote control & boss-key state
    remote_control_subscribed: bool,
    app_hidden_by_boss: bool,

    // Emitted notifications log (replaces NSNotificationCenter broadcast)
    notifications: Vec<VlcNotification>,
}

impl<B: VlcPlayerBackend> VlcPlayerController<B> {
    /// Mirrors `-[VLCPlayerController initWithPlayer:]` (lines 681-734).
    pub fn new(backend: B) -> Self {
        let aout_volume = backend.aout_get_volume();
        let volume = if aout_volume >= 0.0 {
            aout_volume
        } else {
            VLC_VOLUME_DEFAULT as f32
        };
        let mute = backend.aout_is_muted().unwrap_or(false);
        let show_lyrics = backend.user_default_bool(VLC_PLAYER_SHOW_LYRICS_KEY);

        Self {
            backend,
            current_media: None,
            current_title_list: Vec::new(),
            selected_title_index: 0,
            selected_chapter_index: 0,
            selected_program_id: 0,
            player_state: VlcPlayerState::Stopped,
            error: VlcPlayerError::None,
            buffer_fill: 0.0,
            playback_rate: 1.0,
            seekable: false,
            rewindable: false,
            pausable: false,
            recordable: false,
            rate_changable: false,
            time: VLC_TICK_INVALID,
            position: -1.0,
            length: VLC_TICK_INVALID,
            player_time: VlcPlayerTimerPoint::default(),
            timers: ControllerTimers::default(),
            ab_loop_state: VlcPlayerAbLoop::None,
            a_loop_time: -1,
            b_loop_time: -1,
            a_loop_position: -1.0,
            b_loop_position: -1.0,
            teletext_menu_available: false,
            teletext_enabled: false,
            teletext_page: 0,
            teletext_transparent: false,
            audio_delay: 0,
            subtitles_fps: 1.0,
            enable_recording: false,
            renderer_item: None,
            statistics: VlcInputStats::default(),
            fullscreen: false,
            active_video_playback: false,
            wallpaper_mode: false,
            volume,
            mute,
            show_lyrics,
            lyrics_available: false,
            external_apps: ExternalAudioApps::default(),
            itunes_playback_was_paused: false,
            apple_music_playback_was_paused: false,
            spotify_playback_was_paused: false,
            remote_control_subscribed: false,
            app_hidden_by_boss: false,
            notifications: Vec::new(),
        }
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Drains notifications emitted since the last call.
    pub fn drain_notifications(&mut self) -> Vec<VlcNotification> {
        std::mem::take(&mut self.notifications)
    }

    pub fn notifications(&self) -> &[VlcNotification] {
        &self.notifications
    }

    pub fn timers(&self) -> ControllerTimers {
        self.timers
    }

    pub fn external_apps(&self) -> ExternalAudioApps {
        self.external_apps
    }

    pub fn set_external_apps(&mut self, apps: ExternalAudioApps) {
        self.external_apps = apps;
    }

    pub fn is_remote_control_subscribed(&self) -> bool {
        self.remote_control_subscribed
    }

    pub fn is_app_hidden_by_boss(&self) -> bool {
        self.app_hidden_by_boss
    }

    // -----------------------------------------------------------------------
    // Lifecycle hooks (lines 660-787)
    // -----------------------------------------------------------------------

    /// Mirrors `-[VLCPlayerController applicationDidFinishLaunching:]` (lines 736-756).
    pub fn application_did_finish_launching(&mut self) {
        self.remote_control_subscribed = true;
        if self.player_state == VlcPlayerState::Playing
            || self.player_state == VlcPlayerState::Started
        {
            self.stop_other_audio_playback_apps();
        }
    }

    /// Mirrors `-[VLCPlayerController applicationWillTerminate:]` (lines 758-782).
    pub fn application_will_terminate(&mut self) {
        self.on_playback_has_truly_ended();
        self.remote_control_subscribed = false;
        self.current_title_list.clear();
    }

    /// Mirrors `BossCallback` (lines 660-675).
    pub fn on_boss_callback(&mut self) {
        self.pause();
        self.app_hidden_by_boss = true;
    }

    // -----------------------------------------------------------------------
    // Lyrics & media item helpers (lines 789-972)
    // -----------------------------------------------------------------------

    pub fn show_lyrics(&self) -> bool {
        self.show_lyrics
    }

    /// Mirrors `-[VLCPlayerController setShowLyrics:]` (lines 789-800).
    pub fn set_show_lyrics(&mut self, show_lyrics: bool) {
        if self.show_lyrics == show_lyrics {
            return;
        }
        self.show_lyrics = show_lyrics;
        self.backend
            .set_user_default_bool(VLC_PLAYER_SHOW_LYRICS_KEY, show_lyrics);
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_SHOW_LYRICS_CHANGED));
    }

    pub fn lyrics_available(&self) -> bool {
        self.lyrics_available
    }

    /// Mirrors `-[VLCPlayerController updateLyricsAvailability]` (lines 881-889).
    pub fn update_lyrics_availability(&mut self) {
        let available = self
            .current_media
            .as_ref()
            .map(|m| m.has_synchronized_lyrics)
            .unwrap_or(false);
        if self.lyrics_available != available {
            self.lyrics_available = available;
            self.notifications
                .push(VlcNotification::simple(VLC_PLAYER_LYRICS_AVAILABLE_CHANGED));
        }
    }

    /// Mirrors `-[VLCPlayerController currentMedia]` (lines 802-813).
    pub fn current_media(&mut self) -> Option<&VlcMediaItem> {
        if self.current_media.is_none() {
            self.current_media = self.backend.current_media();
        }
        self.current_media.as_ref()
    }

    /// Mirrors `-[VLCPlayerController durationOfCurrentMediaItem]` (lines 917-924).
    pub fn duration_of_current_media_item(&mut self) -> VlcTick {
        match self.current_media() {
            Some(media) => media.duration,
            None => -1,
        }
    }

    /// Mirrors `-[VLCPlayerController URLOfCurrentMediaItem]` (lines 926-933).
    pub fn url_of_current_media_item(&mut self) -> Option<String> {
        self.current_media().map(|m| m.mrl.clone())
    }

    /// Mirrors `-[VLCPlayerController nameOfCurrentMediaItem]` (lines 935-951).
    pub fn name_of_current_media_item(&mut self) -> Option<String> {
        let media = self.current_media()?.clone();
        if let Some(name) = media.name {
            return Some(name);
        }
        if let Some(path) = media.mrl.strip_prefix("file://") {
            let trimmed = path.trim_end_matches('/');
            if let Some(file_name) = trimmed.rsplit('/').next() {
                if !file_name.is_empty() {
                    return Some(file_name.to_owned());
                }
            }
            return Some(path.to_owned());
        }
        Some(media.mrl)
    }

    /// Mirrors `-[VLCPlayerController currentMediaIsAudioOnly]` (lines 953-971).
    pub fn current_media_is_audio_only(&mut self) -> bool {
        if self.url_of_current_media_item().is_none() {
            return false;
        }
        if !self.video_tracks().is_empty() {
            return false;
        }
        if let Some(ml_type) = self
            .current_media()
            .and_then(|m| m.media_library_type)
        {
            return ml_type == VlcMediaLibraryType::Audio;
        }
        !self.audio_tracks().is_empty()
    }

    // -----------------------------------------------------------------------
    // Time interpolation & playback control (lines 821-879, 899-904)
    // -----------------------------------------------------------------------

    /// Mirrors `-[VLCPlayerController interpolateTime:]` (lines 821-829).
    pub fn interpolate_time(&mut self, system_now: VlcTick) -> VlcResult<()> {
        let (new_time, new_pos) = self.player_time.interpolate(system_now)?;
        self.position = new_pos;
        self.time = if new_time != VLC_TICK_INVALID {
            new_time - VLC_TICK_0
        } else {
            0
        };
        Ok(())
    }

    /// Mirrors `-[VLCPlayerController start]` (lines 833-839).
    pub fn start(&mut self) -> VlcResult<()> {
        self.backend.start()
    }

    /// Mirrors `-[VLCPlayerController startInPausedState:]` (lines 841-846).
    pub fn start_in_paused_state(&mut self, start_paused: bool) {
        self.backend.set_start_paused(start_paused);
    }

    /// Mirrors `-[VLCPlayerController pause]` (lines 848-853).
    pub fn pause(&mut self) {
        self.backend.pause();
    }

    /// Mirrors `-[VLCPlayerController resume]` (lines 855-860).
    pub fn resume(&mut self) {
        self.backend.resume();
    }

    /// Mirrors `-[VLCPlayerController togglePlayPause]` (lines 862-872).
    pub fn toggle_play_pause(&mut self) {
        match self.player_state {
            VlcPlayerState::Playing => self.backend.pause(),
            VlcPlayerState::Paused => self.backend.resume(),
            _ => {
                let _ = self.backend.start();
            }
        }
    }

    /// Mirrors `-[VLCPlayerController stop]` (lines 874-879).
    pub fn stop(&mut self) -> VlcResult<()> {
        self.backend.stop()
    }

    /// Mirrors `-[VLCPlayerController nextVideoFrame]` (lines 899-904).
    pub fn next_video_frame(&mut self) {
        self.backend.next_video_frame();
    }

    // -----------------------------------------------------------------------
    // Player callback handlers (lines 482-555, 891-1224)
    // -----------------------------------------------------------------------

    /// Mirrors `-[VLCPlayerController currentMediaItemChanged:]` (lines 908-915).
    pub fn on_current_media_item_changed(&mut self, new_media: Option<VlcMediaItem>) {
        self.current_media = new_media;
        self.update_lyrics_availability();
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED));
    }

    /// Mirrors `-[VLCPlayerController metaDataChangedForInput:]` (lines 891-897).
    pub fn on_metadata_changed_for_input(&mut self, updated_media: Option<VlcMediaItem>) {
        if let Some(media) = updated_media {
            self.current_media = Some(media);
        }
        self.update_lyrics_availability();
        self.notifications.push(VlcNotification::simple(
            VLC_PLAYER_METADATA_CHANGED_FOR_CURRENT_MEDIA,
        ));
    }

    pub fn player_state(&self) -> VlcPlayerState {
        self.player_state
    }

    /// Mirrors `-[VLCPlayerController stateChanged:]` (lines 973-1012).
    pub fn on_state_changed(&mut self, state: VlcPlayerState) {
        self.player_state = state;

        if self.player_state != VlcPlayerState::Stopped {
            self.timers.playback_ended_timer_sec = None;
        }

        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_STATE_CHANGED));
        self.notifications.push(VlcNotification::distributed(
            VLC_PLAYER_STATE_DID_CHANGE_DISTRIBUTED,
        ));

        if self.player_state == VlcPlayerState::Stopped {
            self.timers.playback_ended_timer_sec = Some(PLAYBACK_ENDED_TIMER_DELAY_SEC);
        }

        if self.player_state == VlcPlayerState::Playing
            || self.player_state == VlcPlayerState::Started
        {
            self.stop_other_audio_playback_apps();
        }
    }

    /// Mirrors `-[VLCPlayerController onPlaybackHasTruelyEnded:]` (lines 1015-1023).
    pub fn on_playback_has_truly_ended(&mut self) {
        self.resume_other_audio_playback_apps();
        self.timers.playback_ended_timer_sec = None;
        self.current_media = None;
    }

    /// Mirrors `-[VLCPlayerController stopOtherAudioPlaybackApps]` (lines 1025-1072).
    pub fn stop_other_audio_playback_apps(&mut self) {
        if self.backend.config_get_int(CFG_CONTROL_ITUNES) <= 0 {
            return;
        }

        if self.external_apps.use_apple_music {
            if !self.apple_music_playback_was_paused
                && self.external_apps.apple_music == ExternalAppState::Playing
            {
                self.external_apps.apple_music = ExternalAppState::Paused;
                self.apple_music_playback_was_paused = true;
            }
        } else if !self.itunes_playback_was_paused
            && self.external_apps.itunes == ExternalAppState::Playing
        {
            self.external_apps.itunes = ExternalAppState::Paused;
            self.itunes_playback_was_paused = true;
        }

        if !self.spotify_playback_was_paused
            && self.external_apps.spotify == ExternalAppState::Playing
        {
            self.external_apps.spotify = ExternalAppState::Paused;
            self.spotify_playback_was_paused = true;
        }
    }

    /// Mirrors `-[VLCPlayerController resumeOtherAudioPlaybackApps]` (lines 1074-1116).
    pub fn resume_other_audio_playback_apps(&mut self) {
        if self.backend.config_get_int(CFG_CONTROL_ITUNES) > 1 {
            if self.external_apps.use_apple_music {
                if self.apple_music_playback_was_paused
                    && self.external_apps.apple_music == ExternalAppState::Paused
                {
                    self.external_apps.apple_music = ExternalAppState::Playing;
                }
            } else if self.itunes_playback_was_paused
                && self.external_apps.itunes == ExternalAppState::Paused
            {
                self.external_apps.itunes = ExternalAppState::Playing;
            }

            if self.spotify_playback_was_paused
                && self.external_apps.spotify == ExternalAppState::Paused
            {
                self.external_apps.spotify = ExternalAppState::Playing;
            }
        }

        self.itunes_playback_was_paused = false;
        self.apple_music_playback_was_paused = false;
        self.spotify_playback_was_paused = false;
    }

    pub fn error(&self) -> VlcPlayerError {
        self.error
    }

    /// Mirrors `-[VLCPlayerController errorChanged:]` (lines 1118-1125).
    pub fn on_error_changed(&mut self, error: VlcPlayerError) {
        self.error = error;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_ERROR_CHANGED));
    }

    pub fn buffer_fill(&self) -> f32 {
        self.buffer_fill
    }

    /// Mirrors `-[VLCPlayerController newBufferingValue:]` (lines 1127-1133).
    pub fn on_buffering(&mut self, buffer_value: f32) {
        self.buffer_fill = buffer_value;
        let mut info = HashMap::new();
        info.insert(
            VLC_PLAYER_BUFFER_FILL.to_owned(),
            NotificationPayload::Float(buffer_value),
        );
        self.notifications
            .push(VlcNotification::with_info(VLC_PLAYER_BUFFER_CHANGED, info));
    }

    pub fn playback_rate(&self) -> f32 {
        self.playback_rate
    }

    /// Mirrors `-[VLCPlayerController newRateValue:]` (lines 1135-1140).
    pub fn on_rate_changed(&mut self, rate_value: f32) {
        self.playback_rate = rate_value;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_RATE_CHANGED));
    }

    /// Mirrors `-[VLCPlayerController setPlaybackRate:]` (lines 1142-1150).
    pub fn set_playback_rate(&mut self, playback_rate: f32) {
        self.on_rate_changed(playback_rate);
        self.backend.change_rate(playback_rate);
    }

    /// Mirrors `-[VLCPlayerController incrementPlaybackRate]` (lines 1152-1157).
    pub fn increment_playback_rate(&mut self) {
        self.backend.increment_rate();
    }

    /// Mirrors `-[VLCPlayerController decrementPlaybackRate]` (lines 1159-1164).
    pub fn decrement_playback_rate(&mut self) {
        self.backend.decrement_rate();
    }

    pub fn seekable(&self) -> bool {
        self.seekable
    }

    pub fn rewindable(&self) -> bool {
        self.rewindable
    }

    pub fn pausable(&self) -> bool {
        self.pausable
    }

    pub fn recordable(&self) -> bool {
        self.recordable
    }

    pub fn rate_changable(&self) -> bool {
        self.rate_changable
    }

    /// Mirrors `-[VLCPlayerController capabilitiesChanged:]` (lines 1166-1175).
    pub fn on_capabilities_changed(&mut self, new_capabilities: i32) {
        self.seekable = (new_capabilities & VLC_PLAYER_CAP_SEEK) != 0;
        self.rewindable = (new_capabilities & VLC_PLAYER_CAP_REWIND) != 0;
        self.pausable = (new_capabilities & VLC_PLAYER_CAP_PAUSE) != 0;
        self.recordable = true;
        self.rate_changable = (new_capabilities & VLC_PLAYER_CAP_CHANGE_RATE) != 0;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_CAPABILITIES_CHANGED));
    }

    pub fn time(&self) -> VlcTick {
        self.time
    }

    pub fn position(&self) -> f64 {
        self.position
    }

    pub fn length(&self) -> VlcTick {
        self.length
    }

    pub fn player_time(&self) -> VlcPlayerTimerPoint {
        self.player_time
    }

    /// Mirrors `cb_player_timer_updated` (lines 482-522).
    pub fn on_timer_updated(&mut self, point: VlcPlayerTimerPoint, system_now: VlcTick) {
        self.player_time = point;

        let mut length_or_rate_changed = false;
        if self.length != point.length {
            self.on_length_changed(point.length);
            length_or_rate_changed = true;
        }
        if (self.playback_rate - point.rate as f32).abs() > f32::EPSILON {
            self.on_rate_changed(point.rate as f32);
            length_or_rate_changed = true;
        }

        if self.interpolate_time(system_now).is_ok() {
            if length_or_rate_changed || self.timers.position_timer_interval_sec.is_none() {
                self.update_position();

                if point.system_date != i64::MAX {
                    let computed = if point.rate > 0.0 && point.length > 0 {
                        let denom = point.rate * (vlc_tick_from_ms(1) as f64);
                        (point.length as f64 / denom).round() as VlcTick
                    } else {
                        POSITION_MIN_UPDATE_INTERVAL
                    };
                    let interval = computed.max(POSITION_MIN_UPDATE_INTERVAL);
                    self.timers.position_timer_interval_sec =
                        Some(interval as f64 / CLOCK_FREQ as f64);
                }
            }
            self.update_time(system_now, length_or_rate_changed);
        }
    }

    /// Mirrors `cb_player_timer_paused` (lines 524-538).
    pub fn on_timer_paused(&mut self, system_date: VlcTick) {
        if system_date != VLC_TICK_INVALID && self.interpolate_time(system_date).is_ok() {
            self.update_position();
            self.update_time(system_date, false);
        }
        self.timers.position_timer_interval_sec = None;
        self.timers.time_timer_delay_sec = None;
    }

    /// Mirrors `cb_player_timer_seeked` (lines 540-555).
    pub fn on_timer_seeked(&mut self, point: Option<VlcPlayerTimerPoint>, system_now: VlcTick) {
        let Some(point) = point else {
            return;
        };
        self.player_time = point;
        if self.interpolate_time(system_now).is_ok() {
            self.update_position();
            self.update_time(system_now, false);
        }
    }

    /// Mirrors `-[VLCPlayerController updatePositionWithTimer:]` (lines 1177-1183).
    pub fn update_position_with_timer(&mut self, system_now: VlcTick) {
        if self.interpolate_time(system_now).is_ok() {
            self.update_position();
        }
    }

    /// Mirrors `-[VLCPlayerController updatePosition]` (lines 1185-1189).
    pub fn update_position(&mut self) {
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_TIME_AND_POSITION_CHANGED));
    }

    /// Mirrors `-[VLCPlayerController updateTimeWithTimer:]` (lines 1191-1197).
    pub fn update_time_with_timer(&mut self, system_now: VlcTick) {
        if self.interpolate_time(system_now).is_ok() {
            self.update_time(system_now, false);
        }
    }

    /// Mirrors `-[VLCPlayerController updateTime:forceUpdate:]` (lines 1199-1224).
    pub fn update_time(&mut self, system_now: VlcTick, force_update: bool) {
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_TIME_AND_POSITION_CHANGED));

        if self.player_time.system_date != i64::MAX
            && (force_update || self.timers.time_timer_delay_sec.is_none())
        {
            let next_update_date = self.player_time.next_interval_date(
                system_now,
                self.time,
                vlc_tick_from_sec(1),
            );
            let next_update_interval = next_update_date - system_now;
            if next_update_interval > 0 {
                let sec = (next_update_interval as f64 / CLOCK_FREQ as f64)
                    + TIME_TIMER_IMPRECISION_DELAY_SEC;
                self.timers.time_timer_delay_sec = Some(sec);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Seeking & jumping (lines 1226-1323)
    // -----------------------------------------------------------------------

    pub fn set_time_fast(&mut self, time: VlcTick) {
        self.backend
            .seek_by_time(time, VlcPlayerSeekSpeed::Fast, VlcPlayerWhence::Absolute);
    }

    pub fn set_time_precise(&mut self, time: VlcTick) {
        self.backend.seek_by_time(
            time,
            VlcPlayerSeekSpeed::Precise,
            VlcPlayerWhence::Absolute,
        );
    }

    pub fn set_position_fast(&mut self, position: f32) {
        self.backend.seek_by_pos(
            position as f64,
            VlcPlayerSeekSpeed::Fast,
            VlcPlayerWhence::Absolute,
        );
    }

    pub fn set_position_precise(&mut self, position: f32) {
        self.backend.seek_by_pos(
            position as f64,
            VlcPlayerSeekSpeed::Precise,
            VlcPlayerWhence::Absolute,
        );
    }

    pub fn display_position(&mut self) {
        self.backend.display_position();
    }

    /// Mirrors `-[VLCPlayerController jumpWithValue:forward:]` (lines 1261-1268).
    pub fn jump_with_config_var(&mut self, var_name: &str, forward: bool) {
        let interval = self.backend.config_get_int(var_name);
        if interval <= 0 {
            return;
        }
        let signed = if forward { interval } else { -interval };
        self.jump_by_time(vlc_tick_from_sec(signed));
    }

    /// Mirrors `-[VLCPlayerController jumpByTime:]` (lines 1270-1276).
    pub fn jump_by_time(&mut self, interval: VlcTick) {
        self.backend.seek_by_time(
            interval,
            VlcPlayerSeekSpeed::Precise,
            VlcPlayerWhence::Relative,
        );
    }

    pub fn jump_forward_extra_short(&mut self) {
        self.jump_with_config_var(JUMP_EXTRA_SHORT_VAR, true);
    }

    pub fn jump_backward_extra_short(&mut self) {
        self.jump_with_config_var(JUMP_EXTRA_SHORT_VAR, false);
    }

    pub fn jump_forward_short(&mut self) {
        self.jump_with_config_var(JUMP_SHORT_VAR, true);
    }

    pub fn jump_backward_short(&mut self) {
        self.jump_with_config_var(JUMP_SHORT_VAR, false);
    }

    pub fn jump_forward_medium(&mut self) {
        self.jump_with_config_var(JUMP_MEDIUM_VAR, true);
    }

    pub fn jump_backward_medium(&mut self) {
        self.jump_with_config_var(JUMP_MEDIUM_VAR, false);
    }

    pub fn jump_forward_long(&mut self) {
        self.jump_with_config_var(JUMP_LONG_VAR, true);
    }

    pub fn jump_backward_long(&mut self) {
        self.jump_with_config_var(JUMP_LONG_VAR, false);
    }

    /// Mirrors `-[VLCPlayerController lengthChanged:]` (lines 1318-1323).
    pub fn on_length_changed(&mut self, length: VlcTick) {
        self.length = length;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_LENGTH_CHANGED));
    }

    // -----------------------------------------------------------------------
    // Titles & chapters (lines 1325-1438)
    // -----------------------------------------------------------------------

    /// Mirrors `-[VLCPlayerController titleListChanged:]` (lines 1325-1337).
    pub fn on_title_list_changed(&mut self, titles: Vec<VlcPlayerTitle>) {
        self.current_title_list = titles;
        self.selected_title_index = 0;
        self.selected_chapter_index = 0;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_TITLE_LIST_CHANGED));
    }

    pub fn selected_title_index(&self) -> usize {
        self.selected_title_index
    }

    /// Mirrors `-[VLCPlayerController selectedTitleChanged:]` (lines 1339-1344).
    pub fn on_selected_title_changed(&mut self, selected_title: usize) {
        self.selected_title_index = selected_title;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_TITLE_SELECTION_CHANGED));
    }

    /// Mirrors `-[VLCPlayerController setSelectedTitleIndex:]` (lines 1354-1362).
    pub fn set_selected_title_index(&mut self, index: usize) {
        self.on_selected_title_changed(index);
        self.backend.select_title_idx(index);
    }

    pub fn selected_title(&self) -> Option<&VlcPlayerTitle> {
        self.current_title_list.get(self.selected_title_index)
    }

    pub fn title_at_index_for_current_media(&self, index: usize) -> Option<&VlcPlayerTitle> {
        self.current_title_list.get(index)
    }

    pub fn number_of_titles_of_current_media(&self) -> usize {
        self.current_title_list.len()
    }

    pub fn titles_of_current_media(&self) -> &[VlcPlayerTitle] {
        &self.current_title_list
    }

    pub fn selected_chapter_index(&self) -> usize {
        self.selected_chapter_index
    }

    /// Mirrors `-[VLCPlayerController selectedChapterChanged:]` (lines 1389-1394).
    pub fn on_selected_chapter_changed(&mut self, chapter_index: usize) {
        self.selected_chapter_index = chapter_index;
        self.notifications.push(VlcNotification::simple(
            VLC_PLAYER_CHAPTER_SELECTION_CHANGED,
        ));
    }

    /// Mirrors `-[VLCPlayerController setSelectedChapterIndex:]` (lines 1396-1404).
    pub fn set_selected_chapter_index(&mut self, index: usize) {
        self.on_selected_chapter_changed(index);
        self.backend.select_chapter_idx(index);
    }

    pub fn select_next_chapter(&mut self) {
        self.backend.select_next_chapter();
    }

    pub fn select_previous_chapter(&mut self) {
        self.backend.select_prev_chapter();
    }

    pub fn number_of_chapters_for_current_title(&self) -> usize {
        self.selected_title()
            .map(|t| t.chapters.len())
            .unwrap_or(0)
    }

    pub fn chapter_at_index_for_current_title(&self, index: usize) -> Option<&VlcPlayerChapter> {
        self.selected_title()
            .and_then(|t| t.chapters.get(index))
    }

    // -----------------------------------------------------------------------
    // Teletext (lines 1440-1496)
    // -----------------------------------------------------------------------

    pub fn teletext_menu_available(&self) -> bool {
        self.teletext_menu_available
    }

    /// Mirrors `-[VLCPlayerController teletextAvailibilityChanged:]` (lines 1440-1445).
    /// Posts `VLC_PLAYER_TELETEXT_MENU_AVAILABLE` matching the header documentation.
    pub fn on_teletext_availability_changed(&mut self, has_teletext_menu: bool) {
        self.teletext_menu_available = has_teletext_menu;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_TELETEXT_MENU_AVAILABLE));
    }

    pub fn teletext_enabled(&self) -> bool {
        self.teletext_enabled
    }

    pub fn on_teletext_enabled_changed(&mut self, teletext_on: bool) {
        self.teletext_enabled = teletext_on;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_TELETEXT_ENABLED));
    }

    pub fn set_teletext_enabled(&mut self, enabled: bool) {
        self.on_teletext_enabled_changed(enabled);
        self.backend.set_teletext_enabled(enabled);
    }

    pub fn teletext_page(&self) -> u32 {
        self.teletext_page
    }

    pub fn on_teletext_page_changed(&mut self, page: u32) {
        self.teletext_page = page;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_TELETEXT_PAGE_CHANGED));
    }

    pub fn set_teletext_page(&mut self, page: u32) {
        self.on_teletext_page_changed(page);
        self.backend.select_teletext_page(page);
    }

    pub fn teletext_transparent(&self) -> bool {
        self.teletext_transparent
    }

    pub fn on_teletext_transparency_changed(&mut self, is_transparent: bool) {
        self.teletext_transparent = is_transparent;
        self.notifications.push(VlcNotification::simple(
            VLC_PLAYER_TELETEXT_TRANSPARENCY_CHANGED,
        ));
    }

    pub fn set_teletext_transparent(&mut self, transparent: bool) {
        self.on_teletext_transparency_changed(transparent);
        self.backend.set_teletext_transparency(transparent);
    }

    // -----------------------------------------------------------------------
    // Delays, subtitles FPS/scaling, associated media, renderer, nav, stats
    // (lines 1498-1650)
    // -----------------------------------------------------------------------

    pub fn audio_delay(&self) -> VlcTick {
        self.audio_delay
    }

    pub fn on_audio_delay_changed(&mut self, audio_delay: VlcTick) {
        self.audio_delay = audio_delay;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_AUDIO_DELAY_CHANGED));
    }

    pub fn set_audio_delay(&mut self, audio_delay: VlcTick) {
        self.on_audio_delay_changed(audio_delay);
        self.backend
            .set_audio_delay(audio_delay, VlcPlayerWhence::Absolute);
    }

    pub fn on_subtitles_delay_changed(&mut self) {
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_SUBTITLES_DELAY_CHANGED));
    }

    pub fn subtitles_delay(&self) -> VlcTick {
        self.backend.get_subtitle_delay()
    }

    pub fn set_subtitles_delay(&mut self, subtitles_delay: VlcTick) {
        self.backend
            .set_subtitle_delay(subtitles_delay, VlcPlayerWhence::Absolute);
    }

    /// Mirrors `cb_player_category_delay_changed` (lines 319-337).
    pub fn on_category_delay_changed(
        &mut self,
        category: EsCategory,
        new_delay: VlcTick,
    ) -> VlcResult<()> {
        match category {
            EsCategory::Audio => {
                self.on_audio_delay_changed(new_delay);
                Ok(())
            }
            EsCategory::Spu => {
                self.on_subtitles_delay_changed();
                Ok(())
            }
            _ => Err(VlcError::InvalidArg(
                "category delay only applies to Audio or Spu".to_owned(),
            )),
        }
    }

    /// Mirrors `-[VLCPlayerController delayChanged:forTrack:]` (lines 1536-1543).
    pub fn on_track_delay_changed(&mut self, track_delay: VlcTick, es_id: u64) {
        let mut info = HashMap::new();
        info.insert(
            VLC_PLAYER_ELEMENTARY_STREAM_ID.to_owned(),
            NotificationPayload::EsId(es_id),
        );
        info.insert(VLC_TICK_KEY.to_owned(), NotificationPayload::Tick(track_delay));
        self.notifications.push(VlcNotification::with_info(
            VLC_PLAYER_DELAY_CHANGED_FOR_SPECIFIC_ELEMENTARY_STREAM,
            info,
        ));
    }

    pub fn delay_for_elementary_stream_id(&self, es_id: u64) -> VlcTick {
        self.backend.get_es_id_delay(es_id)
    }

    pub fn set_delay_for_elementary_stream_id(
        &mut self,
        delay: VlcTick,
        es_id: u64,
        relative: bool,
    ) -> VlcResult<()> {
        let whence = if relative {
            VlcPlayerWhence::Relative
        } else {
            VlcPlayerWhence::Absolute
        };
        self.backend.set_es_id_delay(es_id, delay, whence)
    }

    pub fn subtitles_fps(&self) -> f32 {
        self.subtitles_fps
    }

    pub fn on_subtitles_fps_changed(&mut self, subtitles_fps: f32) {
        self.subtitles_fps = subtitles_fps;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_SUBTITLES_FPS_CHANGED));
    }

    pub fn set_subtitles_fps(&mut self, subtitles_fps: f32) {
        self.on_subtitles_fps_changed(subtitles_fps);
        self.backend.set_associated_subs_fps(subtitles_fps);
    }

    pub fn subtitle_text_scaling_factor(&self) -> u32 {
        self.backend.get_subtitle_text_scale()
    }

    /// Mirrors `-[VLCPlayerController setSubtitleTextScalingFactor:]` (lines 1587-1597).
    pub fn set_subtitle_text_scaling_factor(&mut self, factor: u32) {
        let clamped = factor.clamp(SUBTITLE_TEXT_SCALE_MIN, SUBTITLE_TEXT_SCALE_MAX);
        self.backend.set_subtitle_text_scale(clamped);
    }

    pub fn add_associated_media_to_current_from_url(
        &mut self,
        url: &str,
        category: EsCategory,
        select_track: bool,
        show_osd: bool,
        verify_extension: bool,
    ) -> VlcResult<()> {
        self.backend
            .add_associated_media(url, category, select_track, show_osd, verify_extension)
    }

    pub fn renderer_item(&self) -> Option<&VlcRendererItem> {
        self.renderer_item.as_ref()
    }

    pub fn on_renderer_changed(&mut self, new_renderer: Option<VlcRendererItem>) {
        self.renderer_item = new_renderer;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_RENDERER_CHANGED));
    }

    pub fn set_renderer_item(&mut self, renderer_item: Option<VlcRendererItem>) {
        self.on_renderer_changed(renderer_item.clone());
        self.backend.set_renderer(renderer_item);
    }

    pub fn navigate_in_interactive_content(&mut self, action: VlcPlayerNav) {
        self.backend.navigate(action);
    }

    pub fn enable_recording(&self) -> bool {
        self.enable_recording
    }

    pub fn on_recording_changed(&mut self, recording: bool) {
        self.enable_recording = recording;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_RECORDING_CHANGED));
    }

    pub fn set_enable_recording(&mut self, enable_recording: bool) {
        self.on_recording_changed(enable_recording);
        self.backend.set_recording_enabled(enable_recording, None);
    }

    pub fn toggle_record(&mut self) {
        self.backend
            .set_recording_enabled(!self.enable_recording, None);
    }

    pub fn statistics(&self) -> &VlcInputStats {
        &self.statistics
    }

    /// Mirrors `-[VLCPlayerController inputStatsUpdated:]` (lines 1643-1649).
    pub fn on_input_stats_updated(&mut self, input_stats: VlcInputStats) {
        self.statistics = input_stats;
        let mut info = HashMap::new();
        info.insert(
            VLC_PLAYER_INPUT_STATS.to_owned(),
            NotificationPayload::Stats(input_stats),
        );
        self.notifications.push(VlcNotification::with_info(
            VLC_PLAYER_STATISTICS_UPDATED,
            info,
        ));
    }

    // -----------------------------------------------------------------------
    // Track selection (lines 46-53, 1651-1828)
    // -----------------------------------------------------------------------

    /// Mirrors `SelectedTrackVoutOrder` (lines 46-53).
    fn selected_track_vout_order(&self, track: &VlcTrackMetaData) -> VlcVoutOrder {
        if track.selected {
            self.backend.get_es_id_vout(track.es_id)
        } else {
            VlcVoutOrder::None
        }
    }

    pub fn on_track_selection_changed(&mut self) {
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_TRACK_SELECTION_CHANGED));
    }

    pub fn on_track_list_changed(&mut self) {
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_TRACK_LIST_CHANGED));
    }

    /// Mirrors `-[VLCPlayerController selectTrack:exclusively:]` (lines 1662-1677).
    pub fn select_track(&mut self, track: &VlcTrackMetaData, exclusive_selection: bool) {
        if let Some(live_track) = self.backend.get_track(track.es_id) {
            let policy = if live_track.category == EsCategory::Audio || exclusive_selection {
                VlcPlayerSelectPolicy::Exclusive
            } else {
                VlcPlayerSelectPolicy::Simultaneous
            };
            self.backend.select_es_id(live_track.es_id, policy);
        }
    }

    /// Mirrors `-[VLCPlayerController selectSubtitleTrack:secondary:]` (lines 1679-1724).
    pub fn select_subtitle_track(
        &mut self,
        track: Option<&VlcTrackMetaData>,
        secondary: bool,
    ) {
        if track.is_none() && !secondary {
            self.unselect_tracks_from_category(EsCategory::Spu);
            return;
        }

        let requested_id = if let Some(t) = track {
            match self.backend.get_track(t.es_id) {
                Some(live) if live.category == EsCategory::Spu => Some(t.es_id),
                _ => return,
            }
        } else {
            None
        };

        let mut ids: [Option<u64>; 2] = [None, None];
        for candidate in self.backend.get_tracks(EsCategory::Spu) {
            match self.selected_track_vout_order(&candidate) {
                VlcVoutOrder::Primary => ids[0] = Some(candidate.es_id),
                VlcVoutOrder::Secondary => ids[1] = Some(candidate.es_id),
                VlcVoutOrder::None => {}
            }
        }

        let index = usize::from(secondary);
        let can_select = !secondary || ids[0].is_some();
        match requested_id {
            None => {
                if let Some(secondary_id) = ids[1] {
                    self.backend.unselect_es_id(secondary_id);
                }
            }
            Some(req_id) => {
                if Some(req_id) != ids[index] && Some(req_id) != ids[1 - index] && can_select {
                    ids[index] = Some(req_id);
                    let list: Vec<u64> = ids.iter().flatten().copied().collect();
                    self.backend.select_es_id_list(EsCategory::Spu, &list);
                }
            }
        }
    }

    pub fn unselect_track(&mut self, track: &VlcTrackMetaData) {
        self.backend.unselect_es_id(track.es_id);
    }

    pub fn unselect_tracks_from_category(&mut self, category: EsCategory) {
        self.backend.unselect_track_category(category);
    }

    pub fn select_previous_track_for_category(&mut self, category: EsCategory) {
        self.backend
            .select_prev_track(category, VlcVoutOrder::Primary);
    }

    pub fn select_next_track_for_category(&mut self, category: EsCategory) {
        self.backend
            .select_next_track(category, VlcVoutOrder::Primary);
    }

    pub fn tracks_for_category(&self, category: EsCategory) -> Vec<VlcTrackMetaData> {
        self.backend
            .get_tracks(category)
            .into_iter()
            .map(|mut t| {
                t.vout_order = self.selected_track_vout_order(&t);
                t
            })
            .collect()
    }

    pub fn audio_tracks(&self) -> Vec<VlcTrackMetaData> {
        self.tracks_for_category(EsCategory::Audio)
    }

    pub fn video_tracks(&self) -> Vec<VlcTrackMetaData> {
        self.tracks_for_category(EsCategory::Video)
    }

    pub fn subtitle_tracks(&self) -> Vec<VlcTrackMetaData> {
        self.tracks_for_category(EsCategory::Spu)
    }

    pub fn selected_track_metadata_of_category(
        &self,
        category: EsCategory,
    ) -> Option<VlcTrackMetaData> {
        self.backend.get_selected_track(category).map(|mut t| {
            t.vout_order = self.selected_track_vout_order(&t);
            t
        })
    }

    pub fn video_tracks_enabled(&self) -> bool {
        self.backend.is_video_enabled()
    }

    pub fn selected_video_track(&self) -> Option<VlcTrackMetaData> {
        self.selected_track_metadata_of_category(EsCategory::Video)
    }

    pub fn audio_tracks_enabled(&self) -> bool {
        self.backend.is_audio_enabled()
    }

    pub fn selected_audio_track(&self) -> Option<VlcTrackMetaData> {
        self.selected_track_metadata_of_category(EsCategory::Audio)
    }

    // -----------------------------------------------------------------------
    // Programs & A->B loop (lines 1830-1934)
    // -----------------------------------------------------------------------

    pub fn on_program_list_changed(&mut self) {
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_PROGRAM_LIST_CHANGED));
    }

    pub fn selected_program_id(&self) -> i32 {
        self.selected_program_id
    }

    pub fn on_program_selection_changed(&mut self, selected_id: i32) {
        self.selected_program_id = selected_id;
        self.notifications.push(VlcNotification::simple(
            VLC_PLAYER_PROGRAM_SELECTION_CHANGED,
        ));
    }

    pub fn select_program(&mut self, program: &VlcProgramMetaData) {
        self.backend.select_program(program.group_id);
    }

    pub fn number_of_programs(&self) -> usize {
        self.backend.program_count()
    }

    pub fn program_at_index(&self, index: usize) -> Option<VlcProgramMetaData> {
        self.backend.program_at(index)
    }

    pub fn program_for_id(&self, program_id: i32) -> Option<VlcProgramMetaData> {
        self.backend.program_for_id(program_id)
    }

    pub fn ab_loop_state(&self) -> VlcPlayerAbLoop {
        self.ab_loop_state
    }

    pub fn a_loop_time(&self) -> VlcTick {
        self.a_loop_time
    }

    pub fn b_loop_time(&self) -> VlcTick {
        self.b_loop_time
    }

    pub fn a_loop_position(&self) -> f64 {
        self.a_loop_position
    }

    pub fn b_loop_position(&self) -> f64 {
        self.b_loop_position
    }

    /// Mirrors `-[VLCPlayerController ABLoopStateChanged:]` (lines 1883-1903).
    pub fn on_ab_loop_state_changed(&mut self, ab_loop_state: VlcPlayerAbLoop) {
        self.ab_loop_state = ab_loop_state;
        let (a_time, a_pos, b_time, b_pos) = self.backend.get_ab_loop();
        self.a_loop_time = a_time;
        self.b_loop_time = b_time;
        self.a_loop_position = a_pos;
        self.b_loop_position = b_pos;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_AB_LOOP_STATE_CHANGED));
    }

    /// Mirrors `-[VLCPlayerController setABLoop]` (lines 1905-1926).
    pub fn set_ab_loop(&mut self) -> VlcResult<()> {
        let next = match self.ab_loop_state {
            VlcPlayerAbLoop::A => VlcPlayerAbLoop::B,
            VlcPlayerAbLoop::B => VlcPlayerAbLoop::None,
            VlcPlayerAbLoop::None => VlcPlayerAbLoop::A,
        };
        self.backend.set_ab_loop(next)
    }

    /// Mirrors `-[VLCPlayerController disableABLoop]` (lines 1928-1934).
    pub fn disable_ab_loop(&mut self) -> VlcResult<()> {
        self.backend.set_ab_loop(VlcPlayerAbLoop::None)
    }

    // -----------------------------------------------------------------------
    // Video output delegation (lines 1953-2062)
    // -----------------------------------------------------------------------

    pub fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    pub fn on_fullscreen_changed(&mut self, is_fullscreen: bool) {
        self.fullscreen = is_fullscreen;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_FULLSCREEN_CHANGED));
    }

    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.on_fullscreen_changed(fullscreen);
        self.backend.set_vout_fullscreen(fullscreen);
    }

    pub fn toggle_fullscreen(&mut self) {
        self.backend.set_vout_fullscreen(!self.fullscreen);
    }

    pub fn toggle_picture_in_picture(&mut self) {
        self.notifications.push(VlcNotification::simple(
            VLC_PLAYER_PICTURE_IN_PICTURE_CHANGED,
        ));
    }

    pub fn active_video_playback(&self) -> bool {
        self.active_video_playback
    }

    pub fn set_active_video_playback(&mut self, active: bool) {
        self.active_video_playback = active;
    }

    pub fn wallpaper_mode(&self) -> bool {
        self.wallpaper_mode
    }

    pub fn on_wallpaper_mode_changed(&mut self, wallpaper_mode_value: bool) {
        self.wallpaper_mode = wallpaper_mode_value;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_WALLPAPER_MODE_CHANGED));
    }

    pub fn set_wallpaper_mode(&mut self, wallpaper_mode: bool) {
        self.on_wallpaper_mode_changed(wallpaper_mode);
        self.backend.set_vout_wallpaper_mode(wallpaper_mode);
    }

    pub fn take_snapshot(&mut self) {
        self.backend.take_vout_snapshot();
    }

    pub fn on_vout_list_updated(&mut self) {
        self.notifications.push(VlcNotification::simple(
            VLC_PLAYER_LIST_OF_VIDEO_OUTPUT_THREADS_CHANGED,
        ));
    }

    pub fn display_osd_message(&mut self, message: &str) {
        self.backend.osd_message(message);
    }

    pub fn set_aspect_ratio_is_locked(&mut self, locked: bool) {
        self.backend
            .config_put_int(CFG_LOCK_ASPECT_RATIO, i64::from(locked));
    }

    pub fn aspect_ratio_is_locked(&self) -> bool {
        self.backend.config_get_int(CFG_LOCK_ASPECT_RATIO) != 0
    }

    // -----------------------------------------------------------------------
    // Audio output & filter delegation (lines 2064-2356)
    // -----------------------------------------------------------------------

    pub fn volume(&self) -> f32 {
        self.volume
    }

    pub fn on_volume_changed(&mut self, volume: f32) {
        self.volume = volume;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_VOLUME_CHANGED));
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.on_volume_changed(volume);
        self.backend.aout_set_volume(volume);
    }

    pub fn increment_volume(&mut self) {
        self.backend.aout_increment_volume(1);
    }

    pub fn decrement_volume(&mut self) {
        self.backend.aout_decrement_volume(1);
    }

    pub fn mute(&self) -> bool {
        self.mute
    }

    pub fn on_mute_changed(&mut self, mute: bool) {
        self.mute = mute;
        self.notifications
            .push(VlcNotification::simple(VLC_PLAYER_MUTE_CHANGED));
    }

    pub fn set_mute(&mut self, mute: bool) {
        self.on_mute_changed(mute);
        self.backend.aout_set_muted(mute);
    }

    pub fn toggle_mute(&mut self) {
        self.backend.aout_toggle_mute();
    }

    pub fn on_audio_output_device_changed(&mut self) {
        self.notifications.push(VlcNotification::simple(
            VLC_PLAYER_AUDIO_OUTPUT_DEVICE_CHANGED,
        ));
    }

    /// Mirrors `-[VLCPlayerController audioOutputDevices]` (lines 2119-2162).
    pub fn audio_output_devices(&self) -> Vec<VlcAudioOption> {
        let current = self.backend.aout_current_device();
        let selected_id = current.as_deref().unwrap_or("0");
        self.backend
            .aout_devices()
            .into_iter()
            .map(|(id, name)| {
                let title = if name.is_empty() { id.clone() } else { name };
                let selected = id == selected_id;
                VlcAudioOption::new(title, VlcAudioOptionId::Str(id), selected)
            })
            .collect()
    }

    /// Mirrors `-[VLCPlayerController selectAudioOutputDevice:]` (lines 2164-2181).
    pub fn select_audio_output_device(&mut self, device: &VlcAudioOption) -> VlcResult<()> {
        for option in self.audio_output_devices() {
            if option.identifier == device.identifier {
                if let VlcAudioOptionId::Str(id) = option.identifier {
                    return self.backend.aout_set_device(&id);
                }
            }
        }
        Ok(())
    }

    /// Mirrors `-[VLCPlayerController stereoModes]` (lines 2183-2220).
    pub fn stereo_modes(&self) -> Vec<VlcAudioOption> {
        let (modes, current_mode) = self.backend.aout_stereo_modes();
        modes
            .into_iter()
            .map(|(val, name)| {
                let title = if name.is_empty() {
                    val.to_string()
                } else {
                    name
                };
                let selected = val == current_mode;
                VlcAudioOption::new(title, VlcAudioOptionId::Int(val), selected)
            })
            .collect()
    }

    /// Mirrors `-[VLCPlayerController selectStereoMode:]` (lines 2222-2237).
    pub fn select_stereo_mode(&mut self, mode: &VlcAudioOption) {
        for option in self.stereo_modes() {
            if option.identifier == mode.identifier {
                if let VlcAudioOptionId::Int(val) = option.identifier {
                    self.backend.aout_set_stereo_mode(val);
                    break;
                }
            }
        }
    }

    /// Mirrors `-[VLCPlayerController enableAudioFilterWithName:state:]` (lines 2239-2246).
    pub fn enable_audio_filter(&mut self, name: &str, state: bool) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "audio filter name must not be empty".to_owned(),
            ));
        }
        self.backend.aout_enable_filter(name, state)
    }

    /// Mirrors `-[VLCPlayerController enableVideoFilterWithName:state:]` (lines 2248-2333).
    pub fn enable_video_filter(&mut self, name: &str, state: bool) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "video filter name must not be empty".to_owned(),
            ));
        }
        if !self.backend.has_main_vout() {
            return Err(VlcError::Generic("no active video output".to_owned()));
        }
        let filter_type = self
            .backend
            .find_video_filter_type(name)
            .ok_or_else(|| VlcError::NotFound(format!("video filter module not found: {name}")))?;

        let var_name = filter_type.var_name();
        let current = self.backend.get_vout_var_string(var_name);
        if let Some(updated) = update_filter_list_string(current.as_deref(), name, state)? {
            self.backend.set_vout_var_string(var_name, &updated);
        }
        Ok(())
    }

    /// Mirrors `-[VLCPlayerController setVideoFilterProperty:forFilter:withValue:]` (lines 2335-2356).
    pub fn set_video_filter_property(
        &mut self,
        property: &str,
        filter_name: &str,
        value: VlcValue,
    ) -> VlcResult<()> {
        if property.is_empty() || filter_name.is_empty() {
            return Err(VlcError::InvalidArg(
                "property and filter_name must not be empty".to_owned(),
            ));
        }
        if !self.backend.has_main_vout() {
            return Err(VlcError::Generic("no active video output".to_owned()));
        }
        self.backend.set_vout_filter_property(property, value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_timer_point_interpolation_and_timers() {
        let mut controller = VlcPlayerController::new(MemoryPlayerBackend::default());
        let point = VlcPlayerTimerPoint {
            position: 0.25,
            rate: 2.0,
            ts: VLC_TICK_0 + vlc_tick_from_sec(10),
            length: vlc_tick_from_sec(40),
            live: false,
            system_date: vlc_tick_from_sec(100),
        };
        // 500ms later at 2.0x rate -> media advances 1.0s to 11.0s / 40.0s (pos 0.275)
        let system_now = vlc_tick_from_sec(100) + vlc_tick_from_ms(500);
        controller.on_timer_updated(point, system_now);

        assert_eq!(controller.length(), vlc_tick_from_sec(40));
        assert!((controller.playback_rate() - 2.0).abs() < f32::EPSILON);
        assert_eq!(controller.time(), vlc_tick_from_sec(11));
        assert!((controller.position() - 0.275).abs() < 1e-6);
        assert!(controller.timers().position_timer_interval_sec.is_some());
        assert!(controller.timers().time_timer_delay_sec.is_some());

        controller.on_timer_paused(system_now);
        assert!(controller.timers().position_timer_interval_sec.is_none());
        assert!(controller.timers().time_timer_delay_sec.is_none());
    }

    #[test]
    fn test_ab_loop_cycle_and_capabilities() {
        let mut backend = MemoryPlayerBackend::default();
        backend.length = vlc_tick_from_sec(120);
        backend.time = vlc_tick_from_sec(30);
        backend.position = 0.25;

        let mut controller = VlcPlayerController::new(backend);
        controller.on_capabilities_changed(VLC_PLAYER_CAP_SEEK | VLC_PLAYER_CAP_PAUSE);
        assert!(controller.seekable());
        assert!(controller.pausable());
        assert!(controller.recordable());
        assert!(!controller.rewindable());
        assert!(!controller.rate_changable());

        // None -> A
        assert!(controller.set_ab_loop().is_ok());
        controller.on_ab_loop_state_changed(VlcPlayerAbLoop::A);
        assert_eq!(controller.ab_loop_state(), VlcPlayerAbLoop::A);
        assert_eq!(controller.a_loop_time(), vlc_tick_from_sec(30));

        // A -> B
        controller.backend_mut().time = vlc_tick_from_sec(60);
        controller.backend_mut().position = 0.5;
        assert!(controller.set_ab_loop().is_ok());
        controller.on_ab_loop_state_changed(VlcPlayerAbLoop::B);
        assert_eq!(controller.ab_loop_state(), VlcPlayerAbLoop::B);
        assert_eq!(controller.b_loop_time(), vlc_tick_from_sec(60));

        // B -> None
        assert!(controller.set_ab_loop().is_ok());
        controller.on_ab_loop_state_changed(VlcPlayerAbLoop::None);
        assert_eq!(controller.a_loop_time(), -1);
        assert_eq!(controller.b_loop_time(), -1);
    }

    #[test]
    fn test_video_filter_list_enable_and_disable() {
        let mut backend = MemoryPlayerBackend::default();
        backend
            .video_filter_modules
            .insert("adjust".to_owned(), VideoFilterType::VideoFilter);
        backend
            .video_filter_modules
            .insert("sharpen".to_owned(), VideoFilterType::VideoFilter);

        let mut controller = VlcPlayerController::new(backend);
        assert!(controller.enable_video_filter("adjust", true).is_ok());
        assert_eq!(
            controller.backend().get_vout_var_string("video-filter").as_deref(),
            Some("adjust")
        );

        assert!(controller.enable_video_filter("sharpen", true).is_ok());
        assert_eq!(
            controller.backend().get_vout_var_string("video-filter").as_deref(),
            Some("adjust:sharpen")
        );

        assert!(controller.enable_video_filter("adjust", false).is_ok());
        assert_eq!(
            controller.backend().get_vout_var_string("video-filter").as_deref(),
            Some("sharpen")
        );

        assert!(controller.enable_video_filter("sharpen", false).is_ok());
        assert_eq!(
            controller.backend().get_vout_var_string("video-filter").as_deref(),
            Some("")
        );
    }

    #[test]
    fn test_secondary_subtitle_selection_and_audio_only_detection() {
        let mut backend = MemoryPlayerBackend::default();
        backend.media = Some(VlcMediaItem {
            mrl: "file:///music/track01.flac".to_owned(),
            name: None,
            duration: vlc_tick_from_sec(200),
            has_synchronized_lyrics: true,
            media_library_type: None,
            meta: VlcMeta::new(),
        });
        backend.tracks = vec![
            VlcTrackMetaData {
                es_id: 1,
                category: EsCategory::Audio,
                name: "FLAC".to_owned(),
                codec: VlcFourcc::from_bytes(*b"fLaC"),
                selected: true,
                vout_order: VlcVoutOrder::Primary,
            },
            VlcTrackMetaData {
                es_id: 10,
                category: EsCategory::Spu,
                name: "English".to_owned(),
                codec: VlcFourcc::from_bytes(*b"subt"),
                selected: false,
                vout_order: VlcVoutOrder::None,
            },
            VlcTrackMetaData {
                es_id: 11,
                category: EsCategory::Spu,
                name: "French".to_owned(),
                codec: VlcFourcc::from_bytes(*b"subt"),
                selected: false,
                vout_order: VlcVoutOrder::None,
            },
        ];

        let mut controller = VlcPlayerController::new(backend);
        assert_eq!(
            controller.name_of_current_media_item().as_deref(),
            Some("track01.flac")
        );
        assert!(controller.current_media_is_audio_only());

        let subs = controller.subtitle_tracks();
        controller.select_subtitle_track(Some(&subs[0]), false);
        controller.select_subtitle_track(Some(&subs[1]), true);
        let updated_subs = controller.subtitle_tracks();
        assert!(updated_subs[0].selected);
        assert_eq!(updated_subs[0].vout_order, VlcVoutOrder::Primary);
        assert!(updated_subs[1].selected);
        assert_eq!(updated_subs[1].vout_order, VlcVoutOrder::Secondary);

        // Unselect secondary subtitle only
        controller.select_subtitle_track(None, true);
        let after_unselect = controller.subtitle_tracks();
        assert!(after_unselect[0].selected);
        assert!(!after_unselect[1].selected);
    }

    #[test]
    fn test_external_audio_apps_and_scaling_clamp() {
        let mut backend = MemoryPlayerBackend::default();
        backend.config_put_int(CFG_CONTROL_ITUNES, 2);
        let mut controller = VlcPlayerController::new(backend);
        controller.set_external_apps(ExternalAudioApps {
            apple_music: ExternalAppState::Playing,
            itunes: ExternalAppState::NotRunning,
            spotify: ExternalAppState::Playing,
            use_apple_music: true,
        });

        controller.on_state_changed(VlcPlayerState::Playing);
        assert_eq!(
            controller.external_apps().apple_music,
            ExternalAppState::Paused
        );
        assert_eq!(controller.external_apps().spotify, ExternalAppState::Paused);

        controller.on_playback_has_truly_ended();
        assert_eq!(
            controller.external_apps().apple_music,
            ExternalAppState::Playing
        );
        assert_eq!(
            controller.external_apps().spotify,
            ExternalAppState::Playing
        );

        controller.set_subtitle_text_scaling_factor(2);
        assert_eq!(controller.subtitle_text_scaling_factor(), 10);
        controller.set_subtitle_text_scaling_factor(999);
        assert_eq!(controller.subtitle_text_scaling_factor(), 500);
    }
}
