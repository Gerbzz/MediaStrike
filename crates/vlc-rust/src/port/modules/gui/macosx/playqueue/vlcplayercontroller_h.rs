//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/playqueue/VLCPlayerController.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/playqueue/VLCPlayerController.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (and compatible with LGPL-2.1-or-later project policy)
//!
//! This module provides the complete pure-Rust controller interface, notification
//! constants, metadata value objects, player state enums, and deterministic
//! state-machine implementation corresponding to `VLCPlayerController`,
//! `VLCInputStats`, `VLCTrackMetaData`, `VLCAudioOption`, and `VLCProgramMetaData`.

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// Maximum representable VLC tick (`VLC_TICK_MAX` in `vlc_tick.h`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// UserInfo dictionary key for an elementary stream ID.
pub const VLC_PLAYER_ELEMENTARY_STREAM_ID: &str = "VLCPlayerElementaryStreamID";
/// UserInfo dictionary key for a `vlc_tick_t` value.
pub const VLC_TICK: &str = "VLCTick";

/// Notification posted when the current media item changes for the player.
pub const VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED: &str = "VLCPlayerCurrentMediaItemChanged";
/// Notification posted when metadata (title, artwork, etc.) changes for the current media item.
pub const VLC_PLAYER_METADATA_CHANGED_FOR_CURRENT_MEDIA: &str =
    "VLCPlayerMetadataChangedForCurrentMedia";
/// Notification posted when the player's playback state changes.
pub const VLC_PLAYER_STATE_CHANGED: &str = "VLCPlayerStateChanged";
/// Notification posted when the player's error state changes.
pub const VLC_PLAYER_ERROR_CHANGED: &str = "VLCPlayerErrorChanged";

/// UserInfo dictionary key holding the buffer fill float value in `[0.0, 1.0]`.
pub const VLC_PLAYER_BUFFER_FILL: &str = "VLCPlayerBufferFill";
/// Notification posted when the player's buffer fill value changes.
pub const VLC_PLAYER_BUFFER_CHANGED: &str = "VLCPlayerBufferChanged";

/// Notification posted when the player's playback rate changes.
pub const VLC_PLAYER_RATE_CHANGED: &str = "VLCPlayerRateChanged";
/// Notification posted when player capabilities (seekable, rewindable, pausable, recordable, rateChangable) change.
pub const VLC_PLAYER_CAPABILITIES_CHANGED: &str = "VLCPlayerCapabilitiesChanged";
/// Notification posted when playback time and/or position change.
pub const VLC_PLAYER_TIME_AND_POSITION_CHANGED: &str = "VLCPlayerTimeAndPositionChanged";
/// Notification posted when the length of the current media changes.
pub const VLC_PLAYER_LENGTH_CHANGED: &str = "VLCPlayerLengthChanged";
/// Notification posted when the selected title of the current media changes.
pub const VLC_PLAYER_TITLE_SELECTION_CHANGED: &str = "VLCPlayerTitleSelectionChanged";
/// Notification posted when the list of titles of the current media changes.
pub const VLC_PLAYER_TITLE_LIST_CHANGED: &str = "VLCPlayerTitleListChanged";
/// Notification posted when the selected chapter of the current title changes.
pub const VLC_PLAYER_CHAPTER_SELECTION_CHANGED: &str = "VLCPlayerChapterSelectionChanged";
/// Notification posted when the selected program of the current media changes.
pub const VLC_PLAYER_PROGRAM_SELECTION_CHANGED: &str = "VLCPlayerProgramSelectionChanged";
/// Notification posted when the list of available programs of the current media changes.
pub const VLC_PLAYER_PROGRAM_LIST_CHANGED: &str = "VLCPlayerProgramListChanged";
/// Notification posted when the A->B loop state changes.
pub const VLC_PLAYER_AB_LOOP_STATE_CHANGED: &str = "VLCPlayerABLoopStateChanged";
/// Notification posted when a teletext menu becomes available or unavailable.
pub const VLC_PLAYER_TELETEXT_MENU_AVAILABLE: &str = "VLCPlayerTeletextMenuAvailable";
/// Notification posted when teletext becomes enabled or disabled.
pub const VLC_PLAYER_TELETEXT_ENABLED: &str = "VLCPlayerTeletextEnabled";
/// Notification posted when the teletext page changes.
pub const VLC_PLAYER_TELETEXT_PAGE_CHANGED: &str = "VLCPlayerTeletextPageChanged";
/// Notification posted when teletext background transparency changes.
pub const VLC_PLAYER_TELETEXT_TRANSPARENCY_CHANGED: &str =
    "VLCPlayerTeletextTransparencyChanged";
/// Notification posted when the audio delay of the current media changes.
pub const VLC_PLAYER_AUDIO_DELAY_CHANGED: &str = "VLCPlayerAudioDelayChanged";
/// Notification posted when the subtitles delay of the current media changes.
pub const VLC_PLAYER_SUBTITLES_DELAY_CHANGED: &str = "VLCPlayerSubtitlesDelayChanged";
/// Notification posted when the delay of a specific elementary stream changes.
pub const VLC_PLAYER_DELAY_CHANGED_FOR_SPECIFIC_ELEMENTARY_STREAM: &str =
    "VLCPlayerDelayChangedForSpecificElementaryStream";
/// Notification posted when the subtitles FPS of the current media changes.
pub const VLC_PLAYER_SUBTITLES_FPS_CHANGED: &str = "VLCPlayerSubtitlesFPSChanged";
/// Notification posted when the recording state of the current media changes.
pub const VLC_PLAYER_RECORDING_CHANGED: &str = "VLCPlayerRecordingChanged";
/// Notification posted when the renderer (such as a Chromecast device) changes.
pub const VLC_PLAYER_RENDERER_CHANGED: &str = "VLCPlayerRendererChanged";

/// UserInfo dictionary key holding a `VlcInputStats` snapshot.
pub const VLC_PLAYER_INPUT_STATS: &str = "VLCPlayerInputStats";
/// Notification posted when playback statistics update.
pub const VLC_PLAYER_STATISTICS_UPDATED: &str = "VLCPlayerStatisticsUpdated";

/// Notification posted when the audio/video/SPU track list changes.
pub const VLC_PLAYER_TRACK_LIST_CHANGED: &str = "VLCPlayerTrackListChanged";
/// Notification posted when a selected audio/video/SPU track changes.
pub const VLC_PLAYER_TRACK_SELECTION_CHANGED: &str = "VLCPlayerTrackSelectionChanged";
/// Notification posted when the fullscreen state of the video output changes.
pub const VLC_PLAYER_FULLSCREEN_CHANGED: &str = "VLCPlayerFullscreenChanged";
/// Notification posted when picture-in-picture state changes.
pub const VLC_PLAYER_PICTURE_IN_PICTURE_CHANGED: &str = "VLCPlayerPictureInPictureChanged";
/// Notification posted when a video output thread is added or removed.
pub const VLC_PLAYER_LIST_OF_VIDEO_OUTPUT_THREADS_CHANGED: &str =
    "VLCPlayerListOfVideoOutputThreadsChanged";
/// Notification posted when wallpaper mode changes.
pub const VLC_PLAYER_WALLPAPER_MODE_CHANGED: &str = "VLCPlayerWallpaperModeChanged";
/// Notification posted when audio output volume changes.
pub const VLC_PLAYER_VOLUME_CHANGED: &str = "VLCPlayerVolumeChanged";
/// Notification posted when audio output mute state changes.
pub const VLC_PLAYER_MUTE_CHANGED: &str = "VLCPlayerMuteChanged";
/// Notification posted when the selected audio output device changes.
pub const VLC_PLAYER_AUDIO_OUTPUT_DEVICE_CHANGED: &str = "VLCPlayerAudioOutputDeviceChanged";
/// Notification posted when synchronized lyrics availability changes.
pub const VLC_PLAYER_LYRICS_AVAILABLE_CHANGED: &str = "VLCPlayerLyricsAvailableChanged";
/// Notification posted when the show-lyrics user preference changes.
pub const VLC_PLAYER_SHOW_LYRICS_CHANGED: &str = "VLCPlayerShowLyricsChanged";

/// Maximum audio volume ratio (200% amplification).
pub const VLC_VOLUME_MAXIMUM: f32 = 2.0;
/// Default unamplified audio volume ratio (100%).
pub const VLC_VOLUME_DEFAULT: f32 = 1.0;
/// Default volume increment/decrement step (5%).
pub const VLC_VOLUME_STEP: f32 = 0.05;

/// Minimum text-based subtitle scaling factor (%).
pub const VLC_SUBTITLE_TEXT_SCALING_MIN: u32 = 10;
/// Maximum text-based subtitle scaling factor (%).
pub const VLC_SUBTITLE_TEXT_SCALING_MAX: u32 = 500;
/// Default text-based subtitle scaling factor (%).
pub const VLC_SUBTITLE_TEXT_SCALING_DEFAULT: u32 = 100;

/// Maximum valid teletext page number (`0..=888`).
pub const VLC_TELETEXT_PAGE_MAX: u32 = 888;
/// Maximum consecutive `nextVideoFrame` steps documented by VLC core.
pub const VLC_NEXT_VIDEO_FRAME_MAX: usize = 20;

/// Teletext special navigation keys (`VLC_PLAYER_TELETEXT_KEY_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcPlayerTeletextKey {
    Red = 0x726564,    // 'red'
    Green = 0x67726e,  // 'grn'
    Yellow = 0x79656c, // 'yel'
    Blue = 0x626c75,   // 'blu'
    Index = 0x696478,  // 'idx'
}

impl VlcPlayerTeletextKey {
    /// Returns the raw unsigned integer code corresponding to this teletext key.
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    /// Returns `true` if `page` is either a valid page (`0..=888`) or a teletext key code.
    pub const fn is_valid_page_or_key(page: u32) -> bool {
        page <= VLC_TELETEXT_PAGE_MAX
            || page == Self::Red as u32
            || page == Self::Green as u32
            || page == Self::Yellow as u32
            || page == Self::Blue as u32
            || page == Self::Index as u32
    }
}

/// A->B loop state (`enum vlc_player_abloop`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerAbLoop {
    #[default]
    None,
    A,
    B,
}

/// Player state (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Player error state (`enum vlc_player_error`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerError {
    #[default]
    None,
    Generic,
}

/// Interactive menu navigation action (`enum vlc_player_nav`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerNav {
    Activate,
    Up,
    Down,
    Left,
    Right,
    Menu,
    Popup,
}

/// Video output order (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    None,
    Primary,
    Secondary,
}

/// Elementary stream identifier (`vlc_es_id_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcEsId {
    pub id: u64,
    pub string_id: String,
    pub category: EsCategory,
}

impl VlcEsId {
    pub fn new(id: u64, string_id: impl Into<String>, category: EsCategory) -> Self {
        Self {
            id,
            string_id: string_id.into(),
            category,
        }
    }
}

/// Chapter descriptor (`struct vlc_player_chapter`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerChapter {
    pub name: String,
    pub time: VlcTick,
}

impl VlcPlayerChapter {
    pub fn new(name: impl Into<String>, time: VlcTick) -> Self {
        Self {
            name: name.into(),
            time,
        }
    }
}

/// Title descriptor (`VLCPlayerTitle` / `struct vlc_player_title`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerTitle {
    pub name: String,
    pub length: VlcTick,
    pub flags: u32,
    pub chapters: Vec<VlcPlayerChapter>,
}

impl VlcPlayerTitle {
    pub fn new(name: impl Into<String>, length: VlcTick, flags: u32) -> Self {
        Self {
            name: name.into(),
            length,
            flags,
            chapters: Vec::new(),
        }
    }
}

/// Playback statistics (`VLCInputStats` / `struct input_stats_t`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcInputStats {
    /* Input */
    pub input_read_packets: i64,
    pub input_read_bytes: i64,
    pub input_bitrate: f32,

    /* Demux */
    pub demux_read_packets: i64,
    pub demux_read_bytes: i64,
    pub demux_bitrate: f32,
    pub demux_corrupted: i64,
    pub demux_discontinuity: i64,

    /* Decoders */
    pub decoded_audio: i64,
    pub decoded_video: i64,

    /* Vout */
    pub displayed_pictures: i64,
    pub late_pictures: i64,
    pub lost_pictures: i64,

    /* Aout */
    pub played_audio_buffers: i64,
    pub lost_audio_buffers: i64,
}

impl VlcInputStats {
    /// Creates a new `VlcInputStats` from an existing stats snapshot.
    pub const fn from_stats(stats: &Self) -> Self {
        *stats
    }
}

/// Elementary stream track metadata (`VLCTrackMetaData` / `struct vlc_player_track`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcTrackMetaData {
    pub es_id: VlcEsId,
    pub name: String,
    pub codec: VlcFourcc,
    pub selected: bool,
    pub vout_order: VlcVoutOrder,
}

impl VlcTrackMetaData {
    /// Initializes track metadata from a track structure.
    pub fn new(
        es_id: VlcEsId,
        name: impl Into<String>,
        codec: VlcFourcc,
        selected: bool,
        vout_order: VlcVoutOrder,
    ) -> Self {
        Self {
            es_id,
            name: name.into(),
            codec,
            selected,
            vout_order,
        }
    }

    pub fn category(&self) -> EsCategory {
        self.es_id.category
    }
}

/// Audio device or stereo mode option (`VLCAudioOption`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcAudioOption {
    pub id: String,
    pub title: String,
    pub selected: bool,
}

impl VlcAudioOption {
    pub(crate) fn new(id: impl Into<String>, title: impl Into<String>, selected: bool) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            selected,
        }
    }
}

/// Program metadata (`VLCProgramMetaData` / `struct vlc_player_program`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcProgramMetaData {
    pub group_id: i32,
    pub name: String,
    pub selected: bool,
    pub scrambled: bool,
}

impl VlcProgramMetaData {
    pub fn new(group_id: i32, name: impl Into<String>, selected: bool, scrambled: bool) -> Self {
        Self {
            group_id,
            name: name.into(),
            selected,
            scrambled,
        }
    }
}

/// Lightweight pure-Rust representation of `VLCInputItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputItem {
    pub url: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub audio_only: bool,
    pub has_synchronized_lyrics: bool,
    pub media_library_id: Option<i64>,
}

impl VlcInputItem {
    pub fn new(url: impl Into<String>, name: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            url: url.into(),
            name: name.into(),
            duration,
            meta: VlcMeta::new(),
            audio_only: false,
            has_synchronized_lyrics: false,
            media_library_id: None,
        }
    }
}

/// Lightweight pure-Rust representation of `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub mrl: String,
    pub duration: VlcTick,
}

/// Lightweight pure-Rust representation of `vlc_renderer_item_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcRendererItem {
    pub name: String,
    pub type_name: String,
    pub sout: String,
}

/// Lightweight pure-Rust representation of `vout_thread_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVoutThread {
    pub id: u64,
    pub is_key_window: bool,
    pub order: VlcVoutOrder,
}

/// Lightweight pure-Rust representation of `audio_output_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcAudioOutput {
    pub id: u64,
    pub name: String,
}

/// Player capability flags reported alongside `VLCPlayerCapabilitiesChanged`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerCapabilities {
    pub seekable: bool,
    pub rewindable: bool,
    pub pausable: bool,
    pub recordable: bool,
    pub rate_changeable: bool,
}

/// User-configurable jump intervals (in VLC ticks).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcJumpIntervals {
    pub extra_short: VlcTick,
    pub short: VlcTick,
    pub medium: VlcTick,
    pub long: VlcTick,
}

impl Default for VlcJumpIntervals {
    fn default() -> Self {
        Self {
            extra_short: vlc_tick_from_sec(3),
            short: vlc_tick_from_sec(10),
            medium: vlc_tick_from_sec(60),
            long: vlc_tick_from_sec(300),
        }
    }
}

/// Associated media attachment record (`addAssociatedMediaToCurrentFromURL`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcAssociatedMedia {
    pub url: String,
    pub category: EsCategory,
    pub select_track: bool,
    pub show_osd: bool,
    pub verify_extension: bool,
}

/// Emitted notification event with optional structured userInfo payload.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerNotification {
    pub name: &'static str,
    pub payload: VlcPlayerNotificationPayload,
}

/// Typed `userInfo` payload variants for player notifications.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcPlayerNotificationPayload {
    None,
    BufferFill(f32),
    EsDelay { es_id: VlcEsId, delay: VlcTick },
    Stats(VlcInputStats),
}

/// Pure-Rust controller mirroring `VLCPlayerController` in
/// `modules/gui/macosx/playqueue/VLCPlayerController.h`.
#[derive(Debug, Clone)]
pub struct VlcPlayerController {
    player_id: u64,
    start_paused: bool,
    player_state: VlcPlayerState,
    error: VlcPlayerError,
    buffer_fill: f32,
    playback_rate: f32,
    capabilities: VlcPlayerCapabilities,

    ab_loop_state: VlcPlayerAbLoop,
    a_loop_time: VlcTick,
    b_loop_time: VlcTick,
    a_loop_position: f32,
    b_loop_position: f32,

    current_media: Option<VlcInputItem>,
    show_lyrics: bool,
    lyrics_available: bool,

    time: VlcTick,
    position: f64,
    length: VlcTick,
    jump_intervals: VlcJumpIntervals,
    consecutive_next_frames: usize,

    titles: Vec<VlcPlayerTitle>,
    selected_title_index: usize,
    selected_chapter_index: usize,

    programs: Vec<VlcProgramMetaData>,
    selected_program_id: i32,

    teletext_menu_available: bool,
    teletext_enabled: bool,
    teletext_page: u32,
    teletext_transparent: bool,

    audio_delay: VlcTick,
    subtitles_delay: VlcTick,
    es_delays: HashMap<u64, VlcTick>,
    subtitles_fps: f32,
    subtitle_text_scaling_factor: u32,

    enable_recording: bool,
    associated_media: Vec<VlcAssociatedMedia>,
    renderer_item: Option<VlcRendererItem>,
    navigation_history: Vec<VlcPlayerNav>,
    statistics: VlcInputStats,

    tracks: Vec<VlcTrackMetaData>,

    vout_threads: Vec<VlcVoutThread>,
    fullscreen: bool,
    picture_in_picture: bool,
    active_video_playback: bool,
    wallpaper_mode: bool,
    aspect_ratio_is_locked: bool,
    snapshot_count: u64,
    osd_messages: Vec<String>,

    volume: f32,
    mute: bool,
    main_audio_output: Option<VlcAudioOutput>,
    audio_output_devices: Vec<VlcAudioOption>,
    stereo_modes: Vec<VlcAudioOption>,
    audio_filters: HashMap<String, bool>,
    video_filters: HashMap<String, bool>,
    video_filter_properties: HashMap<(String, String), VlcValue>,

    notifications: VecDeque<VlcPlayerNotification>,
}

impl Default for VlcPlayerController {
    fn default() -> Self {
        Self::new(0)
    }
}

impl VlcPlayerController {
    /// Initializes a controller for the given player handle identifier (`initWithPlayer:`).
    pub fn new(player_id: u64) -> Self {
        Self {
            player_id,
            start_paused: false,
            player_state: VlcPlayerState::Stopped,
            error: VlcPlayerError::None,
            buffer_fill: 0.0,
            playback_rate: 1.0,
            capabilities: VlcPlayerCapabilities {
                seekable: true,
                rewindable: true,
                pausable: true,
                recordable: true,
                rate_changeable: true,
            },
            ab_loop_state: VlcPlayerAbLoop::None,
            a_loop_time: VLC_TICK_INVALID,
            b_loop_time: VLC_TICK_INVALID,
            a_loop_position: 0.0,
            b_loop_position: 0.0,
            current_media: None,
            show_lyrics: false,
            lyrics_available: false,
            time: VLC_TICK_INVALID,
            position: 0.0,
            length: VLC_TICK_INVALID,
            jump_intervals: VlcJumpIntervals::default(),
            consecutive_next_frames: 0,
            titles: Vec::new(),
            selected_title_index: 0,
            selected_chapter_index: 0,
            programs: Vec::new(),
            selected_program_id: -1,
            teletext_menu_available: false,
            teletext_enabled: false,
            teletext_page: 100,
            teletext_transparent: false,
            audio_delay: 0,
            subtitles_delay: 0,
            es_delays: HashMap::new(),
            subtitles_fps: 1.0,
            subtitle_text_scaling_factor: VLC_SUBTITLE_TEXT_SCALING_DEFAULT,
            enable_recording: false,
            associated_media: Vec::new(),
            renderer_item: None,
            navigation_history: Vec::new(),
            statistics: VlcInputStats::default(),
            tracks: Vec::new(),
            vout_threads: Vec::new(),
            fullscreen: false,
            picture_in_picture: false,
            active_video_playback: false,
            wallpaper_mode: false,
            aspect_ratio_is_locked: false,
            snapshot_count: 0,
            osd_messages: Vec::new(),
            volume: VLC_VOLUME_DEFAULT,
            mute: false,
            main_audio_output: None,
            audio_output_devices: Vec::new(),
            stereo_modes: Vec::new(),
            audio_filters: HashMap::new(),
            video_filters: HashMap::new(),
            video_filter_properties: HashMap::new(),
            notifications: VecDeque::new(),
        }
    }

    pub fn player_id(&self) -> u64 {
        self.player_id
    }

    fn emit(&mut self, name: &'static str) {
        self.notifications.push_back(VlcPlayerNotification {
            name,
            payload: VlcPlayerNotificationPayload::None,
        });
    }

    fn emit_with(&mut self, name: &'static str, payload: VlcPlayerNotificationPayload) {
        self.notifications
            .push_back(VlcPlayerNotification { name, payload });
    }

    /// Drains all pending notifications emitted by state mutations.
    pub fn drain_notifications(&mut self) -> Vec<VlcPlayerNotification> {
        self.notifications.drain(..).collect()
    }

    /// Configures the current media item and emits `VLCPlayerCurrentMediaItemChanged`.
    pub fn set_current_media(&mut self, media: Option<VlcInputItem>) {
        self.length = media
            .as_ref()
            .map(|m| m.duration)
            .unwrap_or(VLC_TICK_INVALID);
        let new_lyrics_available = media
            .as_ref()
            .map(|m| m.has_synchronized_lyrics)
            .unwrap_or(false);
        self.current_media = media;
        self.time = if self.length > VLC_TICK_INVALID {
            VLC_TICK_0
        } else {
            VLC_TICK_INVALID
        };
        self.position = 0.0;
        self.consecutive_next_frames = 0;
        self.emit(VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED);
        self.emit(VLC_PLAYER_LENGTH_CHANGED);
        if self.lyrics_available != new_lyrics_available {
            self.lyrics_available = new_lyrics_available;
            self.emit(VLC_PLAYER_LYRICS_AVAILABLE_CHANGED);
        }
    }

    /// Starts playback of the current media (`start`).
    pub fn start(&mut self) -> VlcResult<()> {
        if self.current_media.is_none() {
            return Err(VlcError::NoObj);
        }
        self.consecutive_next_frames = 0;
        self.error = VlcPlayerError::None;
        if self.start_paused {
            self.player_state = VlcPlayerState::Paused;
        } else {
            self.player_state = VlcPlayerState::Playing;
        }
        if self.time == VLC_TICK_INVALID {
            self.time = VLC_TICK_0;
        }
        self.emit(VLC_PLAYER_STATE_CHANGED);
        Ok(())
    }

    /// Requests to start playback in paused state (`startInPausedState:`).
    pub fn start_in_paused_state(&mut self, start_paused: bool) {
        self.start_paused = start_paused;
    }

    /// Pauses the current playback (`pause`).
    pub fn pause(&mut self) {
        if self.capabilities.pausable
            && matches!(
                self.player_state,
                VlcPlayerState::Playing | VlcPlayerState::Started
            )
        {
            self.player_state = VlcPlayerState::Paused;
            self.emit(VLC_PLAYER_STATE_CHANGED);
        }
    }

    /// Resumes the current playback (`resume`).
    pub fn resume(&mut self) {
        if self.player_state == VlcPlayerState::Paused {
            self.consecutive_next_frames = 0;
            self.player_state = VlcPlayerState::Playing;
            self.emit(VLC_PLAYER_STATE_CHANGED);
        }
    }

    /// Convenience method to either start/resume or pause playback (`togglePlayPause`).
    pub fn toggle_play_pause(&mut self) {
        match self.player_state {
            VlcPlayerState::Playing | VlcPlayerState::Started => self.pause(),
            VlcPlayerState::Paused => self.resume(),
            VlcPlayerState::Stopped | VlcPlayerState::Stopping => {
                let _ = self.start();
            }
        }
    }

    /// Stops the current playback (`stop`).
    pub fn stop(&mut self) {
        if self.player_state != VlcPlayerState::Stopped {
            self.player_state = VlcPlayerState::Stopped;
            self.consecutive_next_frames = 0;
            self.emit(VLC_PLAYER_STATE_CHANGED);
        }
    }

    // --- A->B Loop ---

    pub fn ab_loop_state(&self) -> VlcPlayerAbLoop {
        self.ab_loop_state
    }

    pub fn a_loop_time(&self) -> VlcTick {
        self.a_loop_time
    }

    pub fn b_loop_time(&self) -> VlcTick {
        self.b_loop_time
    }

    pub fn a_loop_position(&self) -> f32 {
        self.a_loop_position
    }

    pub fn b_loop_position(&self) -> f32 {
        self.b_loop_position
    }

    /// Advances the A->B loop state (`None -> A -> B -> None`) using the current time/position.
    pub fn set_ab_loop(&mut self) -> VlcResult<()> {
        if self.current_media.is_none() || self.time == VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(
                "no active media with valid time for A-B loop".to_string(),
            ));
        }
        match self.ab_loop_state {
            VlcPlayerAbLoop::None => {
                self.a_loop_time = self.time;
                self.a_loop_position = self.position as f32;
                self.b_loop_time = VLC_TICK_INVALID;
                self.b_loop_position = 0.0;
                self.ab_loop_state = VlcPlayerAbLoop::A;
            }
            VlcPlayerAbLoop::A => {
                self.b_loop_time = self.time;
                self.b_loop_position = self.position as f32;
                self.ab_loop_state = VlcPlayerAbLoop::B;
            }
            VlcPlayerAbLoop::B => {
                self.a_loop_time = VLC_TICK_INVALID;
                self.b_loop_time = VLC_TICK_INVALID;
                self.a_loop_position = 0.0;
                self.b_loop_position = 0.0;
                self.ab_loop_state = VlcPlayerAbLoop::None;
            }
        }
        self.emit(VLC_PLAYER_AB_LOOP_STATE_CHANGED);
        Ok(())
    }

    /// Disables the A->B loop (`disableABLoop`).
    pub fn disable_ab_loop(&mut self) -> VlcResult<()> {
        if self.ab_loop_state != VlcPlayerAbLoop::None {
            self.ab_loop_state = VlcPlayerAbLoop::None;
            self.a_loop_time = VLC_TICK_INVALID;
            self.b_loop_time = VLC_TICK_INVALID;
            self.a_loop_position = 0.0;
            self.b_loop_position = 0.0;
            self.emit(VLC_PLAYER_AB_LOOP_STATE_CHANGED);
        }
        Ok(())
    }

    /// Moves on to the next video frame and pauses (`nextVideoFrame`).
    /// Honors the upstream limit of 20 consecutive frames.
    pub fn next_video_frame(&mut self) -> VlcResult<()> {
        if self.current_media.is_none() {
            return Err(VlcError::NoObj);
        }
        if self.consecutive_next_frames >= VLC_NEXT_VIDEO_FRAME_MAX {
            return Err(VlcError::Unsupported(
                "nextVideoFrame supports at most 20 consecutive frames".to_string(),
            ));
        }
        self.consecutive_next_frames += 1;
        if self.player_state != VlcPlayerState::Paused {
            self.player_state = VlcPlayerState::Paused;
            self.emit(VLC_PLAYER_STATE_CHANGED);
        }
        Ok(())
    }

    // --- Current media properties ---

    pub fn current_media(&self) -> Option<&VlcInputItem> {
        self.current_media.as_ref()
    }

    pub fn current_media_library_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        let media = self.current_media.as_ref()?;
        let library_id = media.media_library_id?;
        Some(VlcMediaLibraryMediaItem {
            library_id,
            title: media.name.clone(),
            mrl: media.url.clone(),
            duration: media.duration,
        })
    }

    pub fn duration_of_current_media_item(&self) -> VlcTick {
        self.current_media
            .as_ref()
            .map(|m| m.duration)
            .unwrap_or(VLC_TICK_INVALID)
    }

    pub fn url_of_current_media_item(&self) -> Option<&str> {
        self.current_media.as_ref().map(|m| m.url.as_str())
    }

    pub fn name_of_current_media_item(&self) -> Option<&str> {
        self.current_media.as_ref().map(|m| m.name.as_str())
    }

    pub fn current_media_is_audio_only(&self) -> bool {
        self.current_media
            .as_ref()
            .map(|m| m.audio_only)
            .unwrap_or(false)
    }

    pub fn show_lyrics(&self) -> bool {
        self.show_lyrics
    }

    pub fn set_show_lyrics(&mut self, show: bool) {
        if self.show_lyrics != show {
            self.show_lyrics = show;
            self.emit(VLC_PLAYER_SHOW_LYRICS_CHANGED);
        }
    }

    pub fn lyrics_available(&self) -> bool {
        self.lyrics_available
    }

    // --- State / Error / Buffer / Rate / Capabilities ---

    pub fn player_state(&self) -> VlcPlayerState {
        self.player_state
    }

    pub fn error(&self) -> VlcPlayerError {
        self.error
    }

    pub fn set_error(&mut self, error: VlcPlayerError) {
        if self.error != error {
            self.error = error;
            self.emit(VLC_PLAYER_ERROR_CHANGED);
        }
    }

    pub fn buffer_fill(&self) -> f32 {
        self.buffer_fill
    }

    pub fn set_buffer_fill(&mut self, fill: f32) {
        let clamped = fill.clamp(0.0, 1.0);
        self.buffer_fill = clamped;
        self.emit_with(
            VLC_PLAYER_BUFFER_CHANGED,
            VlcPlayerNotificationPayload::BufferFill(clamped),
        );
    }

    pub fn playback_rate(&self) -> f32 {
        self.playback_rate
    }

    pub fn set_playback_rate(&mut self, rate: f32) {
        if !self.capabilities.rate_changeable || !rate.is_finite() || rate <= 0.0 {
            return;
        }
        let clamped = rate.clamp(0.03125, 64.0);
        self.playback_rate = clamped;
        self.emit(VLC_PLAYER_RATE_CHANGED);
    }

    pub fn increment_playback_rate(&mut self) {
        let next = if self.playback_rate < 1.0 {
            (self.playback_rate + 0.1).min(1.0)
        } else {
            (self.playback_rate + 0.25).min(64.0)
        };
        self.set_playback_rate(next);
    }

    pub fn decrement_playback_rate(&mut self) {
        let next = if self.playback_rate <= 1.0 {
            (self.playback_rate - 0.1).max(0.03125)
        } else {
            (self.playback_rate - 0.25).max(1.0)
        };
        self.set_playback_rate(next);
    }

    pub fn capabilities(&self) -> VlcPlayerCapabilities {
        self.capabilities
    }

    pub fn set_capabilities(&mut self, capabilities: VlcPlayerCapabilities) {
        if self.capabilities != capabilities {
            self.capabilities = capabilities;
            self.emit(VLC_PLAYER_CAPABILITIES_CHANGED);
        }
    }

    pub fn seekable(&self) -> bool {
        self.capabilities.seekable
    }

    pub fn rewindable(&self) -> bool {
        self.capabilities.rewindable
    }

    pub fn pausable(&self) -> bool {
        self.capabilities.pausable
    }

    pub fn recordable(&self) -> bool {
        self.capabilities.recordable
    }

    pub fn rate_changeable(&self) -> bool {
        self.capabilities.rate_changeable
    }

    // --- Time / Position / Seeking / Length ---

    pub fn time(&self) -> VlcTick {
        self.time
    }

    pub fn position(&self) -> f64 {
        self.position
    }

    pub fn length(&self) -> VlcTick {
        self.length
    }

    pub fn set_length(&mut self, length: VlcTick) {
        if self.length != length {
            self.length = length;
            self.emit(VLC_PLAYER_LENGTH_CHANGED);
        }
    }

    fn apply_time_seek(&mut self, time: VlcTick, _precise: bool) {
        if !self.capabilities.seekable {
            return;
        }
        let target = if self.length > VLC_TICK_INVALID {
            time.clamp(VLC_TICK_0, self.length)
        } else {
            time.max(VLC_TICK_INVALID)
        };
        self.time = target;
        self.position = if self.length > VLC_TICK_INVALID {
            (target.saturating_sub(VLC_TICK_0) as f64 / self.length as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.emit(VLC_PLAYER_TIME_AND_POSITION_CHANGED);
    }

    pub fn set_time_fast(&mut self, time: VlcTick) {
        self.apply_time_seek(time, false);
    }

    pub fn set_time_precise(&mut self, time: VlcTick) {
        self.apply_time_seek(time, true);
    }

    fn apply_position_seek(&mut self, position: f32, _precise: bool) {
        if !self.capabilities.seekable || !position.is_finite() {
            return;
        }
        let clamped = (position as f64).clamp(0.0, 1.0);
        self.position = clamped;
        if self.length > VLC_TICK_INVALID {
            let delta = (self.length as f64 * clamped).round() as i64;
            self.time = VLC_TICK_0.saturating_add(delta).min(self.length);
        }
        self.emit(VLC_PLAYER_TIME_AND_POSITION_CHANGED);
    }

    pub fn set_position_fast(&mut self, position: f32) {
        self.apply_position_seek(position, false);
    }

    pub fn set_position_precise(&mut self, position: f32) {
        self.apply_position_seek(position, true);
    }

    pub fn display_position(&mut self) {
        if !self.vout_threads.is_empty() && self.length > VLC_TICK_INVALID {
            let pct = (self.position * 100.0).round();
            self.osd_messages.push(format!("{pct:.0}%"));
        }
    }

    pub fn jump_intervals(&self) -> VlcJumpIntervals {
        self.jump_intervals
    }

    pub fn set_jump_intervals(&mut self, intervals: VlcJumpIntervals) {
        self.jump_intervals = intervals;
    }

    pub fn jump_by_time(&mut self, interval: VlcTick) {
        if self.time == VLC_TICK_INVALID {
            return;
        }
        let target = self.time.saturating_add(interval).max(VLC_TICK_0);
        self.set_time_fast(target);
    }

    pub fn jump_forward_extra_short(&mut self) {
        self.jump_by_time(self.jump_intervals.extra_short);
    }

    pub fn jump_backward_extra_short(&mut self) {
        self.jump_by_time(-self.jump_intervals.extra_short);
    }

    pub fn jump_forward_short(&mut self) {
        self.jump_by_time(self.jump_intervals.short);
    }

    pub fn jump_backward_short(&mut self) {
        self.jump_by_time(-self.jump_intervals.short);
    }

    pub fn jump_forward_medium(&mut self) {
        self.jump_by_time(self.jump_intervals.medium);
    }

    pub fn jump_backward_medium(&mut self) {
        self.jump_by_time(-self.jump_intervals.medium);
    }

    pub fn jump_forward_long(&mut self) {
        self.jump_by_time(self.jump_intervals.long);
    }

    pub fn jump_backward_long(&mut self) {
        self.jump_by_time(-self.jump_intervals.long);
    }

    // --- Titles & Chapters ---

    pub fn set_titles(&mut self, titles: Vec<VlcPlayerTitle>) {
        self.titles = titles;
        self.selected_title_index = 0;
        self.selected_chapter_index = 0;
        self.emit(VLC_PLAYER_TITLE_LIST_CHANGED);
    }

    pub fn selected_title_index(&self) -> usize {
        self.selected_title_index
    }

    pub fn set_selected_title_index(&mut self, index: usize) {
        if index < self.titles.len() {
            self.selected_title_index = index;
            self.selected_chapter_index = 0;
            self.emit(VLC_PLAYER_TITLE_SELECTION_CHANGED);
            self.emit(VLC_PLAYER_CHAPTER_SELECTION_CHANGED);
        }
    }

    pub fn selected_title(&self) -> Option<&VlcPlayerTitle> {
        self.titles.get(self.selected_title_index)
    }

    pub fn number_of_titles_of_current_media(&self) -> usize {
        self.titles.len()
    }

    pub fn titles_of_current_media(&self) -> &[VlcPlayerTitle] {
        &self.titles
    }

    pub fn title_at_index_for_current_media(&self, index: usize) -> Option<&VlcPlayerTitle> {
        self.titles.get(index)
    }

    pub fn selected_chapter_index(&self) -> usize {
        self.selected_chapter_index
    }

    pub fn set_selected_chapter_index(&mut self, index: usize) {
        let count = self.number_of_chapters_for_current_title();
        if index < count {
            self.selected_chapter_index = index;
            if let Some(ch) = self.chapter_at_index_for_current_title(index).cloned() {
                self.time = ch.time;
            }
            self.emit(VLC_PLAYER_CHAPTER_SELECTION_CHANGED);
        }
    }

    pub fn select_next_chapter(&mut self) {
        let count = self.number_of_chapters_for_current_title();
        if self.selected_chapter_index + 1 < count {
            self.set_selected_chapter_index(self.selected_chapter_index + 1);
        }
    }

    pub fn select_previous_chapter(&mut self) {
        if self.selected_chapter_index > 0 {
            self.set_selected_chapter_index(self.selected_chapter_index - 1);
        }
    }

    pub fn number_of_chapters_for_current_title(&self) -> usize {
        self.selected_title()
            .map(|t| t.chapters.len())
            .unwrap_or(0)
    }

    pub fn chapter_at_index_for_current_title(&self, index: usize) -> Option<&VlcPlayerChapter> {
        self.selected_title()?.chapters.get(index)
    }

    // --- Programs ---

    pub fn set_programs(&mut self, programs: Vec<VlcProgramMetaData>) {
        self.selected_program_id = programs
            .iter()
            .find(|p| p.selected)
            .map(|p| p.group_id)
            .unwrap_or(-1);
        self.programs = programs;
        self.emit(VLC_PLAYER_PROGRAM_LIST_CHANGED);
    }

    pub fn selected_program_id(&self) -> i32 {
        self.selected_program_id
    }

    pub fn select_program(&mut self, program: &VlcProgramMetaData) {
        if self.programs.iter().any(|p| p.group_id == program.group_id) {
            for p in &mut self.programs {
                p.selected = p.group_id == program.group_id;
            }
            self.selected_program_id = program.group_id;
            self.emit(VLC_PLAYER_PROGRAM_SELECTION_CHANGED);
        }
    }

    pub fn number_of_programs(&self) -> usize {
        self.programs.len()
    }

    pub fn program_at_index(&self, index: usize) -> Option<&VlcProgramMetaData> {
        self.programs.get(index)
    }

    pub fn program_for_id(&self, program_id: i32) -> Option<&VlcProgramMetaData> {
        self.programs.iter().find(|p| p.group_id == program_id)
    }

    // --- Teletext ---

    pub fn teletext_menu_available(&self) -> bool {
        self.teletext_menu_available
    }

    pub fn set_teletext_menu_available(&mut self, available: bool) {
        if self.teletext_menu_available != available {
            self.teletext_menu_available = available;
            self.emit(VLC_PLAYER_TELETEXT_MENU_AVAILABLE);
        }
    }

    pub fn teletext_enabled(&self) -> bool {
        self.teletext_enabled
    }

    pub fn set_teletext_enabled(&mut self, enabled: bool) {
        if self.teletext_enabled != enabled {
            self.teletext_enabled = enabled;
            self.emit(VLC_PLAYER_TELETEXT_ENABLED);
        }
    }

    pub fn teletext_page(&self) -> u32 {
        self.teletext_page
    }

    pub fn set_teletext_page(&mut self, page: u32) -> VlcResult<()> {
        if !VlcPlayerTeletextKey::is_valid_page_or_key(page) {
            return Err(VlcError::InvalidArg(format!(
                "teletext page {page} out of range 0..={VLC_TELETEXT_PAGE_MAX}"
            )));
        }
        self.teletext_page = page;
        self.emit(VLC_PLAYER_TELETEXT_PAGE_CHANGED);
        Ok(())
    }

    pub fn teletext_transparent(&self) -> bool {
        self.teletext_transparent
    }

    pub fn set_teletext_transparent(&mut self, transparent: bool) {
        if self.teletext_transparent != transparent {
            self.teletext_transparent = transparent;
            self.emit(VLC_PLAYER_TELETEXT_TRANSPARENCY_CHANGED);
        }
    }

    // --- Delays & Subtitles ---

    pub fn audio_delay(&self) -> VlcTick {
        self.audio_delay
    }

    pub fn set_audio_delay(&mut self, delay: VlcTick) {
        self.audio_delay = delay;
        self.emit(VLC_PLAYER_AUDIO_DELAY_CHANGED);
    }

    pub fn subtitles_delay(&self) -> VlcTick {
        self.subtitles_delay
    }

    pub fn set_subtitles_delay(&mut self, delay: VlcTick) {
        self.subtitles_delay = delay;
        self.emit(VLC_PLAYER_SUBTITLES_DELAY_CHANGED);
    }

    pub fn delay_for_elementary_stream_id(&self, es_id: &VlcEsId) -> VlcTick {
        self.es_delays
            .get(&es_id.id)
            .copied()
            .unwrap_or(VLC_TICK_MAX)
    }

    pub fn set_delay_for_elementary_stream_id(
        &mut self,
        delay: VlcTick,
        es_id: &VlcEsId,
        relative: bool,
    ) -> VlcResult<()> {
        if delay == VLC_TICK_MAX {
            self.es_delays.remove(&es_id.id);
            self.emit_with(
                VLC_PLAYER_DELAY_CHANGED_FOR_SPECIFIC_ELEMENTARY_STREAM,
                VlcPlayerNotificationPayload::EsDelay {
                    es_id: es_id.clone(),
                    delay: VLC_TICK_MAX,
                },
            );
            return Ok(());
        }

        let new_delay = if relative {
            let current = self.es_delays.get(&es_id.id).copied().unwrap_or(0);
            current.saturating_add(delay)
        } else {
            delay
        };
        self.es_delays.insert(es_id.id, new_delay);
        self.emit_with(
            VLC_PLAYER_DELAY_CHANGED_FOR_SPECIFIC_ELEMENTARY_STREAM,
            VlcPlayerNotificationPayload::EsDelay {
                es_id: es_id.clone(),
                delay: new_delay,
            },
        );
        Ok(())
    }

    pub fn subtitles_fps(&self) -> f32 {
        self.subtitles_fps
    }

    pub fn set_subtitles_fps(&mut self, fps: f32) {
        if fps.is_finite() && fps > 0.0 {
            self.subtitles_fps = fps;
            self.emit(VLC_PLAYER_SUBTITLES_FPS_CHANGED);
        }
    }

    pub fn subtitle_text_scaling_factor(&self) -> u32 {
        self.subtitle_text_scaling_factor
    }

    pub fn set_subtitle_text_scaling_factor(&mut self, factor: u32) {
        self.subtitle_text_scaling_factor =
            factor.clamp(VLC_SUBTITLE_TEXT_SCALING_MIN, VLC_SUBTITLE_TEXT_SCALING_MAX);
    }

    // --- Recording / Associated Media / Renderer / Navigation / Statistics ---

    pub fn enable_recording(&self) -> bool {
        self.enable_recording
    }

    pub fn set_enable_recording(&mut self, enable: bool) {
        if !self.capabilities.recordable {
            return;
        }
        if self.enable_recording != enable {
            self.enable_recording = enable;
            self.emit(VLC_PLAYER_RECORDING_CHANGED);
        }
    }

    pub fn toggle_record(&mut self) {
        self.set_enable_recording(!self.enable_recording);
    }

    pub fn add_associated_media_to_current_from_url(
        &mut self,
        url: impl Into<String>,
        category: EsCategory,
        select_track: bool,
        show_osd: bool,
        verify_extension: bool,
    ) -> VlcResult<()> {
        if self.current_media.is_none() {
            return Err(VlcError::NoObj);
        }
        if !matches!(category, EsCategory::Spu | EsCategory::Audio) {
            return Err(VlcError::InvalidArg(
                "associated media category must be Spu or Audio".to_string(),
            ));
        }
        let url_str = url.into();
        if url_str.is_empty() {
            return Err(VlcError::InvalidArg("empty associated media URL".to_string()));
        }
        self.associated_media.push(VlcAssociatedMedia {
            url: url_str,
            category,
            select_track,
            show_osd,
            verify_extension,
        });
        Ok(())
    }

    pub fn associated_media(&self) -> &[VlcAssociatedMedia] {
        &self.associated_media
    }

    pub fn renderer_item(&self) -> Option<&VlcRendererItem> {
        self.renderer_item.as_ref()
    }

    pub fn set_renderer_item(&mut self, item: Option<VlcRendererItem>) {
        self.renderer_item = item;
        self.emit(VLC_PLAYER_RENDERER_CHANGED);
    }

    pub fn navigate_in_interactive_content(&mut self, action: VlcPlayerNav) {
        self.navigation_history.push(action);
    }

    pub fn navigation_history(&self) -> &[VlcPlayerNav] {
        &self.navigation_history
    }

    pub fn statistics(&self) -> &VlcInputStats {
        &self.statistics
    }

    pub fn update_statistics(&mut self, stats: VlcInputStats) {
        self.statistics = stats;
        self.emit_with(
            VLC_PLAYER_STATISTICS_UPDATED,
            VlcPlayerNotificationPayload::Stats(stats),
        );
    }

    // --- Track selection ---

    pub fn set_tracks(&mut self, tracks: Vec<VlcTrackMetaData>) {
        self.tracks = tracks;
        self.emit(VLC_PLAYER_TRACK_LIST_CHANGED);
    }

    pub fn select_track(&mut self, track: &VlcTrackMetaData, exclusive_selection: bool) {
        let cat = track.category();
        let mut changed = false;
        for t in &mut self.tracks {
            if t.es_id.id == track.es_id.id {
                if !t.selected {
                    t.selected = true;
                    changed = true;
                }
            } else if exclusive_selection && t.category() == cat && t.selected {
                t.selected = false;
                changed = true;
            }
        }
        if changed {
            self.emit(VLC_PLAYER_TRACK_SELECTION_CHANGED);
        }
    }

    pub fn select_subtitle_track(&mut self, track: Option<&VlcTrackMetaData>, secondary: bool) {
        match track {
            None => {
                let mut changed = false;
                for t in &mut self.tracks {
                    if t.category() == EsCategory::Spu
                        && t.selected
                        && (!secondary || t.vout_order == VlcVoutOrder::Secondary)
                    {
                        t.selected = false;
                        changed = true;
                    }
                }
                if changed {
                    self.emit(VLC_PLAYER_TRACK_SELECTION_CHANGED);
                }
            }
            Some(target) => {
                let target_order = if secondary {
                    VlcVoutOrder::Secondary
                } else {
                    VlcVoutOrder::Primary
                };
                for t in &mut self.tracks {
                    if t.category() == EsCategory::Spu {
                        if t.es_id.id == target.es_id.id {
                            t.selected = true;
                            t.vout_order = target_order;
                        } else if !secondary && t.vout_order != VlcVoutOrder::Secondary {
                            t.selected = false;
                        }
                    }
                }
                self.emit(VLC_PLAYER_TRACK_SELECTION_CHANGED);
            }
        }
    }

    pub fn unselect_track(&mut self, track: &VlcTrackMetaData) {
        for t in &mut self.tracks {
            if t.es_id.id == track.es_id.id && t.selected {
                t.selected = false;
                self.emit(VLC_PLAYER_TRACK_SELECTION_CHANGED);
                break;
            }
        }
    }

    pub fn unselect_tracks_from_category(&mut self, category: EsCategory) {
        let mut changed = false;
        for t in &mut self.tracks {
            if t.category() == category && t.selected {
                t.selected = false;
                changed = true;
            }
        }
        if changed {
            self.emit(VLC_PLAYER_TRACK_SELECTION_CHANGED);
        }
    }

    fn cycle_track_for_category(&mut self, category: EsCategory, forward: bool) {
        let indices: Vec<usize> = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.category() == category)
            .map(|(i, _)| i)
            .collect();
        if indices.is_empty() {
            return;
        }
        let current_pos = indices.iter().position(|&idx| self.tracks[idx].selected);
        for &idx in &indices {
            self.tracks[idx].selected = false;
        }
        let next_pos = match (current_pos, forward) {
            (None, true) => 0,
            (None, false) => indices.len() - 1,
            (Some(p), true) => (p + 1) % indices.len(),
            (Some(p), false) => (p + indices.len() - 1) % indices.len(),
        };
        self.tracks[indices[next_pos]].selected = true;
        self.emit(VLC_PLAYER_TRACK_SELECTION_CHANGED);
    }

    pub fn select_previous_track_for_category(&mut self, category: EsCategory) {
        self.cycle_track_for_category(category, false);
    }

    pub fn select_next_track_for_category(&mut self, category: EsCategory) {
        self.cycle_track_for_category(category, true);
    }

    pub fn audio_tracks(&self) -> Vec<&VlcTrackMetaData> {
        self.tracks
            .iter()
            .filter(|t| t.category() == EsCategory::Audio)
            .collect()
    }

    pub fn video_tracks(&self) -> Vec<&VlcTrackMetaData> {
        self.tracks
            .iter()
            .filter(|t| t.category() == EsCategory::Video)
            .collect()
    }

    pub fn subtitle_tracks(&self) -> Vec<&VlcTrackMetaData> {
        self.tracks
            .iter()
            .filter(|t| t.category() == EsCategory::Spu)
            .collect()
    }

    pub fn video_tracks_enabled(&self) -> bool {
        self.tracks
            .iter()
            .any(|t| t.category() == EsCategory::Video && t.selected)
    }

    pub fn selected_video_track(&self) -> Option<&VlcTrackMetaData> {
        self.tracks
            .iter()
            .find(|t| t.category() == EsCategory::Video && t.selected)
    }

    pub fn audio_tracks_enabled(&self) -> bool {
        self.tracks
            .iter()
            .any(|t| t.category() == EsCategory::Audio && t.selected)
    }

    pub fn selected_audio_track(&self) -> Option<&VlcTrackMetaData> {
        self.tracks
            .iter()
            .find(|t| t.category() == EsCategory::Audio && t.selected)
    }

    // --- Video output properties ---

    pub fn set_vout_threads(&mut self, threads: Vec<VlcVoutThread>) {
        self.vout_threads = threads;
        self.emit(VLC_PLAYER_LIST_OF_VIDEO_OUTPUT_THREADS_CHANGED);
    }

    pub fn main_video_output_thread(&self) -> Option<&VlcVoutThread> {
        self.vout_threads
            .iter()
            .find(|v| v.order == VlcVoutOrder::Primary)
            .or_else(|| self.vout_threads.first())
    }

    pub fn video_output_thread_for_key_window(&self) -> Option<&VlcVoutThread> {
        self.vout_threads
            .iter()
            .find(|v| v.is_key_window)
            .or_else(|| self.main_video_output_thread())
    }

    pub fn all_video_output_threads(&self) -> &[VlcVoutThread] {
        &self.vout_threads
    }

    pub fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        if self.fullscreen != fullscreen {
            self.fullscreen = fullscreen;
            self.emit(VLC_PLAYER_FULLSCREEN_CHANGED);
        }
    }

    pub fn toggle_fullscreen(&mut self) {
        self.set_fullscreen(!self.fullscreen);
    }

    pub fn picture_in_picture(&self) -> bool {
        self.picture_in_picture
    }

    pub fn toggle_picture_in_picture(&mut self) {
        self.picture_in_picture = !self.picture_in_picture;
        self.emit(VLC_PLAYER_PICTURE_IN_PICTURE_CHANGED);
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

    pub fn set_wallpaper_mode(&mut self, wallpaper_mode: bool) {
        if self.wallpaper_mode != wallpaper_mode {
            self.wallpaper_mode = wallpaper_mode;
            self.emit(VLC_PLAYER_WALLPAPER_MODE_CHANGED);
        }
    }

    pub fn take_snapshot(&mut self) {
        if !self.vout_threads.is_empty() {
            self.snapshot_count += 1;
        }
    }

    pub fn snapshot_count(&self) -> u64 {
        self.snapshot_count
    }

    pub fn display_osd_message(&mut self, message: impl Into<String>) {
        self.osd_messages.push(message.into());
    }

    pub fn osd_messages(&self) -> &[String] {
        &self.osd_messages
    }

    pub fn aspect_ratio_is_locked(&self) -> bool {
        self.aspect_ratio_is_locked
    }

    pub fn set_aspect_ratio_is_locked(&mut self, locked: bool) {
        self.aspect_ratio_is_locked = locked;
    }

    // --- Audio output properties ---

    pub fn volume(&self) -> f32 {
        self.volume
    }

    pub fn set_volume(&mut self, volume: f32) {
        if !volume.is_finite() {
            return;
        }
        let clamped = volume.clamp(0.0, VLC_VOLUME_MAXIMUM);
        self.volume = clamped;
        self.emit(VLC_PLAYER_VOLUME_CHANGED);
    }

    pub fn increment_volume(&mut self) {
        self.set_volume(self.volume + VLC_VOLUME_STEP);
    }

    pub fn decrement_volume(&mut self) {
        self.set_volume(self.volume - VLC_VOLUME_STEP);
    }

    pub fn mute(&self) -> bool {
        self.mute
    }

    pub fn set_mute(&mut self, mute: bool) {
        if self.mute != mute {
            self.mute = mute;
            self.emit(VLC_PLAYER_MUTE_CHANGED);
        }
    }

    pub fn toggle_mute(&mut self) {
        self.set_mute(!self.mute);
    }

    pub fn main_audio_output(&self) -> Option<&VlcAudioOutput> {
        self.main_audio_output.as_ref()
    }

    pub fn set_main_audio_output(&mut self, aout: Option<VlcAudioOutput>) {
        self.main_audio_output = aout;
    }

    pub fn set_audio_output_devices(&mut self, devices: Vec<(String, String, bool)>) {
        self.audio_output_devices = devices
            .into_iter()
            .map(|(id, title, selected)| VlcAudioOption::new(id, title, selected))
            .collect();
    }

    pub fn audio_output_devices(&self) -> &[VlcAudioOption] {
        &self.audio_output_devices
    }

    pub fn set_stereo_modes(&mut self, modes: Vec<(String, String, bool)>) {
        self.stereo_modes = modes
            .into_iter()
            .map(|(id, title, selected)| VlcAudioOption::new(id, title, selected))
            .collect();
    }

    pub fn stereo_modes(&self) -> &[VlcAudioOption] {
        &self.stereo_modes
    }

    pub fn select_audio_output_device(&mut self, device: &VlcAudioOption) {
        if self.audio_output_devices.iter().any(|d| d.id == device.id) {
            for d in &mut self.audio_output_devices {
                d.selected = d.id == device.id;
            }
            self.emit(VLC_PLAYER_AUDIO_OUTPUT_DEVICE_CHANGED);
        }
    }

    pub fn select_stereo_mode(&mut self, mode: &VlcAudioOption) {
        for m in &mut self.stereo_modes {
            m.selected = m.id == mode.id;
        }
    }

    pub fn enable_audio_filter(&mut self, name: impl Into<String>, state: bool) -> VlcResult<()> {
        let key = name.into();
        if key.is_empty() {
            return Err(VlcError::InvalidArg("empty audio filter name".to_string()));
        }
        self.audio_filters.insert(key, state);
        Ok(())
    }

    pub fn audio_filter_enabled(&self, name: &str) -> bool {
        self.audio_filters.get(name).copied().unwrap_or(false)
    }

    pub fn enable_video_filter(&mut self, name: impl Into<String>, state: bool) -> VlcResult<()> {
        let key = name.into();
        if key.is_empty() {
            return Err(VlcError::InvalidArg("empty video filter name".to_string()));
        }
        self.video_filters.insert(key, state);
        Ok(())
    }

    pub fn video_filter_enabled(&self, name: &str) -> bool {
        self.video_filters.get(name).copied().unwrap_or(false)
    }

    pub fn set_video_filter_property(
        &mut self,
        property: impl Into<String>,
        filter_name: impl Into<String>,
        value: VlcValue,
    ) -> VlcResult<()> {
        let prop = property.into();
        let filter = filter_name.into();
        if prop.is_empty() || filter.is_empty() {
            return Err(VlcError::InvalidArg(
                "filter name and property must be non-empty".to_string(),
            ));
        }
        self.video_filter_properties.insert((filter, prop), value);
        Ok(())
    }

    pub fn video_filter_property(&self, filter_name: &str, property: &str) -> Option<&VlcValue> {
        self.video_filter_properties
            .get(&(filter_name.to_string(), property.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_and_ab_loop_state_machine() {
        let mut ctrl = VlcPlayerController::new(42);
        assert_eq!(ctrl.player_state(), VlcPlayerState::Stopped);
        assert!(ctrl.start().is_err());

        let mut item = VlcInputItem::new("file:///movie.mkv", "Movie", vlc_tick_from_sec(120));
        item.media_library_id = Some(7);
        item.has_synchronized_lyrics = true;
        ctrl.set_current_media(Some(item));
        assert!(ctrl.lyrics_available());
        assert_eq!(ctrl.current_media_library_item().unwrap().library_id, 7);

        ctrl.start_in_paused_state(true);
        ctrl.start().unwrap();
        assert_eq!(ctrl.player_state(), VlcPlayerState::Paused);
        ctrl.resume();
        assert_eq!(ctrl.player_state(), VlcPlayerState::Playing);

        ctrl.set_position_precise(0.25);
        assert_eq!(ctrl.set_ab_loop(), Ok(()));
        assert_eq!(ctrl.ab_loop_state(), VlcPlayerAbLoop::A);
        ctrl.set_position_fast(0.75);
        assert_eq!(ctrl.set_ab_loop(), Ok(()));
        assert_eq!(ctrl.ab_loop_state(), VlcPlayerAbLoop::B);
        assert!(ctrl.b_loop_time() > ctrl.a_loop_time());
        assert_eq!(ctrl.disable_ab_loop(), Ok(()));
        assert_eq!(ctrl.ab_loop_state(), VlcPlayerAbLoop::None);
    }

    #[test]
    fn track_selection_and_es_delays() {
        let mut ctrl = VlcPlayerController::new(1);
        let a1 = VlcEsId::new(1, "audio/1", EsCategory::Audio);
        let a2 = VlcEsId::new(2, "audio/2", EsCategory::Audio);
        let s1 = VlcEsId::new(3, "spu/1", EsCategory::Spu);
        let s2 = VlcEsId::new(4, "spu/2", EsCategory::Spu);

        let t_a1 = VlcTrackMetaData::new(
            a1.clone(),
            "English",
            VlcFourcc::from_bytes(*b"mp4a"),
            true,
            VlcVoutOrder::None,
        );
        let t_a2 = VlcTrackMetaData::new(
            a2.clone(),
            "French",
            VlcFourcc::from_bytes(*b"mp4a"),
            false,
            VlcVoutOrder::None,
        );
        let t_s1 = VlcTrackMetaData::new(
            s1.clone(),
            "Sub1",
            VlcFourcc::from_bytes(*b"subt"),
            false,
            VlcVoutOrder::None,
        );
        let t_s2 = VlcTrackMetaData::new(
            s2.clone(),
            "Sub2",
            VlcFourcc::from_bytes(*b"subt"),
            false,
            VlcVoutOrder::None,
        );
        ctrl.set_tracks(vec![t_a1, t_a2.clone(), t_s1.clone(), t_s2.clone()]);

        ctrl.select_next_track_for_category(EsCategory::Audio);
        assert_eq!(ctrl.selected_audio_track().unwrap().es_id.id, a2.id);

        ctrl.select_subtitle_track(Some(&t_s1), false);
        ctrl.select_subtitle_track(Some(&t_s2), true);
        assert_eq!(
            ctrl.subtitle_tracks().iter().filter(|t| t.selected).count(),
            2
        );

        assert_eq!(ctrl.delay_for_elementary_stream_id(&a1), VLC_TICK_MAX);
        ctrl.set_delay_for_elementary_stream_id(vlc_tick_from_ms(150), &a1, false)
            .unwrap();
        ctrl.set_delay_for_elementary_stream_id(vlc_tick_from_ms(-50), &a1, true)
            .unwrap();
        assert_eq!(
            ctrl.delay_for_elementary_stream_id(&a1),
            vlc_tick_from_ms(100)
        );
        ctrl.set_delay_for_elementary_stream_id(VLC_TICK_MAX, &a1, false)
            .unwrap();
        assert_eq!(ctrl.delay_for_elementary_stream_id(&a1), VLC_TICK_MAX);
    }

    #[test]
    fn volume_teletext_and_filter_bounds() {
        let mut ctrl = VlcPlayerController::new(9);
        assert!((ctrl.volume() - VLC_VOLUME_DEFAULT).abs() < f32::EPSILON);
        ctrl.set_volume(5.0);
        assert!((ctrl.volume() - VLC_VOLUME_MAXIMUM).abs() < f32::EPSILON);
        ctrl.decrement_volume();
        assert!((ctrl.volume() - (VLC_VOLUME_MAXIMUM - VLC_VOLUME_STEP)).abs() < 1e-6);

        assert!(ctrl.set_teletext_page(888).is_ok());
        assert!(ctrl.set_teletext_page(VlcPlayerTeletextKey::Red.as_u32()).is_ok());
        assert!(ctrl.set_teletext_page(889).is_err());

        ctrl.set_subtitle_text_scaling_factor(999);
        assert_eq!(ctrl.subtitle_text_scaling_factor(), VLC_SUBTITLE_TEXT_SCALING_MAX);
        ctrl.set_subtitle_text_scaling_factor(1);
        assert_eq!(ctrl.subtitle_text_scaling_factor(), VLC_SUBTITLE_TEXT_SCALING_MIN);

        ctrl.enable_video_filter("adjust", true).unwrap();
        assert!(ctrl.video_filter_enabled("adjust"));
        ctrl.set_video_filter_property("contrast", "adjust", VlcValue::Float(1.25))
            .unwrap();
        assert_eq!(
            ctrl.video_filter_property("adjust", "contrast"),
            Some(&VlcValue::Float(1.25))
        );
    }

    #[test]
    fn next_frame_limit_and_titles_chapters() {
        let mut ctrl = VlcPlayerController::new(3);
        ctrl.set_current_media(Some(VlcInputItem::new(
            "file:///clip.mp4",
            "Clip",
            vlc_tick_from_sec(30),
        )));
        for _ in 0..VLC_NEXT_VIDEO_FRAME_MAX {
            ctrl.next_video_frame().unwrap();
        }
        assert!(ctrl.next_video_frame().is_err());
        ctrl.resume();
        assert!(ctrl.next_video_frame().is_ok());

        let mut title = VlcPlayerTitle::new("Main", vlc_tick_from_sec(30), 0);
        title.chapters = vec![
            VlcPlayerChapter::new("Intro", vlc_tick_from_sec(0)),
            VlcPlayerChapter::new("Middle", vlc_tick_from_sec(15)),
        ];
        ctrl.set_titles(vec![title]);
        assert_eq!(ctrl.number_of_chapters_for_current_title(), 2);
        ctrl.select_next_chapter();
        assert_eq!(ctrl.selected_chapter_index(), 1);
        assert_eq!(ctrl.time(), vlc_tick_from_sec(15));
        ctrl.select_previous_chapter();
        assert_eq!(ctrl.selected_chapter_index(), 0);
    }
}
