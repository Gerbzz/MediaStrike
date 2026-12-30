//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/player/player_controller_p.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/player/player_controller_p.hpp` (with companion
//!   state-machine contracts from `modules/gui/qt/player/player_controller.hpp`,
//!   `modules/gui/qt/player/player_controller.cpp`, and `include/vlc_player.h`)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with upstream LGPL-2.1-or-later / GPL-2.0-or-later)

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::RwLock;

use crate::prelude::*;

/// Player capability flag: seeking is supported (`VLC_PLAYER_CAP_SEEK`).
pub const VLC_PLAYER_CAP_SEEK: i32 = 1 << 0;
/// Player capability flag: pausing is supported (`VLC_PLAYER_CAP_PAUSE`).
pub const VLC_PLAYER_CAP_PAUSE: i32 = 1 << 1;
/// Player capability flag: rate changes are supported (`VLC_PLAYER_CAP_CHANGE_RATE`).
pub const VLC_PLAYER_CAP_CHANGE_RATE: i32 = 1 << 2;
/// Player capability flag: backward seeking / rewind is supported (`VLC_PLAYER_CAP_REWIND`).
pub const VLC_PLAYER_CAP_REWIND: i32 = 1 << 3;

/// Minimum UI position timer update interval (`POSITION_MIN_UPDATE_INTERVAL = 15 ms`).
pub const POSITION_MIN_UPDATE_INTERVAL: VlcTick = vlc_tick_from_ms(15);

/// Playback lifecycle state (`PlayerController::PlayingState` / `enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum PlayingState {
    #[default]
    Stopped = 0,
    Started = 1,
    Playing = 2,
    Paused = 3,
    Stopping = 4,
}

/// A-B loop state (`PlayerController::ABLoopState` / `enum vlc_player_abloop`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AbLoopState {
    #[default]
    None = 0,
    A = 1,
    B = 2,
}

/// List mutation action for player track/program lists (`enum vlc_player_list_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcPlayerListAction {
    Added = 0,
    Removed = 1,
    Updated = 2,
}

/// Video output lifecycle action (`enum vlc_player_vout_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcPlayerVoutAction {
    Started = 0,
    Stopped = 1,
}

/// Output / SPU channel priority order (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcVoutOrder {
    #[default]
    None = 0,
    Primary = 1,
    Secondary = 2,
}

/// Media playback timestamp wrapper (`VLCTime` from `util/vlctick.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct VlcTime(pub VlcTick);

impl VlcTime {
    pub const fn new(ticks: VlcTick) -> Self {
        Self(ticks)
    }

    pub const fn from_ms(ms: i64) -> Self {
        Self(vlc_tick_from_ms(ms))
    }

    pub const fn valid(self) -> bool {
        self.0 >= VLC_TICK_0
    }

    pub const fn to_vlc_tick(self) -> VlcTick {
        self.0
    }

    pub const fn as_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.0)
    }

    pub const fn as_seconds(self) -> i64 {
        sec_from_vlc_tick(self.0)
    }
}

/// Media duration wrapper (`VLCDuration` from `util/vlctick.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VlcDuration {
    ticks: VlcTick,
    valid: bool,
}

impl Default for VlcDuration {
    fn default() -> Self {
        Self {
            ticks: VLC_TICK_INVALID,
            valid: false,
        }
    }
}

impl VlcDuration {
    pub const fn invalid() -> Self {
        Self {
            ticks: VLC_TICK_INVALID,
            valid: false,
        }
    }

    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self {
            ticks,
            valid: ticks >= 0,
        }
    }

    pub const fn from_ms(ms: i64) -> Self {
        Self::from_ticks(vlc_tick_from_ms(ms))
    }

    pub const fn valid(self) -> bool {
        self.valid
    }

    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    pub const fn as_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.ticks)
    }

    pub const fn as_seconds(self) -> i64 {
        sec_from_vlc_tick(self.ticks)
    }
}

/// Synchronized lyric / timed text entry (`TimedText` in `player_controller.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TimedText {
    pub text: String,
    pub time: VlcTime,
}

impl TimedText {
    pub fn new(text: impl Into<String>, time: VlcTime) -> Self {
        Self {
            text: text.into(),
            time,
        }
    }
}

/// SMPTE high-resolution timecode (`struct vlc_player_timer_smpte_timecode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcPlayerTimerSmpteTimecode {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub frames: u32,
    pub frame_resolution: u32,
    pub drop_frame: bool,
}

impl VlcPlayerTimerSmpteTimecode {
    /// Formats the SMPTE timecode matching `PlayerController::highResolutionTime()`.
    pub fn format_timecode(self) -> String {
        let sep = if self.drop_frame { '.' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

/// Player timer snapshot (`struct vlc_player_timer_point`).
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
            position: 0.0,
            rate: 1.0,
            ts: VLC_TICK_INVALID,
            length: VLC_TICK_INVALID,
            live: false,
            system_date: i64::MAX,
        }
    }
}

impl VlcPlayerTimerPoint {
    /// Interpolates `(ts, position)` at `system_now`, mirroring `vlc_player_timer_point_Interpolate`.
    pub fn interpolate(&self, system_now: VlcTick) -> VlcResult<(VlcTick, f64)> {
        if system_now <= 0 {
            return Err(VlcError::InvalidArg("system_now must be > 0".into()));
        }

        let drift: VlcTick = if self.system_date == i64::MAX {
            0
        } else {
            ((system_now - self.system_date) as f64 * self.rate) as VlcTick
        };

        let mut ts = self.ts;
        let mut pos = self.position;

        if ts != VLC_TICK_INVALID {
            ts = ts.saturating_add(drift);
            if ts < VLC_TICK_0 {
                return Err(VlcError::Generic("interpolated timestamp is before VLC_TICK_0".into()));
            }
        }

        if self.length != VLC_TICK_INVALID && !self.live && self.length > 0 {
            pos += drift as f64 / self.length as f64;
            if pos < 0.0 {
                return Err(VlcError::Generic("interpolated position is negative".into()));
            }
            if pos > 1.0 {
                pos = 1.0;
            }
            if ts != VLC_TICK_INVALID && ts > self.length {
                ts = self.length;
            }
        }

        Ok((ts, pos))
    }
}

/// Demux / decoder / output statistics (`struct input_stats_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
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

/// Lightweight track entry tracked by `TrackListState` (`TrackListModel`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsTrackItem {
    pub es_id: u64,
    pub category: EsCategory,
    pub name: String,
    pub selected: bool,
}

/// Track list model state (`TrackListModel`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackListState {
    pub category: EsCategory,
    pub tracks: BTreeMap<u64, EsTrackItem>,
}

impl TrackListState {
    pub fn new(category: EsCategory) -> Self {
        Self {
            category,
            tracks: BTreeMap::new(),
        }
    }

    pub fn update_tracks(&mut self, action: VlcPlayerListAction, track: EsTrackItem) {
        match action {
            VlcPlayerListAction::Added | VlcPlayerListAction::Updated => {
                self.tracks.insert(track.es_id, track);
            }
            VlcPlayerListAction::Removed => {
                self.tracks.remove(&track.es_id);
            }
        }
    }

    pub fn update_track_selection(&mut self, track_id: u64, selected: bool) -> bool {
        if let Some(track) = self.tracks.get_mut(&track_id) {
            track.selected = selected;
            true
        } else {
            false
        }
    }
}

/// Program entry (`struct vlc_player_program`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ProgramEntry {
    pub group_id: i32,
    pub name: String,
    pub selected: bool,
    pub scrambled: bool,
}

/// Program list model state (`ProgramListModel`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgramListState {
    pub programs: BTreeMap<i32, ProgramEntry>,
}

impl ProgramListState {
    pub fn update_programs(&mut self, action: VlcPlayerListAction, program: &ProgramEntry) {
        match action {
            VlcPlayerListAction::Added | VlcPlayerListAction::Updated => {
                self.programs.insert(program.group_id, program.clone());
            }
            VlcPlayerListAction::Removed => {
                self.programs.remove(&program.group_id);
            }
        }
    }

    pub fn count(&self) -> usize {
        self.programs.len()
    }
}

/// Title entry (`TitleListModel`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TitleEntry {
    pub index: usize,
    pub name: String,
    pub length: VlcDuration,
    pub flags: u32,
}

/// Title list model state (`TitleListModel`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TitleListState {
    pub titles: Vec<TitleEntry>,
    pub current_index: Option<usize>,
}

/// Chapter entry (`ChapterListModel`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ChapterEntry {
    pub index: usize,
    pub name: String,
    pub time: VlcTime,
}

/// Chapter list model state (`ChapterListModel`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChapterListState {
    pub chapters: Vec<ChapterEntry>,
    pub current_index: Option<usize>,
}

/// Variable choice list model (`VLCVarChoiceModel`).
#[derive(Debug, Clone, PartialEq)]
pub struct VarChoiceModel {
    pub var_name: String,
    pub object_id: Option<usize>,
    pub choices: Vec<(String, VlcValue)>,
    pub current_index: Option<usize>,
}

impl VarChoiceModel {
    pub fn new(var_name: impl Into<String>) -> Self {
        Self {
            var_name: var_name.into(),
            object_id: None,
            choices: Vec::new(),
            current_index: None,
        }
    }

    pub fn reset_object(&mut self, object_id: Option<usize>) {
        self.object_id = object_id;
        if object_id.is_none() {
            self.current_index = None;
        }
    }

    pub fn has_current(&self) -> bool {
        self.current_index.is_some()
    }
}

/// Audio output device entry (`AudioDeviceModel`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioDeviceEntry {
    pub id: String,
    pub description: String,
    pub selected: bool,
}

/// Audio output device list model (`AudioDeviceModel`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioDeviceModel {
    pub devices: Vec<AudioDeviceEntry>,
}

/// Simple Qt-style timer state (`QTimer`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TimerState {
    pub active: bool,
    pub single_shot: bool,
    pub interval_ms: u64,
}

impl TimerState {
    pub fn start(&mut self, interval_ms: u64) {
        self.interval_ms = interval_ms;
        self.active = true;
    }

    pub fn stop(&mut self) {
        self.active = false;
    }
}

/// Snapshot of an `input_item_t` for pure-Rust `PlayerControllerPrivate` updates.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItemSnapshot {
    pub id: u64,
    pub uri: String,
    pub name: Option<String>,
    pub art_url: Option<String>,
    pub meta: VlcMeta,
    pub extra_meta: BTreeMap<String, String>,
}

impl InputItemSnapshot {
    pub fn new(id: u64, uri: impl Into<String>) -> Self {
        Self {
            id,
            uri: uri.into(),
            ..Self::default()
        }
    }

    pub fn get_extra(&self, key: &str) -> Option<&str> {
        self.extra_meta.get(key).map(|s| s.as_str())
    }
}

/// Renderer manager state (`RendererManager`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct RendererManagerState {
    pub active_renderer: Option<String>,
    pub available_renderers: Vec<String>,
}

/// Signal / event notifications emitted by `PlayerControllerPrivate` updates.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerControllerEvent {
    NameChanged(String),
    ArtChanged(String),
    InfoChanged(Option<u64>),
    CurrentMetaChanged(Option<u64>),
    StatisticsUpdated(InputStats),
    HasProgramsChanged(bool),
    IsEncryptedChanged(bool),
    HasVideoOutputChanged(bool),
    VoutListChanged(Vec<usize>),
    HasLyricsChanged(bool),
    SyltLyricsChanged,
    SecondarySubtitleDelayApplied { es_id: u64, delay: VlcTick },
}

/// Cached SMPTE timecode pair (`QPair<vlc_player_timer_smpte_timecode, QString>`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct HighResolutionTimeSample {
    pub timecode: VlcPlayerTimerSmpteTimecode,
    pub formatted: String,
}

/// Cached SYLT raw data + hash (`QPair<QByteArray, size_t>`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SyltRawCache {
    pub raw_bytes: Vec<u8>,
    pub hash: u64,
}

/// Pure-Rust port of `PlayerControllerPrivate` (`modules/gui/qt/player/player_controller_p.hpp`).
pub struct PlayerControllerPrivate {
    // Playback
    pub playing_status: PlayingState,
    pub name: String,
    pub buffering: f32,
    pub rate: f32,

    pub time: VlcTime,
    pub remaining_time: VlcDuration,
    pub position: f64,
    pub length: VlcDuration,

    pub high_resolution_time: RwLock<VlcPlayerTimerSmpteTimecode>,
    pub high_resolution_time_sample: RwLock<HighResolutionTimeSample>,
    pub smpte_timer_request_count: u32,

    pub current_item: Option<InputItemSnapshot>,
    pub can_restore_playback: bool,
    pub capabilities: i32,

    // Tracks
    pub video_tracks: TrackListState,
    pub audio_tracks: TrackListState,
    pub subtitle_tracks: TrackListState,

    pub secondary_spu_es_id: Option<u64>,

    pub audio_delay: VlcDuration,
    pub subtitle_delay: VlcDuration,
    pub secondary_subtitle_delay: VlcDuration,
    pub subtitle_fps: f32,

    // Timers
    pub player_timer_active: bool,
    pub player_timer_smpte_active: bool,
    pub player_time: VlcPlayerTimerPoint,
    pub seeking: bool,
    pub position_timer: TimerState,
    pub time_timer: TimerState,

    // Title / chapters / menu
    pub title_list: TitleListState,
    pub chapter_list: ChapterListState,
    pub has_titles: bool,
    pub has_chapters: bool,
    pub has_menu: bool,
    pub is_menu: bool,
    pub is_interactive: bool,

    // Programs
    pub program_list: ProgramListState,
    pub has_programs: bool,
    pub encrypted: bool,

    // Teletext
    pub teletext_enabled: bool,
    pub teletext_available: bool,
    pub teletext_page: i32,
    pub teletext_transparent: bool,

    // Vout properties
    pub video_stereo_mode: VarChoiceModel,
    pub zoom: VarChoiceModel,
    pub aspect_ratio: VarChoiceModel,
    pub crop: VarChoiceModel,
    pub fit: VarChoiceModel,
    pub deinterlace: VarChoiceModel,
    pub deinterlace_mode: VarChoiceModel,
    pub autoscale: bool,
    pub has_video: bool,
    pub fullscreen: bool,
    pub wallpaper_mode: bool,
    pub vout_ref: i32,

    // Aout properties
    pub audio_stereo_mode: VarChoiceModel,
    pub audio_mix_mode: VarChoiceModel,
    pub volume: f32,
    pub muted: bool,
    pub audio_device_list: AudioDeviceModel,
    pub audio_visualization: VarChoiceModel,

    // Misc
    pub recording: bool,
    pub ab_loop_state: AbLoopState,
    pub ab_loop_a: VlcTime,
    pub ab_loop_b: VlcTime,

    // Others
    pub art_url: String,
    pub stats: InputStats,
    pub renderer_manager: RendererManagerState,

    // Meta
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork: String,
    pub url: String,

    pub sylt_raw: RwLock<Option<SyltRawCache>>,
    pub sylt_lyrics_cache: RwLock<Option<Vec<TimedText>>>,
    pub current_lyric_index: i32,

    // Emitted events for observers
    pub pending_events: VecDeque<PlayerControllerEvent>,
}

impl Default for PlayerControllerPrivate {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerControllerPrivate {
    /// Constructs a new `PlayerControllerPrivate` initialized to upstream defaults.
    pub fn new() -> Self {
        Self {
            playing_status: PlayingState::Stopped,
            name: String::new(),
            buffering: 0.0,
            rate: 1.0,
            time: VlcTime::default(),
            remaining_time: VlcDuration::default(),
            position: 0.0,
            length: VlcDuration::default(),
            high_resolution_time: RwLock::new(VlcPlayerTimerSmpteTimecode::default()),
            high_resolution_time_sample: RwLock::new(HighResolutionTimeSample::default()),
            smpte_timer_request_count: 0,
            current_item: None,
            can_restore_playback: false,
            capabilities: 0,
            video_tracks: TrackListState::new(EsCategory::Video),
            audio_tracks: TrackListState::new(EsCategory::Audio),
            subtitle_tracks: TrackListState::new(EsCategory::Spu),
            secondary_spu_es_id: None,
            audio_delay: VlcDuration::default(),
            subtitle_delay: VlcDuration::default(),
            secondary_subtitle_delay: VlcDuration::default(),
            subtitle_fps: 1.0,
            player_timer_active: true,
            player_timer_smpte_active: false,
            player_time: VlcPlayerTimerPoint::default(),
            seeking: false,
            position_timer: TimerState::default(),
            time_timer: TimerState {
                active: false,
                single_shot: true,
                interval_ms: 0,
            },
            title_list: TitleListState::default(),
            chapter_list: ChapterListState::default(),
            has_titles: false,
            has_chapters: false,
            has_menu: false,
            is_menu: false,
            is_interactive: false,
            program_list: ProgramListState::default(),
            has_programs: false,
            encrypted: false,
            teletext_enabled: false,
            teletext_available: false,
            teletext_page: 0,
            teletext_transparent: false,
            video_stereo_mode: VarChoiceModel::new("video-stereo-mode"),
            zoom: VarChoiceModel::new("zoom"),
            aspect_ratio: VarChoiceModel::new("aspect-ratio"),
            crop: VarChoiceModel::new("crop"),
            fit: VarChoiceModel::new("fit"),
            deinterlace: VarChoiceModel::new("deinterlace"),
            deinterlace_mode: VarChoiceModel::new("deinterlace-mode"),
            autoscale: true,
            has_video: false,
            fullscreen: false,
            wallpaper_mode: false,
            vout_ref: 0,
            audio_stereo_mode: VarChoiceModel::new("stereo-mode"),
            audio_mix_mode: VarChoiceModel::new("mix-mode"),
            volume: 0.0,
            muted: false,
            audio_device_list: AudioDeviceModel::default(),
            audio_visualization: VarChoiceModel::new("visual"),
            recording: false,
            ab_loop_state: AbLoopState::None,
            ab_loop_a: VlcTime::default(),
            ab_loop_b: VlcTime::default(),
            art_url: String::new(),
            stats: InputStats::default(),
            renderer_manager: RendererManagerState::default(),
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            artwork: String::new(),
            url: String::new(),
            sylt_raw: RwLock::new(None),
            sylt_lyrics_cache: RwLock::new(None),
            current_lyric_index: -1,
            pending_events: VecDeque::new(),
        }
    }

    /// Updates the display name from an `InputItemSnapshot` (`UpdateName`).
    pub fn update_name(&mut self, item: Option<&InputItemSnapshot>) {
        let Some(media) = item else {
            return;
        };

        let mut candidate = media
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_default();

        if candidate.is_empty() {
            if let Some((_, file)) = media.uri.rsplit_once('/') {
                candidate = percent_decode_lossy(file);
            } else {
                candidate = media.uri.clone();
            }
        }

        let trimmed = candidate.trim().to_string();
        if self.name != trimmed {
            self.pending_events
                .push_back(PlayerControllerEvent::NameChanged(trimmed.clone()));
            self.name = trimmed;
        }
    }

    /// Updates artwork URL if changed (`UpdateArt`).
    pub fn update_art(&mut self, item: Option<&InputItemSnapshot>) {
        let Some(media) = item else {
            return;
        };

        let decoded = decode_art_url(media.art_url.as_deref().unwrap_or(""));
        if self.art_url == decoded {
            return;
        }
        self.art_url = decoded.clone();
        self.pending_events
            .push_back(PlayerControllerEvent::ArtChanged(decoded));
    }

    /// Updates metadata fields and captures raw SYLT/USLT lyric data (`UpdateMeta`).
    pub fn update_meta(&mut self, item: Option<&InputItemSnapshot>) {
        let Some(media) = item else {
            self.pending_events
                .push_back(PlayerControllerEvent::CurrentMetaChanged(None));
            return;
        };

        self.title = media.meta.get("title").unwrap_or("").to_string();
        self.artist = media.meta.get("artist").unwrap_or("").to_string();
        self.album = media.meta.get("album").unwrap_or("").to_string();
        self.artwork = media.meta.get("artwork_url").unwrap_or("").to_string();

        let sylt_data = media
            .get_extra("sylt-data")
            .or_else(|| media.get_extra("uslt-data"));

        if let Some(raw_str) = sylt_data {
            let bytes = raw_str.as_bytes().to_vec();
            let hash = hash_bytes(&bytes);

            let mut needs_invalidation = false;
            if let Ok(mut guard) = self.sylt_raw.write() {
                let changed = match guard.as_ref() {
                    Some(existing) => existing.hash != hash,
                    None => true,
                };
                if changed {
                    *guard = Some(SyltRawCache {
                        raw_bytes: bytes,
                        hash,
                    });
                    needs_invalidation = true;
                }
            }
            if needs_invalidation {
                if let Ok(mut lyrics_guard) = self.sylt_lyrics_cache.write() {
                    *lyrics_guard = None;
                }
            }
        }

        if self.has_lyrics() {
            self.pending_events
                .push_back(PlayerControllerEvent::HasLyricsChanged(true));
            self.pending_events
                .push_back(PlayerControllerEvent::SyltLyricsChanged);
        }
        self.pending_events
            .push_back(PlayerControllerEvent::CurrentMetaChanged(Some(media.id)));
    }

    /// Emits info-changed notification for `item` (`UpdateInfo`).
    pub fn update_info(&mut self, item: Option<&InputItemSnapshot>) {
        self.pending_events
            .push_back(PlayerControllerEvent::InfoChanged(item.map(|m| m.id)));
    }

    /// Stores and emits updated input statistics (`UpdateStats`).
    pub fn update_stats(&mut self, stats: InputStats) {
        self.stats = stats;
        self.pending_events
            .push_back(PlayerControllerEvent::StatisticsUpdated(stats));
    }

    /// Updates program list and emits `HasProgramsChanged` / `IsEncryptedChanged` (`UpdateProgram`).
    pub fn update_program(&mut self, action: VlcPlayerListAction, prgm: &ProgramEntry) {
        self.program_list.update_programs(action, prgm);
        let has_programs = self.program_list.count() > 1;
        if self.has_programs != has_programs {
            self.has_programs = has_programs;
            self.pending_events
                .push_back(PlayerControllerEvent::HasProgramsChanged(has_programs));
        }
        self.encrypted = prgm.scrambled;
        self.pending_events
            .push_back(PlayerControllerEvent::IsEncryptedChanged(prgm.scrambled));
    }

    /// Updates active video output reference count and dependent var-choice models (`UpdateVouts`).
    pub fn update_vouts(&mut self, vouts: &[usize], action: VlcPlayerVoutAction) {
        let had_video = self.has_video;

        match action {
            VlcPlayerVoutAction::Started => {
                self.vout_ref = self.vout_ref.saturating_add(1);
            }
            VlcPlayerVoutAction::Stopped => {
                self.vout_ref = self.vout_ref.saturating_sub(1);
            }
        }
        self.has_video = self.vout_ref > 0;

        let main_vout = if self.has_video {
            vouts.first().copied()
        } else {
            None
        };

        self.video_stereo_mode.reset_object(main_vout);
        self.zoom.reset_object(main_vout);
        self.aspect_ratio.reset_object(main_vout);
        self.crop.reset_object(main_vout);
        self.fit.reset_object(main_vout);
        self.deinterlace.reset_object(main_vout);
        self.deinterlace_mode.reset_object(main_vout);

        self.pending_events
            .push_back(PlayerControllerEvent::VoutListChanged(vouts.to_vec()));
        if had_video != self.has_video {
            self.pending_events
                .push_back(PlayerControllerEvent::HasVideoOutputChanged(self.has_video));
        }
    }

    /// Updates selection state for a track in its corresponding `TrackListState` (`UpdateTrackSelection`).
    pub fn update_track_selection(&mut self, track_id: u64, cat: EsCategory, selected: bool) {
        let list = match cat {
            EsCategory::Video => &mut self.video_tracks,
            EsCategory::Audio => &mut self.audio_tracks,
            EsCategory::Spu => &mut self.subtitle_tracks,
            EsCategory::Unknown | EsCategory::Data => return,
        };
        list.update_track_selection(track_id, selected);
    }

    /// Tracks secondary SPU ES ID and propagates any pending secondary subtitle delay (`UpdateSpuOrder`).
    pub fn update_spu_order(&mut self, es_id: u64, spu_order: VlcVoutOrder) {
        match spu_order {
            VlcVoutOrder::None => {
                if self.secondary_spu_es_id == Some(es_id) {
                    self.secondary_spu_es_id = None;
                }
            }
            VlcVoutOrder::Secondary => {
                self.secondary_spu_es_id = Some(es_id);
                if self.secondary_subtitle_delay.valid() {
                    self.pending_events.push_back(
                        PlayerControllerEvent::SecondarySubtitleDelayApplied {
                            es_id,
                            delay: self.secondary_subtitle_delay.to_vlc_tick(),
                        },
                    );
                }
            }
            VlcVoutOrder::Primary => {}
        }
    }

    /// Interpolates current `time` and `position` from `player_time` (`interpolateTime`).
    pub fn interpolate_time(&mut self, system_now: VlcTick) -> VlcResult<()> {
        let (new_time, new_pos) = self.player_time.interpolate(system_now)?;
        self.time = VlcTime::new(new_time);
        self.position = new_pos;
        Ok(())
    }

    /// Returns whether the cached `current_item` matches the active media (`isCurrentItemSynced`).
    pub fn is_current_item_synced(&self, active_media_id: Option<u64>) -> bool {
        self.current_item.as_ref().map(|item| item.id) == active_media_id
    }

    /// Returns whether raw SYLT/USLT lyric data is available (`hasLyrics`).
    pub fn has_lyrics(&self) -> bool {
        self.sylt_raw
            .read()
            .map(|guard| guard.is_some())
            .unwrap_or(false)
    }

    /// Lazily parses `sylt_raw` into `TimedText` entries (`syltLyrics`).
    ///
    /// Entries are separated by ASCII Record Separator (`0x1E`) and each entry's
    /// millisecond timestamp and text are separated by Unit Separator (`0x1F`).
    /// Once parsed, `sylt_raw`'s byte buffer is cleared while keeping `has_lyrics() == true`.
    pub fn sylt_lyrics(&self) -> Vec<TimedText> {
        if let Ok(guard) = self.sylt_lyrics_cache.read() {
            if let Some(cached) = guard.as_ref() {
                return cached.clone();
            }
        }

        let mut lyrics = Vec::new();
        if let Ok(mut raw_guard) = self.sylt_raw.write() {
            if let Some(raw_cache) = raw_guard.as_mut() {
                if !raw_cache.raw_bytes.is_empty() {
                    let text = String::from_utf8_lossy(&raw_cache.raw_bytes);
                    for entry in text.split('\u{001E}').filter(|s| !s.is_empty()) {
                        if let Some(sep) = entry.find('\u{001F}') {
                            if sep == 0 {
                                continue;
                            }
                            if let Ok(ms) = entry[..sep].parse::<i64>() {
                                let tick = vlc_tick_from_ms(ms);
                                lyrics.push(TimedText::new(&entry[sep + 1..], VlcTime::new(tick)));
                            }
                        }
                    }
                    raw_cache.raw_bytes.clear();
                }
            }
        }

        if let Ok(mut cache_guard) = self.sylt_lyrics_cache.write() {
            *cache_guard = Some(lyrics.clone());
        }

        lyrics
    }

    /// Handles completion of an asynchronous art fetch (`onArtFetchEnded`).
    pub fn on_art_fetch_ended(
        &mut self,
        item: &InputItemSnapshot,
        active_media_id: Option<u64>,
        fetched: bool,
    ) {
        let is_current_item = active_media_id == Some(item.id);
        if is_current_item {
            self.update_art(Some(item));
        } else if fetched {
            let decoded = decode_art_url(item.art_url.as_deref().unwrap_or(""));
            self.pending_events
                .push_back(PlayerControllerEvent::ArtChanged(decoded));
        }
    }

    /// Enables the underlying SMPTE timer (`addSMPTETimer`).
    pub fn add_smpte_timer(&mut self) -> VlcResult<()> {
        if self.player_timer_smpte_active {
            return Err(VlcError::Generic("SMPTE timer is already active".into()));
        }
        self.player_timer_smpte_active = true;
        Ok(())
    }

    /// Disables the underlying SMPTE timer (`removeSMPTETimer`).
    pub fn remove_smpte_timer(&mut self) -> VlcResult<()> {
        if !self.player_timer_smpte_active {
            return Err(VlcError::Generic("SMPTE timer is not active".into()));
        }
        self.player_timer_smpte_active = false;
        Ok(())
    }

    /// Reference-counted request to attach the SMPTE timer (`requestAddSMPTETimer`).
    pub fn request_add_smpte_timer(&mut self) -> VlcResult<()> {
        self.smpte_timer_request_count = self.smpte_timer_request_count.saturating_add(1);
        if self.smpte_timer_request_count == 1 {
            self.add_smpte_timer()?;
        }
        Ok(())
    }

    /// Reference-counted request to detach the SMPTE timer (`requestRemoveSMPTETimer`).
    pub fn request_remove_smpte_timer(&mut self) -> VlcResult<()> {
        if self.smpte_timer_request_count == 0 {
            return Err(VlcError::InvalidArg("SMPTE timer request count is already zero".into()));
        }
        self.smpte_timer_request_count -= 1;
        if self.smpte_timer_request_count == 0 {
            self.remove_smpte_timer()?;
        }
        Ok(())
    }

    /// Updates the high-resolution SMPTE timecode atomically/under lock.
    pub fn set_smpte_timecode(&self, tc: VlcPlayerTimerSmpteTimecode) {
        if let Ok(mut guard) = self.high_resolution_time.write() {
            *guard = tc;
        }
    }

    /// Returns the formatted high-resolution SMPTE timecode, using cached formatting when unchanged.
    pub fn high_resolution_time(&self) -> String {
        let sample = self
            .high_resolution_time
            .read()
            .map(|g| *g)
            .unwrap_or_default();

        if let Ok(cache) = self.high_resolution_time_sample.read() {
            if cache.timecode == sample && !cache.formatted.is_empty() {
                return cache.formatted.clone();
            }
        }

        let formatted = sample.format_timecode();
        if let Ok(mut cache) = self.high_resolution_time_sample.write() {
            cache.timecode = sample;
            cache.formatted = formatted.clone();
        }
        formatted
    }

    /// Executes a callback on the controller state (`callAsync` pure-Rust equivalent).
    pub fn call_async<F, R>(&mut self, fun: F) -> R
    where
        F: FnOnce(&mut Self) -> R,
    {
        fun(self)
    }

    /// Drains pending controller events for observation.
    pub fn drain_events(&mut self) -> Vec<PlayerControllerEvent> {
        self.pending_events.drain(..).collect()
    }
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

fn decode_art_url(uri: &str) -> String {
    if let Some(stripped) = uri.strip_prefix("file://") {
        percent_decode_lossy(stripped)
    } else {
        uri.to_string()
    }
}

fn percent_decode_lossy(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sylt_lyrics_lazy_parse_and_cache_invalidation() {
        let mut p = PlayerControllerPrivate::new();
        let mut item = InputItemSnapshot::new(1, "file:///music/song.mp3");
        item.extra_meta.insert(
            "sylt-data".into(),
            "1000\u{001F}First line\u{001E}2500\u{001F}Second line\u{001E}bad_entry".into(),
        );

        p.update_meta(Some(&item));
        assert!(p.has_lyrics());

        let parsed = p.sylt_lyrics();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0], TimedText::new("First line", VlcTime::from_ms(1000)));
        assert_eq!(parsed[1], TimedText::new("Second line", VlcTime::from_ms(2500)));

        // Calling again serves from cache even though raw_bytes was cleared.
        let cached = p.sylt_lyrics();
        assert_eq!(cached, parsed);

        // Updating with new sylt-data invalidates cache.
        item.extra_meta
            .insert("sylt-data".into(), "4000\u{001F}Updated".into());
        p.update_meta(Some(&item));
        let refreshed = p.sylt_lyrics();
        assert_eq!(refreshed, vec![TimedText::new("Updated", VlcTime::from_ms(4000))]);
    }

    #[test]
    fn interpolate_time_advances_and_clamps() {
        let mut p = PlayerControllerPrivate::new();
        p.player_time = VlcPlayerTimerPoint {
            position: 0.25,
            rate: 2.0,
            ts: VLC_TICK_0 + vlc_tick_from_sec(10),
            length: vlc_tick_from_sec(40),
            live: false,
            system_date: 1_000_000,
        };

        // 5 seconds elapsed at 2x rate => +10s media time => 20s + VLC_TICK_0, pos = 0.5
        p.interpolate_time(1_000_000 + vlc_tick_from_sec(5))
            .expect("interpolation should succeed");
        assert_eq!(p.time.to_vlc_tick(), VLC_TICK_0 + vlc_tick_from_sec(20));
        assert!((p.position - 0.5).abs() < 1e-9);

        // Clamps to length and 1.0 when elapsed exceeds duration.
        p.interpolate_time(1_000_000 + vlc_tick_from_sec(30))
            .expect("clamped interpolation should succeed");
        assert_eq!(p.time.to_vlc_tick(), vlc_tick_from_sec(40));
        assert!((p.position - 1.0).abs() < 1e-9);
    }

    #[test]
    fn smpte_timer_refcount_and_formatting() {
        let mut p = PlayerControllerPrivate::new();
        assert!(!p.player_timer_smpte_active);

        p.request_add_smpte_timer().unwrap();
        p.request_add_smpte_timer().unwrap();
        assert_eq!(p.smpte_timer_request_count, 2);
        assert!(p.player_timer_smpte_active);

        p.set_smpte_timecode(VlcPlayerTimerSmpteTimecode {
            hours: 1,
            minutes: 2,
            seconds: 3,
            frames: 24,
            frame_resolution: 2,
            drop_frame: true,
        });
        assert_eq!(p.high_resolution_time(), "01:02:03.24");

        p.request_remove_smpte_timer().unwrap();
        assert!(p.player_timer_smpte_active);
        p.request_remove_smpte_timer().unwrap();
        assert!(!p.player_timer_smpte_active);
        assert!(p.request_remove_smpte_timer().is_err());
    }

    #[test]
    fn vout_refcount_program_and_spu_order_state_machines() {
        let mut p = PlayerControllerPrivate::new();
        p.secondary_subtitle_delay = VlcDuration::from_ms(250);

        p.update_vouts(&[42], VlcPlayerVoutAction::Started);
        assert!(p.has_video);
        assert_eq!(p.zoom.object_id, Some(42));
        p.update_vouts(&[], VlcPlayerVoutAction::Stopped);
        assert!(!p.has_video);
        assert_eq!(p.zoom.object_id, None);

        p.update_spu_order(99, VlcVoutOrder::Secondary);
        assert_eq!(p.secondary_spu_es_id, Some(99));
        p.update_spu_order(99, VlcVoutOrder::None);
        assert_eq!(p.secondary_spu_es_id, None);

        let prgm = ProgramEntry {
            group_id: 1,
            name: "HD".into(),
            selected: true,
            scrambled: true,
        };
        p.update_program(VlcPlayerListAction::Added, &prgm);
        assert!(!p.has_programs);
        assert!(p.encrypted);

        let prgm2 = ProgramEntry {
            group_id: 2,
            name: "SD".into(),
            selected: false,
            scrambled: false,
        };
        p.update_program(VlcPlayerListAction::Added, &prgm2);
        assert!(p.has_programs);
        assert!(!p.encrypted);
    }
}
