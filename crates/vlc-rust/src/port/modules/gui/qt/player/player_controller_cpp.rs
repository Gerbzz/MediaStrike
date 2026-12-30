//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/player/player_controller.cpp`.
//!
//! Upstream source: `modules/gui/qt/player/player_controller.cpp`
//! Upstream license: GPL-2.0-or-later / LGPL-2.1-or-later (Copyright (C) 2019 VLC authors and VideoLAN).
//!
//! Provides `PlayerController`, its private state container, player/vout/aout/timer
//! event callbacks, SYLT/USLT timed-lyrics parsing, SMPTE high-resolution timecode
//! formatting, AB-loop cycling, track/title/chapter/program list state models,
//! and pure-Rust playback control dispatch.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::prelude::*;

/// Minimum update interval for the position timer (`VLC_TICK_FROM_MS(15)`).
pub const POSITION_MIN_UPDATE_INTERVAL: VlcTick = vlc_tick_from_ms(15);

/// Default player timer callback resolution (`VLC_TICK_FROM_MS(500)`).
pub const PLAYER_TIMER_RESOLUTION: VlcTick = vlc_tick_from_ms(500);

/// Small imprecision cushion added when scheduling the 1-second time timer (`30 ms`).
pub const TIME_TIMER_IMPRECISION_DELAY_MS: u64 = 30;

/// Sentinel tick value representing an unbounded / infinite system date (`VLC_TICK_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Default short-jump duration in seconds (`short-jump-size`).
pub const DEFAULT_SHORT_JUMP_SEC: i64 = 10;

/// Player capability flag: seeking is supported (`VLC_PLAYER_CAP_SEEK`).
pub const VLC_PLAYER_CAP_SEEK: u32 = 1 << 0;
/// Player capability flag: rewinding / negative rate is supported (`VLC_PLAYER_CAP_REWIND`).
pub const VLC_PLAYER_CAP_REWIND: u32 = 1 << 1;
/// Player capability flag: pausing is supported (`VLC_PLAYER_CAP_PAUSE`).
pub const VLC_PLAYER_CAP_PAUSE: u32 = 1 << 2;
/// Player capability flag: changing playback rate is supported (`VLC_PLAYER_CAP_CHANGE_RATE`).
pub const VLC_PLAYER_CAP_CHANGE_RATE: u32 = 1 << 3;

/// Title flag: title represents a disc menu (`INPUT_TITLE_MENU` / `VLC_PLAYER_TITLE_MENU`).
pub const VLC_PLAYER_TITLE_MENU: u32 = 1 << 0;
/// Title flag: title is interactive (`VLC_PLAYER_TITLE_INTERACTIVE`).
pub const VLC_PLAYER_TITLE_INTERACTIVE: u32 = 1 << 1;

/// SYLT entry record separator (`0x1E`).
const SYLT_RECORD_SEP: char = '\u{001E}';
/// SYLT timestamp/text unit separator (`0x1F`).
const SYLT_UNIT_SEP: char = '\u{001F}';

/// Timestamp wrapper matching Qt's `VLCTime`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VlcTime(pub VlcTick);

impl Default for VlcTime {
    fn default() -> Self {
        Self(VLC_TICK_INVALID)
    }
}

impl VlcTime {
    pub const fn new(tick: VlcTick) -> Self {
        Self(tick)
    }

    pub const fn from_ms(ms: i64) -> Self {
        Self(vlc_tick_from_ms(ms))
    }

    pub const fn valid(self) -> bool {
        self.0 > VLC_TICK_INVALID
    }

    pub const fn to_vlc_tick(self) -> VlcTick {
        self.0
    }

    pub const fn to_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.0)
    }
}

/// Duration wrapper matching Qt's `VLCDuration`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VlcDuration(pub VlcTick);

impl Default for VlcDuration {
    fn default() -> Self {
        Self(VLC_TICK_INVALID)
    }
}

impl VlcDuration {
    pub const fn new(tick: VlcTick) -> Self {
        Self(tick)
    }

    pub const fn from_ms(ms: i64) -> Self {
        Self(vlc_tick_from_ms(ms))
    }

    pub const fn valid(self) -> bool {
        self.0 > VLC_TICK_INVALID
    }

    pub const fn to_vlc_tick(self) -> VlcTick {
        self.0
    }

    pub const fn to_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.0)
    }
}

/// Timed lyric entry (`TimedText`).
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

/// A-B loop state (`PlayerController::ABLoopState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ABLoopState {
    #[default]
    None = 0,
    A = 1,
    B = 2,
}

/// Playback state (`PlayerController::PlayingState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayingState {
    Started = 0,
    Playing = 1,
    Paused = 2,
    Stopping = 3,
    #[default]
    Stopped = 4,
}

/// Teletext key constants (`PlayerController::Telekeys`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Telekeys {
    Red = 0,
    Green = 1,
    Yellow = 2,
    Blue = 3,
    Index = 4,
}

/// List mutation action (`vlc_player_list_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerListAction {
    Added,
    Removed,
    Updated,
}

/// Video output lifecycle action (`vlc_player_vout_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerVoutAction {
    Started,
    Stopped,
}

/// Video/SPU output order (`vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VoutOrder {
    #[default]
    None,
    Primary,
    Secondary,
}

/// Interactive disc/menu navigation command (`vlc_player_nav`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerNav {
    Activate,
    Up,
    Down,
    Left,
    Right,
    Menu,
}

/// Relative or absolute delay/seek mode (`vlc_player_whence`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerWhence {
    Absolute,
    Relative,
}

/// Key action identifiers (`vlc_action_id_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KeyAction {
    RateFasterFine,
    RateSlowerFine,
}

/// Elementary stream identifier (`vlc_es_id_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct EsId {
    pub id: String,
    pub cat: EsCategory,
}

impl EsId {
    pub fn new(id: impl Into<String>, cat: EsCategory) -> Self {
        Self { id: id.into(), cat }
    }
}

/// Track descriptor (`vlc_player_track`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayerTrack {
    pub es_id: EsId,
    pub name: String,
    pub selected: bool,
}

/// Program descriptor (`vlc_player_program`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayerProgram {
    pub group_id: i32,
    pub name: String,
    pub scrambled: bool,
    pub selected: bool,
}

/// Chapter descriptor (`vlc_player_chapter`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayerChapter {
    pub name: String,
    pub time: VlcTick,
}

/// Title descriptor (`vlc_player_title`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlayerTitle {
    pub name: String,
    pub length: VlcTick,
    pub flags: u32,
    pub chapters: Vec<PlayerChapter>,
}

/// Input statistics (`input_stats_t`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InputStats {
    pub read_packets: i64,
    pub read_bytes: i64,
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
    pub played_abuffers: i64,
    pub lost_abuffers: i64,
}

/// SMPTE high-resolution timecode (`vlc_player_timer_smpte_timecode`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct SmpteTimecode {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub frames: u32,
    pub frame_resolution: u32,
    pub drop_frame: bool,
}

impl SmpteTimecode {
    /// Formats as `"%02u:%02u:%02u%c%02u"` using `.` for drop-frame and `:` otherwise.
    pub fn format(&self) -> String {
        let sep = if self.drop_frame { '.' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

/// Player timer point (`vlc_player_timer_point`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerTimerPoint {
    pub position: f64,
    pub rate: f32,
    pub ts: VlcTick,
    pub length: VlcTick,
    pub system_date: VlcTick,
}

impl Default for PlayerTimerPoint {
    fn default() -> Self {
        Self {
            position: 0.0,
            rate: 1.0,
            ts: VLC_TICK_INVALID,
            length: VLC_TICK_INVALID,
            system_date: VLC_TICK_MAX,
        }
    }
}

impl PlayerTimerPoint {
    /// Port of `vlc_player_timer_point_Interpolate`.
    ///
    /// Interpolates the media timestamp and normalized position at `system_now`
    /// given the drift from `self.system_date` scaled by `self.rate`.
    pub fn interpolate(&self, system_now: VlcTick) -> Option<(VlcTick, f64)> {
        if self.ts == VLC_TICK_INVALID {
            return None;
        }
        let drift = if self.system_date == VLC_TICK_MAX {
            0
        } else {
            let dt = system_now.saturating_sub(self.system_date);
            ((dt as f64) * (self.rate as f64)) as VlcTick
        };
        let mut ts = self.ts.saturating_add(drift);
        if ts < VLC_TICK_0 {
            ts = VLC_TICK_0;
        }

        let position = if self.length > 0 {
            let rel = ts.saturating_sub(VLC_TICK_0) as f64;
            (rel / (self.length as f64)).clamp(0.0, 1.0)
        } else {
            self.position
        };
        Some((ts, position))
    }

    /// Port of `vlc_player_timer_point_GetNextIntervalDate`.
    ///
    /// Returns the system timestamp when the media clock will next reach a
    /// multiple of `interval` ticks after `interpolated_ts`.
    pub fn next_interval_date(
        &self,
        system_now: VlcTick,
        interpolated_ts: VlcTick,
        interval: VlcTick,
    ) -> VlcTick {
        if interval <= 0 || self.rate <= 0.0 || self.system_date == VLC_TICK_MAX {
            return VLC_TICK_MAX;
        }
        let media_rel = interpolated_ts.saturating_sub(VLC_TICK_0).max(0);
        let rem = media_rel % interval;
        let media_delta = interval - rem;
        let system_delta = ((media_delta as f64) / (self.rate as f64)).ceil() as VlcTick;
        system_now.saturating_add(system_delta.max(1))
    }
}

/// Media item descriptor (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub art_url: Option<String>,
    pub art_fetched: bool,
    pub meta: VlcMeta,
    pub extra_meta: HashMap<String, String>,
    pub info: HashMap<String, String>,
}

impl InputItem {
    pub fn new(id: u64, uri: impl Into<String>) -> Self {
        Self {
            id,
            uri: uri.into(),
            ..Self::default()
        }
    }

    pub fn set_art_url(&mut self, url: impl Into<String>) {
        self.art_url = Some(url.into());
        self.meta.set("artwork_url", self.art_url.as_deref().unwrap_or(""));
    }
}

/// Lightweight track list model (`TrackListModel`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackListModel {
    pub tracks: Vec<PlayerTrack>,
}

impl TrackListModel {
    pub fn update_tracks(&mut self, action: PlayerListAction, track: &PlayerTrack) {
        match action {
            PlayerListAction::Added => {
                if !self.tracks.iter().any(|t| t.es_id == track.es_id) {
                    self.tracks.push(track.clone());
                }
            }
            PlayerListAction::Removed => {
                self.tracks.retain(|t| t.es_id != track.es_id);
            }
            PlayerListAction::Updated => {
                if let Some(existing) = self.tracks.iter_mut().find(|t| t.es_id == track.es_id) {
                    *existing = track.clone();
                } else {
                    self.tracks.push(track.clone());
                }
            }
        }
    }

    pub fn update_track_selection(&mut self, es_id: &EsId, selected: bool) {
        if let Some(track) = self.tracks.iter_mut().find(|t| &t.es_id == es_id) {
            track.selected = selected;
        }
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
    }
}

/// Lightweight title list model (`TitleListModel`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TitleListModel {
    pub titles: Vec<PlayerTitle>,
    pub current: Option<usize>,
}

impl TitleListModel {
    pub fn reset_titles(&mut self, titles: Vec<PlayerTitle>) {
        self.titles = titles;
        self.current = None;
    }

    pub fn set_current(&mut self, idx: Option<usize>) {
        self.current = idx;
    }
}

/// Lightweight chapter list model (`ChapterListModel`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChapterListModel {
    pub chapters: Vec<PlayerChapter>,
    pub current: Option<usize>,
}

impl ChapterListModel {
    pub fn reset_title(&mut self, title: Option<&PlayerTitle>) {
        self.chapters = title.map(|t| t.chapters.clone()).unwrap_or_default();
        self.current = None;
    }

    pub fn set_current(&mut self, idx: Option<usize>) {
        self.current = idx;
    }
}

/// Lightweight program list model (`ProgramListModel`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProgramListModel {
    pub programs: Vec<PlayerProgram>,
}

impl ProgramListModel {
    pub fn update_programs(&mut self, action: PlayerListAction, prgm: &PlayerProgram) {
        match action {
            PlayerListAction::Added => {
                if !self.programs.iter().any(|p| p.group_id == prgm.group_id) {
                    self.programs.push(prgm.clone());
                }
            }
            PlayerListAction::Removed => {
                self.programs.retain(|p| p.group_id != prgm.group_id);
            }
            PlayerListAction::Updated => {
                if let Some(existing) = self
                    .programs
                    .iter_mut()
                    .find(|p| p.group_id == prgm.group_id)
                {
                    *existing = prgm.clone();
                } else {
                    self.programs.push(prgm.clone());
                }
            }
        }
    }

    pub fn update_program_selection(&mut self, group_id: i32, selected: bool) {
        if let Some(prgm) = self.programs.iter_mut().find(|p| p.group_id == group_id) {
            prgm.selected = selected;
        }
    }

    pub fn count(&self) -> usize {
        self.programs.len()
    }
}

/// Lightweight variable-choice model (`VLCVarChoiceModel`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VarChoiceModel {
    pub var_name: String,
    pub bound_object_id: Option<u64>,
    pub choices: Vec<String>,
    pub current_row: Option<usize>,
}

impl VarChoiceModel {
    pub fn new(var_name: impl Into<String>) -> Self {
        Self {
            var_name: var_name.into(),
            bound_object_id: None,
            choices: Vec::new(),
            current_row: None,
        }
    }

    pub fn reset_object(&mut self, object_id: Option<u64>) {
        self.bound_object_id = object_id;
        if object_id.is_none() {
            self.current_row = None;
        }
    }

    pub fn row_count(&self) -> usize {
        self.choices.len()
    }

    pub fn has_current(&self) -> bool {
        self.current_row
            .map(|r| r < self.choices.len())
            .unwrap_or(false)
    }

    pub fn current_row(&self) -> usize {
        self.current_row.unwrap_or(0)
    }

    pub fn set_checked_row(&mut self, row: usize) -> bool {
        if row < self.choices.len() {
            self.current_row = Some(row);
            true
        } else {
            false
        }
    }
}

/// Lightweight boolean variable wrapper (`QVLCBool`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoolVar {
    pub var_name: String,
    pub bound_object_id: Option<u64>,
    pub value: bool,
}

impl BoolVar {
    pub fn new(var_name: impl Into<String>) -> Self {
        Self {
            var_name: var_name.into(),
            bound_object_id: None,
            value: false,
        }
    }

    pub fn reset_object(&mut self, object_id: Option<u64>) {
        self.bound_object_id = object_id;
    }
}

/// Lightweight timer model (`QTimer`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TimerState {
    pub active: bool,
    pub interval_ms: u64,
    pub single_shot: bool,
    pub precise: bool,
}

impl TimerState {
    pub fn start(&mut self, interval_ms: u64) {
        self.active = true;
        self.interval_ms = interval_ms;
    }

    pub fn stop(&mut self) {
        self.active = false;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }
}

/// Audio device model (`AudioDeviceModel`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioDeviceModel {
    pub devices: Vec<(String, String)>,
    pub current_id: Option<String>,
}

/// Renderer manager placeholder state (`RendererManager`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RendererManager {
    pub active_renderer: Option<String>,
}

/// Signals emitted by `PlayerController` (mirrors Qt `signals:` in `player_controller.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    PlayingStateChanged(PlayingState),
    InputChanged(bool),
    NameChanged(String),
    BufferingChanged(f32),
    RateChanged(f32),
    TimeChanged(VlcTime),
    RemainingTimeChanged(VlcDuration),
    PositionChanged(f64),
    LengthChanged(VlcDuration),
    PositionUpdated {
        position: f64,
        time: VlcTime,
        length: VlcDuration,
    },
    SeekRequested(f64),
    SeekableChanged(bool),
    RewindableChanged(bool),
    PausableChanged(bool),
    RateChangableChanged(bool),
    PlaybackRestoreQueried,
    AudioDelayChanged(VlcDuration),
    SubtitleDelayChanged(VlcDuration),
    SecondarySubtitleDelayChanged(VlcDuration),
    SubtitleFpsChanged(f32),
    HasTitlesChanged(bool),
    HasChaptersChanged(bool),
    HasMenuChanged(bool),
    IsMenuChanged(bool),
    IsInteractiveChanged(bool),
    HasProgramsChanged(bool),
    IsEncryptedChanged(bool),
    TeletextEnabledChanged(bool),
    TeletextAvailableChanged(bool),
    TeletextPageChanged(i32),
    TeletextTransparencyChanged(bool),
    HasVideoOutputChanged(bool),
    FullscreenChanged(bool),
    WallpaperModeChanged(bool),
    AutoscaleChanged(bool),
    VoutListChanged(Vec<u64>),
    VolumeChanged(f32),
    SoundMuteChanged(bool),
    HasAudioVisualizationChanged(bool),
    RecordingChanged(bool),
    ABLoopStateChanged(ABLoopState),
    ABLoopAChanged(VlcTime),
    ABLoopBChanged(VlcTime),
    StatisticsUpdated(InputStats),
    InfoChanged(Option<u64>),
    CurrentMetaChanged(Option<u64>),
    CurrentLyricChanged,
    HasLyricsChanged(bool),
    SyltLyricsChanged,
    CurrentLyricIndexChanged(i32),
    ArtChangedUrl(String),
    ArtChangedItem(u64),
    EpgChanged,
}

/// Abstract backend interface representing `libvlc` player operations invoked by
/// `PlayerController`.
pub trait PlayerBackend {
    fn current_media_id(&self) -> Option<u64>;
    fn is_started(&self) -> bool;
    fn can_change_rate(&self) -> bool;
    fn get_rate(&self) -> f32;
    fn change_rate(&mut self, rate: f32);
    fn increment_rate(&mut self);
    fn decrement_rate(&mut self);
    fn trigger_key_action(&mut self, action: KeyAction);
    fn set_time(&mut self, time: VlcTick);
    fn set_position(&mut self, position: f64);
    fn jump_time(&mut self, delta: VlcTick);
    fn next_video_frame(&mut self);
    fn prev_video_frame(&mut self);
    fn set_audio_delay(&mut self, delay: VlcTick, whence: PlayerWhence);
    fn set_subtitle_delay(&mut self, delay: VlcTick, whence: PlayerWhence);
    fn set_es_id_delay(&mut self, es_id: &EsId, delay: VlcTick, whence: PlayerWhence);
    fn set_associated_subs_fps(&mut self, fps: f32);
    fn has_selected_chapter(&self) -> bool;
    fn select_prev_chapter(&mut self);
    fn select_next_chapter(&mut self);
    fn select_prev_title(&mut self);
    fn select_next_title(&mut self);
    fn navigate(&mut self, nav: PlayerNav);
    fn select_program(&mut self, program: i32);
    fn set_teletext_enabled(&mut self, enabled: bool);
    fn is_teletext_enabled(&self) -> bool;
    fn select_teletext_page(&mut self, page: i32);
    fn set_teletext_transparency(&mut self, transparent: bool);
    fn vout_ids(&self) -> Vec<u64>;
    fn main_vout_id(&self) -> Option<u64>;
    fn main_aout_id(&self) -> Option<u64>;
    fn is_fullscreen(&self) -> bool;
    fn set_fullscreen(&mut self, fullscreen: bool);
    fn set_wallpaper_mode(&mut self, enabled: bool);
    fn get_volume(&self) -> f32;
    fn set_volume(&mut self, volume: f32);
    fn increment_volume(&mut self, steps: i32);
    fn decrement_volume(&mut self, steps: i32);
    fn set_muted(&mut self, muted: bool);
    fn restore_playback_pos(&mut self);
    fn set_ab_loop(&mut self, state: ABLoopState);
    fn set_recording_enabled(&mut self, enabled: bool);
    fn trigger_snapshot(&mut self, vout_id: u64);
    fn add_associated_media(
        &mut self,
        cat: EsCategory,
        uri: &str,
        select: bool,
        notify: bool,
        check_ext: bool,
    ) -> VlcResult<()>;
    fn short_jump_seconds(&self) -> i64 {
        DEFAULT_SHORT_JUMP_SEC
    }
    fn input_title_format(&self) -> Option<&str> {
        None
    }
    fn cache_dir(&self) -> Option<&str> {
        None
    }
    fn smpte_timer_add(&mut self) -> bool {
        true
    }
    fn smpte_timer_remove(&mut self) {}
}

/// Self-contained in-memory `PlayerBackend` implementation for deterministic
/// headless operation and testing.
#[derive(Debug, Clone)]
pub struct InMemoryPlayerBackend {
    pub current_media: Option<u64>,
    pub started: bool,
    pub can_change_rate_flag: bool,
    pub rate: f32,
    pub time: VlcTick,
    pub position: f64,
    pub audio_delay: VlcTick,
    pub subtitle_delay: VlcTick,
    pub es_delays: HashMap<String, VlcTick>,
    pub subs_fps: f32,
    pub selected_chapter: Option<usize>,
    pub selected_title: Option<usize>,
    pub selected_program: Option<i32>,
    pub teletext_enabled: bool,
    pub teletext_page: i32,
    pub teletext_transparent: bool,
    pub vouts: Vec<u64>,
    pub aout: Option<u64>,
    pub fullscreen: bool,
    pub wallpaper_mode: bool,
    pub volume: f32,
    pub muted: bool,
    pub ab_loop: ABLoopState,
    pub recording: bool,
    pub smpte_active: bool,
    pub snapshots_taken: u32,
    pub frame_steps: i32,
    pub last_nav: Option<PlayerNav>,
    pub last_key_action: Option<KeyAction>,
    pub restore_requested: bool,
    pub associated_media: Vec<(EsCategory, String, bool, bool, bool)>,
    pub short_jump_sec: i64,
    pub title_format: Option<String>,
    pub cache_directory: Option<String>,
}

impl Default for InMemoryPlayerBackend {
    fn default() -> Self {
        Self {
            current_media: None,
            started: false,
            can_change_rate_flag: true,
            rate: 1.0,
            time: VLC_TICK_INVALID,
            position: 0.0,
            audio_delay: 0,
            subtitle_delay: 0,
            es_delays: HashMap::new(),
            subs_fps: 1.0,
            selected_chapter: None,
            selected_title: None,
            selected_program: None,
            teletext_enabled: false,
            teletext_page: 100,
            teletext_transparent: false,
            vouts: Vec::new(),
            aout: None,
            fullscreen: false,
            wallpaper_mode: false,
            volume: 1.0,
            muted: false,
            ab_loop: ABLoopState::None,
            recording: false,
            smpte_active: false,
            snapshots_taken: 0,
            frame_steps: 0,
            last_nav: None,
            last_key_action: None,
            restore_requested: false,
            associated_media: Vec::new(),
            short_jump_sec: DEFAULT_SHORT_JUMP_SEC,
            title_format: None,
            cache_directory: None,
        }
    }
}

impl PlayerBackend for InMemoryPlayerBackend {
    fn current_media_id(&self) -> Option<u64> {
        self.current_media
    }
    fn is_started(&self) -> bool {
        self.started
    }
    fn can_change_rate(&self) -> bool {
        self.can_change_rate_flag
    }
    fn get_rate(&self) -> f32 {
        self.rate
    }
    fn change_rate(&mut self, rate: f32) {
        self.rate = rate;
    }
    fn increment_rate(&mut self) {
        self.rate *= 1.5;
    }
    fn decrement_rate(&mut self) {
        self.rate /= 1.5;
    }
    fn trigger_key_action(&mut self, action: KeyAction) {
        self.last_key_action = Some(action);
    }
    fn set_time(&mut self, time: VlcTick) {
        self.time = time;
    }
    fn set_position(&mut self, position: f64) {
        self.position = position;
    }
    fn jump_time(&mut self, delta: VlcTick) {
        self.time = self.time.saturating_add(delta);
    }
    fn next_video_frame(&mut self) {
        self.frame_steps += 1;
    }
    fn prev_video_frame(&mut self) {
        self.frame_steps -= 1;
    }
    fn set_audio_delay(&mut self, delay: VlcTick, whence: PlayerWhence) {
        match whence {
            PlayerWhence::Absolute => self.audio_delay = delay,
            PlayerWhence::Relative => self.audio_delay = self.audio_delay.saturating_add(delay),
        }
    }
    fn set_subtitle_delay(&mut self, delay: VlcTick, whence: PlayerWhence) {
        match whence {
            PlayerWhence::Absolute => self.subtitle_delay = delay,
            PlayerWhence::Relative => {
                self.subtitle_delay = self.subtitle_delay.saturating_add(delay);
            }
        }
    }
    fn set_es_id_delay(&mut self, es_id: &EsId, delay: VlcTick, whence: PlayerWhence) {
        let entry = self.es_delays.entry(es_id.id.clone()).or_insert(0);
        match whence {
            PlayerWhence::Absolute => *entry = delay,
            PlayerWhence::Relative => *entry = entry.saturating_add(delay),
        }
    }
    fn set_associated_subs_fps(&mut self, fps: f32) {
        self.subs_fps = fps;
    }
    fn has_selected_chapter(&self) -> bool {
        self.selected_chapter.is_some()
    }
    fn select_prev_chapter(&mut self) {
        if let Some(ch) = self.selected_chapter.as_mut() {
            *ch = ch.saturating_sub(1);
        }
    }
    fn select_next_chapter(&mut self) {
        if let Some(ch) = self.selected_chapter.as_mut() {
            *ch = ch.saturating_add(1);
        }
    }
    fn select_prev_title(&mut self) {
        if let Some(t) = self.selected_title.as_mut() {
            *t = t.saturating_sub(1);
        }
    }
    fn select_next_title(&mut self) {
        if let Some(t) = self.selected_title.as_mut() {
            *t = t.saturating_add(1);
        }
    }
    fn navigate(&mut self, nav: PlayerNav) {
        self.last_nav = Some(nav);
    }
    fn select_program(&mut self, program: i32) {
        self.selected_program = Some(program);
    }
    fn set_teletext_enabled(&mut self, enabled: bool) {
        self.teletext_enabled = enabled;
    }
    fn is_teletext_enabled(&self) -> bool {
        self.teletext_enabled
    }
    fn select_teletext_page(&mut self, page: i32) {
        self.teletext_page = page;
    }
    fn set_teletext_transparency(&mut self, transparent: bool) {
        self.teletext_transparent = transparent;
    }
    fn vout_ids(&self) -> Vec<u64> {
        self.vouts.clone()
    }
    fn main_vout_id(&self) -> Option<u64> {
        self.vouts.first().copied()
    }
    fn main_aout_id(&self) -> Option<u64> {
        self.aout
    }
    fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }
    fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }
    fn set_wallpaper_mode(&mut self, enabled: bool) {
        self.wallpaper_mode = enabled;
    }
    fn get_volume(&self) -> f32 {
        self.volume
    }
    fn set_volume(&mut self, volume: f32) {
        self.volume = volume;
    }
    fn increment_volume(&mut self, steps: i32) {
        self.volume += (steps as f32) * 0.05;
    }
    fn decrement_volume(&mut self, steps: i32) {
        self.volume = (self.volume - (steps as f32) * 0.05).max(0.0);
    }
    fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }
    fn restore_playback_pos(&mut self) {
        self.restore_requested = true;
    }
    fn set_ab_loop(&mut self, state: ABLoopState) {
        self.ab_loop = state;
    }
    fn set_recording_enabled(&mut self, enabled: bool) {
        self.recording = enabled;
    }
    fn trigger_snapshot(&mut self, _vout_id: u64) {
        self.snapshots_taken += 1;
    }
    fn add_associated_media(
        &mut self,
        cat: EsCategory,
        uri: &str,
        select: bool,
        notify: bool,
        check_ext: bool,
    ) -> VlcResult<()> {
        self.associated_media
            .push((cat, uri.to_string(), select, notify, check_ext));
        Ok(())
    }
    fn short_jump_seconds(&self) -> i64 {
        self.short_jump_sec
    }
    fn input_title_format(&self) -> Option<&str> {
        self.title_format.as_deref()
    }
    fn cache_dir(&self) -> Option<&str> {
        self.cache_directory.as_deref()
    }
    fn smpte_timer_add(&mut self) -> bool {
        self.smpte_active = true;
        true
    }
    fn smpte_timer_remove(&mut self) {
        self.smpte_active = false;
    }
}

/// Pure-Rust port of `PlayerController` + `PlayerControllerPrivate`.
pub struct PlayerController<B: PlayerBackend = InMemoryPlayerBackend> {
    pub backend: B,

    // Playback state
    playing_status: PlayingState,
    name: String,
    buffering: f32,
    rate: f32,
    time: VlcTime,
    remaining_time: VlcDuration,
    position: f64,
    length: VlcDuration,

    // High-resolution SMPTE timer state
    high_resolution_time: SmpteTimecode,
    high_resolution_time_sample: (SmpteTimecode, String),
    smpte_timer_request_count: u32,
    has_smpte_timer: bool,

    current_item: Option<InputItem>,
    can_restore_playback: bool,
    capabilities: u32,

    // Tracks
    pub video_tracks: TrackListModel,
    pub audio_tracks: TrackListModel,
    pub subtitle_tracks: TrackListModel,
    secondary_spu_es_id: Option<EsId>,
    audio_delay: VlcDuration,
    subtitle_delay: VlcDuration,
    secondary_subtitle_delay: VlcDuration,
    subtitle_fps: f32,

    // Timers
    player_time: PlayerTimerPoint,
    seeking: bool,
    pub position_timer: TimerState,
    pub time_timer: TimerState,

    // Titles / chapters / menu
    pub title_list: TitleListModel,
    pub chapter_list: ChapterListModel,
    has_titles: bool,
    has_chapters: bool,
    has_menu: bool,
    is_menu: bool,
    is_interactive: bool,

    // Programs
    pub program_list: ProgramListModel,
    has_programs: bool,
    encrypted: bool,

    // Teletext
    teletext_enabled: bool,
    teletext_available: bool,
    teletext_page: i32,
    teletext_transparent: bool,

    // Vout properties
    pub video_stereo_mode: VarChoiceModel,
    pub zoom: VarChoiceModel,
    pub aspect_ratio: VarChoiceModel,
    pub crop: VarChoiceModel,
    pub fit: VarChoiceModel,
    pub deinterlace: VarChoiceModel,
    pub deinterlace_mode: VarChoiceModel,
    pub autoscale: BoolVar,
    has_video: bool,
    fullscreen: bool,
    wallpaper_mode: bool,
    vout_ref: i32,

    // Aout properties
    pub audio_stereo_mode: VarChoiceModel,
    pub audio_mix_mode: VarChoiceModel,
    volume: f32,
    muted: bool,
    pub audio_device_list: AudioDeviceModel,
    pub audio_visualization: VarChoiceModel,

    // Misc
    recording: bool,
    ab_loop_state: ABLoopState,
    ab_loop_a: VlcTime,
    ab_loop_b: VlcTime,

    // Metadata / lyrics / artwork
    art_url: String,
    stats: InputStats,
    pub renderer_manager: RendererManager,
    title: String,
    artist: String,
    album: String,
    artwork: String,
    url: String,

    sylt_raw: Option<(Vec<u8>, u64)>,
    sylt_lyrics: Option<Vec<TimedText>>,
    current_lyric_index: i32,

    // Signal queue (observable output matching Qt signals)
    events: Vec<PlayerEvent>,
}

impl Default for PlayerController<InMemoryPlayerBackend> {
    fn default() -> Self {
        Self::new(InMemoryPlayerBackend::default())
    }
}

impl<B: PlayerBackend> PlayerController<B> {
    /// Port of `PlayerController::PlayerController` + `PlayerControllerPrivate::PlayerControllerPrivate`.
    pub fn new(backend: B) -> Self {
        let fullscreen = backend.is_fullscreen();
        let volume = backend.get_volume();
        Self {
            backend,
            playing_status: PlayingState::Stopped,
            name: String::new(),
            buffering: 0.0,
            rate: 1.0,
            time: VlcTime::default(),
            remaining_time: VlcDuration::default(),
            position: 0.0,
            length: VlcDuration::default(),
            high_resolution_time: SmpteTimecode::default(),
            high_resolution_time_sample: (SmpteTimecode::default(), String::new()),
            smpte_timer_request_count: 0,
            has_smpte_timer: false,
            current_item: None,
            can_restore_playback: false,
            capabilities: 0,
            video_tracks: TrackListModel::default(),
            audio_tracks: TrackListModel::default(),
            subtitle_tracks: TrackListModel::default(),
            secondary_spu_es_id: None,
            audio_delay: VlcDuration::default(),
            subtitle_delay: VlcDuration::default(),
            secondary_subtitle_delay: VlcDuration::default(),
            subtitle_fps: 1.0,
            player_time: PlayerTimerPoint::default(),
            seeking: false,
            position_timer: TimerState::default(),
            time_timer: TimerState {
                active: false,
                interval_ms: 0,
                single_shot: true,
                precise: true,
            },
            title_list: TitleListModel::default(),
            chapter_list: ChapterListModel::default(),
            has_titles: false,
            has_chapters: false,
            has_menu: false,
            is_menu: false,
            is_interactive: false,
            program_list: ProgramListModel::default(),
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
            autoscale: BoolVar::new("autoscale"),
            has_video: false,
            fullscreen,
            wallpaper_mode: false,
            vout_ref: 0,
            audio_stereo_mode: VarChoiceModel::new("stereo-mode"),
            audio_mix_mode: VarChoiceModel::new("mix-mode"),
            volume,
            muted: false,
            audio_device_list: AudioDeviceModel::default(),
            audio_visualization: VarChoiceModel::new("visual"),
            recording: false,
            ab_loop_state: ABLoopState::None,
            ab_loop_a: VlcTime::default(),
            ab_loop_b: VlcTime::default(),
            art_url: String::new(),
            stats: InputStats::default(),
            renderer_manager: RendererManager::default(),
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            artwork: String::new(),
            url: String::new(),
            sylt_raw: None,
            sylt_lyrics: None,
            current_lyric_index: -1,
            events: Vec::new(),
        }
    }

    /// Drains all emitted `PlayerEvent` signals since the last drain.
    pub fn drain_events(&mut self) -> Vec<PlayerEvent> {
        std::mem::take(&mut self.events)
    }

    /// Peeks at emitted `PlayerEvent` signals without draining.
    pub fn events(&self) -> &[PlayerEvent] {
        &self.events
    }

    fn emit(&mut self, ev: PlayerEvent) {
        self.events.push(ev);
    }

    /// Port of `PlayerControllerPrivate::isCurrentItemSynced`.
    pub fn is_current_item_synced(&self) -> bool {
        self.current_item.as_ref().map(|item| item.id) == self.backend.current_media_id()
    }

    // -----------------------------------------------------------------------
    // Private update helpers
    // -----------------------------------------------------------------------

    /// Port of `PlayerControllerPrivate::UpdateName`.
    pub fn update_name(&mut self, media: &InputItem) {
        let mut name = String::new();
        if let Some(fmt) = self.backend.input_title_format() {
            name = format_title_pattern(fmt, media);
        }

        if name.split_whitespace().next().is_none() {
            let uri = media.uri.as_str();
            if let Some(pos) = uri.rfind('/') {
                name = uri_decode(&uri[pos + 1..]);
            } else {
                name = uri.to_string();
            }
        }

        let name = name.trim().to_string();
        if self.name != name {
            self.emit(PlayerEvent::NameChanged(name.clone()));
            self.name = name;
        }
    }

    /// Port of `PlayerControllerPrivate::UpdateArt`.
    pub fn update_art(&mut self, item: &InputItem) {
        let url = Self::decode_art_url(item);
        if self.art_url == url {
            return;
        }
        self.art_url = url.clone();
        self.emit(PlayerEvent::ArtChangedUrl(url));
    }

    /// Port of `PlayerControllerPrivate::UpdateStats`.
    pub fn update_stats(&mut self, stats: InputStats) {
        self.stats = stats;
        self.emit(PlayerEvent::StatisticsUpdated(stats));
    }

    /// Port of `PlayerControllerPrivate::UpdateProgram`.
    pub fn update_program(&mut self, action: PlayerListAction, prgm: &PlayerProgram) {
        self.program_list.update_programs(action, prgm);
        let has_programs = self.program_list.count() > 1;
        if self.has_programs != has_programs {
            self.has_programs = has_programs;
            self.emit(PlayerEvent::HasProgramsChanged(has_programs));
        }
        self.encrypted = prgm.scrambled;
        self.emit(PlayerEvent::IsEncryptedChanged(prgm.scrambled));
    }

    /// Port of `PlayerControllerPrivate::UpdateTrackSelection`.
    pub fn update_track_selection(&mut self, track_id: &EsId, selected: bool) {
        match track_id.cat {
            EsCategory::Video => self.video_tracks.update_track_selection(track_id, selected),
            EsCategory::Audio => self.audio_tracks.update_track_selection(track_id, selected),
            EsCategory::Spu => self
                .subtitle_tracks
                .update_track_selection(track_id, selected),
            _ => {}
        }
    }

    /// Port of `PlayerControllerPrivate::UpdateMeta`.
    pub fn update_meta(&mut self, item: &InputItem) {
        self.title = item.meta.get("title").unwrap_or("").to_string();
        self.artist = item.meta.get("artist").unwrap_or("").to_string();
        self.album = item.meta.get("album").unwrap_or("").to_string();
        self.artwork = item.meta.get("artwork_url").unwrap_or("").to_string();

        let raw_sylt = item
            .extra_meta
            .get("sylt-data")
            .or_else(|| item.extra_meta.get("uslt-data"));

        if let Some(sylt_str) = raw_sylt {
            let new_raw = sylt_str.as_bytes().to_vec();
            let hash = hash_bytes(&new_raw);
            let changed = match &self.sylt_raw {
                Some((_, old_hash)) => *old_hash != hash,
                None => true,
            };
            if changed {
                self.sylt_raw = Some((new_raw, hash));
                self.sylt_lyrics = None;
            }
        }

        if self.sylt_raw.is_some() {
            self.emit(PlayerEvent::HasLyricsChanged(true));
            self.emit(PlayerEvent::SyltLyricsChanged);
        }

        self.emit(PlayerEvent::CurrentMetaChanged(Some(item.id)));
    }

    /// Port of `PlayerControllerPrivate::syltLyrics`.
    ///
    /// Lazily parses the raw SYLT/USLT buffer (`\x1E`-delimited entries of
    /// `<ms>\x1F<text>`) on first read and caches the resulting list.
    pub fn sylt_lyrics(&mut self) -> &[TimedText] {
        if self.sylt_lyrics.is_none() {
            let mut lyrics = Vec::new();
            if let Some((ref mut raw_bytes, _)) = self.sylt_raw {
                if !raw_bytes.is_empty() {
                    let sylt = String::from_utf8_lossy(raw_bytes).into_owned();
                    raw_bytes.clear();
                    for entry in sylt.split(SYLT_RECORD_SEP).filter(|s| !s.is_empty()) {
                        if let Some(sep) = entry.find(SYLT_UNIT_SEP) {
                            if sep > 0 {
                                let ms_str = &entry[..sep];
                                if let Ok(ms) = ms_str.parse::<i64>() {
                                    let tick = vlc_tick_from_ms(ms);
                                    let text = entry[sep + 1..].to_string();
                                    lyrics.push(TimedText::new(text, VlcTime::new(tick)));
                                }
                            }
                        }
                    }
                }
            }
            self.sylt_lyrics = Some(lyrics);
        }
        self.sylt_lyrics.as_deref().unwrap_or(&[])
    }

    /// Port of `PlayerControllerPrivate::UpdateInfo`.
    pub fn update_info(&mut self, item: &InputItem) {
        self.emit(PlayerEvent::InfoChanged(Some(item.id)));
    }

    /// Port of `PlayerControllerPrivate::UpdateVouts`.
    pub fn update_vouts(&mut self, vouts: &[u64], action: PlayerVoutAction) {
        let had_video = self.has_video;
        match action {
            PlayerVoutAction::Started => self.vout_ref += 1,
            PlayerVoutAction::Stopped => {
                if self.vout_ref > 0 {
                    self.vout_ref -= 1;
                }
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
        self.autoscale.reset_object(main_vout);

        self.emit(PlayerEvent::VoutListChanged(vouts.to_vec()));
        if had_video != self.has_video {
            let has_video = self.has_video;
            self.emit(PlayerEvent::HasVideoOutputChanged(has_video));
        }
    }

    /// Port of `PlayerControllerPrivate::UpdateSpuOrder`.
    pub fn update_spu_order(&mut self, es_id: &EsId, order: VoutOrder) {
        match order {
            VoutOrder::None => {
                if self.secondary_spu_es_id.as_ref() == Some(es_id) {
                    self.secondary_spu_es_id = None;
                }
            }
            VoutOrder::Secondary => {
                self.secondary_spu_es_id = Some(es_id.clone());
                if self.secondary_subtitle_delay.valid() {
                    self.backend.set_es_id_delay(
                        es_id,
                        self.secondary_subtitle_delay.to_vlc_tick(),
                        PlayerWhence::Absolute,
                    );
                }
            }
            VoutOrder::Primary => {}
        }
    }

    /// Port of `PlayerControllerPrivate::interpolateTime`.
    pub fn interpolate_time(&mut self, system_now: VlcTick) -> VlcResult<()> {
        if let Some((new_time, new_pos)) = self.player_time.interpolate(system_now) {
            self.time = VlcTime::new(new_time);
            self.position = new_pos;
            Ok(())
        } else {
            Err(VlcError::Generic("interpolation unavailable".into()))
        }
    }

    // -----------------------------------------------------------------------
    // Player callbacks (ports of `on_player_*` C callbacks)
    // -----------------------------------------------------------------------

    /// Port of `on_player_current_media_changed`.
    pub fn on_current_media_changed(&mut self, new_media: Option<InputItem>) {
        self.sylt_raw = None;
        self.sylt_lyrics = None;
        self.current_lyric_index = -1;
        self.emit(PlayerEvent::HasLyricsChanged(false));
        self.emit(PlayerEvent::SyltLyricsChanged);
        self.emit(PlayerEvent::CurrentLyricIndexChanged(-1));
        self.emit(PlayerEvent::CurrentLyricChanged);

        match new_media {
            None => {
                self.current_item = None;
                self.emit(PlayerEvent::InputChanged(false));
            }
            Some(item) => {
                self.update_art(&item);
                self.update_meta(&item);
                self.update_info(&item);
                self.update_name(&item);
                self.url = item.uri.clone();
                self.current_item = Some(item);
                self.can_restore_playback = false;
                self.emit(PlayerEvent::PlaybackRestoreQueried);
                self.emit(PlayerEvent::InputChanged(true));
            }
        }
    }

    /// Port of `on_player_state_changed`.
    pub fn on_state_changed(&mut self, state: PlayingState) {
        self.playing_status = state;
        match state {
            PlayingState::Started | PlayingState::Paused | PlayingState::Stopping => {}
            PlayingState::Playing => {
                let aout = self.backend.main_aout_id();
                self.audio_stereo_mode.reset_object(aout);
                self.audio_mix_mode.reset_object(aout);
                self.audio_visualization.reset_object(aout);
            }
            PlayingState::Stopped => {
                self.audio_stereo_mode.reset_object(None);
                self.audio_mix_mode.reset_object(None);
                self.audio_visualization.reset_object(None);

                self.position = 0.0;
                self.time = VlcTime::default();
                self.length = VlcDuration::default();
                self.emit(PlayerEvent::PositionUpdated {
                    position: -1.0,
                    time: VlcTime::default(),
                    length: VlcDuration::default(),
                });
                self.rate = 1.0;
                self.emit(PlayerEvent::RateChanged(1.0));
                self.name.clear();
                self.emit(PlayerEvent::NameChanged(String::new()));
                self.has_chapters = false;
                self.emit(PlayerEvent::HasChaptersChanged(false));
                self.has_titles = false;
                self.emit(PlayerEvent::HasTitlesChanged(false));
                self.has_menu = false;
                self.emit(PlayerEvent::HasMenuChanged(false));
                self.is_menu = false;
                self.emit(PlayerEvent::IsMenuChanged(false));
                self.is_interactive = false;
                self.emit(PlayerEvent::IsInteractiveChanged(false));
                self.can_restore_playback = false;
                self.emit(PlayerEvent::PlaybackRestoreQueried);

                self.teletext_available = false;
                self.emit(PlayerEvent::TeletextAvailableChanged(false));
                self.ab_loop_state = ABLoopState::None;
                self.ab_loop_a = VlcTime::default();
                self.ab_loop_b = VlcTime::default();
                let ab_a = self.ab_loop_a;
                let ab_b = self.ab_loop_b;
                self.emit(PlayerEvent::ABLoopStateChanged(ABLoopState::None));
                self.emit(PlayerEvent::ABLoopAChanged(ab_a));
                self.emit(PlayerEvent::ABLoopBChanged(ab_b));
                self.has_video = false;
                self.emit(PlayerEvent::HasVideoOutputChanged(false));
                self.emit(PlayerEvent::VoutListChanged(Vec::new()));

                self.art_url.clear();
                self.emit(PlayerEvent::ArtChangedUrl(String::new()));
                self.emit(PlayerEvent::InfoChanged(None));
                self.emit(PlayerEvent::CurrentMetaChanged(None));

                if self.sylt_raw.is_some() || self.current_lyric_index != -1 {
                    self.sylt_raw = None;
                    self.sylt_lyrics = None;
                    self.current_lyric_index = -1;
                    self.emit(PlayerEvent::HasLyricsChanged(false));
                    self.emit(PlayerEvent::SyltLyricsChanged);
                    self.emit(PlayerEvent::CurrentLyricIndexChanged(-1));
                    self.emit(PlayerEvent::CurrentLyricChanged);
                }

                self.has_programs = false;
                self.emit(PlayerEvent::HasProgramsChanged(false));
                self.encrypted = false;
                self.emit(PlayerEvent::IsEncryptedChanged(false));
                self.recording = false;
                self.emit(PlayerEvent::RecordingChanged(false));
                self.buffering = 0.0;
                self.emit(PlayerEvent::BufferingChanged(0.0));
            }
        }
        let playing_status = self.playing_status;
        self.emit(PlayerEvent::PlayingStateChanged(playing_status));
    }

    /// Port of `on_player_buffering`.
    pub fn on_buffering(&mut self, new_buffering: f32) {
        self.buffering = new_buffering;
        self.emit(PlayerEvent::BufferingChanged(new_buffering));
    }

    /// Port of `on_player_capabilities_changed`.
    pub fn on_capabilities_changed(&mut self, old_caps: u32, new_caps: u32) {
        self.capabilities = new_caps;

        let old_seekable = (old_caps & VLC_PLAYER_CAP_SEEK) != 0;
        let new_seekable = (new_caps & VLC_PLAYER_CAP_SEEK) != 0;
        if new_seekable != old_seekable {
            self.emit(PlayerEvent::SeekableChanged(new_seekable));
        }

        let old_rewindable = (old_caps & VLC_PLAYER_CAP_REWIND) != 0;
        let new_rewindable = (new_caps & VLC_PLAYER_CAP_REWIND) != 0;
        if new_rewindable != old_rewindable {
            self.emit(PlayerEvent::RewindableChanged(new_rewindable));
        }

        let old_pausable = (old_caps & VLC_PLAYER_CAP_PAUSE) != 0;
        let new_pausable = (new_caps & VLC_PLAYER_CAP_PAUSE) != 0;
        if new_pausable != old_pausable {
            self.emit(PlayerEvent::PausableChanged(new_pausable));
        }

        let old_rate = (old_caps & VLC_PLAYER_CAP_CHANGE_RATE) != 0;
        let new_rate = (new_caps & VLC_PLAYER_CAP_CHANGE_RATE) != 0;
        if new_rate != old_rate {
            self.emit(PlayerEvent::RateChangableChanged(new_rate));
        }
    }

    /// Port of `on_player_track_list_changed`.
    pub fn on_track_list_changed(&mut self, action: PlayerListAction, track: &PlayerTrack) {
        match track.es_id.cat {
            EsCategory::Video => self.video_tracks.update_tracks(action, track),
            EsCategory::Audio => self.audio_tracks.update_tracks(action, track),
            EsCategory::Spu => self.subtitle_tracks.update_tracks(action, track),
            _ => {}
        }
    }

    /// Port of `on_player_track_selection_changed`.
    pub fn on_track_selection_changed(
        &mut self,
        unselected: Option<&EsId>,
        selected: Option<&EsId>,
    ) {
        if let Some(u) = unselected {
            self.update_track_selection(u, false);
        }
        if let Some(s) = selected {
            self.update_track_selection(s, true);
        }
    }

    /// Port of `on_player_program_list_changed`.
    pub fn on_program_list_changed(&mut self, action: PlayerListAction, prgm: &PlayerProgram) {
        self.update_program(action, prgm);
    }

    /// Port of `on_player_program_selection_changed`.
    pub fn on_program_selection_changed(&mut self, unselected: i32, selected: i32) {
        self.program_list.update_program_selection(unselected, false);
        self.program_list.update_program_selection(selected, true);
    }

    /// Port of `on_player_titles_changed`.
    pub fn on_titles_changed(&mut self, titles: Vec<PlayerTitle>) {
        self.chapter_list.reset_title(None);
        let has_menu = titles
            .iter()
            .any(|t| (t.flags & VLC_PLAYER_TITLE_MENU) != 0);
        let has_titles = !titles.is_empty();
        self.title_list.reset_titles(titles);

        if has_titles != self.has_titles {
            self.has_titles = has_titles;
            self.emit(PlayerEvent::HasTitlesChanged(has_titles));
        }
        if !has_titles && self.has_chapters {
            self.has_chapters = false;
            self.emit(PlayerEvent::HasChaptersChanged(false));
        }
        if has_menu != self.has_menu {
            self.has_menu = has_menu;
            self.emit(PlayerEvent::HasMenuChanged(has_menu));
        }
    }

    /// Port of `on_player_title_selection_changed`.
    pub fn on_title_selection_changed(&mut self, new_title: Option<&PlayerTitle>, new_idx: usize) {
        let has_chapter = new_title.map(|t| !t.chapters.is_empty()).unwrap_or(false);
        self.chapter_list.reset_title(new_title);
        self.title_list.set_current(Some(new_idx));
        self.has_chapters = has_chapter;
        self.is_interactive = new_title
            .map(|t| (t.flags & VLC_PLAYER_TITLE_INTERACTIVE) != 0)
            .unwrap_or(false);
        self.is_menu = new_title
            .map(|t| (t.flags & VLC_PLAYER_TITLE_MENU) != 0)
            .unwrap_or(false);
        let is_menu = self.is_menu;
        let is_interactive = self.is_interactive;
        self.emit(PlayerEvent::IsMenuChanged(is_menu));
        self.emit(PlayerEvent::IsInteractiveChanged(is_interactive));
        self.emit(PlayerEvent::HasChaptersChanged(has_chapter));
    }

    /// Port of `on_player_chapter_selection_changed`.
    pub fn on_chapter_selection_changed(&mut self, chapter_idx: usize) {
        self.chapter_list.set_current(Some(chapter_idx));
    }

    /// Port of `on_player_teletext_menu_changed`.
    pub fn on_teletext_menu_changed(&mut self, has_teletext_menu: bool) {
        self.teletext_available = has_teletext_menu;
        self.emit(PlayerEvent::TeletextAvailableChanged(has_teletext_menu));
    }

    /// Port of `on_player_teletext_enabled_changed`.
    pub fn on_teletext_enabled_changed(&mut self, enabled: bool) {
        self.teletext_enabled = enabled;
        self.emit(PlayerEvent::TeletextEnabledChanged(enabled));
    }

    /// Port of `on_player_teletext_page_changed`.
    pub fn on_teletext_page_changed(&mut self, new_page: i32) {
        self.teletext_page = new_page;
        self.emit(PlayerEvent::TeletextPageChanged(new_page));
    }

    /// Port of `on_player_teletext_transparency_changed`.
    pub fn on_teletext_transparency_changed(&mut self, enabled: bool) {
        self.teletext_transparent = enabled;
        self.emit(PlayerEvent::TeletextTransparencyChanged(enabled));
    }

    /// Port of `on_player_category_delay_changed`.
    pub fn on_category_delay_changed(&mut self, cat: EsCategory, new_delay: VlcTick) {
        let dur = VlcDuration::new(new_delay);
        match cat {
            EsCategory::Audio => {
                self.audio_delay = dur;
                self.emit(PlayerEvent::AudioDelayChanged(dur));
            }
            EsCategory::Spu => {
                self.subtitle_delay = dur;
                self.emit(PlayerEvent::SubtitleDelayChanged(dur));
            }
            _ => {}
        }
    }

    /// Port of `on_player_track_delay_changed`.
    pub fn on_track_delay_changed(&mut self, es_id: &EsId, new_delay: VlcTick) {
        if self.secondary_spu_es_id.as_ref() == Some(es_id) {
            let dur = VlcDuration::new(new_delay);
            self.secondary_subtitle_delay = dur;
            self.emit(PlayerEvent::SecondarySubtitleDelayChanged(dur));
        }
    }

    /// Port of `on_player_associated_subs_fps_changed`.
    pub fn on_associated_subs_fps_changed(&mut self, subs_fps: f32) {
        self.subtitle_fps = subs_fps;
        self.emit(PlayerEvent::SubtitleFpsChanged(subs_fps));
    }

    /// Port of `on_player_record_changed`.
    pub fn on_record_changed(&mut self, recording: bool) {
        self.recording = recording;
        self.emit(PlayerEvent::RecordingChanged(recording));
    }

    /// Port of `on_player_atobloop_changed`.
    pub fn on_ab_loop_changed(&mut self, state: ABLoopState, time: VlcTick) {
        match state {
            ABLoopState::None => {
                let ab_a = VlcTime::default();
                let ab_b = VlcTime::default();
                self.ab_loop_a = ab_a;
                self.ab_loop_b = ab_b;
                self.emit(PlayerEvent::ABLoopAChanged(ab_a));
                self.emit(PlayerEvent::ABLoopBChanged(ab_b));
            }
            ABLoopState::A => {
                let ab_a = VlcTime::new(time);
                self.ab_loop_a = ab_a;
                self.emit(PlayerEvent::ABLoopAChanged(ab_a));
            }
            ABLoopState::B => {
                let ab_b = VlcTime::new(time);
                self.ab_loop_b = ab_b;
                self.emit(PlayerEvent::ABLoopBChanged(ab_b));
            }
        }
        self.ab_loop_state = state;
        self.emit(PlayerEvent::ABLoopStateChanged(state));
    }

    /// Port of `on_player_media_meta_changed`.
    pub fn on_media_meta_changed(&mut self, media: &InputItem) {
        self.update_name(media);
        self.update_art(media);
        self.update_meta(media);
        self.update_info(media);
    }

    /// Port of `on_player_media_epg_changed`.
    pub fn on_media_epg_changed(&mut self) {
        self.emit(PlayerEvent::EpgChanged);
    }

    /// Port of `on_player_vout_fullscreen_changed`.
    pub fn on_vout_fullscreen_changed(&mut self, vout_id: Option<u64>, is_fullscreen: bool) {
        let vouts = self.backend.vout_ids();
        if vout_id.is_none() || (vouts.len() == 1 && vout_id == vouts.first().copied()) {
            self.fullscreen = is_fullscreen;
            self.emit(PlayerEvent::FullscreenChanged(is_fullscreen));
        }
    }

    /// Port of `on_player_vout_wallpaper_mode_changed`.
    pub fn on_vout_wallpaper_mode_changed(&mut self, vout_id: Option<u64>, enabled: bool) {
        let vouts = self.backend.vout_ids();
        if vout_id.is_none() || (vouts.len() == 1 && vout_id == vouts.first().copied()) {
            self.wallpaper_mode = enabled;
            self.emit(PlayerEvent::WallpaperModeChanged(enabled));
        }
    }

    /// Port of `on_player_aout_volume_changed`.
    pub fn on_aout_volume_changed(&mut self, volume: f32) {
        self.volume = volume;
        self.emit(PlayerEvent::VolumeChanged(volume));
    }

    /// Port of `on_player_aout_mute_changed`.
    pub fn on_aout_mute_changed(&mut self, muted: bool) {
        self.muted = muted;
        self.emit(PlayerEvent::SoundMuteChanged(muted));
    }

    /// Port of `on_player_playback_restore_queried`.
    pub fn on_playback_restore_queried(&mut self) {
        self.can_restore_playback = true;
        self.emit(PlayerEvent::PlaybackRestoreQueried);
    }

    /// Port of `on_player_timer_update`.
    pub fn on_timer_update(&mut self, point: PlayerTimerPoint, system_now: VlcTick) {
        if self.seeking {
            return;
        }
        self.player_time = point;
        let mut length_or_rate_changed = false;

        if self.length.to_vlc_tick() != self.player_time.length {
            let new_len = if self.player_time.length > 0 {
                VlcDuration::new(self.player_time.length)
            } else {
                VlcDuration::default()
            };
            self.length = new_len;
            self.emit(PlayerEvent::LengthChanged(new_len));
            length_or_rate_changed = true;
        }

        if (self.rate - self.player_time.rate).abs() > f32::EPSILON {
            let new_rate = self.player_time.rate;
            self.rate = new_rate;
            self.emit(PlayerEvent::RateChanged(new_rate));
            length_or_rate_changed = true;
        }

        if self.interpolate_time(system_now).is_ok() {
            if length_or_rate_changed || !self.position_timer.is_active() {
                self.update_position();
                if self.player_time.system_date != VLC_TICK_MAX && self.player_time.rate > 0.0 {
                    let tick_per_ms = vlc_tick_from_ms(1).max(1) as f64;
                    let raw = (self.length.to_vlc_tick() as f64)
                        / (self.player_time.rate as f64)
                        / tick_per_ms;
                    let mut interval = raw as VlcTick;
                    if interval < POSITION_MIN_UPDATE_INTERVAL {
                        interval = POSITION_MIN_UPDATE_INTERVAL;
                    }
                    let ms = ms_from_vlc_tick(interval).max(1) as u64;
                    self.position_timer.start(ms);
                }
            }
            self.update_time(system_now, length_or_rate_changed);
        }
    }

    /// Port of `on_player_timer_paused`.
    pub fn on_timer_paused(&mut self, system_date: VlcTick) {
        if system_date != VLC_TICK_INVALID && self.interpolate_time(system_date).is_ok() {
            self.update_position();
            self.update_time(system_date, false);
        }
        self.position_timer.stop();
        self.time_timer.stop();
    }

    /// Port of `on_player_timer_seek`.
    pub fn on_timer_seek(&mut self, point: Option<PlayerTimerPoint>) {
        match point {
            Some(pt) => {
                self.seeking = true;
                self.player_time = pt;
                if pt.position > 0.0 {
                    self.position = pt.position;
                }
                if pt.ts != VLC_TICK_INVALID {
                    self.time = VlcTime::new(pt.ts - VLC_TICK_0);
                }
                self.update_position();
                self.update_time(VLC_TICK_INVALID, false);
                self.position_timer.stop();
                self.time_timer.stop();
            }
            None => {
                self.seeking = false;
            }
        }
    }

    /// Port of `on_player_timer_smpte_update`.
    pub fn on_timer_smpte_update(&mut self, tc: SmpteTimecode) {
        self.high_resolution_time = tc;
    }

    /// Port of `PlayerControllerPrivate::onArtFetchEnded`.
    pub fn on_art_fetch_ended(&mut self, item: &InputItem) {
        if Some(item.id) == self.backend.current_media_id() {
            self.update_art(item);
        } else {
            self.emit(PlayerEvent::ArtChangedItem(item.id));
        }
    }

    // -----------------------------------------------------------------------
    // Playback controls
    // -----------------------------------------------------------------------

    pub fn is_started(&self) -> bool {
        self.backend.is_started()
    }

    pub fn has_input(&self) -> bool {
        self.backend.current_media_id().is_some()
    }

    /// Port of `PlayerController::reverse`.
    pub fn reverse(&mut self) {
        if self.backend.can_change_rate() {
            let r = self.backend.get_rate();
            self.backend.change_rate(-r);
        }
    }

    /// Port of `PlayerController::setRate`.
    pub fn set_rate(&mut self, new_rate: f32) {
        if fuzzy_compare_f32(self.rate, new_rate) {
            return;
        }
        if self.backend.can_change_rate() {
            self.backend.change_rate(new_rate);
            self.rate = new_rate;
            self.emit(PlayerEvent::RateChanged(new_rate));
        }
    }

    pub fn slower(&mut self) {
        if self.backend.can_change_rate() {
            self.backend.decrement_rate();
        }
    }

    pub fn faster(&mut self) {
        if self.backend.can_change_rate() {
            self.backend.increment_rate();
        }
    }

    pub fn little_faster(&mut self) {
        self.backend.trigger_key_action(KeyAction::RateFasterFine);
    }

    pub fn little_slower(&mut self) {
        self.backend.trigger_key_action(KeyAction::RateSlowerFine);
    }

    pub fn normal_rate(&mut self) {
        if self.backend.can_change_rate() {
            self.backend.change_rate(1.0);
        }
    }

    pub fn set_time(&mut self, new_time: VlcTime) {
        if !self.is_current_item_synced() {
            return;
        }
        self.backend.set_time(new_time.to_vlc_tick());
    }

    pub fn set_position(&mut self, position: f64) {
        if fuzzy_compare_f64(self.position, position) {
            return;
        }
        if !self.is_current_item_synced() {
            return;
        }
        self.backend.set_position(position);
    }

    pub fn jump_fwd(&mut self) {
        if !self.is_current_item_synced() {
            return;
        }
        let sec = self.backend.short_jump_seconds();
        self.backend.jump_time(vlc_tick_from_sec(sec));
    }

    pub fn jump_bwd(&mut self) {
        if !self.is_current_item_synced() {
            return;
        }
        let sec = self.backend.short_jump_seconds();
        self.backend.jump_time(vlc_tick_from_sec(-sec));
    }

    pub fn jump_time(&mut self, time: VlcTime) {
        if !self.is_current_item_synced() {
            return;
        }
        self.backend.jump_time(time.to_vlc_tick());
    }

    pub fn jump_to_pos(&mut self, new_pos: f64) {
        if !self.is_current_item_synced() {
            return;
        }
        if self.backend.is_started() {
            self.backend.set_position(new_pos);
        }
        self.emit(PlayerEvent::SeekRequested(new_pos));
    }

    pub fn frame_next(&mut self) {
        if !self.is_current_item_synced() {
            return;
        }
        self.backend.next_video_frame();
    }

    pub fn frame_prev(&mut self) {
        if !self.is_current_item_synced() {
            return;
        }
        self.backend.prev_video_frame();
    }

    // -----------------------------------------------------------------------
    // Tracks & delays
    // -----------------------------------------------------------------------

    pub fn set_audio_delay(&mut self, delay: VlcDuration) {
        if !self.is_current_item_synced() {
            return;
        }
        self.backend
            .set_audio_delay(delay.to_vlc_tick(), PlayerWhence::Absolute);
    }

    pub fn add_audio_delay(&mut self, delay: VlcDuration) {
        self.backend
            .set_audio_delay(delay.to_vlc_tick(), PlayerWhence::Relative);
        self.emit(PlayerEvent::AudioDelayChanged(delay));
    }

    pub fn set_subtitle_delay(&mut self, delay: VlcDuration) {
        if !self.is_current_item_synced() {
            return;
        }
        self.backend
            .set_subtitle_delay(delay.to_vlc_tick(), PlayerWhence::Absolute);
    }

    pub fn add_subtitle_delay(&mut self, delay: VlcDuration) {
        self.backend
            .set_subtitle_delay(delay.to_vlc_tick(), PlayerWhence::Relative);
        self.emit(PlayerEvent::SubtitleDelayChanged(delay));
    }

    pub fn set_secondary_subtitle_delay(&mut self, delay: VlcDuration) {
        if !self.is_current_item_synced() {
            return;
        }
        if let Some(ref es_id) = self.secondary_spu_es_id {
            self.backend
                .set_es_id_delay(es_id, delay.to_vlc_tick(), PlayerWhence::Absolute);
        }
    }

    pub fn add_secondary_subtitle_delay(&mut self, delay: VlcDuration) {
        let updated = if let Some(ref es_id) = self.secondary_spu_es_id {
            self.backend
                .set_es_id_delay(es_id, delay.to_vlc_tick(), PlayerWhence::Relative);
            true
        } else {
            false
        };
        if updated {
            self.emit(PlayerEvent::SecondarySubtitleDelayChanged(delay));
        }
    }

    pub fn get_audio_delay_ms(&self) -> i64 {
        self.audio_delay.to_milliseconds()
    }

    pub fn set_audio_delay_ms(&mut self, ms: i64) {
        self.set_audio_delay(VlcDuration::from_ms(ms));
    }

    pub fn get_subtitle_delay_ms(&self) -> i64 {
        self.subtitle_delay.to_milliseconds()
    }

    pub fn set_subtitle_delay_ms(&mut self, ms: i64) {
        self.set_subtitle_delay(VlcDuration::from_ms(ms));
    }

    pub fn get_secondary_subtitle_delay_ms(&self) -> i64 {
        self.secondary_subtitle_delay.to_milliseconds()
    }

    pub fn set_secondary_subtitle_delay_ms(&mut self, ms: i64) {
        self.set_secondary_subtitle_delay(VlcDuration::from_ms(ms));
    }

    pub fn set_subtitle_fps(&mut self, fps: f32) {
        if !self.is_current_item_synced() {
            return;
        }
        self.backend.set_associated_subs_fps(fps);
    }

    // -----------------------------------------------------------------------
    // Title / chapter / menu / program / teletext
    // -----------------------------------------------------------------------

    pub fn section_prev(&mut self) {
        if !self.is_current_item_synced() || !self.backend.is_started() {
            return;
        }
        if self.backend.has_selected_chapter() {
            self.backend.select_prev_chapter();
        } else {
            self.backend.select_prev_title();
        }
    }

    pub fn section_next(&mut self) {
        if !self.is_current_item_synced() || !self.backend.is_started() {
            return;
        }
        if self.backend.has_selected_chapter() {
            self.backend.select_next_chapter();
        } else {
            self.backend.select_next_title();
        }
    }

    pub fn section_menu(&mut self) {
        if self.is_current_item_synced() && self.backend.is_started() {
            self.backend.navigate(PlayerNav::Menu);
        }
    }

    pub fn navigate_up(&mut self) {
        if self.is_current_item_synced() && self.backend.is_started() {
            self.backend.navigate(PlayerNav::Up);
        }
    }

    pub fn navigate_down(&mut self) {
        if self.is_current_item_synced() && self.backend.is_started() {
            self.backend.navigate(PlayerNav::Down);
        }
    }

    pub fn navigate_left(&mut self) {
        if self.is_current_item_synced() && self.backend.is_started() {
            self.backend.navigate(PlayerNav::Left);
        }
    }

    pub fn navigate_right(&mut self) {
        if self.is_current_item_synced() && self.backend.is_started() {
            self.backend.navigate(PlayerNav::Right);
        }
    }

    pub fn navigate_activate(&mut self) {
        if self.is_current_item_synced() && self.backend.is_started() {
            self.backend.navigate(PlayerNav::Activate);
        }
    }

    pub fn chapter_next(&mut self) {
        if self.is_current_item_synced() && self.backend.is_started() {
            self.backend.select_next_chapter();
        }
    }

    pub fn chapter_prev(&mut self) {
        if self.is_current_item_synced() && self.backend.is_started() {
            self.backend.select_prev_chapter();
        }
    }

    pub fn title_next(&mut self) {
        if self.is_current_item_synced() && self.backend.is_started() {
            self.backend.select_next_title();
        }
    }

    pub fn title_prev(&mut self) {
        if self.is_current_item_synced() && self.backend.is_started() {
            self.backend.select_prev_title();
        }
    }

    pub fn change_program(&mut self, program: i32) {
        if self.is_current_item_synced() && self.backend.is_started() {
            self.backend.select_program(program);
        }
    }

    pub fn enable_teletext(&mut self, enable: bool) {
        if self.is_current_item_synced() && self.backend.is_started() {
            self.backend.set_teletext_enabled(enable);
        }
    }

    pub fn set_teletext_page(&mut self, page: i32) {
        if self.is_current_item_synced() && self.backend.is_teletext_enabled() {
            self.backend.select_teletext_page(page);
        }
    }

    pub fn set_teletext_transparency(&mut self, transparent: bool) {
        if self.is_current_item_synced() && self.backend.is_teletext_enabled() {
            self.backend.set_teletext_transparency(transparent);
        }
    }

    // -----------------------------------------------------------------------
    // Vout / Aout controls
    // -----------------------------------------------------------------------

    pub fn set_fullscreen(&mut self, new_val: bool) {
        self.backend.set_fullscreen(new_val);
    }

    pub fn toggle_fullscreen(&mut self) {
        let target = !self.fullscreen;
        self.set_fullscreen(target);
    }

    pub fn set_wallpaper_mode(&mut self, new_val: bool) {
        self.backend.set_wallpaper_mode(new_val);
    }

    pub fn get_autoscale(&self) -> bool {
        self.autoscale.value
    }

    pub fn set_autoscale(&mut self, new_val: bool) {
        if self.autoscale.value != new_val {
            self.autoscale.value = new_val;
            self.emit(PlayerEvent::AutoscaleChanged(new_val));
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.backend.set_volume(volume);
    }

    pub fn set_volume_up(&mut self, steps: i32) {
        self.backend.increment_volume(steps);
    }

    pub fn set_volume_down(&mut self, steps: i32) {
        self.backend.decrement_volume(steps);
    }

    pub fn set_muted(&mut self, muted: bool) {
        if self.muted == muted {
            return;
        }
        self.backend.set_muted(muted);
    }

    pub fn toggle_muted(&mut self) {
        let target = !self.muted;
        self.set_muted(target);
    }

    pub fn has_audio_visualization(&self) -> bool {
        self.audio_visualization.has_current()
    }

    // -----------------------------------------------------------------------
    // Position / time / lyrics updates
    // -----------------------------------------------------------------------

    pub fn update_position(&mut self) {
        let position = self.position;
        let time = self.time;
        let length = self.length;
        self.emit(PlayerEvent::PositionChanged(position));
        self.emit(PlayerEvent::PositionUpdated {
            position,
            time,
            length,
        });
    }

    pub fn update_position_from_timer(&mut self, system_now: VlcTick) {
        if self.interpolate_time(system_now).is_ok() {
            self.update_position();
        }
    }

    pub fn update_time(&mut self, system_now: VlcTick, force_update: bool) {
        let time = self.time;
        self.emit(PlayerEvent::TimeChanged(time));
        let remaining = if self.time.valid() && self.length.valid() && self.time.0 <= self.length.0
        {
            VlcDuration::new(self.length.0 - self.time.0)
        } else {
            VlcDuration::default()
        };
        self.remaining_time = remaining;
        self.emit(PlayerEvent::RemainingTimeChanged(remaining));

        if self.sylt_raw.is_some() && self.time.valid() {
            let current_time = self.time.to_vlc_tick();
            let _ = self.sylt_lyrics();
            let mut current_index: i32 = -1;
            if let Some(ref lyrics) = self.sylt_lyrics {
                for (i, entry) in lyrics.iter().enumerate() {
                    if entry.time.to_vlc_tick().saturating_sub(1) > current_time {
                        break;
                    }
                    current_index = i as i32;
                }
            }
            if current_index != self.current_lyric_index {
                self.current_lyric_index = current_index;
                self.emit(PlayerEvent::CurrentLyricIndexChanged(current_index));
                self.emit(PlayerEvent::CurrentLyricChanged);
            }
        }

        if system_now != VLC_TICK_INVALID
            && self.player_time.system_date != VLC_TICK_MAX
            && (force_update || !self.time_timer.is_active())
        {
            let next_update_date = self.player_time.next_interval_date(
                system_now,
                self.time.to_vlc_tick(),
                vlc_tick_from_sec(1),
            );
            let next_update_interval = next_update_date.saturating_sub(system_now);
            if next_update_interval > 0 {
                let ms = ms_from_vlc_tick(next_update_interval).max(0) as u64;
                self.time_timer
                    .start(ms.saturating_add(TIME_TIMER_IMPRECISION_DELAY_MS));
            }
        }
    }

    pub fn update_time_from_timer(&mut self, system_now: VlcTick) {
        if self.interpolate_time(system_now).is_ok() {
            self.update_time(system_now, false);
        }
    }

    pub fn restore_playback_pos(&mut self) {
        if !self.is_current_item_synced() {
            return;
        }
        self.backend.restore_playback_pos();
    }

    pub fn acknowledge_restore_callback(&mut self) {
        if self.can_restore_playback {
            self.can_restore_playback = false;
            self.emit(PlayerEvent::PlaybackRestoreQueried);
        }
    }

    // -----------------------------------------------------------------------
    // Misc (AB loop, recording, visualization, SMPTE timer, snapshot, art)
    // -----------------------------------------------------------------------

    pub fn set_ab_loop_state(&mut self, state: ABLoopState) {
        self.backend.set_ab_loop(state);
    }

    pub fn toggle_ab_loop_state(&mut self) {
        match self.ab_loop_state {
            ABLoopState::None => self.set_ab_loop_state(ABLoopState::A),
            ABLoopState::A => self.set_ab_loop_state(ABLoopState::B),
            ABLoopState::B => self.set_ab_loop_state(ABLoopState::None),
        }
    }

    pub fn set_recording(&mut self, recording: bool) {
        self.backend.set_recording_enabled(recording);
    }

    pub fn toggle_record(&mut self) {
        let target = !self.recording;
        self.set_recording(target);
    }

    /// Port of `PlayerController::toggleVisualization`.
    pub fn toggle_visualization(&mut self, pick_index: Option<usize>) {
        let count = self.audio_visualization.row_count();
        if count < 1 {
            return;
        }
        let had = self.has_audio_visualization();
        if !self.audio_visualization.has_current() || self.audio_visualization.current_row() == 0 {
            let row = match pick_index {
                Some(idx) => idx % count,
                None => {
                    if count > 1 {
                        1
                    } else {
                        0
                    }
                }
            };
            self.audio_visualization.set_checked_row(row);
        } else {
            self.audio_visualization.set_checked_row(0);
        }
        let now_has = self.has_audio_visualization();
        if had != now_has {
            self.emit(PlayerEvent::HasAudioVisualizationChanged(now_has));
        }
    }

    pub fn request_add_smpte_timer(&mut self) {
        self.smpte_timer_request_count += 1;
        if self.smpte_timer_request_count == 1 && !self.has_smpte_timer {
            self.has_smpte_timer = self.backend.smpte_timer_add();
        }
    }

    pub fn request_remove_smpte_timer(&mut self) {
        if self.smpte_timer_request_count == 0 {
            return;
        }
        self.smpte_timer_request_count -= 1;
        if self.smpte_timer_request_count == 0 && self.has_smpte_timer {
            self.backend.smpte_timer_remove();
            self.has_smpte_timer = false;
        }
    }

    pub fn snapshot(&mut self) {
        if let Some(vout_id) = self.backend.main_vout_id() {
            self.backend.trigger_snapshot(vout_id);
        }
    }

    /// Port of `PlayerController::highResolutionTime`.
    pub fn high_resolution_time(&mut self) -> &str {
        let sample = self.high_resolution_time;
        let last = &self.high_resolution_time_sample.0;
        if sample != *last || self.high_resolution_time_sample.1.is_empty() {
            self.high_resolution_time_sample.1 = sample.format();
            self.high_resolution_time_sample.0 = sample;
        }
        &self.high_resolution_time_sample.1
    }

    /// Port of `PlayerController::decodeArtURL`.
    pub fn decode_art_url(item: &InputItem) -> String {
        let Some(raw) = item
            .art_url
            .as_deref()
            .or_else(|| item.meta.get("artwork_url"))
        else {
            return String::new();
        };
        uri_to_path(raw)
    }

    /// Port of `PlayerController::setArt`.
    pub fn set_art(&mut self, item: &mut InputItem, file_url: String) {
        if self.has_input() {
            if let Some(cache_dir) = self.backend.cache_dir() {
                let old_url = Self::decode_art_url(item);
                if old_url.starts_with(cache_dir) {
                    let _ = std::fs::remove_file(&old_url);
                }
            }
            item.set_art_url(file_url);
            self.update_art(item);
        }
    }

    /// Port of `PlayerController::refreshMediaMeta`.
    pub fn refresh_media_meta(&mut self, item: &InputItem) {
        if Some(item.id) != self.backend.current_media_id() {
            return;
        }
        self.update_name(item);
        self.update_art(item);
        self.update_meta(item);
        self.update_info(item);
    }

    pub fn associate_subtitle_file(&mut self, uri: &str) -> bool {
        self.add_associated_media(EsCategory::Spu, uri, true, true, true)
            .is_ok()
    }

    pub fn add_associated_media(
        &mut self,
        cat: EsCategory,
        uri: &str,
        select: bool,
        notify: bool,
        check_ext: bool,
    ) -> VlcResult<()> {
        self.backend
            .add_associated_media(cat, uri, select, notify, check_ext)
    }

    // -----------------------------------------------------------------------
    // Property getters
    // -----------------------------------------------------------------------

    pub fn get_playing_state(&self) -> PlayingState {
        self.playing_status
    }
    pub fn get_name(&self) -> &str {
        &self.name
    }
    pub fn get_time(&self) -> VlcTime {
        self.time
    }
    pub fn get_remaining_time(&self) -> VlcDuration {
        self.remaining_time
    }
    pub fn get_position(&self) -> f64 {
        self.position
    }
    pub fn get_length(&self) -> VlcDuration {
        self.length
    }
    pub fn get_audio_delay(&self) -> VlcDuration {
        self.audio_delay
    }
    pub fn get_subtitle_delay(&self) -> VlcDuration {
        self.subtitle_delay
    }
    pub fn get_secondary_subtitle_delay(&self) -> VlcDuration {
        self.secondary_subtitle_delay
    }
    pub fn is_seekable(&self) -> bool {
        (self.capabilities & VLC_PLAYER_CAP_SEEK) != 0
    }
    pub fn is_rewindable(&self) -> bool {
        (self.capabilities & VLC_PLAYER_CAP_REWIND) != 0
    }
    pub fn is_pausable(&self) -> bool {
        (self.capabilities & VLC_PLAYER_CAP_PAUSE) != 0
    }
    pub fn is_rate_changable(&self) -> bool {
        (self.capabilities & VLC_PLAYER_CAP_CHANGE_RATE) != 0
    }
    pub fn can_restore_playback(&self) -> bool {
        self.can_restore_playback
    }
    pub fn get_subtitle_fps(&self) -> f32 {
        self.subtitle_fps
    }
    pub fn has_video_output(&self) -> bool {
        self.has_video
    }
    pub fn get_buffering(&self) -> f32 {
        self.buffering
    }
    pub fn get_volume(&self) -> f32 {
        self.volume
    }
    pub fn is_muted(&self) -> bool {
        self.muted
    }
    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }
    pub fn get_wallpaper_mode(&self) -> bool {
        self.wallpaper_mode
    }
    pub fn get_rate(&self) -> f32 {
        self.rate
    }
    pub fn has_titles(&self) -> bool {
        self.has_titles
    }
    pub fn has_chapters(&self) -> bool {
        self.has_chapters
    }
    pub fn has_menu(&self) -> bool {
        self.has_menu
    }
    pub fn is_menu(&self) -> bool {
        self.is_menu
    }
    pub fn is_interactive(&self) -> bool {
        self.is_interactive
    }
    pub fn has_programs(&self) -> bool {
        self.has_programs
    }
    pub fn is_encrypted(&self) -> bool {
        self.encrypted
    }
    pub fn is_recording(&self) -> bool {
        self.recording
    }
    pub fn get_ab_loop_state(&self) -> ABLoopState {
        self.ab_loop_state
    }
    pub fn get_ab_loop_a(&self) -> VlcTime {
        self.ab_loop_a
    }
    pub fn get_ab_loop_b(&self) -> VlcTime {
        self.ab_loop_b
    }
    pub fn is_teletext_enabled(&self) -> bool {
        self.teletext_enabled
    }
    pub fn is_teletext_available(&self) -> bool {
        self.teletext_available
    }
    pub fn get_teletext_page(&self) -> i32 {
        self.teletext_page
    }
    pub fn get_teletext_transparency(&self) -> bool {
        self.teletext_transparent
    }
    pub fn get_title(&self) -> &str {
        &self.title
    }
    pub fn get_artist(&self) -> &str {
        &self.artist
    }
    pub fn get_album(&self) -> &str {
        &self.album
    }
    pub fn get_artwork(&self) -> &str {
        &self.artwork
    }
    pub fn get_url(&self) -> &str {
        &self.url
    }
    pub fn has_lyrics(&self) -> bool {
        self.sylt_raw.is_some()
    }
    pub fn get_current_lyric_index(&self) -> i32 {
        self.current_lyric_index
    }

    pub fn get_current_lyric(&mut self) -> Option<TimedText> {
        if self.current_lyric_index < 0 {
            return None;
        }
        let idx = self.current_lyric_index as usize;
        let lyrics = self.sylt_lyrics();
        lyrics.get(idx).cloned()
    }
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

fn fuzzy_compare_f32(a: f32, b: f32) -> bool {
    (a - b).abs() * 100_000.0 <= a.abs().min(b.abs())
}

fn fuzzy_compare_f64(a: f64, b: f64) -> bool {
    (a - b).abs() * 1_000_000_000_000.0 <= a.abs().min(b.abs())
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// Minimal `vlc_uri_decode` equivalent for filename fallback in `UpdateName`.
pub fn uri_decode(input: &str) -> String {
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

/// Minimal `vlc_uri2path` equivalent for `decodeArtURL`.
pub fn uri_to_path(uri: &str) -> String {
    if let Some(rest) = uri.strip_prefix("file://") {
        let path_part = rest.strip_prefix("localhost").unwrap_or(rest);
        uri_decode(path_part)
    } else {
        uri.to_string()
    }
}

/// Minimal `vlc_strfplayer`-compatible formatter for common `$t`, `$a`, `$b`, `$N` tokens.
fn format_title_pattern(fmt: &str, item: &InputItem) -> String {
    let mut out = String::with_capacity(fmt.len());
    let mut chars = fmt.chars();
    while let Some(c) = chars.next() {
        if c == '$' {
            match chars.next() {
                Some('t') => out.push_str(item.meta.get("title").unwrap_or("")),
                Some('a') => out.push_str(item.meta.get("artist").unwrap_or("")),
                Some('b') => out.push_str(item.meta.get("album").unwrap_or("")),
                Some('N') => out.push_str(&item.name),
                Some(other) => {
                    out.push('$');
                    out.push(other);
                }
                None => out.push('$'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sylt_lyrics_lazy_parsing_and_sync() {
        let mut pc = PlayerController::default();
        let mut item = InputItem::new(42, "file:///music/song%20one.mp3");
        item.meta.set("title", "Song One");
        item.meta.set("artist", "Artist A");
        item.extra_meta.insert(
            "sylt-data".to_string(),
            format!(
                "1000{u}First line{r}5000{u}Second line{r}10000{u}Third line",
                u = SYLT_UNIT_SEP,
                r = SYLT_RECORD_SEP
            ),
        );
        pc.backend.current_media = Some(42);
        pc.on_current_media_changed(Some(item));

        assert!(pc.has_lyrics());
        assert_eq!(pc.get_name(), "song one.mp3");
        assert_eq!(pc.get_title(), "Song One");
        assert_eq!(pc.get_artist(), "Artist A");

        pc.on_timer_update(
            PlayerTimerPoint {
                position: 0.2,
                rate: 1.0,
                ts: VLC_TICK_0 + vlc_tick_from_ms(5500),
                length: vlc_tick_from_ms(20_000),
                system_date: 1_000_000,
            },
            1_000_000,
        );

        assert_eq!(pc.get_current_lyric_index(), 1);
        let cur = pc.get_current_lyric().expect("current lyric");
        assert_eq!(cur.text, "Second line");
        assert_eq!(cur.time.to_milliseconds(), 5000);
    }

    #[test]
    fn test_ab_loop_and_capabilities_state_transitions() {
        let mut pc = PlayerController::default();
        pc.drain_events();

        pc.on_capabilities_changed(0, VLC_PLAYER_CAP_SEEK | VLC_PLAYER_CAP_PAUSE);
        assert!(pc.is_seekable());
        assert!(pc.is_pausable());
        assert!(!pc.is_rewindable());

        pc.toggle_ab_loop_state();
        assert_eq!(pc.backend.ab_loop, ABLoopState::A);
        pc.on_ab_loop_changed(ABLoopState::A, vlc_tick_from_sec(12));
        assert_eq!(pc.get_ab_loop_state(), ABLoopState::A);
        assert_eq!(pc.get_ab_loop_a().to_vlc_tick(), vlc_tick_from_sec(12));

        pc.toggle_ab_loop_state();
        assert_eq!(pc.backend.ab_loop, ABLoopState::B);
        pc.on_ab_loop_changed(ABLoopState::B, vlc_tick_from_sec(24));
        assert_eq!(pc.get_ab_loop_state(), ABLoopState::B);

        pc.toggle_ab_loop_state();
        assert_eq!(pc.backend.ab_loop, ABLoopState::None);
    }

    #[test]
    fn test_smpte_formatting_and_timer_stop_reset() {
        let mut pc = PlayerController::default();
        pc.request_add_smpte_timer();
        assert!(pc.backend.smpte_active);

        pc.on_timer_smpte_update(SmpteTimecode {
            hours: 1,
            minutes: 2,
            seconds: 3,
            frames: 24,
            frame_resolution: 30,
            drop_frame: true,
        });
        assert_eq!(pc.high_resolution_time(), "01:02:03.24");

        pc.on_timer_smpte_update(SmpteTimecode {
            hours: 0,
            minutes: 45,
            seconds: 9,
            frames: 7,
            frame_resolution: 25,
            drop_frame: false,
        });
        assert_eq!(pc.high_resolution_time(), "00:45:09:07");

        pc.request_remove_smpte_timer();
        assert!(!pc.backend.smpte_active);

        pc.on_state_changed(PlayingState::Stopped);
        assert_eq!(pc.get_playing_state(), PlayingState::Stopped);
        assert_eq!(pc.get_rate(), 1.0);
        assert!(!pc.has_titles());
        assert!(!pc.is_recording());
    }

    #[test]
    fn test_vout_spu_order_and_track_updates() {
        let mut pc = PlayerController::default();
        let vout_es = EsId::new("video/0", EsCategory::Video);
        let spu2 = EsId::new("spu/1", EsCategory::Spu);

        pc.on_track_list_changed(
            PlayerListAction::Added,
            &PlayerTrack {
                es_id: vout_es.clone(),
                name: "H264".to_string(),
                selected: false,
            },
        );
        pc.on_track_selection_changed(None, Some(&vout_es));
        assert!(pc.video_tracks.tracks[0].selected);

        pc.set_secondary_subtitle_delay(VlcDuration::from_ms(250));
        pc.on_track_delay_changed(&spu2, vlc_tick_from_ms(250));
        // Not bound yet
        assert_eq!(pc.get_secondary_subtitle_delay_ms(), 0);

        pc.update_spu_order(&spu2, VoutOrder::Secondary);
        pc.on_track_delay_changed(&spu2, vlc_tick_from_ms(250));
        assert_eq!(pc.get_secondary_subtitle_delay_ms(), 250);

        pc.update_vouts(&[101], PlayerVoutAction::Started);
        assert!(pc.has_video_output());
        pc.update_vouts(&[], PlayerVoutAction::Stopped);
        assert!(!pc.has_video_output());
    }
}
