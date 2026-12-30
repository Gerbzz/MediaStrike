//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/player/player_controller.hpp`.
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//!
//! Upstream file: `modules/gui/qt/player/player_controller.hpp`
//! License: GPL-2.0-or-later (compatible with VLC / MediaStrike pure-Rust port)
//!
//! This module provides the pure-Rust `PlayerController` state machine,
//! playback/track/title/program/teletext/vout/aout/A-B loop/lyric controls,
//! `TimedText`, `PlayerHighResolutionTimeUpdater`, and `MainPlayerController`
//! singleton wrapper without Qt or C FFI dependencies.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::*;

/// Player capability flag: seeking is supported.
pub const PLAYER_CAP_SEEK: u32 = 1 << 0;
/// Player capability flag: pausing is supported.
pub const PLAYER_CAP_PAUSE: u32 = 1 << 1;
/// Player capability flag: playback rate changes are supported.
pub const PLAYER_CAP_CHANGE_RATE: u32 = 1 << 2;
/// Player capability flag: rewinding / negative rate is supported.
pub const PLAYER_CAP_REWIND: u32 = 1 << 3;

/// Default step for `set_volume_up` / `set_volume_down` (5% per step).
pub const DEFAULT_VOLUME_STEP: f32 = 0.05;
/// Maximum allowed volume ratio in Qt player controller (200%).
pub const MAX_VOLUME: f32 = 2.0;
/// Default jump duration in ticks (10 seconds).
pub const DEFAULT_JUMP_TICKS: VlcTick = vlc_tick_from_sec(10);
/// Minimum playback rate supported by player controller.
pub const MIN_PLAYBACK_RATE: f32 = 0.03125;
/// Maximum playback rate supported by player controller.
pub const MAX_PLAYBACK_RATE: f32 = 64.0;

/// Metadata key for artwork URL inside `VlcMeta`.
pub const META_KEY_ARTWORK_URL: &str = "artwork_url";
/// Metadata key for title inside `VlcMeta`.
pub const META_KEY_TITLE: &str = "title";
/// Metadata key for artist inside `VlcMeta`.
pub const META_KEY_ARTIST: &str = "artist";
/// Metadata key for album inside `VlcMeta`.
pub const META_KEY_ALBUM: &str = "album";

/// A-B loop state (`PlayerController::ABLoopState` / `enum vlc_player_abloop`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum ABLoopState {
    #[default]
    None = 0,
    A = 1,
    B = 2,
}

/// Playback state (`PlayerController::PlayingState` / `enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum PlayingState {
    #[default]
    Stopped = 0,
    Started = 1,
    Playing = 2,
    Paused = 3,
    Stopping = 4,
}

/// Teletext navigation keys (`PlayerController::Telekeys` / `VLC_PLAYER_TELETEXT_KEY_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum Telekeys {
    Red = (b'r' as u32) << 16,
    Green = (b'g' as u32) << 16,
    Yellow = (b'y' as u32) << 16,
    Blue = (b'b' as u32) << 16,
    Index = (b'i' as u32) << 16,
}

impl Telekeys {
    /// Convert a raw teletext page/key value into a `Telekeys` variant if it matches.
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            x if x == Self::Red as u32 => Some(Self::Red),
            x if x == Self::Green as u32 => Some(Self::Green),
            x if x == Self::Yellow as u32 => Some(Self::Yellow),
            x if x == Self::Blue as u32 => Some(Self::Blue),
            x if x == Self::Index as u32 => Some(Self::Index),
            _ => None,
        }
    }
}

/// Duration wrapper mirroring `VLCDuration` from `util/vlctick.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcDuration {
    ticks: VlcTick,
    valid: bool,
}

impl Default for VlcDuration {
    fn default() -> Self {
        Self::invalid()
    }
}

impl VlcDuration {
    /// Create an invalid/unset duration.
    pub const fn invalid() -> Self {
        Self {
            ticks: VLC_TICK_INVALID,
            valid: false,
        }
    }

    /// Create a valid duration from VLC ticks (`VLC_TICK_INVALID` marks invalid).
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        if ticks == VLC_TICK_INVALID {
            Self::invalid()
        } else {
            Self { ticks, valid: true }
        }
    }

    /// Create a valid duration from milliseconds (0 ms is valid).
    pub const fn from_ms(ms: i64) -> Self {
        Self {
            ticks: vlc_tick_from_ms(ms),
            valid: true,
        }
    }

    /// Create a valid duration from seconds (0 s is valid).
    pub const fn from_sec(sec: i64) -> Self {
        Self {
            ticks: vlc_tick_from_sec(sec),
            valid: true,
        }
    }

    /// Return whether this duration holds a valid value.
    pub const fn valid(self) -> bool {
        self.valid
    }

    /// Raw VLC ticks.
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Convert to milliseconds (0 if invalid).
    pub const fn as_milliseconds(self) -> i64 {
        if self.valid {
            ms_from_vlc_tick(self.ticks)
        } else {
            0
        }
    }

    /// Convert to whole seconds (0 if invalid).
    pub const fn as_seconds(self) -> i64 {
        if self.valid {
            sec_from_vlc_tick(self.ticks)
        } else {
            0
        }
    }

    /// Scale a duration by a factor, preserving invalidity.
    pub fn scale(self, factor: f32) -> Self {
        if !self.valid || !factor.is_finite() {
            return Self::invalid();
        }
        Self {
            ticks: (self.ticks as f64 * factor as f64).round() as VlcTick,
            valid: true,
        }
    }

    /// Add two durations if both are valid.
    pub const fn checked_add(self, rhs: Self) -> Self {
        if self.valid && rhs.valid {
            Self {
                ticks: self.ticks.saturating_add(rhs.ticks),
                valid: true,
            }
        } else {
            Self::invalid()
        }
    }
}

/// Time point wrapper mirroring `VLCTime` from `util/vlctick.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VlcTime {
    ticks: VlcTick,
}

impl Default for VlcTime {
    fn default() -> Self {
        Self::invalid()
    }
}

impl VlcTime {
    /// Create an invalid time point (`VLC_TICK_INVALID`).
    pub const fn invalid() -> Self {
        Self {
            ticks: VLC_TICK_INVALID,
        }
    }

    /// Create a time point from raw VLC ticks.
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks }
    }

    /// Create a time point from a valid `VlcDuration` relative to `VLC_TICK_0`.
    pub const fn from_duration(dur: VlcDuration) -> Self {
        if dur.valid() {
            Self {
                ticks: VLC_TICK_0.saturating_add(dur.to_vlc_tick()),
            }
        } else {
            Self::invalid()
        }
    }

    /// Return whether this time point is valid.
    pub const fn valid(self) -> bool {
        self.ticks != VLC_TICK_INVALID
    }

    /// Raw VLC ticks.
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Milliseconds relative to `VLC_TICK_0` (0 if invalid).
    pub const fn as_milliseconds(self) -> i64 {
        if self.valid() {
            ms_from_vlc_tick(self.ticks - VLC_TICK_0)
        } else {
            0
        }
    }

    /// Whole seconds relative to `VLC_TICK_0` (0 if invalid).
    pub const fn as_seconds(self) -> i64 {
        if self.valid() {
            sec_from_vlc_tick(self.ticks - VLC_TICK_0)
        } else {
            0
        }
    }

    /// Difference between two time points as a `VlcDuration`.
    pub const fn elapsed_since(self, earlier: Self) -> VlcDuration {
        if self.valid() && earlier.valid() {
            VlcDuration {
                ticks: self.ticks.saturating_sub(earlier.ticks),
                valid: true,
            }
        } else {
            VlcDuration::invalid()
        }
    }
}

/// Timed lyric / text entry (`TimedText`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TimedText {
    text: String,
    time: VlcTime,
}

impl TimedText {
    /// Construct a new `TimedText` entry.
    pub fn new(text: impl Into<String>, time: VlcTime) -> Self {
        Self {
            text: text.into(),
            time,
        }
    }

    /// Return the lyric or text string.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Return the associated timestamp.
    pub const fn time(&self) -> VlcTime {
        self.time
    }
}

/// Shared video output handle (`SharedVOutThread`).
#[derive(Debug, Clone, Default)]
pub struct VOutThreadState {
    pub id: u64,
    pub fullscreen: bool,
    pub wallpaper_mode: bool,
    pub autoscale: bool,
    pub snapshot_count: u64,
}

pub type SharedVOutThread = Arc<Mutex<VOutThreadState>>;
pub type VOutThreadList = Vec<SharedVOutThread>;

/// Shared audio output handle (`SharedAOut`).
#[derive(Debug, Clone, Default)]
pub struct AOutState {
    pub volume: f32,
    pub muted: bool,
    pub device_id: Option<String>,
}

pub type SharedAOut = Arc<Mutex<AOutState>>;

/// Media input item metadata and URI (`input_item_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub meta: VlcMeta,
    pub duration: VlcDuration,
    pub art_fetched: bool,
}

impl InputItem {
    /// Construct a new `InputItem` with a given ID and URI.
    pub fn new(id: u64, uri: impl Into<String>) -> Self {
        let uri_str = uri.into();
        let name = uri_str
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(&uri_str)
            .to_string();
        Self {
            id,
            uri: uri_str,
            name,
            meta: VlcMeta::new(),
            duration: VlcDuration::invalid(),
            art_fetched: false,
        }
    }
}

/// Playback input statistics (`input_stats_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq)]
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

/// Entry in a `TrackListModel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackEntry {
    pub id: String,
    pub name: String,
    pub category: EsCategory,
    pub selected: bool,
}

/// Track list model (`TrackListModel`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackListModel {
    pub category: EsCategory,
    pub tracks: Vec<TrackEntry>,
}

impl TrackListModel {
    pub fn new(category: EsCategory) -> Self {
        Self {
            category,
            tracks: Vec::new(),
        }
    }

    pub fn count(&self) -> usize {
        self.tracks.len()
    }

    pub fn update_selection(&mut self, track_id: &str, selected: bool) {
        for track in &mut self.tracks {
            if track.id == track_id {
                track.selected = selected;
            }
        }
    }
}

/// Entry in `TitleListModel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleEntry {
    pub index: usize,
    pub name: String,
    pub length: VlcDuration,
    pub is_menu: bool,
    pub is_interactive: bool,
}

/// Title list model (`TitleListModel`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TitleListModel {
    pub titles: Vec<TitleEntry>,
    pub current_index: Option<usize>,
}

impl TitleListModel {
    pub fn count(&self) -> usize {
        self.titles.len()
    }
}

/// Entry in `ChapterListModel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterEntry {
    pub index: usize,
    pub name: String,
    pub time: VlcTime,
}

/// Chapter list model (`ChapterListModel`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChapterListModel {
    pub chapters: Vec<ChapterEntry>,
    pub current_index: Option<usize>,
}

impl ChapterListModel {
    pub fn count(&self) -> usize {
        self.chapters.len()
    }
}

/// Entry in `ProgramListModel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramEntry {
    pub group_id: i32,
    pub name: String,
    pub selected: bool,
    pub scrambled: bool,
}

/// Program list model (`ProgramListModel`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgramListModel {
    pub programs: Vec<ProgramEntry>,
}

impl ProgramListModel {
    pub fn count(&self) -> usize {
        self.programs.len()
    }

    pub fn select(&mut self, group_id: i32) -> bool {
        let mut found = false;
        for program in &mut self.programs {
            if program.group_id == group_id {
                program.selected = true;
                found = true;
            } else {
                program.selected = false;
            }
        }
        found
    }
}

/// Entry in `AudioDeviceModel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDeviceEntry {
    pub id: String,
    pub description: String,
    pub selected: bool,
}

/// Audio device model (`AudioDeviceModel`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioDeviceModel {
    pub devices: Vec<AudioDeviceEntry>,
}

/// Choice item in `VlcVarChoiceModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct VarChoiceEntry {
    pub label: String,
    pub value: VlcValue,
    pub selected: bool,
}

/// Variable choice list model (`VLCVarChoiceModel`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcVarChoiceModel {
    pub var_name: String,
    pub choices: Vec<VarChoiceEntry>,
}

impl VlcVarChoiceModel {
    pub fn new(var_name: impl Into<String>) -> Self {
        Self {
            var_name: var_name.into(),
            choices: Vec::new(),
        }
    }

    pub fn has_choices(&self) -> bool {
        !self.choices.is_empty()
    }

    pub fn toggle_next(&mut self) -> Option<&VarChoiceEntry> {
        if self.choices.is_empty() {
            return None;
        }
        let current = self.choices.iter().position(|c| c.selected).unwrap_or(0);
        let next = (current + 1) % self.choices.len();
        for (idx, item) in self.choices.iter_mut().enumerate() {
            item.selected = idx == next;
        }
        self.choices.get(next)
    }
}

/// Renderer manager state (`RendererManager`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RendererManager {
    pub active_renderer: Option<String>,
    pub available_renderers: Vec<String>,
}

/// SMPTE timecode representation (`vlc_player_timer_smpte_timecode`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct SmpteTimecode {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub frames: u32,
    pub drop_frame: bool,
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sep = if self.drop_frame { ';' } else { ':' };
        write!(
            f,
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

/// Player timer point (`vlc_player_timer_point`) used for time interpolation.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PlayerTimerPoint {
    pub position: f64,
    pub rate: f64,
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
            system_date: VLC_TICK_INVALID,
        }
    }
}

impl PlayerTimerPoint {
    /// Interpolate playback tick at `system_now` following `vlc_player_timer_point_Interpolate`.
    pub fn interpolate(&self, system_now: VlcTick) -> Option<VlcTick> {
        if self.ts == VLC_TICK_INVALID {
            return None;
        }
        if self.system_date == VLC_TICK_INVALID || self.rate == 0.0 {
            return Some(self.ts);
        }
        let drift = (system_now.saturating_sub(self.system_date) as f64) * self.rate;
        let mut out = self.ts.saturating_add(drift.round() as VlcTick);
        if out < VLC_TICK_0 {
            out = VLC_TICK_0;
        }
        if self.length != VLC_TICK_INVALID && out > self.length {
            out = self.length;
        }
        Some(out)
    }
}

/// Signals emitted by `PlayerController` (mirrors Qt `signals:` section).
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerSignal {
    PlayingStateChanged(PlayingState),
    InputChanged(bool),
    NameChanged(String),
    BufferingChanged(f32),
    RateChanged(f32),
    TimeChanged(VlcTime),
    RemainingTimeChanged(VlcTime),
    PositionChanged(f64),
    LengthChanged(VlcDuration),
    PositionUpdated {
        pos: f64,
        time: VlcTime,
        length: VlcDuration,
    },
    SeekRequested(f64),
    SeekableChanged(bool),
    RewindableChanged(bool),
    PausableChanged(bool),
    RecordableChanged(bool),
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
    VoutListChanged(usize),
    VolumeChanged(f32),
    SoundMuteChanged(bool),
    HasAudioVisualizationChanged(bool),
    RecordingChanged(bool),
    ABLoopStateChanged(ABLoopState),
    ABLoopAChanged(VlcTime),
    ABLoopBChanged(VlcTime),
    HighResolutionTimeChanged(String),
    ResumePlayback(VlcTime),
    StatisticsUpdated(InputStats),
    InfoChanged,
    CurrentMetaChanged,
    CurrentLyricChanged,
    HasLyricsChanged(bool),
    SyltLyricsChanged,
    CurrentLyricIndexChanged(i32),
    MetaChanged,
    ArtChanged(String),
    BookmarksChanged,
    EpgChanged,
}

/// Core player controller state machine (`PlayerController`).
#[derive(Debug)]
pub struct PlayerController {
    // Playback
    playing_status: PlayingState,
    name: String,
    buffering: f32,
    rate: f32,
    time: VlcTime,
    remaining_time: VlcTime,
    position: f64,
    length: VlcDuration,
    high_resolution_time: SmpteTimecode,
    smpte_timer_request_count: u32,
    current_item: Option<InputItem>,
    can_restore_playback: bool,
    restore_playback_pos: Option<VlcTime>,
    capabilities: u32,
    recordable: bool,
    player_time: PlayerTimerPoint,

    // Tracks
    video_tracks: TrackListModel,
    audio_tracks: TrackListModel,
    subtitle_tracks: TrackListModel,
    audio_delay: VlcDuration,
    subtitle_delay: VlcDuration,
    secondary_subtitle_delay: VlcDuration,
    subtitle_fps: f32,
    associated_media: Vec<(EsCategory, String)>,

    // Title / chapters / menu
    title_list: TitleListModel,
    chapter_list: ChapterListModel,
    has_titles: bool,
    has_chapters: bool,
    has_menu: bool,
    is_menu: bool,
    is_interactive: bool,

    // Programs
    program_list: ProgramListModel,
    has_programs: bool,
    encrypted: bool,

    // Teletext
    teletext_enabled: bool,
    teletext_available: bool,
    teletext_page: i32,
    teletext_transparent: bool,

    // Vout properties
    vouts: VOutThreadList,
    video_stereo_mode: VlcVarChoiceModel,
    zoom: VlcVarChoiceModel,
    aspect_ratio: VlcVarChoiceModel,
    crop: VlcVarChoiceModel,
    fit: VlcVarChoiceModel,
    deinterlace: VlcVarChoiceModel,
    deinterlace_mode: VlcVarChoiceModel,
    autoscale: bool,
    has_video: bool,
    fullscreen: bool,
    wallpaper_mode: bool,

    // Aout properties
    aout: SharedAOut,
    audio_stereo_mode: VlcVarChoiceModel,
    audio_mix_mode: VlcVarChoiceModel,
    audio_devices: AudioDeviceModel,
    audio_visualization: VlcVarChoiceModel,
    volume: f32,
    muted: bool,

    // Misc
    recording: bool,
    ab_loop_state: ABLoopState,
    ab_loop_a: VlcTime,
    ab_loop_b: VlcTime,
    snapshot_counter: u64,
    last_nav_action: Option<&'static str>,

    // Metadata & lyrics
    art_url: String,
    stats: InputStats,
    renderer_manager: RendererManager,
    title: String,
    artist: String,
    album: String,
    artwork: String,
    url: String,
    sylt_lyrics: Vec<TimedText>,
    current_lyric_index: i32,

    // Signal queue for deterministic inspection by callers/UI
    signals: VecDeque<PlayerSignal>,
}

impl Default for PlayerController {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerController {
    /// Construct a new `PlayerController` in its initial `Stopped` state.
    pub fn new() -> Self {
        Self {
            playing_status: PlayingState::Stopped,
            name: String::new(),
            buffering: 0.0,
            rate: 1.0,
            time: VlcTime::invalid(),
            remaining_time: VlcTime::invalid(),
            position: 0.0,
            length: VlcDuration::invalid(),
            high_resolution_time: SmpteTimecode::default(),
            smpte_timer_request_count: 0,
            current_item: None,
            can_restore_playback: false,
            restore_playback_pos: None,
            capabilities: 0,
            recordable: false,
            player_time: PlayerTimerPoint::default(),

            video_tracks: TrackListModel::new(EsCategory::Video),
            audio_tracks: TrackListModel::new(EsCategory::Audio),
            subtitle_tracks: TrackListModel::new(EsCategory::Spu),
            audio_delay: VlcDuration::from_ms(0),
            subtitle_delay: VlcDuration::from_ms(0),
            secondary_subtitle_delay: VlcDuration::from_ms(0),
            subtitle_fps: 1.0,
            associated_media: Vec::new(),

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
            teletext_page: 100,
            teletext_transparent: false,

            vouts: Vec::new(),
            video_stereo_mode: VlcVarChoiceModel::new("video-stereo-mode"),
            zoom: VlcVarChoiceModel::new("zoom"),
            aspect_ratio: VlcVarChoiceModel::new("aspect-ratio"),
            crop: VlcVarChoiceModel::new("crop"),
            fit: VlcVarChoiceModel::new("fit"),
            deinterlace: VlcVarChoiceModel::new("deinterlace"),
            deinterlace_mode: VlcVarChoiceModel::new("deinterlace-mode"),
            autoscale: true,
            has_video: false,
            fullscreen: false,
            wallpaper_mode: false,

            aout: Arc::new(Mutex::new(AOutState {
                volume: 1.0,
                muted: false,
                device_id: None,
            })),
            audio_stereo_mode: VlcVarChoiceModel::new("stereo-mode"),
            audio_mix_mode: VlcVarChoiceModel::new("mix-mode"),
            audio_devices: AudioDeviceModel::default(),
            audio_visualization: VlcVarChoiceModel::new("visual"),
            volume: 1.0,
            muted: false,

            recording: false,
            ab_loop_state: ABLoopState::None,
            ab_loop_a: VlcTime::invalid(),
            ab_loop_b: VlcTime::invalid(),
            snapshot_counter: 0,
            last_nav_action: None,

            art_url: String::new(),
            stats: InputStats::default(),
            renderer_manager: RendererManager::default(),
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            artwork: String::new(),
            url: String::new(),
            sylt_lyrics: Vec::new(),
            current_lyric_index: -1,

            signals: VecDeque::new(),
        }
    }

    fn emit(&mut self, signal: PlayerSignal) {
        self.signals.push_back(signal);
    }

    /// Drain all pending emitted signals since the last check.
    pub fn drain_signals(&mut self) -> Vec<PlayerSignal> {
        self.signals.drain(..).collect()
    }

    /// Decode an artwork URL from an `InputItem`'s metadata (`decodeArtURL`).
    pub fn decode_art_url(item: &InputItem) -> Option<String> {
        let raw = item.meta.get(META_KEY_ARTWORK_URL)?.trim();
        if raw.is_empty() {
            return None;
        }
        Some(percent_decode(raw))
    }

    /// Attach or clear the current `InputItem`.
    pub fn set_input(&mut self, item: Option<InputItem>) {
        if let Some(media) = item {
            self.url = media.uri.clone();
            self.length = media.duration;
            self.refresh_media_meta_inner(&media);
            self.current_item = Some(media);
            self.emit(PlayerSignal::InputChanged(true));
            self.emit(PlayerSignal::LengthChanged(self.length));
        } else {
            self.current_item = None;
            self.url.clear();
            self.name.clear();
            self.title.clear();
            self.artist.clear();
            self.album.clear();
            self.artwork.clear();
            self.art_url.clear();
            self.length = VlcDuration::invalid();
            self.time = VlcTime::invalid();
            self.remaining_time = VlcTime::invalid();
            self.position = 0.0;
            self.emit(PlayerSignal::InputChanged(false));
            self.emit(PlayerSignal::NameChanged(String::new()));
        }
    }

    /// Get current `InputItem`, if any (`getInput`).
    pub fn get_input(&self) -> Option<&InputItem> {
        self.current_item.as_ref()
    }

    /// Set playback state and emit `PlayingStateChanged`.
    pub fn set_playing_state(&mut self, state: PlayingState) {
        if self.playing_status != state {
            self.playing_status = state;
            self.emit(PlayerSignal::PlayingStateChanged(state));
        }
    }

    /// Set player capabilities bitmask (`PLAYER_CAP_*`).
    pub fn set_capabilities(&mut self, caps: u32) {
        let old_seek = self.is_seekable();
        let old_rewind = self.is_rewindable();
        let old_pause = self.is_pausable();
        let old_rate = self.is_rate_changable();
        self.capabilities = caps;
        if old_seek != self.is_seekable() {
            self.emit(PlayerSignal::SeekableChanged(self.is_seekable()));
        }
        if old_rewind != self.is_rewindable() {
            self.emit(PlayerSignal::RewindableChanged(self.is_rewindable()));
        }
        if old_pause != self.is_pausable() {
            self.emit(PlayerSignal::PausableChanged(self.is_pausable()));
        }
        if old_rate != self.is_rate_changable() {
            self.emit(PlayerSignal::RateChangableChanged(self.is_rate_changable()));
        }
    }

    /// Configure recordable capability.
    pub fn set_recordable(&mut self, recordable: bool) {
        if self.recordable != recordable {
            self.recordable = recordable;
            self.emit(PlayerSignal::RecordableChanged(recordable));
        }
    }

    /// Update buffering progress (`0.0..=1.0`).
    pub fn set_buffering(&mut self, buffering: f32) {
        let clamped = if buffering.is_finite() {
            buffering.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if (self.buffering - clamped).abs() > f32::EPSILON {
            self.buffering = clamped;
            self.emit(PlayerSignal::BufferingChanged(clamped));
        }
    }

    /// Get primary video output thread if present (`getVout`).
    pub fn get_vout(&self) -> Option<SharedVOutThread> {
        self.vouts.first().cloned()
    }

    /// Get all active video output threads (`getVouts`).
    pub fn get_vouts(&self) -> VOutThreadList {
        self.vouts.clone()
    }

    /// Register or replace the list of active vout handles.
    pub fn set_vouts(&mut self, vouts: VOutThreadList) {
        let had_vout = self.has_video_output();
        self.vouts = vouts;
        self.has_video = !self.vouts.is_empty();
        let count = self.vouts.len();
        self.emit(PlayerSignal::VoutListChanged(count));
        if had_vout != self.has_video {
            self.emit(PlayerSignal::HasVideoOutputChanged(self.has_video));
        }
    }

    /// Get audio output handle (`getAout`).
    pub fn get_aout(&self) -> SharedAOut {
        Arc::clone(&self.aout)
    }

    /// Associate external media (e.g. subtitle or audio track) (`AddAssociatedMedia`).
    pub fn add_associated_media(
        &mut self,
        cat: EsCategory,
        uri: &str,
        select: bool,
        _notify: bool,
        _check_ext: bool,
    ) -> VlcResult<()> {
        if uri.trim().is_empty() {
            return Err(VlcError::InvalidArg("empty associated media URI".to_string()));
        }
        self.associated_media.push((cat, uri.to_string()));
        let entry = TrackEntry {
            id: format!("assoc-{}", self.associated_media.len()),
            name: uri.rsplit('/').next().unwrap_or(uri).to_string(),
            category: cat,
            selected: select,
        };
        match cat {
            EsCategory::Video => self.video_tracks.tracks.push(entry),
            EsCategory::Audio => self.audio_tracks.tracks.push(entry),
            EsCategory::Spu => self.subtitle_tracks.tracks.push(entry),
            EsCategory::Unknown | EsCategory::Data => {}
        }
        Ok(())
    }

    /// Request artwork fetch for the current item (`requestArtUpdate`).
    pub fn request_art_update(&mut self) {
        if let Some(ref mut item) = self.current_item {
            item.art_fetched = true;
            if let Some(decoded) = Self::decode_art_url(item) {
                self.art_url = decoded.clone();
                self.artwork = decoded.clone();
                self.emit(PlayerSignal::ArtChanged(decoded));
            }
        }
    }

    /// Set artwork URL on the current item (`setArt`).
    pub fn set_art(&mut self, file_url: impl Into<String>) {
        let url = file_url.into();
        if let Some(ref mut item) = self.current_item {
            item.meta.set(META_KEY_ARTWORK_URL, url.clone());
        }
        self.art_url = url.clone();
        self.artwork = url.clone();
        self.emit(PlayerSignal::ArtChanged(url));
        self.emit(PlayerSignal::CurrentMetaChanged);
    }

    /// Refresh metadata fields from the current item (`refreshMediaMeta`).
    pub fn refresh_media_meta(&mut self) {
        if let Some(item) = self.current_item.clone() {
            self.refresh_media_meta_inner(&item);
        }
    }

    fn refresh_media_meta_inner(&mut self, item: &InputItem) {
        let new_name = item
            .meta
            .get(META_KEY_TITLE)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| item.name.clone());
        if self.name != new_name {
            self.name = new_name.clone();
            self.emit(PlayerSignal::NameChanged(new_name));
        }
        self.title = item.meta.get(META_KEY_TITLE).unwrap_or("").to_string();
        self.artist = item.meta.get(META_KEY_ARTIST).unwrap_or("").to_string();
        self.album = item.meta.get(META_KEY_ALBUM).unwrap_or("").to_string();
        if let Some(art) = Self::decode_art_url(item) {
            self.artwork = art.clone();
            if self.art_url != art {
                self.art_url = art.clone();
                self.emit(PlayerSignal::ArtChanged(art));
            }
        }
        self.emit(PlayerSignal::CurrentMetaChanged);
        self.emit(PlayerSignal::MetaChanged);
    }

    /// Update position from current time and length (`updatePosition`).
    pub fn update_position(&mut self) {
        if self.length.valid() && self.length.to_vlc_tick() > 0 && self.time.valid() {
            let pos = (self.time.to_vlc_tick() - VLC_TICK_0) as f64
                / self.length.to_vlc_tick() as f64;
            let clamped = pos.clamp(0.0, 1.0);
            self.position = clamped;
            self.emit(PlayerSignal::PositionChanged(clamped));
            self.emit(PlayerSignal::PositionUpdated {
                pos: clamped,
                time: self.time,
                length: self.length,
            });
        }
    }

    /// Update time using timer point interpolation (`updateTime`).
    pub fn update_time(&mut self, system_now: VlcTick, force_timer: bool) {
        if let Some(interp) = self.player_time.interpolate(system_now) {
            let new_time = VlcTime::from_ticks(interp);
            if force_timer || new_time != self.time {
                self.time = new_time;
                self.recompute_remaining_time();
                self.update_lyric_index_for_time(new_time);
                self.emit(PlayerSignal::TimeChanged(new_time));
                self.emit(PlayerSignal::RemainingTimeChanged(self.remaining_time));
            }
        }
    }

    /// Update the underlying `PlayerTimerPoint` used for interpolation.
    pub fn set_timer_point(&mut self, point: PlayerTimerPoint) {
        self.player_time = point;
        if point.length != VLC_TICK_INVALID {
            self.length = VlcDuration::from_ticks(point.length);
            self.emit(PlayerSignal::LengthChanged(self.length));
        }
        if point.ts != VLC_TICK_INVALID {
            self.time = VlcTime::from_ticks(point.ts);
            self.recompute_remaining_time();
            self.update_lyric_index_for_time(self.time);
            self.emit(PlayerSignal::TimeChanged(self.time));
            self.emit(PlayerSignal::RemainingTimeChanged(self.remaining_time));
        }
        self.position = point.position.clamp(0.0, 1.0);
        self.emit(PlayerSignal::PositionChanged(self.position));
    }

    fn recompute_remaining_time(&mut self) {
        if self.length.valid() && self.time.valid() {
            let end_tick = VLC_TICK_0.saturating_add(self.length.to_vlc_tick());
            let rem = end_tick.saturating_sub(self.time.to_vlc_tick()).max(0);
            self.remaining_time = VlcTime::from_ticks(VLC_TICK_0.saturating_add(rem));
        } else {
            self.remaining_time = VlcTime::invalid();
        }
    }

    // ---- Exposed playback actions (slots) ----

    /// Reverse playback direction if rewindable (`reverse`).
    pub fn reverse(&mut self) {
        if self.is_rewindable() || self.rate < 0.0 {
            let new_rate = -self.rate;
            self.set_rate(new_rate);
        }
    }

    /// Halve playback rate (`slower`).
    pub fn slower(&mut self) {
        let next = (self.rate * 0.5).clamp(-MAX_PLAYBACK_RATE, MAX_PLAYBACK_RATE);
        let adjusted = if next.abs() < MIN_PLAYBACK_RATE {
            MIN_PLAYBACK_RATE * next.signum()
        } else {
            next
        };
        self.set_rate(adjusted);
    }

    /// Double playback rate (`faster`).
    pub fn faster(&mut self) {
        let next = (self.rate * 2.0).clamp(-MAX_PLAYBACK_RATE, MAX_PLAYBACK_RATE);
        self.set_rate(next);
    }

    /// Slightly increase playback rate (`littlefaster`).
    pub fn little_faster(&mut self) {
        let next = (self.rate * 1.1).clamp(-MAX_PLAYBACK_RATE, MAX_PLAYBACK_RATE);
        self.set_rate(next);
    }

    /// Slightly decrease playback rate (`littleslower`).
    pub fn little_slower(&mut self) {
        let next = (self.rate / 1.1).clamp(-MAX_PLAYBACK_RATE, MAX_PLAYBACK_RATE);
        let adjusted = if next.abs() < MIN_PLAYBACK_RATE {
            MIN_PLAYBACK_RATE * next.signum()
        } else {
            next
        };
        self.set_rate(adjusted);
    }

    /// Reset playback rate to `1.0` (`normalRate`).
    pub fn normal_rate(&mut self) {
        self.set_rate(1.0);
    }

    /// Jump forward by default interval (`jumpFwd`).
    pub fn jump_fwd(&mut self) {
        self.jump_relative(DEFAULT_JUMP_TICKS);
    }

    /// Jump backward by default interval (`jumpBwd`).
    pub fn jump_bwd(&mut self) {
        self.jump_relative(-DEFAULT_JUMP_TICKS);
    }

    fn jump_relative(&mut self, delta: VlcTick) {
        let base = if self.time.valid() {
            self.time.to_vlc_tick()
        } else {
            VLC_TICK_0
        };
        let mut target = base.saturating_add(delta);
        if target < VLC_TICK_0 {
            target = VLC_TICK_0;
        }
        if self.length.valid() {
            let max_tick = VLC_TICK_0.saturating_add(self.length.to_vlc_tick());
            if target > max_tick {
                target = max_tick;
            }
        }
        self.set_time(VlcTime::from_ticks(target));
    }

    /// Jump to an explicit `VlcTime` (`jumpTime`).
    pub fn jump_time(&mut self, time: VlcTime) {
        self.set_time(time);
    }

    /// Jump to a normalized position `0.0..=1.0` (`jumpToPos`).
    pub fn jump_to_pos(&mut self, pos: f64) {
        self.set_position(pos);
    }

    /// Advance by one frame (`frameNext`).
    pub fn frame_next(&mut self) {
        if self.playing_status == PlayingState::Playing {
            self.set_playing_state(PlayingState::Paused);
        }
        // Step forward by 1/30s nominal frame if length/time valid.
        let frame_step = CLOCK_FREQ / 30;
        self.jump_relative(frame_step);
    }

    /// Step backward by one frame (`framePrev`).
    pub fn frame_prev(&mut self) {
        if self.playing_status == PlayingState::Playing {
            self.set_playing_state(PlayingState::Paused);
        }
        let frame_step = CLOCK_FREQ / 30;
        self.jump_relative(-frame_step);
    }

    // ---- Title / Chapters / Menu ----

    /// Jump to next chapter or title (`sectionNext`).
    pub fn section_next(&mut self) {
        if self.has_chapters {
            self.chapter_next();
        } else if self.has_titles {
            self.title_next();
        }
    }

    /// Jump to previous chapter or title (`sectionPrev`).
    pub fn section_prev(&mut self) {
        if self.has_chapters {
            self.chapter_prev();
        } else if self.has_titles {
            self.title_prev();
        }
    }

    /// Open disc/title menu if available (`sectionMenu`).
    pub fn section_menu(&mut self) {
        if let Some(menu_idx) = self.title_list.titles.iter().position(|t| t.is_menu) {
            self.title_list.current_index = Some(menu_idx);
            self.is_menu = true;
            self.emit(PlayerSignal::IsMenuChanged(true));
        }
    }

    /// Select next chapter (`chapterNext`).
    pub fn chapter_next(&mut self) {
        if self.chapter_list.chapters.is_empty() {
            return;
        }
        let next = match self.chapter_list.current_index {
            Some(i) if i + 1 < self.chapter_list.chapters.len() => i + 1,
            Some(i) => i,
            None => 0,
        };
        self.chapter_list.current_index = Some(next);
        let t = self.chapter_list.chapters[next].time;
        if t.valid() {
            self.set_time(t);
        }
    }

    /// Select previous chapter (`chapterPrev`).
    pub fn chapter_prev(&mut self) {
        if self.chapter_list.chapters.is_empty() {
            return;
        }
        let prev = match self.chapter_list.current_index {
            Some(i) if i > 0 => i - 1,
            _ => 0,
        };
        self.chapter_list.current_index = Some(prev);
        let t = self.chapter_list.chapters[prev].time;
        if t.valid() {
            self.set_time(t);
        }
    }

    /// Select next title (`titleNext`).
    pub fn title_next(&mut self) {
        if self.title_list.titles.is_empty() {
            return;
        }
        let next = match self.title_list.current_index {
            Some(i) if i + 1 < self.title_list.titles.len() => i + 1,
            Some(i) => i,
            None => 0,
        };
        self.select_title_index(next);
    }

    /// Select previous title (`titlePrev`).
    pub fn title_prev(&mut self) {
        if self.title_list.titles.is_empty() {
            return;
        }
        let prev = match self.title_list.current_index {
            Some(i) if i > 0 => i - 1,
            _ => 0,
        };
        self.select_title_index(prev);
    }

    fn select_title_index(&mut self, index: usize) {
        if let Some(title) = self.title_list.titles.get(index).cloned() {
            self.title_list.current_index = Some(index);
            if self.is_menu != title.is_menu {
                self.is_menu = title.is_menu;
                self.emit(PlayerSignal::IsMenuChanged(self.is_menu));
            }
            if self.is_interactive != title.is_interactive {
                self.is_interactive = title.is_interactive;
                self.emit(PlayerSignal::IsInteractiveChanged(self.is_interactive));
            }
        }
    }

    /// Change active MPEG-TS / DVB program (`changeProgram`).
    pub fn change_program(&mut self, program_id: i32) {
        if self.program_list.select(program_id) {
            let scrambled = self
                .program_list
                .programs
                .iter()
                .find(|p| p.group_id == program_id)
                .map(|p| p.scrambled)
                .unwrap_or(false);
            if self.encrypted != scrambled {
                self.encrypted = scrambled;
                self.emit(PlayerSignal::IsEncryptedChanged(scrambled));
            }
        }
    }

    // ---- Menu navigation ----

    pub fn navigate_up(&mut self) {
        self.last_nav_action = Some("up");
    }

    pub fn navigate_down(&mut self) {
        self.last_nav_action = Some("down");
    }

    pub fn navigate_left(&mut self) {
        self.last_nav_action = Some("left");
    }

    pub fn navigate_right(&mut self) {
        self.last_nav_action = Some("right");
    }

    pub fn navigate_activate(&mut self) {
        self.last_nav_action = Some("activate");
    }

    /// Inspect last recorded menu navigation action.
    pub fn last_navigation_action(&self) -> Option<&'static str> {
        self.last_nav_action
    }

    // ---- Vout properties ----

    /// Toggle fullscreen state (`toggleFullscreen`).
    pub fn toggle_fullscreen(&mut self) {
        let next = !self.fullscreen;
        self.set_fullscreen(next);
    }

    // ---- Aout properties ----

    /// Increase volume by `steps` increments (`setVolumeUp`).
    pub fn set_volume_up(&mut self, steps: i32) {
        let delta = steps.max(0) as f32 * DEFAULT_VOLUME_STEP;
        self.set_volume(self.volume + delta);
    }

    /// Decrease volume by `steps` increments (`setVolumeDown`).
    pub fn set_volume_down(&mut self, steps: i32) {
        let delta = steps.max(0) as f32 * DEFAULT_VOLUME_STEP;
        self.set_volume(self.volume - delta);
    }

    /// Toggle audio mute state (`toggleMuted`).
    pub fn toggle_muted(&mut self) {
        let next = !self.muted;
        self.set_muted(next);
    }

    // ---- Misc actions ----

    /// Advance A-B loop state machine: `None -> A -> B -> None` (`toggleABloopState`).
    pub fn toggle_ab_loop_state(&mut self) {
        let next = match self.ab_loop_state {
            ABLoopState::None => ABLoopState::A,
            ABLoopState::A => ABLoopState::B,
            ABLoopState::B => ABLoopState::None,
        };
        self.set_ab_loop_state(next);
    }

    /// Trigger a video snapshot (`snapshot`).
    pub fn snapshot(&mut self) {
        self.snapshot_counter += 1;
        for vout in &self.vouts {
            if let Ok(mut guard) = vout.lock() {
                guard.snapshot_count += 1;
            }
        }
    }

    /// Return total snapshots taken.
    pub fn snapshot_count(&self) -> u64 {
        self.snapshot_counter
    }

    /// Toggle recording state (`toggleRecord`).
    pub fn toggle_record(&mut self) {
        let next = !self.recording;
        self.set_recording(next);
    }

    /// Cycle through audio visualizations (`toggleVisualization`).
    pub fn toggle_visualization(&mut self) {
        let had = self.has_audio_visualization();
        self.audio_visualization.toggle_next();
        let has = self.has_audio_visualization();
        if had != has {
            self.emit(PlayerSignal::HasAudioVisualizationChanged(has));
        }
    }

    // ---- SMPTE Timer ----

    /// Request activation of high-resolution SMPTE timer (`requestAddSMPTETimer`).
    pub fn request_add_smpte_timer(&mut self) {
        self.smpte_timer_request_count = self.smpte_timer_request_count.saturating_add(1);
    }

    /// Release one SMPTE timer reference (`requestRemoveSMPTETimer`).
    pub fn request_remove_smpte_timer(&mut self) {
        self.smpte_timer_request_count = self.smpte_timer_request_count.saturating_sub(1);
    }

    /// Active SMPTE timer reference count.
    pub fn smpte_timer_request_count(&self) -> u32 {
        self.smpte_timer_request_count
    }

    /// Update the current SMPTE high-resolution timecode.
    pub fn set_high_resolution_time(&mut self, timecode: SmpteTimecode) {
        self.high_resolution_time = timecode;
        self.emit(PlayerSignal::HighResolutionTimeChanged(
            timecode.to_string(),
        ));
    }

    // ---- Getters / Setters bound to Q_PROPERTY ----

    pub fn get_playing_state(&self) -> PlayingState {
        self.playing_status
    }

    pub fn is_started(&self) -> bool {
        matches!(
            self.playing_status,
            PlayingState::Started | PlayingState::Playing | PlayingState::Paused
        )
    }

    pub fn has_input(&self) -> bool {
        self.current_item.is_some()
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn get_buffering(&self) -> f32 {
        self.buffering
    }

    pub fn get_rate(&self) -> f32 {
        self.rate
    }

    pub fn set_rate(&mut self, rate: f32) {
        if !rate.is_finite() || rate == 0.0 {
            return;
        }
        let clamped = rate.clamp(-MAX_PLAYBACK_RATE, MAX_PLAYBACK_RATE);
        if (self.rate - clamped).abs() > f32::EPSILON {
            self.rate = clamped;
            self.player_time.rate = clamped as f64;
            self.emit(PlayerSignal::RateChanged(clamped));
        }
    }

    pub fn get_time(&self) -> VlcTime {
        self.time
    }

    pub fn set_time(&mut self, time: VlcTime) {
        if !time.valid() {
            return;
        }
        self.time = time;
        self.recompute_remaining_time();
        self.update_lyric_index_for_time(time);
        self.emit(PlayerSignal::TimeChanged(time));
        self.emit(PlayerSignal::RemainingTimeChanged(self.remaining_time));
        self.update_position();
    }

    pub fn get_remaining_time(&self) -> VlcTime {
        self.remaining_time
    }

    pub fn get_position(&self) -> f64 {
        self.position
    }

    pub fn set_position(&mut self, pos: f64) {
        if !pos.is_finite() {
            return;
        }
        let clamped = pos.clamp(0.0, 1.0);
        self.position = clamped;
        self.emit(PlayerSignal::SeekRequested(clamped));
        self.emit(PlayerSignal::PositionChanged(clamped));
        if self.length.valid() {
            let offset = (self.length.to_vlc_tick() as f64 * clamped).round() as VlcTick;
            let new_time = VlcTime::from_ticks(VLC_TICK_0.saturating_add(offset));
            self.time = new_time;
            self.recompute_remaining_time();
            self.update_lyric_index_for_time(new_time);
            self.emit(PlayerSignal::TimeChanged(new_time));
            self.emit(PlayerSignal::RemainingTimeChanged(self.remaining_time));
            self.emit(PlayerSignal::PositionUpdated {
                pos: clamped,
                time: new_time,
                length: self.length,
            });
        }
    }

    pub fn get_length(&self) -> VlcDuration {
        self.length
    }

    pub fn is_seekable(&self) -> bool {
        (self.capabilities & PLAYER_CAP_SEEK) != 0
    }

    pub fn is_rewindable(&self) -> bool {
        (self.capabilities & PLAYER_CAP_REWIND) != 0
    }

    pub fn is_pausable(&self) -> bool {
        (self.capabilities & PLAYER_CAP_PAUSE) != 0
    }

    pub fn is_rate_changable(&self) -> bool {
        (self.capabilities & PLAYER_CAP_CHANGE_RATE) != 0
    }

    pub fn update_position_from_timer(&mut self) {
        self.update_position();
    }

    pub fn update_time_from_timer(&mut self) {
        let sys = self.player_time.system_date;
        self.update_time(sys, true);
    }

    pub fn can_restore_playback(&self) -> bool {
        self.can_restore_playback
    }

    /// Notify controller of a resumable playback position.
    pub fn query_playback_restore(&mut self, pos: Option<VlcTime>) {
        self.restore_playback_pos = pos;
        self.can_restore_playback = pos.map(|t| t.valid()).unwrap_or(false);
        self.emit(PlayerSignal::PlaybackRestoreQueried);
        if let Some(t) = pos {
            if t.valid() {
                self.emit(PlayerSignal::ResumePlayback(t));
            }
        }
    }

    pub fn restore_playback_pos(&mut self) {
        if let Some(pos) = self.restore_playback_pos {
            if pos.valid() {
                self.set_time(pos);
            }
        }
        self.acknowledge_restore_callback();
    }

    pub fn acknowledge_restore_callback(&mut self) {
        self.can_restore_playback = false;
        self.restore_playback_pos = None;
        self.emit(PlayerSignal::PlaybackRestoreQueried);
    }

    pub fn get_url(&self) -> &str {
        &self.url
    }

    // ---- Tracks & delays ----

    pub fn get_video_tracks(&mut self) -> &mut TrackListModel {
        &mut self.video_tracks
    }

    pub fn get_audio_tracks(&mut self) -> &mut TrackListModel {
        &mut self.audio_tracks
    }

    pub fn get_subtitle_tracks(&mut self) -> &mut TrackListModel {
        &mut self.subtitle_tracks
    }

    pub fn get_audio_delay(&self) -> VlcDuration {
        self.audio_delay
    }

    pub fn set_audio_delay(&mut self, delay: VlcDuration) {
        if self.audio_delay != delay {
            self.audio_delay = delay;
            self.emit(PlayerSignal::AudioDelayChanged(delay));
        }
    }

    pub fn add_audio_delay(&mut self, delta: VlcDuration) {
        let next = self.audio_delay.checked_add(delta);
        if next.valid() {
            self.set_audio_delay(next);
        }
    }

    pub fn get_subtitle_delay(&self) -> VlcDuration {
        self.subtitle_delay
    }

    pub fn get_secondary_subtitle_delay(&self) -> VlcDuration {
        self.secondary_subtitle_delay
    }

    pub fn set_subtitle_delay(&mut self, delay: VlcDuration) {
        if self.subtitle_delay != delay {
            self.subtitle_delay = delay;
            self.emit(PlayerSignal::SubtitleDelayChanged(delay));
        }
    }

    pub fn add_subtitle_delay(&mut self, delta: VlcDuration) {
        let next = self.subtitle_delay.checked_add(delta);
        if next.valid() {
            self.set_subtitle_delay(next);
        }
    }

    pub fn set_secondary_subtitle_delay(&mut self, delay: VlcDuration) {
        if self.secondary_subtitle_delay != delay {
            self.secondary_subtitle_delay = delay;
            self.emit(PlayerSignal::SecondarySubtitleDelayChanged(delay));
        }
    }

    pub fn add_secondary_subtitle_delay(&mut self, delta: VlcDuration) {
        let next = self.secondary_subtitle_delay.checked_add(delta);
        if next.valid() {
            self.set_secondary_subtitle_delay(next);
        }
    }

    pub fn get_audio_delay_ms(&self) -> i32 {
        self.audio_delay.as_milliseconds() as i32
    }

    pub fn set_audio_delay_ms(&mut self, ms: i32) {
        self.set_audio_delay(VlcDuration::from_ms(ms as i64));
    }

    pub fn get_subtitle_delay_ms(&self) -> i32 {
        self.subtitle_delay.as_milliseconds() as i32
    }

    pub fn set_subtitle_delay_ms(&mut self, ms: i32) {
        self.set_subtitle_delay(VlcDuration::from_ms(ms as i64));
    }

    pub fn get_secondary_subtitle_delay_ms(&self) -> i32 {
        self.secondary_subtitle_delay.as_milliseconds() as i32
    }

    pub fn set_secondary_subtitle_delay_ms(&mut self, ms: i32) {
        self.set_secondary_subtitle_delay(VlcDuration::from_ms(ms as i64));
    }

    pub fn get_subtitle_fps(&self) -> f32 {
        self.subtitle_fps
    }

    pub fn set_subtitle_fps(&mut self, fps: f32) {
        if fps.is_finite() && fps > 0.0 && (self.subtitle_fps - fps).abs() > f32::EPSILON {
            self.subtitle_fps = fps;
            self.emit(PlayerSignal::SubtitleFpsChanged(fps));
        }
    }

    // ---- Title / Chapters / Menu ----

    pub fn get_titles(&mut self) -> &mut TitleListModel {
        &mut self.title_list
    }

    pub fn get_chapters(&mut self) -> &mut ChapterListModel {
        &mut self.chapter_list
    }

    /// Replace title list and update derived flags.
    pub fn set_titles(&mut self, titles: Vec<TitleEntry>) {
        self.title_list.titles = titles;
        let has_titles = !self.title_list.titles.is_empty();
        let has_menu = self.title_list.titles.iter().any(|t| t.is_menu);
        if self.has_titles != has_titles {
            self.has_titles = has_titles;
            self.emit(PlayerSignal::HasTitlesChanged(has_titles));
        }
        if self.has_menu != has_menu {
            self.has_menu = has_menu;
            self.emit(PlayerSignal::HasMenuChanged(has_menu));
        }
    }

    /// Replace chapter list and update derived flags.
    pub fn set_chapters(&mut self, chapters: Vec<ChapterEntry>) {
        self.chapter_list.chapters = chapters;
        let has_chapters = !self.chapter_list.chapters.is_empty();
        if self.has_chapters != has_chapters {
            self.has_chapters = has_chapters;
            self.emit(PlayerSignal::HasChaptersChanged(has_chapters));
        }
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

    // ---- Programs ----

    pub fn get_programs(&mut self) -> &mut ProgramListModel {
        &mut self.program_list
    }

    pub fn set_programs(&mut self, programs: Vec<ProgramEntry>) {
        self.program_list.programs = programs;
        let has_programs = self.program_list.count() > 1;
        if self.has_programs != has_programs {
            self.has_programs = has_programs;
            self.emit(PlayerSignal::HasProgramsChanged(has_programs));
        }
    }

    pub fn has_programs(&self) -> bool {
        self.has_programs
    }

    pub fn is_encrypted(&self) -> bool {
        self.encrypted
    }

    // ---- Teletext ----

    pub fn is_teletext_enabled(&self) -> bool {
        self.teletext_enabled
    }

    pub fn enable_teletext(&mut self, enable: bool) {
        if self.teletext_enabled != enable {
            self.teletext_enabled = enable;
            self.emit(PlayerSignal::TeletextEnabledChanged(enable));
        }
    }

    pub fn set_teletext_available(&mut self, available: bool) {
        if self.teletext_available != available {
            self.teletext_available = available;
            self.emit(PlayerSignal::TeletextAvailableChanged(available));
        }
    }

    pub fn is_teletext_available(&self) -> bool {
        self.teletext_available
    }

    pub fn get_teletext_page(&self) -> i32 {
        self.teletext_page
    }

    /// Select a teletext page in `1..=888` or a `Telekeys` raw code (`setTeletextPage`).
    pub fn set_teletext_page(&mut self, page: i32) {
        let is_numeric = (1..=888).contains(&page);
        let is_key = page >= 0 && Telekeys::from_raw(page as u32).is_some();
        if (is_numeric || is_key) && self.teletext_page != page {
            self.teletext_page = page;
            self.emit(PlayerSignal::TeletextPageChanged(page));
        }
    }

    /// Select a teletext shortcut key.
    pub fn select_teletext_key(&mut self, key: Telekeys) {
        self.set_teletext_page(key as i32);
    }

    pub fn get_teletext_transparency(&self) -> bool {
        self.teletext_transparent
    }

    pub fn set_teletext_transparency(&mut self, transparent: bool) {
        if self.teletext_transparent != transparent {
            self.teletext_transparent = transparent;
            self.emit(PlayerSignal::TeletextTransparencyChanged(transparent));
        }
    }

    // ---- Vout properties ----

    pub fn has_video_output(&self) -> bool {
        self.has_video
    }

    pub fn get_video_stereo_mode(&mut self) -> &mut VlcVarChoiceModel {
        &mut self.video_stereo_mode
    }

    pub fn get_zoom(&mut self) -> &mut VlcVarChoiceModel {
        &mut self.zoom
    }

    pub fn get_aspect_ratio(&mut self) -> &mut VlcVarChoiceModel {
        &mut self.aspect_ratio
    }

    pub fn get_crop(&mut self) -> &mut VlcVarChoiceModel {
        &mut self.crop
    }

    pub fn get_fit(&mut self) -> &mut VlcVarChoiceModel {
        &mut self.fit
    }

    pub fn get_deinterlace(&mut self) -> &mut VlcVarChoiceModel {
        &mut self.deinterlace
    }

    pub fn get_deinterlace_mode(&mut self) -> &mut VlcVarChoiceModel {
        &mut self.deinterlace_mode
    }

    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        if self.fullscreen != fullscreen {
            self.fullscreen = fullscreen;
            for vout in &self.vouts {
                if let Ok(mut guard) = vout.lock() {
                    guard.fullscreen = fullscreen;
                }
            }
            self.emit(PlayerSignal::FullscreenChanged(fullscreen));
        }
    }

    pub fn get_wallpaper_mode(&self) -> bool {
        self.wallpaper_mode
    }

    pub fn set_wallpaper_mode(&mut self, wallpaper_mode: bool) {
        if self.wallpaper_mode != wallpaper_mode {
            self.wallpaper_mode = wallpaper_mode;
            for vout in &self.vouts {
                if let Ok(mut guard) = vout.lock() {
                    guard.wallpaper_mode = wallpaper_mode;
                }
            }
            self.emit(PlayerSignal::WallpaperModeChanged(wallpaper_mode));
        }
    }

    pub fn get_autoscale(&self) -> bool {
        self.autoscale
    }

    pub fn set_autoscale(&mut self, autoscale: bool) {
        if self.autoscale != autoscale {
            self.autoscale = autoscale;
            for vout in &self.vouts {
                if let Ok(mut guard) = vout.lock() {
                    guard.autoscale = autoscale;
                }
            }
            self.emit(PlayerSignal::AutoscaleChanged(autoscale));
        }
    }

    // ---- Aout properties ----

    pub fn get_volume(&self) -> f32 {
        self.volume
    }

    pub fn set_volume(&mut self, volume: f32) {
        if !volume.is_finite() {
            return;
        }
        let clamped = volume.clamp(0.0, MAX_VOLUME);
        if (self.volume - clamped).abs() > f32::EPSILON {
            self.volume = clamped;
            if let Ok(mut guard) = self.aout.lock() {
                guard.volume = clamped;
            }
            self.emit(PlayerSignal::VolumeChanged(clamped));
        }
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn set_muted(&mut self, muted: bool) {
        if self.muted != muted {
            self.muted = muted;
            if let Ok(mut guard) = self.aout.lock() {
                guard.muted = muted;
            }
            self.emit(PlayerSignal::SoundMuteChanged(muted));
        }
    }

    pub fn get_audio_devices(&mut self) -> &mut AudioDeviceModel {
        &mut self.audio_devices
    }

    pub fn get_audio_stereo_mode(&mut self) -> &mut VlcVarChoiceModel {
        &mut self.audio_stereo_mode
    }

    pub fn get_audio_mix_mode(&mut self) -> &mut VlcVarChoiceModel {
        &mut self.audio_mix_mode
    }

    pub fn get_audio_visualizations(&mut self) -> &mut VlcVarChoiceModel {
        &mut self.audio_visualization
    }

    pub fn has_audio_visualization(&self) -> bool {
        self.audio_visualization.has_choices()
    }

    // ---- Misc ----

    pub fn is_recording(&self) -> bool {
        self.recording
    }

    pub fn set_recording(&mut self, record: bool) {
        if self.recording != record {
            self.recording = record;
            self.emit(PlayerSignal::RecordingChanged(record));
        }
    }

    pub fn set_ab_loop_state(&mut self, state: ABLoopState) {
        match state {
            ABLoopState::None => {
                self.ab_loop_state = ABLoopState::None;
                self.ab_loop_a = VlcTime::invalid();
                self.ab_loop_b = VlcTime::invalid();
                self.emit(PlayerSignal::ABLoopAChanged(self.ab_loop_a));
                self.emit(PlayerSignal::ABLoopBChanged(self.ab_loop_b));
                self.emit(PlayerSignal::ABLoopStateChanged(ABLoopState::None));
            }
            ABLoopState::A => {
                let a = if self.time.valid() {
                    self.time
                } else {
                    VlcTime::from_ticks(VLC_TICK_0)
                };
                self.ab_loop_a = a;
                self.ab_loop_b = VlcTime::invalid();
                self.ab_loop_state = ABLoopState::A;
                self.emit(PlayerSignal::ABLoopAChanged(a));
                self.emit(PlayerSignal::ABLoopBChanged(self.ab_loop_b));
                self.emit(PlayerSignal::ABLoopStateChanged(ABLoopState::A));
            }
            ABLoopState::B => {
                let b = if self.time.valid() {
                    self.time
                } else {
                    VlcTime::from_ticks(VLC_TICK_0)
                };
                if !self.ab_loop_a.valid() || b <= self.ab_loop_a {
                    // Upstream requires B > A; reset cleanly to None if invalid ordering.
                    self.ab_loop_state = ABLoopState::None;
                    self.ab_loop_a = VlcTime::invalid();
                    self.ab_loop_b = VlcTime::invalid();
                    self.emit(PlayerSignal::ABLoopAChanged(self.ab_loop_a));
                    self.emit(PlayerSignal::ABLoopBChanged(self.ab_loop_b));
                    self.emit(PlayerSignal::ABLoopStateChanged(ABLoopState::None));
                } else {
                    self.ab_loop_b = b;
                    self.ab_loop_state = ABLoopState::B;
                    self.emit(PlayerSignal::ABLoopBChanged(b));
                    self.emit(PlayerSignal::ABLoopStateChanged(ABLoopState::B));
                }
            }
        }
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

    /// Format SMPTE high resolution time (`highResolutionTime`).
    pub fn high_resolution_time(&self) -> String {
        self.high_resolution_time.to_string()
    }

    /// Associate a subtitle file to the currently playing media (`associateSubtitleFile`).
    pub fn associate_subtitle_file(&mut self, uri: &str) -> bool {
        self.add_associated_media(EsCategory::Spu, uri, true, true, true)
            .is_ok()
    }

    // ---- Metadata & Lyrics ----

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

    /// Set parsed SYLT timed lyrics list.
    pub fn set_sylt_lyrics(&mut self, mut lyrics: Vec<TimedText>) {
        lyrics.sort_by_key(|entry| entry.time());
        let had = self.has_lyrics();
        self.sylt_lyrics = lyrics;
        let has = self.has_lyrics();
        self.emit(PlayerSignal::SyltLyricsChanged);
        if had != has {
            self.emit(PlayerSignal::HasLyricsChanged(has));
        }
        self.update_lyric_index_for_time(self.time);
    }

    fn update_lyric_index_for_time(&mut self, time: VlcTime) {
        let new_index = if !time.valid() || self.sylt_lyrics.is_empty() {
            -1
        } else {
            let mut idx: i32 = -1;
            for (i, entry) in self.sylt_lyrics.iter().enumerate() {
                if entry.time() <= time {
                    idx = i as i32;
                } else {
                    break;
                }
            }
            idx
        };
        if self.current_lyric_index != new_index {
            self.current_lyric_index = new_index;
            self.emit(PlayerSignal::CurrentLyricIndexChanged(new_index));
            self.emit(PlayerSignal::CurrentLyricChanged);
        }
    }

    pub fn get_current_lyric(&self) -> TimedText {
        if self.current_lyric_index >= 0 {
            if let Some(entry) = self.sylt_lyrics.get(self.current_lyric_index as usize) {
                return entry.clone();
            }
        }
        TimedText::default()
    }

    pub fn has_lyrics(&self) -> bool {
        !self.sylt_lyrics.is_empty()
    }

    pub fn get_sylt_lyrics(&self) -> &[TimedText] {
        &self.sylt_lyrics
    }

    pub fn get_current_lyric_index(&self) -> i32 {
        self.current_lyric_index
    }

    /// Update input statistics and emit `StatisticsUpdated`.
    pub fn update_stats(&mut self, stats: InputStats) {
        self.stats = stats;
        self.emit(PlayerSignal::StatisticsUpdated(stats));
    }

    pub fn get_stats(&self) -> &InputStats {
        &self.stats
    }

    pub fn get_renderer_manager(&mut self) -> &mut RendererManager {
        &mut self.renderer_manager
    }
}

/// Percent-decode a URI string (`vlc_uri_decode` helper).
fn percent_decode(input: &str) -> String {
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

/// Per-frame high-resolution time updater (`PlayerHighResolutionTimeUpdater`).
///
/// Updates a target string property with `PlayerController::high_resolution_time()`
/// whenever a window frame tick triggers `update()` and a window is bound.
#[derive(Debug, Clone)]
pub struct PlayerHighResolutionTimeUpdater {
    player_controller: Option<Arc<Mutex<PlayerController>>>,
    window_attached: bool,
    target_attached: bool,
    constant_updates: bool,
    target_value: String,
    item_update_count: u64,
    item_polish_count: u64,
}

impl Default for PlayerHighResolutionTimeUpdater {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerHighResolutionTimeUpdater {
    pub fn new() -> Self {
        Self {
            player_controller: None,
            window_attached: false,
            target_attached: false,
            constant_updates: true,
            target_value: String::new(),
            item_update_count: 0,
            item_polish_count: 0,
        }
    }

    pub fn set_player_controller(&mut self, controller: Option<Arc<Mutex<PlayerController>>>) {
        self.player_controller = controller;
    }

    pub fn set_window(&mut self, attached: bool) {
        if self.window_attached == attached {
            return;
        }
        self.window_attached = attached;
    }

    pub fn is_window_attached(&self) -> bool {
        self.window_attached
    }

    pub fn set_constant_updates(&mut self, constant_updates: bool) {
        self.constant_updates = constant_updates;
    }

    pub fn set_target_attached(&mut self, attached: bool) {
        self.target_attached = attached;
    }

    pub fn target_value(&self) -> &str {
        &self.target_value
    }

    pub fn item_update_count(&self) -> u64 {
        self.item_update_count
    }

    pub fn item_polish_count(&self) -> u64 {
        self.item_polish_count
    }

    /// Sample `PlayerController::high_resolution_time()` and write to the target property.
    pub fn update(&mut self) -> bool {
        if !self.target_attached {
            return false;
        }
        let Some(ref controller_arc) = self.player_controller else {
            return false;
        };
        let Ok(controller) = controller_arc.lock() else {
            return false;
        };

        if self.constant_updates {
            self.item_update_count += 1;
        }

        self.target_value = controller.high_resolution_time();
        self.item_polish_count += 1;
        true
    }
}

/// Singleton main player controller (`MainPlayerController`).
pub struct MainPlayerController;

static MAIN_PLAYER_CONTROLLER: OnceLock<Arc<Mutex<PlayerController>>> = OnceLock::new();

impl MainPlayerController {
    /// Return the global `PlayerController` singleton bound to the main playlist.
    pub fn instance() -> &'static Arc<Mutex<PlayerController>> {
        MAIN_PLAYER_CONTROLLER.get_or_init(|| Arc::new(Mutex::new(PlayerController::new())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ab_loop_state_transitions_and_telekeys() {
        let mut pc = PlayerController::new();
        assert_eq!(pc.get_ab_loop_state(), ABLoopState::None);

        pc.set_time(VlcTime::from_ticks(vlc_tick_from_sec(10)));
        pc.toggle_ab_loop_state();
        assert_eq!(pc.get_ab_loop_state(), ABLoopState::A);
        assert_eq!(pc.get_ab_loop_a().to_vlc_tick(), vlc_tick_from_sec(10));

        pc.set_time(VlcTime::from_ticks(vlc_tick_from_sec(25)));
        pc.toggle_ab_loop_state();
        assert_eq!(pc.get_ab_loop_state(), ABLoopState::B);
        assert_eq!(pc.get_ab_loop_b().to_vlc_tick(), vlc_tick_from_sec(25));

        pc.toggle_ab_loop_state();
        assert_eq!(pc.get_ab_loop_state(), ABLoopState::None);
        assert!(!pc.get_ab_loop_a().valid());
        assert!(!pc.get_ab_loop_b().valid());

        assert_eq!(Telekeys::Red as u32, (b'r' as u32) << 16);
        assert_eq!(
            Telekeys::from_raw(Telekeys::Index as u32),
            Some(Telekeys::Index)
        );
        pc.select_teletext_key(Telekeys::Blue);
        assert_eq!(pc.get_teletext_page(), Telekeys::Blue as i32);
    }

    #[test]
    fn test_volume_rate_and_timer_interpolation() {
        let mut pc = PlayerController::new();
        pc.set_capabilities(
            PLAYER_CAP_SEEK | PLAYER_CAP_PAUSE | PLAYER_CAP_CHANGE_RATE | PLAYER_CAP_REWIND,
        );
        assert!(pc.is_seekable());
        assert!(pc.is_rewindable());

        pc.set_volume(0.5);
        pc.set_volume_up(3);
        assert!((pc.get_volume() - 0.65).abs() < 1e-6);
        pc.set_volume_down(2);
        assert!((pc.get_volume() - 0.55).abs() < 1e-6);

        pc.faster();
        assert!((pc.get_rate() - 2.0).abs() < 1e-6);
        pc.reverse();
        assert!((pc.get_rate() + 2.0).abs() < 1e-6);
        pc.normal_rate();
        assert!((pc.get_rate() - 1.0).abs() < 1e-6);

        pc.set_timer_point(PlayerTimerPoint {
            position: 0.2,
            rate: 2.0,
            ts: vlc_tick_from_sec(10),
            length: vlc_tick_from_sec(100),
            system_date: vlc_tick_from_sec(50),
        });
        pc.update_time(vlc_tick_from_sec(55), false);
        assert_eq!(pc.get_time().to_vlc_tick(), vlc_tick_from_sec(20));
    }

    #[test]
    fn test_lyrics_art_and_high_res_updater() {
        let mut item = InputItem::new(1, "file:///media/song.mp3");
        item.duration = VlcDuration::from_sec(120);
        item.meta.set(META_KEY_TITLE, "Test Song");
        item.meta
            .set(META_KEY_ARTWORK_URL, "file:///tmp/cover%20art.png");
        assert_eq!(
            PlayerController::decode_art_url(&item).as_deref(),
            Some("file:///tmp/cover art.png")
        );

        let mut pc = PlayerController::new();
        pc.set_input(Some(item));
        assert!(pc.has_input());
        assert_eq!(pc.get_title(), "Test Song");
        assert_eq!(pc.get_artwork(), "file:///tmp/cover art.png");

        pc.set_sylt_lyrics(vec![
            TimedText::new("Line 2", VlcTime::from_ticks(vlc_tick_from_sec(12))),
            TimedText::new("Line 1", VlcTime::from_ticks(vlc_tick_from_sec(4))),
        ]);
        pc.set_time(VlcTime::from_ticks(vlc_tick_from_sec(6)));
        assert!(pc.has_lyrics());
        assert_eq!(pc.get_current_lyric_index(), 0);
        assert_eq!(pc.get_current_lyric().text(), "Line 1");

        pc.set_high_resolution_time(SmpteTimecode {
            hours: 1,
            minutes: 2,
            seconds: 3,
            frames: 24,
            drop_frame: false,
        });
        let shared = Arc::new(Mutex::new(pc));
        let mut updater = PlayerHighResolutionTimeUpdater::new();
        updater.set_player_controller(Some(shared));
        updater.set_window(true);
        updater.set_target_attached(true);
        assert!(updater.update());
        assert_eq!(updater.target_value(), "01:02:03:24");
        assert_eq!(updater.item_update_count(), 1);
        assert_eq!(updater.item_polish_count(), 1);
    }

    #[test]
    fn test_associated_media_and_main_singleton() {
        let mut pc = PlayerController::new();
        assert!(pc.add_associated_media(EsCategory::Spu, "", true, false, false).is_err());
        assert!(pc.associate_subtitle_file("file:///subs/movie.srt"));
        assert_eq!(pc.get_subtitle_tracks().count(), 1);

        let main_a = MainPlayerController::instance();
        let main_b = MainPlayerController::instance();
        assert!(Arc::ptr_eq(main_a, main_b));
    }
}
