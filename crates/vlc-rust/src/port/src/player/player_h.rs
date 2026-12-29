//! Pure-Rust port of `videolan/vlc` `src/player/player.h` (Player internal interface).
//!
//! Upstream provenance:
//! - File: `src/player/player.h` (~608 LOC)
//! - Copyright © 2018-2019 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides the self-contained safe Rust equivalents of the internal
//! player state structs, track/program/title collections, timer & SMPTE state,
//! A-to-B loop and medialib restore state, inline helpers, and internal
//! subsystem interface contracts.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::prelude::*;

/// Threshold used to mitigate CPU spin when tiny or broken streams emit EOS
/// bursts in a loop (`VLC_PLAYER_EOS_BURST_THRESHOLD = VLC_TICK_FROM_MS(250)`).
pub const VLC_PLAYER_EOS_BURST_THRESHOLD: VlcTick = vlc_tick_from_ms(250);

/// Number of timer source slots (`VLC_PLAYER_TIMER_TYPE_COUNT`).
pub const VLC_PLAYER_TIMER_TYPE_COUNT: usize = 2;

/// Number of elementary-stream delay slots indexed before `DATA_ES`
/// (`UNKNOWN_ES`, `VIDEO_ES`, `AUDIO_ES`, `SPU_ES`).
pub const DATA_ES_COUNT: usize = 4;

/// Player capability flag: can seek (`VLC_PLAYER_CAP_SEEK`).
pub const VLC_PLAYER_CAP_SEEK: i32 = 1 << 0;
/// Player capability flag: can pause (`VLC_PLAYER_CAP_PAUSE`).
pub const VLC_PLAYER_CAP_PAUSE: i32 = 1 << 1;
/// Player capability flag: can change playback rate (`VLC_PLAYER_CAP_CHANGE_RATE`).
pub const VLC_PLAYER_CAP_CHANGE_RATE: i32 = 1 << 2;
/// Player capability flag: can seek backwards (`VLC_PLAYER_CAP_REWIND`).
pub const VLC_PLAYER_CAP_REWIND: i32 = 1 << 3;

/// Title flag: the title is a menu (`VLC_PLAYER_TITLE_MENU`).
pub const VLC_PLAYER_TITLE_MENU: u32 = 0x01;
/// Title flag: the title is interactive (`VLC_PLAYER_TITLE_INTERACTIVE`).
pub const VLC_PLAYER_TITLE_INTERACTIVE: u32 = 0x02;
/// Title flag: the title is the main title (`VLC_PLAYER_TITLE_MAIN`).
pub const VLC_PLAYER_TITLE_MAIN: u32 = 0x04;

/// Default field of view in degrees for `VlcViewpoint` (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;

/// Video output or SPU channel order (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    None,
    /// Primary vout or primary SPU channel.
    Primary,
    /// Secondary vout or secondary SPU channel.
    Secondary,
}

/// Player playback state (`enum vlc_player_state`).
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

/// Seek precision mode (`enum vlc_player_seek_speed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerSeekSpeed {
    #[default]
    Precise,
    Fast,
}

/// Seek or category-delay reference (`enum vlc_player_whence`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerWhence {
    #[default]
    Absolute,
    Relative,
}

/// Player metadata listener option (`enum vlc_player_metadata_option`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerMetadataOption {
    LoudnessMomentary,
    LoudnessFull,
}

/// Timer source slot index (`enum vlc_player_timer_source_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum VlcPlayerTimerSourceType {
    Best = 0,
    Smpte = 1,
}

/// Timer event dispatched from input/output (`enum vlc_player_timer_event`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerTimerEvent {
    Playing,
    Paused,
    Discontinuity,
    Stopping,
}

/// Internal pause/resume update state machine inside `VlcPlayerTimer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerTimerUpdateState {
    #[default]
    Resumed,
    Paused,
    Resuming,
}

/// Medialib playback-position restore target (`vlc_player_input.ml.restore`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcRestorePoint {
    Title,
    Position,
    #[default]
    None,
}

/// OSD widget type (`enum vlc_osd_widget_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcOsdWidgetType {
    PlayIcon = 1,
    PauseIcon = 2,
    SpeakerIcon = 3,
    MuteIcon = 4,
    HorSlider = 5,
    VertSlider = 6,
}

/// Safe identifier for an elementary stream (`vlc_es_id_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcEsId {
    pub id: i32,
    pub str_id: String,
    pub cat: EsCategory,
}

impl VlcEsId {
    pub fn new(id: i32, str_id: impl Into<String>, cat: EsCategory) -> Self {
        Self {
            id,
            str_id: str_id.into(),
            cat,
        }
    }
}

/// Public track descriptor (`struct vlc_player_track`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerTrack {
    pub es_id: VlcEsId,
    pub name: String,
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub selected: bool,
}

/// Internal track wrapper (`struct vlc_player_track_priv`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerTrackPriv {
    pub t: VlcPlayerTrack,
    /// Weak reference identifier to the bound video output thread, if any.
    pub vout_id: Option<u64>,
    pub delay: VlcTick,
    /// Valid only when selected and category is `EsCategory::Video` or `EsCategory::Spu`.
    pub vout_order: VlcVoutOrder,
    /// Whether the user explicitly requested this track selection.
    pub selected_by_user: bool,
}

impl VlcPlayerTrackPriv {
    /// Creates a new internal track descriptor (`vlc_player_track_priv_New`).
    pub fn new(id: VlcEsId, name: impl Into<String>, cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            t: VlcPlayerTrack {
                es_id: id,
                name: name.into(),
                cat,
                codec,
                selected: false,
            },
            vout_id: None,
            delay: 0,
            vout_order: VlcVoutOrder::None,
            selected_by_user: false,
        }
    }

    /// Updates track metadata and format (`vlc_player_track_priv_Update`).
    pub fn update(&mut self, name: impl Into<String>, cat: EsCategory, codec: VlcFourcc) {
        self.t.name = name.into();
        self.t.cat = cat;
        self.t.codec = codec;
    }
}

/// Program entry (`struct vlc_player_program`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerProgram {
    pub group_id: i32,
    pub name: String,
    pub selected: bool,
    pub scrambled: bool,
}

impl VlcPlayerProgram {
    /// Creates a new program entry (`vlc_player_program_New`).
    pub fn new(id: i32, name: impl Into<String>) -> Self {
        Self {
            group_id: id,
            name: name.into(),
            selected: false,
            scrambled: false,
        }
    }

    /// Updates program identifier and name (`vlc_player_program_Update`).
    pub fn update(&mut self, id: i32, name: impl Into<String>) {
        self.group_id = id;
        self.name = name.into();
    }
}

/// Vector of player programs (`vlc_player_program_vector`).
pub type VlcPlayerProgramVector = Vec<VlcPlayerProgram>;

/// Vector of internal player tracks (`vlc_player_track_vector`).
pub type VlcPlayerTrackVector = Vec<VlcPlayerTrackPriv>;

/// Chapter descriptor (`struct vlc_player_chapter`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerChapter {
    pub name: String,
    pub time: VlcTick,
}

/// Title descriptor (`struct vlc_player_title`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerTitle {
    pub name: String,
    pub length: VlcTick,
    pub flags: u32,
    pub chapters: Vec<VlcPlayerChapter>,
}

/// Reference-counted title list (`struct vlc_player_title_list`).
///
/// Upstream uses `vlc_atomic_rc_t` with a flexible array member; in safe Rust
/// callers share ownership via `Arc<VlcPlayerTitleList>`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerTitleList {
    pub array: Vec<VlcPlayerTitle>,
}

impl VlcPlayerTitleList {
    /// Creates a shared title list (`vlc_player_title_list_Create`).
    pub fn create(array: Vec<VlcPlayerTitle>) -> Arc<Self> {
        Arc::new(Self { array })
    }

    pub fn count(&self) -> usize {
        self.array.len()
    }

    pub fn get_at(&self, index: usize) -> Option<&VlcPlayerTitle> {
        self.array.get(index)
    }
}

/// Input playback statistics (`struct input_stats_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputStats {
    pub read_packets: u64,
    pub read_bytes: u64,
    pub input_bitrate: f32,
    pub demux_read_packets: u64,
    pub demux_read_bytes: u64,
    pub demux_bitrate: f32,
    pub demux_corrupted: u64,
    pub demux_discontinuity: u64,
    pub decoded_audio: u64,
    pub decoded_video: u64,
    pub displayed_pictures: u64,
    pub late_pictures: u64,
    pub lost_pictures: u64,
    pub played_abuffers: u64,
    pub lost_abuffers: u64,
}

/// A-to-B loop endpoint (`abloop_state[2]` element in `struct vlc_player_input`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcPlayerAbLoopState {
    pub time: VlcTick,
    pub pos: f64,
    pub set: bool,
}

/// All persisted media-library playback states (`vlc_ml_playback_states_all`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlPlaybackStatesAll {
    pub rate: f32,
    pub zoom: f32,
    pub current_title: i32,
    pub current_video_track: Option<String>,
    pub current_audio_track: Option<String>,
    pub current_subtitle_track: Option<String>,
    pub aspect_ratio: Option<String>,
    pub crop: Option<String>,
    pub deinterlace: Option<String>,
    pub video_filter: Option<String>,
}

/// Media-library restore tracking inside `struct vlc_player_input`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPlayerMlState {
    pub states: VlcMlPlaybackStatesAll,
    pub restore: VlcRestorePoint,
    pub pos: f32,
    pub restore_states: bool,
    pub delay_restore: bool,
    /// Tracks seen before input stop so state saving knows media capabilities.
    pub has_video_tracks: bool,
    pub has_audio_tracks: bool,
}

/// 360° viewpoint coordinates (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }
}

/// Active input playback context (`struct vlc_player_input`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerInput {
    pub thread_id: u64,
    pub media_uri: Option<String>,
    pub started: bool,
    /// Monitors the `STARTED` (opening) -> `PLAYING` transition.
    pub playing: bool,
    /// `play-and-pause` holds this input at EOF with no subsequent seek.
    pub eof_held: bool,
    /// A media switch resumed a held input so it terminates cleanly.
    pub eof_released: bool,

    pub state: VlcPlayerState,
    pub error: VlcPlayerError,
    pub rate: f32,
    pub capabilities: i32,
    pub length: VlcTick,
    pub live: bool,

    pub position: f64,
    pub time: VlcTick,
    pub normal_time: VlcTick,
    pub pause_date: VlcTick,
    pub recording: bool,

    pub signal_quality: f32,
    pub signal_strength: f32,
    pub cache: f32,

    pub stats: InputStats,
    pub cat_delays: [VlcTick; DATA_ES_COUNT],

    pub program_vector: VlcPlayerProgramVector,
    pub video_track_vector: VlcPlayerTrackVector,
    pub audio_track_vector: VlcPlayerTrackVector,
    pub spu_track_vector: VlcPlayerTrackVector,
    pub teletext_source: Option<VlcEsId>,

    pub titles: Option<Arc<VlcPlayerTitleList>>,
    pub title_selected: usize,
    pub chapter_selected: usize,

    pub teletext_enabled: bool,
    pub teletext_transparent: bool,
    pub teletext_page: u32,

    pub abloop_state: [VlcPlayerAbLoopState; 2],
    pub ml: VlcPlayerMlState,
    pub repeat: u32,

    /// Current viewpoint tracked for relative/absolute viewpoint updates.
    pub viewpoint: VlcViewpoint,
}

impl Default for VlcPlayerInput {
    fn default() -> Self {
        Self {
            thread_id: 0,
            media_uri: None,
            started: false,
            playing: false,
            eof_held: false,
            eof_released: false,
            state: VlcPlayerState::Stopped,
            error: VlcPlayerError::None,
            rate: 1.0,
            capabilities: 0,
            length: VLC_TICK_INVALID,
            live: false,
            position: 0.0,
            time: VLC_TICK_INVALID,
            normal_time: VLC_TICK_0,
            pause_date: VLC_TICK_INVALID,
            recording: false,
            signal_quality: 0.0,
            signal_strength: 0.0,
            cache: 0.0,
            stats: InputStats::default(),
            cat_delays: [0; DATA_ES_COUNT],
            program_vector: Vec::new(),
            video_track_vector: Vec::new(),
            audio_track_vector: Vec::new(),
            spu_track_vector: Vec::new(),
            teletext_source: None,
            titles: None,
            title_selected: 0,
            chapter_selected: 0,
            teletext_enabled: false,
            teletext_transparent: false,
            teletext_page: 100,
            abloop_state: [VlcPlayerAbLoopState::default(); 2],
            ml: VlcPlayerMlState::default(),
            repeat: 0,
            viewpoint: VlcViewpoint::default(),
        }
    }
}

impl VlcPlayerInput {
    /// Creates a new input state (`vlc_player_input_New`).
    pub fn new(thread_id: u64, media_uri: Option<String>) -> Self {
        Self {
            thread_id,
            media_uri,
            ..Self::default()
        }
    }

    /// Returns the track vector for a media category (`vlc_player_input_GetTrackVector`).
    pub fn get_track_vector(&self, cat: EsCategory) -> Option<&VlcPlayerTrackVector> {
        match cat {
            EsCategory::Video => Some(&self.video_track_vector),
            EsCategory::Audio => Some(&self.audio_track_vector),
            EsCategory::Spu => Some(&self.spu_track_vector),
            EsCategory::Unknown | EsCategory::Data => None,
        }
    }

    /// Returns a mutable track vector for a media category (`vlc_player_input_GetTrackVector`).
    pub fn get_track_vector_mut(&mut self, cat: EsCategory) -> Option<&mut VlcPlayerTrackVector> {
        match cat {
            EsCategory::Video => Some(&mut self.video_track_vector),
            EsCategory::Audio => Some(&mut self.audio_track_vector),
            EsCategory::Spu => Some(&mut self.spu_track_vector),
            EsCategory::Unknown | EsCategory::Data => None,
        }
    }

    /// Finds a track by ES identifier across its category vector (`vlc_player_input_FindTrackById`).
    pub fn find_track_by_id(&self, id: &VlcEsId) -> Option<(usize, &VlcPlayerTrackPriv)> {
        let vec = self.get_track_vector(id.cat)?;
        vlc_player_track_vector_find_by_id(vec, id)
    }

    /// Selects tracks matching a comma-separated list of string IDs
    /// (`vlc_player_input_SelectTracksByStringIds`).
    pub fn select_tracks_by_string_ids(&mut self, cat: EsCategory, str_ids: Option<&str>) {
        let Some(vec) = self.get_track_vector_mut(cat) else {
            return;
        };
        let requested: Vec<&str> = match str_ids {
            Some(s) if !s.is_empty() => s.split(',').map(str::trim).filter(|p| !p.is_empty()).collect(),
            _ => Vec::new(),
        };
        for track in vec.iter_mut() {
            let is_selected = requested.iter().any(|&sid| sid == track.t.es_id.str_id);
            track.t.selected = is_selected;
            track.selected_by_user = is_selected;
        }
    }

    /// Serializes currently selected tracks for `cat` into a comma-separated string
    /// (`vlc_player_input_GetSelectedTrackStringIds`).
    pub fn get_selected_track_string_ids(&self, cat: EsCategory) -> Option<String> {
        let vec = self.get_track_vector(cat)?;
        let ids: Vec<&str> = vec
            .iter()
            .filter(|tr| tr.t.selected)
            .map(|tr| tr.t.es_id.str_id.as_str())
            .collect();
        if ids.is_empty() {
            None
        } else {
            Some(ids.join(","))
        }
    }

    /// Checks whether an active A-to-B loop should trigger a jump back to A
    /// (`vlc_player_input_HandleAtoBLoop`).
    ///
    /// Returns `true` when both A and B points are set and either `forced` is set
    /// or current playback time/position has reached B, updating `self.time` / `self.position`
    /// to point A.
    pub fn handle_a_to_b_loop(&mut self, forced: bool) -> bool {
        let a = self.abloop_state[0];
        let b = self.abloop_state[1];
        if !a.set || !b.set {
            return false;
        }
        let reached_b = if a.time != VLC_TICK_INVALID && b.time != VLC_TICK_INVALID && self.time != VLC_TICK_INVALID {
            self.time >= b.time
        } else {
            self.position >= b.pos
        };
        if !forced && !reached_b {
            return false;
        }
        if a.time != VLC_TICK_INVALID {
            self.time = a.time;
        }
        self.position = a.pos;
        true
    }
}

/// Listener registration handle (`struct vlc_player_listener_id`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerListenerId {
    pub id: u64,
    pub active: bool,
}

/// Metadata listener registration handle (`struct vlc_player_metadata_listener_id`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerMetadataListenerId {
    pub id: u64,
    pub option: VlcPlayerMetadataOption,
    pub audio_meter_active: bool,
}

/// Video-output listener registration handle (`struct vlc_player_vout_listener_id`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerVoutListenerId {
    pub id: u64,
    pub active: bool,
}

/// Audio-output listener registration handle (`struct vlc_player_aout_listener_id`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerAoutListenerId {
    pub id: u64,
    pub active: bool,
}

/// Player timer point (`struct vlc_player_timer_point`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcPlayerTimerPoint {
    /// Normalized position in `[0.0, 1.0]`.
    pub position: f64,
    /// Playback speed multiplier.
    pub rate: f64,
    /// Valid timestamp `>= VLC_TICK_0` or `VLC_TICK_INVALID`.
    pub ts: VlcTick,
    /// Valid length `>= VLC_TICK_0` or `VLC_TICK_INVALID`.
    pub length: VlcTick,
    /// True if `length` describes a live seek window.
    pub live: bool,
    /// System timestamp (`i64::MAX` means clock was paused when recorded).
    pub system_date: VlcTick,
}

impl Default for VlcPlayerTimerPoint {
    fn default() -> Self {
        Self {
            position: 0.0,
            rate: 1.0,
            ts: VLC_TICK_INVALID,
            length: VLC_TICK_INVALID,
            live: false,
            system_date: VLC_TICK_INVALID,
        }
    }
}

impl VlcPlayerTimerPoint {
    /// Interpolates timestamp and position at `system_now`.
    pub fn interpolate(&self, system_now: VlcTick) -> (VlcTick, f64) {
        if self.ts == VLC_TICK_INVALID {
            return (VLC_TICK_INVALID, self.position.clamp(0.0, 1.0));
        }
        if self.system_date == i64::MAX || self.system_date == VLC_TICK_INVALID || system_now == VLC_TICK_INVALID {
            return (self.ts, self.position.clamp(0.0, 1.0));
        }
        let drift = ((system_now.saturating_sub(self.system_date)) as f64 * self.rate) as i64;
        let mut ts = self.ts.saturating_add(drift);
        if ts < VLC_TICK_0 {
            ts = VLC_TICK_0;
        }
        let pos = if self.length >= VLC_TICK_0 && self.length > VLC_TICK_0 {
            let rel = ts.saturating_sub(VLC_TICK_0) as f64;
            let total = self.length.saturating_sub(VLC_TICK_0) as f64;
            if total > 0.0 {
                (rel / total).clamp(0.0, 1.0)
            } else {
                self.position.clamp(0.0, 1.0)
            }
        } else {
            self.position.clamp(0.0, 1.0)
        };
        (ts, pos)
    }
}

/// SMPTE timecode value (`struct vlc_player_timer_smpte_timecode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerTimerSmpteTimecode {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub frames: u32,
    pub frame_resolution: u32,
    pub drop_frame: bool,
}

/// Timer listener subscription (`struct vlc_player_timer_id`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerTimerId {
    pub id: u64,
    pub period: VlcTick,
    pub last_update_date: VlcTick,
    pub is_smpte: bool,
}

/// SMPTE state stored on a `VlcPlayerTimerSource`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerTimerSmpteState {
    pub last_framenum: u64,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub frame_resolution: u32,
    pub df_fps: u32,
    pub df: i32,
    pub frames_per_10mins: i32,
}

/// Single timer source (`struct vlc_player_timer_source`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerTimerSource {
    pub listeners: Vec<VlcPlayerTimerId>,
    pub es: Option<VlcEsId>,
    pub point: VlcPlayerTimerPoint,
    pub seeking: bool,
    /// Date of the last reported pause to deduplicate input/output pause notifications.
    pub reported_pause_date: VlcTick,
    pub smpte: VlcPlayerTimerSmpteState,
}

impl Default for VlcPlayerTimerSource {
    fn default() -> Self {
        Self {
            listeners: Vec::new(),
            es: None,
            point: VlcPlayerTimerPoint::default(),
            seeking: false,
            reported_pause_date: VLC_TICK_INVALID,
            smpte: VlcPlayerTimerSmpteState::default(),
        }
    }
}

/// Player timer subsystem state (`struct vlc_player_timer`).
#[derive(Debug)]
pub struct VlcPlayerTimer {
    pub lock: Mutex<VlcPlayerTimerState>,
}

/// Guarded fields of `struct vlc_player_timer`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerTimerState {
    pub input_live: bool,
    pub input_length: VlcTick,
    pub input_normal_time: VlcTick,
    pub last_ts: VlcTick,
    pub start_offset: VlcTick,
    pub input_position: f64,

    pub seek_ts: VlcTick,
    pub seek_position: f64,
    pub update_state: VlcPlayerTimerUpdateState,
    pub pause_date: VlcTick,
    /// Date of the last input `PLAYING` event to ignore stale ES `PAUSED` events.
    pub last_resume_date: VlcTick,
    pub stopping: bool,

    pub sources: [VlcPlayerTimerSource; VLC_PLAYER_TIMER_TYPE_COUNT],
}

impl Default for VlcPlayerTimerState {
    fn default() -> Self {
        Self {
            input_live: false,
            input_length: VLC_TICK_INVALID,
            input_normal_time: VLC_TICK_0,
            last_ts: VLC_TICK_INVALID,
            start_offset: 0,
            input_position: 0.0,
            seek_ts: VLC_TICK_INVALID,
            seek_position: 0.0,
            update_state: VlcPlayerTimerUpdateState::Resumed,
            pause_date: VLC_TICK_INVALID,
            last_resume_date: VLC_TICK_INVALID,
            stopping: false,
            sources: [
                VlcPlayerTimerSource::default(),
                VlcPlayerTimerSource::default(),
            ],
        }
    }
}

impl VlcPlayerTimerState {
    /// Returns the best timer source (`#define best_source sources[VLC_PLAYER_TIMER_TYPE_BEST]`).
    pub fn best_source(&self) -> &VlcPlayerTimerSource {
        &self.sources[VlcPlayerTimerSourceType::Best as usize]
    }

    /// Mutable access to the best timer source.
    pub fn best_source_mut(&mut self) -> &mut VlcPlayerTimerSource {
        &mut self.sources[VlcPlayerTimerSourceType::Best as usize]
    }

    /// Returns the SMPTE timer source (`#define smpte_source sources[VLC_PLAYER_TIMER_TYPE_SMPTE]`).
    pub fn smpte_source(&self) -> &VlcPlayerTimerSource {
        &self.sources[VlcPlayerTimerSourceType::Smpte as usize]
    }

    /// Mutable access to the SMPTE timer source.
    pub fn smpte_source_mut(&mut self) -> &mut VlcPlayerTimerSource {
        &mut self.sources[VlcPlayerTimerSourceType::Smpte as usize]
    }

    /// Resets transient input timer fields (`vlc_player_ResetTimer`).
    pub fn reset(&mut self) {
        self.input_live = false;
        self.input_length = VLC_TICK_INVALID;
        self.input_normal_time = VLC_TICK_0;
        self.last_ts = VLC_TICK_INVALID;
        self.start_offset = 0;
        self.input_position = 0.0;
        self.seek_ts = VLC_TICK_INVALID;
        self.seek_position = 0.0;
        self.update_state = VlcPlayerTimerUpdateState::Resumed;
        self.pause_date = VLC_TICK_INVALID;
        self.last_resume_date = VLC_TICK_INVALID;
        self.stopping = false;
        for src in &mut self.sources {
            src.es = None;
            src.point = VlcPlayerTimerPoint::default();
            src.seeking = false;
            src.reported_pause_date = VLC_TICK_INVALID;
            src.smpte = VlcPlayerTimerSmpteState::default();
        }
    }

    /// Queries the current interpolated timer point (`vlc_player_GetTimerPoint`).
    pub fn get_point(&self, system_now: VlcTick) -> VlcResult<(bool, VlcTick, f64)> {
        let best = self.best_source();
        if best.seeking {
            return Ok((true, self.seek_ts, self.seek_position));
        }
        if best.point.ts == VLC_TICK_INVALID {
            return Err(VlcError::Generic("timer point not initialized".to_string()));
        }
        let ref_now = if self.update_state == VlcPlayerTimerUpdateState::Paused
            && self.pause_date != VLC_TICK_INVALID
        {
            self.pause_date
        } else {
            system_now
        };
        let (ts, pos) = best.point.interpolate(ref_now);
        Ok((false, ts, pos))
    }
}

impl Default for VlcPlayerTimer {
    fn default() -> Self {
        Self {
            lock: Mutex::new(VlcPlayerTimerState::default()),
        }
    }
}

/// Destructor mainloop queues (`vlc_player_t.mainloop`).
#[derive(Debug, Default)]
pub struct VlcPlayerMainloop {
    pub stop_inputs: Vec<VlcPlayerInput>,
    pub stopping_inputs: Vec<VlcPlayerInput>,
    pub joinable_inputs: Vec<VlcPlayerInput>,
}

/// Core internal player object (`struct vlc_player_t`).
#[derive(Debug)]
pub struct VlcPlayer {
    pub lock: Mutex<VlcPlayerInner>,
    pub metadata_listeners_lock: Mutex<Vec<VlcPlayerMetadataListenerId>>,
    pub aout_listeners_lock: Mutex<Vec<VlcPlayerAoutListenerId>>,
    pub vout_listeners_lock: Mutex<Vec<VlcPlayerVoutListenerId>>,
    pub start_delay_cond: Condvar,
    pub mainloop_wait: Condvar,
    pub mainloop_notify: Condvar,
    pub timer: VlcPlayerTimer,
}

/// Lock-protected inner state of `VlcPlayer` (`struct vlc_player_t`).
#[derive(Debug)]
pub struct VlcPlayerInner {
    pub start_paused: bool,
    pub play_and_pause: bool,

    pub pause_on_cork: bool,
    pub corked: bool,

    pub listeners: Vec<VlcPlayerListenerId>,

    pub media: Option<String>,
    pub input: Option<VlcPlayerInput>,

    pub releasing_media: bool,
    pub next_media: Option<String>,

    pub video_string_ids: Option<String>,
    pub audio_string_ids: Option<String>,
    pub sub_string_ids: Option<String>,

    pub global_state: VlcPlayerState,
    pub started: bool,

    pub last_eos: VlcTick,
    pub eos_burst_count: u32,
    pub repeat: u32,

    pub deleting: bool,
    pub mainloop: VlcPlayerMainloop,
}

impl Default for VlcPlayerInner {
    fn default() -> Self {
        Self {
            start_paused: false,
            play_and_pause: false,
            pause_on_cork: false,
            corked: false,
            listeners: Vec::new(),
            media: None,
            input: None,
            releasing_media: false,
            next_media: None,
            video_string_ids: None,
            audio_string_ids: None,
            sub_string_ids: None,
            global_state: VlcPlayerState::Stopped,
            started: false,
            last_eos: VLC_TICK_INVALID,
            eos_burst_count: 0,
            repeat: 0,
            deleting: false,
            mainloop: VlcPlayerMainloop::default(),
        }
    }
}

impl Default for VlcPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlayer {
    /// Creates a new player instance in the `Stopped` state.
    pub fn new() -> Self {
        Self {
            lock: Mutex::new(VlcPlayerInner::default()),
            metadata_listeners_lock: Mutex::new(Vec::new()),
            aout_listeners_lock: Mutex::new(Vec::new()),
            vout_listeners_lock: Mutex::new(Vec::new()),
            start_delay_cond: Condvar::new(),
            mainloop_wait: Condvar::new(),
            mainloop_notify: Condvar::new(),
            timer: VlcPlayerTimer::default(),
        }
    }

    /// Acquires the player state lock (`vlc_player_Lock`).
    pub fn lock_state(&self) -> VlcResult<MutexGuard<'_, VlcPlayerInner>> {
        self.lock
            .lock()
            .map_err(|_| VlcError::Generic("player mutex poisoned".to_string()))
    }

    /// Returns the active input while holding the player lock (`vlc_player_get_input_locked`).
    pub fn get_input_locked<'a>(guard: &'a VlcPlayerInner) -> Option<&'a VlcPlayerInput> {
        guard.input.as_ref()
    }

    /// Enqueues an input to be stopped asynchronously (`vlc_player_destructor_AddStoppingInput`).
    pub fn destructor_add_stopping_input(&self, input: VlcPlayerInput) -> VlcResult<()> {
        let mut guard = self.lock_state()?;
        guard.mainloop.stopping_inputs.push(input);
        self.mainloop_wait.notify_one();
        Ok(())
    }

    /// Enqueues an input ready to be joined/deleted (`vlc_player_destructor_AddJoinableInput`).
    pub fn destructor_add_joinable_input(&self, input: VlcPlayerInput) -> VlcResult<()> {
        let mut guard = self.lock_state()?;
        guard.mainloop.joinable_inputs.push(input);
        self.mainloop_wait.notify_one();
        Ok(())
    }

    /// Records an EOS timestamp and returns `true` if EOS events are arriving in a
    /// tight burst faster than `VLC_PLAYER_EOS_BURST_THRESHOLD`.
    pub fn record_eos_burst(&self, now: VlcTick) -> VlcResult<bool> {
        let mut guard = self.lock_state()?;
        let is_burst = guard.last_eos != VLC_TICK_INVALID
            && now.saturating_sub(guard.last_eos) < VLC_PLAYER_EOS_BURST_THRESHOLD;
        if is_burst {
            guard.eos_burst_count = guard.eos_burst_count.saturating_add(1);
        } else {
            guard.eos_burst_count = 0;
        }
        guard.last_eos = now;
        Ok(is_burst)
    }
}

/// Converts an `EsCategory` to its human-readable label (`es_format_category_to_string`).
pub const fn es_format_category_to_string(cat: EsCategory) -> Option<&'static str> {
    match cat {
        EsCategory::Video => Some("Video"),
        EsCategory::Audio => Some("Audio"),
        EsCategory::Spu => Some("Subtitle"),
        EsCategory::Unknown | EsCategory::Data => None,
    }
}

/// Maps `EsCategory` to its index in `VlcPlayerInput::cat_delays` (`cat < DATA_ES`).
pub const fn es_category_delay_index(cat: EsCategory) -> Option<usize> {
    match cat {
        EsCategory::Unknown => Some(0),
        EsCategory::Video => Some(1),
        EsCategory::Audio => Some(2),
        EsCategory::Spu => Some(3),
        EsCategory::Data => None,
    }
}

/// Finds a program in a program vector by group id (`vlc_player_program_vector_FindById`).
pub fn vlc_player_program_vector_find_by_id(
    vec: &[VlcPlayerProgram],
    id: i32,
) -> Option<(usize, &VlcPlayerProgram)> {
    vec.iter().enumerate().find(|(_, p)| p.group_id == id)
}

/// Mutable variant of `vlc_player_program_vector_find_by_id`.
pub fn vlc_player_program_vector_find_by_id_mut(
    vec: &mut [VlcPlayerProgram],
    id: i32,
) -> Option<(usize, &mut VlcPlayerProgram)> {
    vec.iter_mut().enumerate().find(|(_, p)| p.group_id == id)
}

/// Finds a track in a track vector by ES identifier (`vlc_player_track_vector_FindById`).
pub fn vlc_player_track_vector_find_by_id<'a>(
    vec: &'a [VlcPlayerTrackPriv],
    id: &VlcEsId,
) -> Option<(usize, &'a VlcPlayerTrackPriv)> {
    vec.iter().enumerate().find(|(_, tr)| &tr.t.es_id == id)
}

/// Mutable variant of `vlc_player_track_vector_find_by_id`.
pub fn vlc_player_track_vector_find_by_id_mut<'a>(
    vec: &'a mut [VlcPlayerTrackPriv],
    id: &VlcEsId,
) -> Option<(usize, &'a mut VlcPlayerTrackPriv)> {
    vec.iter_mut().enumerate().find(|(_, tr)| &tr.t.es_id == id)
}

/// Returns the ES id of the first selected track (`vlc_player_GetFirstSelectedTrackId`),
/// or `-1` if no track is selected.
pub fn vlc_player_get_first_selected_track_id(tracks: &[VlcPlayerTrackPriv]) -> i32 {
    tracks
        .iter()
        .find(|tr| tr.t.selected)
        .map(|tr| tr.t.es_id.id)
        .unwrap_or(-1)
}

/// Internal contract covering the sub-modules declared in `src/player/player.h`:
/// `player.c`, `player_input.c`, `player_timer.c`, `player_vout.c`,
/// `player_aout.c`, `player_osd.c`, and `player/medialib.c`.
pub trait VlcPlayerInternal {
    // player.c
    fn open_next_media(&mut self) -> VlcResult<()>;
    fn signal_a_to_b_loop(&mut self);

    // player_input.c
    fn input_start(&mut self) -> VlcResult<()>;
    fn input_get_time(&self, seeking: bool, system_now: VlcTick) -> VlcTick;
    fn input_get_pos(&self, seeking: bool, system_now: VlcTick) -> f64;
    fn input_seek_by_pos(&mut self, position: f64, speed: VlcPlayerSeekSpeed, whence: VlcPlayerWhence);
    fn input_seek_by_time(&mut self, time: VlcTick, speed: VlcPlayerSeekSpeed, whence: VlcPlayerWhence);
    fn input_update_viewpoint(&mut self, viewpoint: &VlcViewpoint, whence: VlcPlayerWhence);
    fn input_handle_state(&mut self, state: VlcPlayerState, state_date: VlcTick);

    // player_timer.c
    fn init_timer(&mut self);
    fn destroy_timer(&mut self);
    fn reset_timer(&mut self);
    fn update_timer_event(&mut self, es_source: Option<&VlcEsId>, event: VlcPlayerTimerEvent, system_date: VlcTick);
    fn update_timer_seek_state(&mut self, time: VlcTick, position: f64);
    #[allow(clippy::too_many_arguments)]
    fn update_timer(
        &mut self,
        es_source: Option<&VlcEsId>,
        es_source_is_master: bool,
        point: &VlcPlayerTimerPoint,
        normal_time: VlcTick,
        frame_rate: u32,
        frame_rate_base: u32,
        start_offset: VlcTick,
    );
    fn remove_timer_source(&mut self, es_source: &VlcEsId);
    fn get_timer_point(&self, system_now: VlcTick) -> VlcResult<(bool, VlcTick, f64)>;

    // player_vout.c / player_aout.c
    fn vout_add_callbacks(&mut self, vout_id: u64);
    fn vout_del_callbacks(&mut self, vout_id: u64);
    fn aout_init(&mut self) -> VlcResult<u64>;
    fn aout_deinit(&mut self);

    // player_osd.c
    fn osd_message(&self, message: &str);
    fn osd_icon(&self, widget_type: VlcOsdWidgetType);
    fn osd_position(&self, time: VlcTick, position: f64);
    fn osd_volume(&self, mute_action: bool);
    fn vout_osd_callback(&mut self, var: &str, oldval: &VlcValue, newval: &VlcValue) -> VlcResult<()>;
    fn osd_track(&self, id: &VlcEsId, select: bool);
    fn osd_tracks(&self, selected: &[VlcEsId], unselect: Option<&VlcEsId>);
    fn osd_program(&self, name: &str);

    // player/medialib.c
    fn input_restore_ml_states(&mut self, force_pos: bool);
    fn update_ml_states(&mut self);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_category_labels_and_constants() {
        assert_eq!(VLC_PLAYER_EOS_BURST_THRESHOLD, 250_000);
        assert_eq!(es_format_category_to_string(EsCategory::Video), Some("Video"));
        assert_eq!(es_format_category_to_string(EsCategory::Audio), Some("Audio"));
        assert_eq!(es_format_category_to_string(EsCategory::Spu), Some("Subtitle"));
        assert_eq!(es_format_category_to_string(EsCategory::Data), None);
        assert_eq!(es_format_category_to_string(EsCategory::Unknown), None);
        assert_eq!(es_category_delay_index(EsCategory::Spu), Some(3));
        assert_eq!(es_category_delay_index(EsCategory::Data), None);
    }

    #[test]
    fn test_program_and_track_vector_lookup() {
        let mut programs = vec![
            VlcPlayerProgram::new(10, "Main"),
            VlcPlayerProgram::new(20, "Alt"),
        ];
        assert_eq!(
            vlc_player_program_vector_find_by_id(&programs, 20).map(|(i, p)| (i, p.name.as_str())),
            Some((1, "Alt"))
        );
        if let Some((_, p)) = vlc_player_program_vector_find_by_id_mut(&mut programs, 10) {
            p.update(11, "Main-Updated");
        }
        assert_eq!(programs[0].group_id, 11);
        assert_eq!(programs[0].name, "Main-Updated");

        let mut input = VlcPlayerInput::new(1, Some("file:///test.mkv".to_string()));
        let es1 = VlcEsId::new(1, "video/0", EsCategory::Video);
        let es2 = VlcEsId::new(2, "video/1", EsCategory::Video);
        input.video_track_vector.push(VlcPlayerTrackPriv::new(
            es1.clone(),
            "H264",
            EsCategory::Video,
            VlcFourcc::from_bytes(*b"h264"),
        ));
        input.video_track_vector.push(VlcPlayerTrackPriv::new(
            es2.clone(),
            "HEVC",
            EsCategory::Video,
            VlcFourcc::from_bytes(*b"hevc"),
        ));
        assert_eq!(vlc_player_get_first_selected_track_id(&input.video_track_vector), -1);

        input.select_tracks_by_string_ids(EsCategory::Video, Some("video/1"));
        assert_eq!(vlc_player_get_first_selected_track_id(&input.video_track_vector), 2);
        assert_eq!(
            input.get_selected_track_string_ids(EsCategory::Video).as_deref(),
            Some("video/1")
        );
        assert_eq!(input.find_track_by_id(&es2).map(|(idx, _)| idx), Some(1));
    }

    #[test]
    fn test_abloop_and_timer_interpolation() {
        let mut input = VlcPlayerInput::default();
        input.abloop_state[0] = VlcPlayerAbLoopState {
            time: vlc_tick_from_sec(10),
            pos: 0.25,
            set: true,
        };
        input.abloop_state[1] = VlcPlayerAbLoopState {
            time: vlc_tick_from_sec(20),
            pos: 0.50,
            set: true,
        };
        input.time = vlc_tick_from_sec(15);
        assert!(!input.handle_a_to_b_loop(false));
        input.time = vlc_tick_from_sec(20);
        assert!(input.handle_a_to_b_loop(false));
        assert_eq!(input.time, vlc_tick_from_sec(10));
        assert_eq!(input.position, 0.25);

        let mut timer = VlcPlayerTimerState::default();
        timer.best_source_mut().point = VlcPlayerTimerPoint {
            position: 0.1,
            rate: 2.0,
            ts: VLC_TICK_0 + vlc_tick_from_sec(10),
            length: VLC_TICK_0 + vlc_tick_from_sec(100),
            live: false,
            system_date: vlc_tick_from_sec(1000),
        };
        let (seeking, ts, pos) = timer.get_point(vlc_tick_from_sec(1005)).unwrap();
        assert!(!seeking);
        assert_eq!(ts, VLC_TICK_0 + vlc_tick_from_sec(20));
        assert!((pos - 0.2).abs() < 1e-9);
    }

    #[test]
    fn test_player_eos_burst_and_title_list() {
        let titles = VlcPlayerTitleList::create(vec![VlcPlayerTitle {
            name: "Main".to_string(),
            length: vlc_tick_from_sec(120),
            flags: VLC_PLAYER_TITLE_MAIN,
            chapters: vec![VlcPlayerChapter {
                name: "Intro".to_string(),
                time: VLC_TICK_0,
            }],
        }]);
        assert_eq!(titles.count(), 1);
        assert_eq!(titles.get_at(0).unwrap().chapters[0].name, "Intro");

        let player = VlcPlayer::new();
        assert!(!player.record_eos_burst(vlc_tick_from_ms(1000)).unwrap());
        assert!(player.record_eos_burst(vlc_tick_from_ms(1100)).unwrap());
        assert!(!player.record_eos_burst(vlc_tick_from_ms(1500)).unwrap());
    }
}
