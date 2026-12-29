//! Pure-Rust port of `videolan/vlc` `src/player/input.c` (Player input implementation).
//!
//! Upstream source: `videolan/vlc` — `src/player/input.c` (and accompanying internal
//! declarations in `src/player/player.h`, `include/vlc_player.h`, and
//! `src/input/input_internal.h`).
//!
//! Copyright © 2018-2019 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;

/// Player capability: can seek (`VLC_PLAYER_CAP_SEEK`).
pub const VLC_PLAYER_CAP_SEEK: i32 = 1 << 0;
/// Player capability: can pause (`VLC_PLAYER_CAP_PAUSE`).
pub const VLC_PLAYER_CAP_PAUSE: i32 = 1 << 1;
/// Player capability: can change playback rate (`VLC_PLAYER_CAP_CHANGE_RATE`).
pub const VLC_PLAYER_CAP_CHANGE_RATE: i32 = 1 << 2;
/// Player capability: can seek back / rewind (`VLC_PLAYER_CAP_REWIND`).
pub const VLC_PLAYER_CAP_REWIND: i32 = 1 << 3;

/// Threshold for detecting rapid consecutive EOS bursts (`VLC_PLAYER_EOS_BURST_THRESHOLD`).
pub const VLC_PLAYER_EOS_BURST_THRESHOLD: VlcTick = vlc_tick_from_ms(250);
/// Base retry delay after successive rapid EOS events (`RETRY_TIMEOUT_BASE`).
pub const RETRY_TIMEOUT_BASE: VlcTick = vlc_tick_from_ms(100);
/// Maximum retry delay after successive rapid EOS events (`RETRY_TIMEOUT_MAX`).
pub const RETRY_TIMEOUT_MAX: VlcTick = vlc_tick_from_ms(3200);
/// Number of rapid EOS events before retry backoff kicks in (`MAX_EOS_BURST`).
pub const MAX_EOS_BURST: u32 = 4;

/// FourCC for Teletext subtitle elementary streams (`VLC_CODEC_TELETEXT`).
pub const VLC_CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");

/// Standard negative status codes used by `vlc_player_DisplayFrameError`.
pub const STATUS_OK: i32 = 0;
pub const STATUS_EAGAIN: i32 = -11;
pub const STATUS_ERANGE: i32 = -34;
pub const STATUS_EBUSY: i32 = -16;
pub const STATUS_ENOTSUP: i32 = -95;
pub const STATUS_EINVAL: i32 = -22;

/// State of the player (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Error state of the player (`enum vlc_player_error`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerError {
    #[default]
    None,
    Generic,
}

/// Seek speed type (`enum vlc_player_seek_speed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerSeekSpeed {
    Precise,
    Fast,
}

/// Seek/delay directive (`enum vlc_player_whence`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerWhence {
    Absolute,
    Relative,
}

/// Reason why the current media is stopping (`enum vlc_player_media_stopping_reason`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerMediaStoppingReason {
    Error,
    Eos,
    User,
}

/// List modification action (`VLC_PLAYER_LIST_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerListAction {
    Added,
    Removed,
    Updated,
}

/// Video output lifecycle action (`VLC_PLAYER_VOUT_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerVoutAction {
    Started,
    Stopped,
}

/// Video output order (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    None,
    Primary,
    Secondary,
}

/// Timer event type (`enum vlc_player_timer_event`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerTimerEvent {
    Playing,
    Paused,
    Discontinuity,
    Stopping,
}

/// Input thread state (`enum input_state_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputState {
    Init,
    Opening,
    Playing,
    Pause,
    End,
    Error,
}

/// Navigation command type (`INPUT_CONTROL_NAV_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputNavType {
    Activate,
    Up,
    Down,
    Left,
    Right,
    Popup,
    Menu,
}

/// Media library restore point (`ml.restore`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcRestorePoint {
    Title,
    Position,
    #[default]
    None,
}

/// Viewpoint orientation (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl VlcViewpoint {
    /// Construct a viewpoint from Euler angles (`vlc_viewpoint_from_euler`).
    pub const fn from_euler(yaw: f32, pitch: f32, roll: f32) -> Self {
        Self {
            yaw,
            pitch,
            roll,
            fov: 0.0,
        }
    }
}

/// A-to-B loop endpoint state (`input->abloop_state[2]`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcPlayerAbLoopState {
    pub time: VlcTick,
    pub pos: f64,
    pub set: bool,
}

/// Timer sample point (`struct vlc_player_timer_point`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcPlayerTimerPoint {
    pub position: f64,
    pub rate: f32,
    pub ts: VlcTick,
    pub length: VlcTick,
    pub live: bool,
    pub system_date: VlcTick,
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
    /// Create a new player program (`vlc_player_program_New`).
    pub fn new(id: i32, name: impl Into<String>) -> Self {
        Self {
            group_id: id,
            name: name.into(),
            selected: false,
            scrambled: false,
        }
    }

    /// Update a player program (`vlc_player_program_Update`).
    pub fn update(&mut self, id: i32, name: impl Into<String>) {
        self.group_id = id;
        self.name = name.into();
    }
}

/// Elementary stream format subset used by player input (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerTrackFmt {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub teletext_magazine: u8,
    pub teletext_page: u8,
}

/// Public track descriptor (`struct vlc_player_track`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerTrack {
    pub es_id: u64,
    pub str_id: Option<String>,
    pub str_id_stable: bool,
    pub name: String,
    pub fmt: VlcPlayerTrackFmt,
    pub selected: bool,
}

/// Private track state (`struct vlc_player_track_priv`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerTrackPriv {
    pub t: VlcPlayerTrack,
    pub vout: Option<u64>,
    pub delay: VlcTick,
    pub vout_order: VlcVoutOrder,
    pub selected_by_user: bool,
}

impl VlcPlayerTrackPriv {
    /// Create a new private track (`vlc_player_track_priv_New`).
    pub fn new(
        es_id: u64,
        str_id: Option<String>,
        str_id_stable: bool,
        name: impl Into<String>,
        fmt: VlcPlayerTrackFmt,
    ) -> Self {
        Self {
            t: VlcPlayerTrack {
                es_id,
                str_id,
                str_id_stable,
                name: name.into(),
                fmt,
                selected: false,
            },
            vout: None,
            delay: 0,
            vout_order: VlcVoutOrder::None,
            selected_by_user: false,
        }
    }

    /// Update track metadata and format (`vlc_player_track_priv_Update`).
    pub fn update(&mut self, name: impl Into<String>, fmt: VlcPlayerTrackFmt) {
        self.t.name = name.into();
        self.t.fmt = fmt;
    }
}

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
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerTitleList {
    pub array: Vec<VlcPlayerTitle>,
}

/// Input stream statistics (`struct input_stats_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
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

/// Media-library restore state (`vlc_ml_playback_states_all` + `input->ml`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerMlState {
    pub aspect_ratio: Option<String>,
    pub crop: Option<String>,
    pub deinterlace: Option<String>,
    pub video_filter: Option<String>,
    pub current_title: i32,
    pub current_video_track: Option<String>,
    pub current_audio_track: Option<String>,
    pub current_subtitle_track: Option<String>,
    pub restore: VlcRestorePoint,
    pub pos: f32,
    pub restore_states: bool,
    pub delay_restore: bool,
    pub has_video_tracks: bool,
    pub has_audio_tracks: bool,
}

impl Default for VlcPlayerMlState {
    fn default() -> Self {
        Self {
            aspect_ratio: None,
            crop: None,
            deinterlace: None,
            video_filter: None,
            current_title: -1,
            current_video_track: None,
            current_audio_track: None,
            current_subtitle_track: None,
            restore: VlcRestorePoint::None,
            pos: -1.0,
            restore_states: false,
            delay_restore: false,
            has_video_tracks: false,
            has_audio_tracks: false,
        }
    }
}

/// Program event action (`struct vlc_input_event_program`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcInputProgramEvent {
    Added { id: i32, title: String },
    Deleted { id: i32 },
    Updated { id: i32, title: String },
    Selected { id: i32 },
    Scrambled { id: i32, scrambled: bool },
}

/// Elementary stream event (`struct vlc_input_event_es`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcInputEsAction {
    Added,
    Deleted,
    Updated,
    Selected,
    Unselected,
}

/// Elementary stream event payload (`struct vlc_input_event_es`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputEsEvent {
    pub action: VlcInputEsAction,
    pub id: u64,
    pub str_id: Option<String>,
    pub str_id_stable: bool,
    pub title: String,
    pub fmt: VlcPlayerTrackFmt,
    pub forced: bool,
    pub vout_order: VlcVoutOrder,
}

/// Video output event action (`struct vlc_input_event_vout`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcInputVoutAction {
    Started,
    Stopped,
}

/// Video output event payload (`struct vlc_input_event_vout`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcInputVoutEvent {
    pub action: VlcInputVoutAction,
    pub vout: u64,
    pub order: VlcVoutOrder,
    pub id: u64,
}

/// Title event (`struct vlc_input_event_title`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcInputTitleEvent {
    NewList { titles: Vec<VlcPlayerTitle> },
    Selected { selected_idx: usize },
}

/// Input thread event (`struct vlc_input_event`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcInputEvent {
    State {
        value: InputState,
        date: VlcTick,
    },
    Dead,
    Eof,
    Rate(f32),
    Capabilities(i32),
    Times {
        position: f64,
        time: VlcTick,
        normal_time: VlcTick,
        length: VlcTick,
        live: bool,
    },
    OutputClock {
        id: u64,
        master: bool,
        system_ts: VlcTick,
        ts: VlcTick,
        rate: f64,
        frame_rate: u32,
        frame_rate_base: u32,
    },
    Title(VlcInputTitleEvent),
    Chapter {
        title: i32,
        seekpoint: i32,
    },
    Program(VlcInputProgramEvent),
    Es(VlcInputEsEvent),
    Record(bool),
    Statistics(InputStats),
    Signal {
        quality: f32,
        strength: f32,
    },
    Cache(f32),
    Vout(VlcInputVoutEvent),
    OutputStatePaused {
        id: u64,
        paused_date: VlcTick,
    },
    OutputStateResumed {
        id: u64,
    },
    ItemMeta,
    ItemInfo,
    ItemEpg,
    Subitems,
    VbiPage(u32),
    VbiTransparency(bool),
    Attachments {
        count: usize,
    },
    NavFailed(InputNavType),
    MouseLeft,
    FrameNextStatus(i32),
    FramePreviousStatus(i32),
}

/// Control pushed to the underlying input thread (`input_ControlPush`).
#[derive(Debug, Clone, PartialEq)]
pub enum InputControl {
    SetPosition { position: f64, fast_seek: bool },
    SetTime { time: VlcTick, fast_seek: bool },
    ResetPosition,
    SetViewpoint(VlcViewpoint),
    UpdateViewpoint(VlcViewpoint),
    SetEsCatIds { cat: EsCategory, str_ids: String },
    SetEsCatDelay { cat: EsCategory, delay: VlcTick },
}

/// Player events emitted via `vlc_player_SendEvent` / `vlc_player_SendEventCount`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcPlayerEvent {
    StateChanged(VlcPlayerState),
    ErrorChanged(VlcPlayerError),
    StoppingCurrentMedia {
        media_id: u64,
        reason: VlcPlayerMediaStoppingReason,
    },
    RateChanged(f32),
    CapabilitiesChanged {
        old_caps: i32,
        new_caps: i32,
    },
    PositionChanged {
        time: VlcTick,
        position: f64,
    },
    LengthChanged(VlcTick),
    ProgramListChanged {
        action: VlcPlayerListAction,
        group_id: i32,
    },
    ProgramSelectionChanged {
        unselected_id: i32,
        selected_id: i32,
    },
    TrackListChanged {
        action: VlcPlayerListAction,
        es_id: u64,
    },
    TrackSelectionChanged {
        unselected_id: Option<u64>,
        selected_id: Option<u64>,
    },
    TitlesChanged(Option<VlcPlayerTitleList>),
    TitleSelectionChanged {
        title_name: String,
        idx: usize,
    },
    ChapterSelectionChanged {
        title_idx: i32,
        chapter_name: String,
        seekpoint: i32,
    },
    RecordingChanged(bool),
    StatisticsChanged(InputStats),
    SignalChanged {
        quality: f32,
        strength: f32,
    },
    BufferingChanged(f32),
    VoutChanged {
        action: VlcPlayerVoutAction,
        vout: u64,
        order: VlcVoutOrder,
        es_id: u64,
    },
    MediaMetaChanged(u64),
    MediaEpgChanged(u64),
    MediaSubitemsChanged(u64),
    MediaAttachmentsAdded {
        media_id: u64,
        count: usize,
    },
    TeletextMenuChanged(bool),
    TeletextEnabledChanged(bool),
    TeletextPageChanged(u32),
    TeletextTransparencyChanged(bool),
    CategoryDelayChanged {
        cat: EsCategory,
        delay: VlcTick,
    },
    NextFrameStatus(i32),
    PrevFrameStatus(i32),
}

/// Side-effect actions triggered by `input.c` against player subsystems.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerSideEffect {
    TimerReset,
    TimerUpdate {
        es_source: Option<u64>,
        es_source_is_master: bool,
        point: VlcPlayerTimerPoint,
        normal_time: VlcTick,
        frame_rate: u32,
        frame_rate_base: u32,
        start_offset: VlcTick,
    },
    TimerEvent {
        es_source: Option<u64>,
        event: VlcPlayerTimerEvent,
        system_date: VlcTick,
    },
    TimerSeekState {
        time: VlcTick,
        position: f64,
    },
    TimerRemoveSource(u64),
    SignalAtoBLoop,
    OpenNextMedia,
    DestructorAddStoppingInput(u64),
    DestructorAddJoinableInput(u64),
    VoutAddCallbacks(u64),
    VoutDelCallbacks(u64),
    AoutIncrementVolume(i32),
    TogglePause,
    Pause,
    SelectTitleIdx(i32),
    OsdPosition {
        time: VlcTick,
        position: f64,
    },
    OsdMessage(String),
    DialogError {
        title: String,
        message: String,
    },
    SetTime(VlcTick),
    SetPosition(f64),
}

/// Player host state required by `src/player/input.c` (`vlc_player_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerContext {
    pub global_state: VlcPlayerState,
    pub started: bool,
    pub deleting: bool,
    pub play_and_pause: bool,
    pub has_next_media: bool,
    pub repeat: u32,
    pub last_eos: VlcTick,
    pub eos_burst_count: u32,
    pub active_input_id: Option<u64>,
    pub now_tick: VlcTick,
    pub start_offset: VlcTick,
    pub short_jump_size_sec: i64,
    pub audio_desync_ms: i64,
    pub sub_delay_tenths: i64,
    pub viewpoint_changeable: bool,
    pub has_frame_status_listener: bool,
    pub video_string_ids: Option<String>,
    pub audio_string_ids: Option<String>,
    pub sub_string_ids: Option<String>,
    pub timer_point: Option<(VlcTick, f64)>,
    pub events: Vec<VlcPlayerEvent>,
    pub controls: Vec<InputControl>,
    pub side_effects: Vec<PlayerSideEffect>,
}

impl Default for VlcPlayerContext {
    fn default() -> Self {
        Self {
            global_state: VlcPlayerState::Stopped,
            started: false,
            deleting: false,
            play_and_pause: false,
            has_next_media: false,
            repeat: 0,
            last_eos: VLC_TICK_INVALID,
            eos_burst_count: 0,
            active_input_id: None,
            now_tick: VLC_TICK_0,
            start_offset: 0,
            short_jump_size_sec: 10,
            audio_desync_ms: 0,
            sub_delay_tenths: 0,
            viewpoint_changeable: false,
            has_frame_status_listener: false,
            video_string_ids: None,
            audio_string_ids: None,
            sub_string_ids: None,
            timer_point: None,
            events: Vec::new(),
            controls: Vec::new(),
            side_effects: Vec::new(),
        }
    }
}

/// Player input instance (`struct vlc_player_input`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerInput {
    pub id: u64,
    pub media_id: u64,
    pub started: bool,
    pub playing: bool,
    pub eof_held: bool,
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
    pub cat_delays: [VlcTick; 4],
    pub program_vector: Vec<VlcPlayerProgram>,
    pub video_track_vector: Vec<VlcPlayerTrackPriv>,
    pub audio_track_vector: Vec<VlcPlayerTrackPriv>,
    pub spu_track_vector: Vec<VlcPlayerTrackPriv>,
    pub teletext_source_es_id: Option<u64>,
    pub titles: Option<VlcPlayerTitleList>,
    pub title_selected: usize,
    pub chapter_selected: usize,
    pub teletext_enabled: bool,
    pub teletext_transparent: bool,
    pub teletext_page: u32,
    pub abloop_state: [VlcPlayerAbLoopState; 2],
    pub ml: VlcPlayerMlState,
    pub repeat: u32,
    pub thread_open: bool,
    pub thread_start_fails: bool,
}

impl VlcPlayerInput {
    /// Allocate and initialize a new `VlcPlayerInput` (`vlc_player_input_New`).
    pub fn new(player: &mut VlcPlayerContext, input_id: u64, media_id: u64) -> VlcResult<Self> {
        let mut input = Self {
            id: input_id,
            media_id,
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
            signal_quality: -1.0,
            signal_strength: -1.0,
            cache: 0.0,
            stats: InputStats::default(),
            cat_delays: [0; 4],
            program_vector: Vec::new(),
            video_track_vector: Vec::new(),
            audio_track_vector: Vec::new(),
            spu_track_vector: Vec::new(),
            teletext_source_es_id: None,
            titles: None,
            title_selected: 0,
            chapter_selected: 0,
            teletext_enabled: false,
            teletext_transparent: false,
            teletext_page: 0,
            abloop_state: [VlcPlayerAbLoopState::default(); 2],
            ml: VlcPlayerMlState::default(),
            repeat: player.repeat,
            thread_open: true,
            thread_start_fails: false,
        };

        if let Some(ids) = player.video_string_ids.clone() {
            input.select_tracks_by_string_ids(player, EsCategory::Video, &ids);
        }
        if let Some(ids) = player.audio_string_ids.clone() {
            input.select_tracks_by_string_ids(player, EsCategory::Audio, &ids);
        }
        if let Some(ids) = player.sub_string_ids.clone() {
            input.select_tracks_by_string_ids(player, EsCategory::Spu, &ids);
        }

        // Initial audio / subtitle delay from configuration.
        let cat_delays = [
            0, // Unknown
            0, // Video
            vlc_tick_from_ms(player.audio_desync_ms),
            player.sub_delay_tenths.saturating_mul(CLOCK_FREQ / 10),
        ];
        let cats = [
            EsCategory::Unknown,
            EsCategory::Video,
            EsCategory::Audio,
            EsCategory::Spu,
        ];
        for (idx, cat) in cats.iter().copied().enumerate() {
            input.cat_delays[idx] = cat_delays[idx];
            if cat_delays[idx] != 0 {
                player.controls.push(InputControl::SetEsCatDelay {
                    cat,
                    delay: cat_delays[idx],
                });
                player.events.push(VlcPlayerEvent::CategoryDelayChanged {
                    cat,
                    delay: cat_delays[idx],
                });
            }
        }

        Ok(input)
    }

    /// Clean up and validate invariants before dropping (`vlc_player_input_Delete`).
    pub fn delete(mut self) -> VlcResult<()> {
        if self.titles.is_some()
            || !self.program_vector.is_empty()
            || !self.video_track_vector.is_empty()
            || !self.audio_track_vector.is_empty()
            || !self.spu_track_vector.is_empty()
            || self.teletext_source_es_id.is_some()
        {
            return Err(VlcError::InvalidArg(
                "player input still holds active titles, programs, tracks, or teletext source"
                    .to_string(),
            ));
        }
        self.thread_open = false;
        Ok(())
    }

    /// Return the track vector for a given ES category (`vlc_player_input_GetTrackVector`).
    pub fn get_track_vector(&self, cat: EsCategory) -> Option<&Vec<VlcPlayerTrackPriv>> {
        match cat {
            EsCategory::Video => Some(&self.video_track_vector),
            EsCategory::Audio => Some(&self.audio_track_vector),
            EsCategory::Spu => Some(&self.spu_track_vector),
            EsCategory::Unknown | EsCategory::Data => None,
        }
    }

    /// Return a mutable track vector for a given ES category (`vlc_player_input_GetTrackVector`).
    pub fn get_track_vector_mut(&mut self, cat: EsCategory) -> Option<&mut Vec<VlcPlayerTrackPriv>> {
        match cat {
            EsCategory::Video => Some(&mut self.video_track_vector),
            EsCategory::Audio => Some(&mut self.audio_track_vector),
            EsCategory::Spu => Some(&mut self.spu_track_vector),
            EsCategory::Unknown | EsCategory::Data => None,
        }
    }

    /// Locate a track and its index by `es_id` (`vlc_player_input_FindTrackById`).
    pub fn find_track_by_id(
        &self,
        cat: EsCategory,
        es_id: u64,
    ) -> Option<(usize, &VlcPlayerTrackPriv)> {
        let vec = self.get_track_vector(cat)?;
        vec.iter().enumerate().find(|(_, t)| t.t.es_id == es_id)
    }

    /// Locate a track across all categories when only `es_id` is known.
    pub fn find_track_by_id_any(&self, es_id: u64) -> Option<(EsCategory, usize, &VlcPlayerTrackPriv)> {
        for cat in [EsCategory::Video, EsCategory::Audio, EsCategory::Spu] {
            if let Some((idx, t)) = self.find_track_by_id(cat, es_id) {
                return Some((cat, idx, t));
            }
        }
        None
    }

    /// Return the current playback time (`vlc_player_input_GetTime`).
    pub fn get_time(&self, player: &VlcPlayerContext, _seeking: bool, _system_now: VlcTick) -> VlcTick {
        if player.active_input_id == Some(self.id) {
            if let Some((ts, _)) = player.timer_point {
                return ts;
            }
        }
        self.time
    }

    /// Return the current playback normalized position (`vlc_player_input_GetPos`).
    pub fn get_pos(&self, player: &VlcPlayerContext, _seeking: bool, _system_now: VlcTick) -> f64 {
        if player.active_input_id == Some(self.id) {
            if let Some((_, pos)) = player.timer_point {
                return pos;
            }
        }
        self.position
    }

    /// Evaluate and trigger A-to-B loop jumps (`vlc_player_input_HandleAtoBLoop`).
    pub fn handle_a_to_b_loop(&self, player: &mut VlcPlayerContext, forced: bool) -> bool {
        if !self.abloop_state[0].set
            || !self.abloop_state[1].set
            || (self.capabilities & VLC_PLAYER_CAP_SEEK) == 0
        {
            return false;
        }

        if player.active_input_id != Some(self.id) {
            return false;
        }

        let now = player.now_tick;
        if self.abloop_state[0].time != VLC_TICK_INVALID
            && self.abloop_state[1].time != VLC_TICK_INVALID
        {
            let time = self.get_time(player, false, now);
            if forced || (time != VLC_TICK_INVALID && time >= self.abloop_state[1].time) {
                player
                    .side_effects
                    .push(PlayerSideEffect::SetTime(self.abloop_state[0].time));
            }
            return true;
        }

        let pos = self.get_pos(player, false, now);
        if forced || pos >= self.abloop_state[1].pos {
            player
                .side_effects
                .push(PlayerSideEffect::SetPosition(self.abloop_state[0].pos));
            return true;
        }

        false
    }

    /// Start the input thread (`vlc_player_input_Start`).
    pub fn start(&mut self) -> VlcResult<()> {
        if !self.thread_open || self.thread_start_fails {
            return Err(VlcError::Generic("failed to start input thread".to_string()));
        }
        self.started = true;
        Ok(())
    }

    /// Seek to an absolute or relative position in `[0.0, 1.0]` (`vlc_player_input_SeekByPos`).
    pub fn seek_by_pos(
        &mut self,
        player: &mut VlcPlayerContext,
        mut position: f64,
        speed: VlcPlayerSeekSpeed,
        whence: VlcPlayerWhence,
    ) {
        if self.eof_released {
            return;
        }

        if whence == VlcPlayerWhence::Relative {
            debug_assert!((-1.0..=1.0).contains(&position));
            position += self.get_pos(player, true, player.now_tick);
        } else {
            debug_assert!((0.0..=1.0).contains(&position));
        }

        position = position.clamp(0.0, 1.0);

        player.side_effects.push(PlayerSideEffect::TimerSeekState {
            time: VLC_TICK_INVALID,
            position,
        });
        self.eof_held = false;

        player.controls.push(InputControl::SetPosition {
            position,
            fast_seek: speed == VlcPlayerSeekSpeed::Fast,
        });
        player.side_effects.push(PlayerSideEffect::OsdPosition {
            time: VLC_TICK_INVALID,
            position,
        });
    }

    /// Seek to an absolute or relative timestamp (`vlc_player_input_SeekByTime`).
    pub fn seek_by_time(
        &mut self,
        player: &mut VlcPlayerContext,
        mut time: VlcTick,
        speed: VlcPlayerSeekSpeed,
        whence: VlcPlayerWhence,
    ) {
        if self.eof_released {
            return;
        }

        if whence == VlcPlayerWhence::Relative {
            time = time.saturating_add(self.get_time(player, true, player.now_tick));
        }

        if time < VLC_TICK_0 {
            time = VLC_TICK_0;
        }

        player.side_effects.push(PlayerSideEffect::TimerSeekState {
            time,
            position: -1.0,
        });
        self.eof_held = false;

        player.controls.push(InputControl::SetTime {
            time,
            fast_seek: speed == VlcPlayerSeekSpeed::Fast,
        });
        player.side_effects.push(PlayerSideEffect::OsdPosition {
            time,
            position: -1.0,
        });
    }

    /// Push a viewpoint set or relative update (`vlc_player_input_UpdateViewpoint`).
    pub fn update_viewpoint(
        &self,
        player: &mut VlcPlayerContext,
        viewpoint: &VlcViewpoint,
        whence: VlcPlayerWhence,
    ) {
        match whence {
            VlcPlayerWhence::Absolute => {
                player
                    .controls
                    .push(InputControl::SetViewpoint(*viewpoint));
            }
            VlcPlayerWhence::Relative => {
                player
                    .controls
                    .push(InputControl::UpdateViewpoint(*viewpoint));
            }
        }
    }

    /// Compute the exponential backoff retry delay after rapid EOS bursts (`vlc_player_WaitRetryDelay`).
    ///
    /// Returns `0` when `eos_burst_count <= MAX_EOS_BURST`, otherwise `100ms * 2^(burst - 5)`
    /// capped at `3200ms`.
    pub fn compute_retry_delay(eos_burst_count: u32) -> VlcTick {
        if eos_burst_count <= MAX_EOS_BURST {
            return 0;
        }
        let pow = eos_burst_count - MAX_EOS_BURST;
        let mut delay = RETRY_TIMEOUT_BASE;
        let mut i = 1;
        while i < pow && delay < RETRY_TIMEOUT_MAX {
            delay = delay.saturating_mul(2);
            i += 1;
        }
        delay.min(RETRY_TIMEOUT_MAX)
    }

    /// Handle player-level input state transitions (`vlc_player_input_HandleState`).
    pub fn handle_state(
        &mut self,
        player: &mut VlcPlayerContext,
        state: VlcPlayerState,
        state_date: VlcTick,
    ) {
        // The STOPPING state can be set earlier by the player. In that case,
        // ignore all future events except the STOPPED one.
        if self.state == VlcPlayerState::Stopping && state != VlcPlayerState::Stopped {
            return;
        }

        let last_state = self.state;
        self.state = state;

        let mut send_event = player.global_state != state;
        match self.state {
            VlcPlayerState::Stopped => {
                debug_assert!(!self.started);
                debug_assert!(player.active_input_id != Some(self.id));

                if self.titles.take().is_some() {
                    player.events.push(VlcPlayerEvent::TitlesChanged(None));
                }

                player.side_effects.push(PlayerSideEffect::TimerReset);

                if player.last_eos != VLC_TICK_INVALID {
                    let diff = player.now_tick - player.last_eos;
                    if diff < VLC_PLAYER_EOS_BURST_THRESHOLD {
                        player.eos_burst_count = player.eos_burst_count.saturating_add(1);
                    } else {
                        player.eos_burst_count = 0;
                    }
                }

                if player.started {
                    let delay = Self::compute_retry_delay(player.eos_burst_count);
                    if delay > 0 {
                        player.now_tick = player.now_tick.saturating_add(delay);
                    }
                }

                player.last_eos = player.now_tick;

                if !player.deleting {
                    player.side_effects.push(PlayerSideEffect::OpenNextMedia);
                    if player.active_input_id.is_some() && player.started {
                        // Caller starts the newly opened next input if present.
                    }
                }
                if player.active_input_id.is_none() {
                    player.started = false;
                }

                send_event = !player.started && last_state != VlcPlayerState::Stopped;
            }
            VlcPlayerState::Stopping => {
                let reason = if self.error != VlcPlayerError::None {
                    VlcPlayerMediaStoppingReason::Error
                } else if !self.started || self.eof_released {
                    VlcPlayerMediaStoppingReason::User
                } else {
                    VlcPlayerMediaStoppingReason::Eos
                };
                self.started = false;

                player.events.push(VlcPlayerEvent::StoppingCurrentMedia {
                    media_id: self.media_id,
                    reason,
                });

                player.side_effects.push(PlayerSideEffect::TimerEvent {
                    es_source: None,
                    event: VlcPlayerTimerEvent::Discontinuity,
                    system_date: VLC_TICK_INVALID,
                });
                player.side_effects.push(PlayerSideEffect::TimerEvent {
                    es_source: None,
                    event: VlcPlayerTimerEvent::Stopping,
                    system_date: VLC_TICK_INVALID,
                });

                if player.active_input_id == Some(self.id) {
                    player.active_input_id = None;
                }

                if player.started && !player.has_next_media {
                    player.started = false;
                }
                send_event = !player.started;
            }
            VlcPlayerState::Playing => {
                self.pause_date = VLC_TICK_INVALID;
                player.side_effects.push(PlayerSideEffect::SignalAtoBLoop);
                player.side_effects.push(PlayerSideEffect::TimerEvent {
                    es_source: None,
                    event: VlcPlayerTimerEvent::Playing,
                    system_date: state_date,
                });
                if player.started && player.global_state == VlcPlayerState::Playing {
                    send_event = false;
                }
            }
            VlcPlayerState::Started => {
                if player.started && player.global_state == VlcPlayerState::Playing {
                    send_event = false;
                }
            }
            VlcPlayerState::Paused => {
                debug_assert!(
                    player.global_state == VlcPlayerState::Playing
                        || player.global_state == VlcPlayerState::Started
                );
                debug_assert!(state_date != VLC_TICK_INVALID);
                self.pause_date = state_date;

                player.side_effects.push(PlayerSideEffect::SignalAtoBLoop);
                player.side_effects.push(PlayerSideEffect::TimerEvent {
                    es_source: None,
                    event: VlcPlayerTimerEvent::Paused,
                    system_date: self.pause_date,
                });
            }
        }

        if send_event {
            debug_assert!(player.global_state != self.state);
            player.global_state = self.state;
            player
                .events
                .push(VlcPlayerEvent::StateChanged(player.global_state));
        }
    }

    /// Translate raw input thread state events into player state transitions (`vlc_player_input_HandleStateEvent`).
    pub fn handle_state_event(
        &mut self,
        player: &mut VlcPlayerContext,
        state: InputState,
        state_date: VlcTick,
    ) {
        match state {
            InputState::Opening => {
                self.handle_state(player, VlcPlayerState::Started, VLC_TICK_INVALID);
            }
            InputState::Playing => {
                self.playing = true;
                self.handle_state(player, VlcPlayerState::Playing, state_date);
            }
            InputState::Pause => {
                self.handle_state(player, VlcPlayerState::Paused, state_date);
            }
            InputState::End => {
                self.playing = false;
                self.handle_state(player, VlcPlayerState::Stopping, VLC_TICK_INVALID);
                player
                    .side_effects
                    .push(PlayerSideEffect::DestructorAddStoppingInput(self.id));
            }
            InputState::Error => {
                // Don't send errors if the input is stopped by the user.
                if self.started {
                    self.error = VlcPlayerError::Generic;
                    player
                        .events
                        .push(VlcPlayerEvent::ErrorChanged(self.error));
                }
                // If `playing` is false, opening failed and END_S will not be reached.
                if !self.playing {
                    self.handle_state(player, VlcPlayerState::Stopping, VLC_TICK_INVALID);
                    player
                        .side_effects
                        .push(PlayerSideEffect::DestructorAddStoppingInput(self.id));
                }
            }
            InputState::Init => {}
        }
    }

    /// Process program add/delete/update/select/scramble events (`vlc_player_input_HandleProgramEvent`).
    pub fn handle_program_event(
        &mut self,
        player: &mut VlcPlayerContext,
        ev: &VlcInputProgramEvent,
    ) {
        match ev {
            VlcInputProgramEvent::Added { id, title } => {
                let prgm = VlcPlayerProgram::new(*id, title.clone());
                self.program_vector.push(prgm);
                player.events.push(VlcPlayerEvent::ProgramListChanged {
                    action: VlcPlayerListAction::Added,
                    group_id: *id,
                });
            }
            VlcInputProgramEvent::Deleted { id } => {
                if let Some(idx) = self.program_vector.iter().position(|p| p.group_id == *id) {
                    player.events.push(VlcPlayerEvent::ProgramListChanged {
                        action: VlcPlayerListAction::Removed,
                        group_id: *id,
                    });
                    self.program_vector.remove(idx);
                }
            }
            VlcInputProgramEvent::Updated { id, title } => {
                if let Some(prgm) = self.program_vector.iter_mut().find(|p| p.group_id == *id) {
                    prgm.update(*id, title.clone());
                    player.events.push(VlcPlayerEvent::ProgramListChanged {
                        action: VlcPlayerListAction::Updated,
                        group_id: *id,
                    });
                }
            }
            VlcInputProgramEvent::Scrambled { id, scrambled } => {
                if let Some(prgm) = self.program_vector.iter_mut().find(|p| p.group_id == *id) {
                    prgm.scrambled = *scrambled;
                    player.events.push(VlcPlayerEvent::ProgramListChanged {
                        action: VlcPlayerListAction::Updated,
                        group_id: *id,
                    });
                }
            }
            VlcInputProgramEvent::Selected { id } => {
                let mut unselected_id = -1;
                let mut selected_id = -1;
                for prgm in &mut self.program_vector {
                    if prgm.group_id == *id {
                        if !prgm.selected {
                            debug_assert_eq!(selected_id, -1);
                            prgm.selected = true;
                            selected_id = prgm.group_id;
                        }
                    } else if prgm.selected {
                        debug_assert_eq!(unselected_id, -1);
                        prgm.selected = false;
                        unselected_id = prgm.group_id;
                    }
                }
                if unselected_id != -1 || selected_id != -1 {
                    player
                        .events
                        .push(VlcPlayerEvent::ProgramSelectionChanged {
                            unselected_id,
                            selected_id,
                        });
                }
            }
        }
    }

    /// Find another Teletext track matching `selected`, excluding `exclude_es_id` (`vlc_player_FindTeletextSource`).
    pub fn find_teletext_source(
        &self,
        exclude_es_id: u64,
        selected: bool,
    ) -> Option<&VlcPlayerTrackPriv> {
        self.spu_track_vector.iter().find(|t| {
            t.t.fmt.codec == VLC_CODEC_TELETEXT
                && t.t.es_id != exclude_es_id
                && t.t.selected == selected
        })
    }

    /// Compute the Teletext 3-digit user page number from magazine and BCD page (`vlc_player_input_TeletextUserPage`).
    pub const fn teletext_user_page(track: &VlcPlayerTrackPriv) -> u32 {
        let mag = track.t.fmt.teletext_magazine as u32;
        let page = track.t.fmt.teletext_page as u32;
        (mag % 10) * 100 + (page & 0x0F) + ((page >> 4) & 0x0F) * 10
    }

    /// Handle Teletext menu/source/page state on ES events (`vlc_player_input_HandleTeletextMenu`).
    pub fn handle_teletext_menu(
        &mut self,
        player: &mut VlcPlayerContext,
        ev: &VlcInputEsEvent,
        track_es_id: u64,
    ) {
        if ev.fmt.cat != EsCategory::Spu || ev.fmt.codec != VLC_CODEC_TELETEXT {
            return;
        }

        match ev.action {
            VlcInputEsAction::Added => {
                if self.teletext_source_es_id.is_none() {
                    self.teletext_source_es_id = Some(track_es_id);
                    player
                        .events
                        .push(VlcPlayerEvent::TeletextMenuChanged(true));
                }
            }
            VlcInputEsAction::Deleted => {
                if self.teletext_source_es_id == Some(track_es_id) {
                    let replacement = self
                        .find_teletext_source(track_es_id, true)
                        .or_else(|| self.find_teletext_source(track_es_id, false))
                        .map(|t| (t.t.es_id, t.t.selected, Self::teletext_user_page(t)));

                    match replacement {
                        None => {
                            self.teletext_source_es_id = None;
                            if self.teletext_enabled {
                                self.teletext_enabled = false;
                                player
                                    .events
                                    .push(VlcPlayerEvent::TeletextEnabledChanged(false));
                            }
                            player
                                .events
                                .push(VlcPlayerEvent::TeletextMenuChanged(false));
                        }
                        Some((new_id, new_selected, new_page)) => {
                            self.teletext_source_es_id = Some(new_id);
                            if new_selected != self.teletext_enabled {
                                self.teletext_enabled = new_selected;
                                player
                                    .events
                                    .push(VlcPlayerEvent::TeletextEnabledChanged(new_selected));
                            }
                            self.teletext_page = new_page;
                            player
                                .events
                                .push(VlcPlayerEvent::TeletextPageChanged(self.teletext_page));
                        }
                    }
                }
            }
            VlcInputEsAction::Updated => {}
            VlcInputEsAction::Selected => {
                if !self.teletext_enabled {
                    let page = self
                        .find_track_by_id(EsCategory::Spu, track_es_id)
                        .map(|(_, t)| Self::teletext_user_page(t))
                        .unwrap_or(100);
                    self.teletext_source_es_id = Some(track_es_id);
                    self.teletext_enabled = true;
                    self.teletext_page = page;
                    player
                        .events
                        .push(VlcPlayerEvent::TeletextEnabledChanged(true));
                    player
                        .events
                        .push(VlcPlayerEvent::TeletextPageChanged(self.teletext_page));
                }
            }
            VlcInputEsAction::Unselected => {
                if self.teletext_source_es_id == Some(track_es_id) {
                    let other = self
                        .find_teletext_source(track_es_id, true)
                        .map(|t| (t.t.es_id, Self::teletext_user_page(t)));
                    if let Some((other_id, other_page)) = other {
                        self.teletext_source_es_id = Some(other_id);
                        if !self.teletext_enabled {
                            self.teletext_enabled = true;
                            player
                                .events
                                .push(VlcPlayerEvent::TeletextEnabledChanged(true));
                        }
                        self.teletext_page = other_page;
                        player
                            .events
                            .push(VlcPlayerEvent::TeletextPageChanged(self.teletext_page));
                    } else {
                        self.teletext_enabled = false;
                        player
                            .events
                            .push(VlcPlayerEvent::TeletextEnabledChanged(false));
                    }
                }
            }
        }
    }

    /// Process elementary stream lifecycle and selection events (`vlc_player_input_HandleEsEvent`).
    pub fn handle_es_event(&mut self, player: &mut VlcPlayerContext, ev: &VlcInputEsEvent) {
        let cat = ev.fmt.cat;
        if self.get_track_vector(cat).is_none() {
            return; // Unknown or Data ES not handled
        }

        match ev.action {
            VlcInputEsAction::Added => {
                let trackpriv = VlcPlayerTrackPriv::new(
                    ev.id,
                    ev.str_id.clone(),
                    ev.str_id_stable,
                    ev.title.clone(),
                    ev.fmt.clone(),
                );
                if cat == EsCategory::Video {
                    self.ml.has_video_tracks = true;
                } else if cat == EsCategory::Audio {
                    self.ml.has_audio_tracks = true;
                }
                if let Some(vec) = self.get_track_vector_mut(cat) {
                    vec.push(trackpriv);
                }
                player.events.push(VlcPlayerEvent::TrackListChanged {
                    action: VlcPlayerListAction::Added,
                    es_id: ev.id,
                });
                self.handle_teletext_menu(player, ev, ev.id);
            }
            VlcInputEsAction::Deleted => {
                let idx_opt = self
                    .get_track_vector(cat)
                    .and_then(|vec| vec.iter().position(|t| t.t.es_id == ev.id));
                if let Some(idx) = idx_opt {
                    self.handle_teletext_menu(player, ev, ev.id);
                    player.events.push(VlcPlayerEvent::TrackListChanged {
                        action: VlcPlayerListAction::Removed,
                        es_id: ev.id,
                    });
                    if let Some(vec) = self.get_track_vector_mut(cat) {
                        vec.remove(idx);
                    }
                }
            }
            VlcInputEsAction::Updated => {
                if let Some(vec) = self.get_track_vector_mut(cat) {
                    if let Some(trackpriv) = vec.iter_mut().find(|t| t.t.es_id == ev.id) {
                        trackpriv.update(ev.title.clone(), ev.fmt.clone());
                        player.events.push(VlcPlayerEvent::TrackListChanged {
                            action: VlcPlayerListAction::Updated,
                            es_id: ev.id,
                        });
                        self.handle_teletext_menu(player, ev, ev.id);
                    }
                }
            }
            VlcInputEsAction::Selected => {
                let mut found = false;
                if let Some(vec) = self.get_track_vector_mut(cat) {
                    if let Some(trackpriv) = vec.iter_mut().find(|t| t.t.es_id == ev.id) {
                        trackpriv.t.selected = true;
                        trackpriv.selected_by_user = ev.forced;
                        trackpriv.vout_order = ev.vout_order;
                        found = true;
                    }
                }
                if found {
                    player.events.push(VlcPlayerEvent::TrackSelectionChanged {
                        unselected_id: None,
                        selected_id: Some(ev.id),
                    });
                    self.handle_teletext_menu(player, ev, ev.id);
                }
            }
            VlcInputEsAction::Unselected => {
                let mut found = false;
                if let Some(vec) = self.get_track_vector_mut(cat) {
                    if let Some(trackpriv) = vec.iter_mut().find(|t| t.t.es_id == ev.id) {
                        player
                            .side_effects
                            .push(PlayerSideEffect::TimerRemoveSource(ev.id));
                        trackpriv.t.selected = false;
                        trackpriv.selected_by_user = false;
                        found = true;
                    }
                }
                if found {
                    player.events.push(VlcPlayerEvent::TrackSelectionChanged {
                        unselected_id: Some(ev.id),
                        selected_id: None,
                    });
                    self.handle_teletext_menu(player, ev, ev.id);
                }
            }
        }
    }

    /// Process title list and selection events (`vlc_player_input_HandleTitleEvent`).
    pub fn handle_title_event(&mut self, player: &mut VlcPlayerContext, ev: &VlcInputTitleEvent) {
        match ev {
            VlcInputTitleEvent::NewList { titles } => {
                self.title_selected = 0;
                self.chapter_selected = 0;
                let list = if titles.is_empty() {
                    None
                } else {
                    Some(VlcPlayerTitleList {
                        array: titles.clone(),
                    })
                };
                self.titles = list.clone();
                player
                    .events
                    .push(VlcPlayerEvent::TitlesChanged(list));

                if let Some(ref title_list) = self.titles {
                    player.events.push(VlcPlayerEvent::TitleSelectionChanged {
                        title_name: title_list.array[0].name.clone(),
                        idx: 0,
                    });
                    if self.ml.restore == VlcRestorePoint::Title
                        && self.ml.current_title >= 0
                        && (self.ml.current_title as usize) < title_list.array.len()
                    {
                        player.side_effects.push(PlayerSideEffect::SelectTitleIdx(
                            self.ml.current_title,
                        ));
                    }
                    self.ml.restore = VlcRestorePoint::Position;
                } else {
                    self.ml.restore = VlcRestorePoint::None;
                }
            }
            VlcInputTitleEvent::Selected { selected_idx } => {
                let Some(ref title_list) = self.titles else {
                    return;
                };
                if *selected_idx >= title_list.array.len() {
                    return;
                }
                self.title_selected = *selected_idx;
                player.events.push(VlcPlayerEvent::TitleSelectionChanged {
                    title_name: title_list.array[self.title_selected].name.clone(),
                    idx: self.title_selected,
                });

                if self.ml.restore == VlcRestorePoint::Position
                    && self.ml.current_title >= 0
                    && (self.ml.current_title as usize) == *selected_idx
                    && self.ml.pos > 0.0
                {
                    player.controls.push(InputControl::SetPosition {
                        position: self.ml.pos as f64,
                        fast_seek: false,
                    });
                }
                self.ml.restore = VlcRestorePoint::None;
            }
        }
    }

    /// Process chapter selection events (`vlc_player_input_HandleChapterEvent`).
    pub fn handle_chapter_event(
        &mut self,
        player: &mut VlcPlayerContext,
        title_idx: i32,
        seekpoint: i32,
    ) {
        let Some(ref title_list) = self.titles else {
            return;
        };
        if title_idx < 0 || seekpoint < 0 {
            return;
        }
        let t_idx = title_idx as usize;
        if t_idx >= title_list.array.len() {
            return;
        }
        let title = &title_list.array[t_idx];
        if title.chapters.is_empty() {
            return;
        }
        let c_idx = seekpoint as usize;
        if c_idx >= title.chapters.len() {
            return;
        }

        self.title_selected = t_idx;
        self.chapter_selected = c_idx;
        let chapter = &title.chapters[c_idx];
        player.events.push(VlcPlayerEvent::ChapterSelectionChanged {
            title_idx,
            chapter_name: chapter.name.clone(),
            seekpoint,
        });
    }

    /// Process video output start/stop events (`vlc_player_input_HandleVoutEvent`).
    pub fn handle_vout_event(&mut self, player: &mut VlcPlayerContext, ev: &VlcInputVoutEvent) {
        let Some((cat, idx, _)) = self.find_track_by_id_any(ev.id) else {
            return;
        };
        let is_video_es = cat == EsCategory::Video;
        let vec = match self.get_track_vector_mut(cat) {
            Some(v) => v,
            None => return,
        };
        let trackpriv = &mut vec[idx];

        match ev.action {
            VlcInputVoutAction::Started => {
                trackpriv.vout = Some(ev.vout);
                player.events.push(VlcPlayerEvent::VoutChanged {
                    action: VlcPlayerVoutAction::Started,
                    vout: ev.vout,
                    order: ev.order,
                    es_id: ev.id,
                });
                if is_video_es {
                    player
                        .side_effects
                        .push(PlayerSideEffect::VoutAddCallbacks(ev.vout));
                }
            }
            VlcInputVoutAction::Stopped => {
                if is_video_es {
                    player
                        .side_effects
                        .push(PlayerSideEffect::VoutDelCallbacks(ev.vout));
                }
                trackpriv.vout = None;
                player.events.push(VlcPlayerEvent::VoutChanged {
                    action: VlcPlayerVoutAction::Stopped,
                    vout: ev.vout,
                    order: VlcVoutOrder::None,
                    es_id: ev.id,
                });
            }
        }
    }

    /// Fallback navigation when the demux cannot handle menu navigation (`vlc_player_input_NavigationFallback`).
    pub fn navigation_fallback(&mut self, player: &mut VlcPlayerContext, nav_type: InputNavType) {
        let (vol_direction, seek_direction, yaw, pitch, roll) = match nav_type {
            InputNavType::Up => (1, 0, 0.0_f32, -1.0_f32, 0.0_f32),
            InputNavType::Down => (-1, 0, 0.0_f32, 1.0_f32, 0.0_f32),
            InputNavType::Left => (0, -1, -1.0_f32, 0.0_f32, 0.0_f32),
            InputNavType::Right => (0, 1, 1.0_f32, 0.0_f32, 0.0_f32),
            InputNavType::Activate | InputNavType::Popup | InputNavType::Menu => return,
        };

        if player.viewpoint_changeable {
            let vp = VlcViewpoint::from_euler(yaw, pitch, roll);
            self.update_viewpoint(player, &vp, VlcPlayerWhence::Relative);
        } else if seek_direction != 0 {
            let it = vlc_tick_from_sec(seek_direction * player.short_jump_size_sec);
            self.seek_by_time(
                player,
                it,
                VlcPlayerSeekSpeed::Precise,
                VlcPlayerWhence::Relative,
            );
        } else if vol_direction != 0 && player.active_input_id == Some(self.id) {
            player
                .side_effects
                .push(PlayerSideEffect::AoutIncrementVolume(vol_direction));
        }
    }

    /// Fallback action when mouse-left is received (`vlc_player_input_MouseFallback`).
    pub fn mouse_fallback(&self, player: &mut VlcPlayerContext) {
        player.side_effects.push(PlayerSideEffect::TogglePause);
    }

    /// Display OSD or error dialog for frame-step status (`vlc_player_DisplayFrameError`).
    pub fn display_frame_error(
        player: &mut VlcPlayerContext,
        title: &str,
        title_error: &str,
        status: i32,
    ) {
        match status {
            STATUS_OK => {
                player
                    .side_effects
                    .push(PlayerSideEffect::OsdMessage(title.to_string()));
            }
            STATUS_EAGAIN => {}
            STATUS_ERANGE => {
                player.side_effects.push(PlayerSideEffect::DialogError {
                    title: title_error.to_string(),
                    message: "can't seek back".to_string(),
                });
            }
            STATUS_EBUSY => {
                player.side_effects.push(PlayerSideEffect::DialogError {
                    title: title_error.to_string(),
                    message: "no video found".to_string(),
                });
            }
            STATUS_ENOTSUP => {
                player.side_effects.push(PlayerSideEffect::DialogError {
                    title: title_error.to_string(),
                    message: "can't pause/seek/pace".to_string(),
                });
            }
            _ => {
                player.side_effects.push(PlayerSideEffect::DialogError {
                    title: title_error.to_string(),
                    message: "invalid state".to_string(),
                });
            }
        }
    }

    /// Handle frame-next status feedback (`vlc_player_input_FrameNextStatus`).
    pub fn frame_next_status(&self, player: &mut VlcPlayerContext, status: i32) {
        player
            .events
            .push(VlcPlayerEvent::NextFrameStatus(status));
        if player.has_frame_status_listener {
            return;
        }
        Self::display_frame_error(player, "Next frame", "Next frame error", status);
    }

    /// Handle frame-previous status feedback (`vlc_player_input_FramePreviousStatus`).
    pub fn frame_previous_status(&self, player: &mut VlcPlayerContext, status: i32) {
        player
            .events
            .push(VlcPlayerEvent::PrevFrameStatus(status));
        if player.has_frame_status_listener {
            return;
        }
        Self::display_frame_error(player, "Previous frame", "Previous frame error", status);
    }

    /// Main input thread event dispatcher (`input_thread_Events`).
    pub fn handle_input_event(
        &mut self,
        player: &mut VlcPlayerContext,
        event: &VlcInputEvent,
    ) -> bool {
        if let VlcInputEvent::OutputClock {
            id,
            master,
            system_ts,
            ts,
            rate,
            frame_rate,
            frame_rate_base,
        } = event
        {
            if *system_ts != VLC_TICK_INVALID {
                let point = VlcPlayerTimerPoint {
                    position: 0.0,
                    rate: *rate as f32,
                    ts: *ts,
                    length: VLC_TICK_INVALID,
                    live: false,
                    system_date: *system_ts,
                };
                player.side_effects.push(PlayerSideEffect::TimerUpdate {
                    es_source: Some(*id),
                    es_source_is_master: *master,
                    point,
                    normal_time: VLC_TICK_INVALID,
                    frame_rate: *frame_rate,
                    frame_rate_base: *frame_rate_base,
                    start_offset: 0,
                });
            } else {
                player.side_effects.push(PlayerSideEffect::TimerEvent {
                    es_source: Some(*id),
                    event: VlcPlayerTimerEvent::Discontinuity,
                    system_date: VLC_TICK_INVALID,
                });
            }
            return true;
        }

        let mut handled = true;
        match event {
            VlcInputEvent::State { value, date } => {
                self.handle_state_event(player, *value, *date);
            }
            VlcInputEvent::Eof => {
                if self.handle_a_to_b_loop(player, true) {
                    return true;
                }
                if player.play_and_pause {
                    player.side_effects.push(PlayerSideEffect::Pause);
                    self.eof_held = true;
                    handled = true;
                } else if self.repeat > 0 {
                    self.repeat -= 1;
                    player.controls.push(InputControl::ResetPosition);
                    handled = true;
                } else {
                    handled = false;
                }
            }
            VlcInputEvent::Rate(rate) => {
                self.rate = *rate;
                player.side_effects.push(PlayerSideEffect::SignalAtoBLoop);
                player
                    .events
                    .push(VlcPlayerEvent::RateChanged(self.rate));
            }
            VlcInputEvent::Capabilities(caps) => {
                let old_caps = self.capabilities;
                self.capabilities = *caps;
                player.events.push(VlcPlayerEvent::CapabilitiesChanged {
                    old_caps,
                    new_caps: self.capabilities,
                });
            }
            VlcInputEvent::Times {
                position,
                time,
                normal_time,
                length,
                live,
            } => {
                let mut changed = false;
                let mut system_date = VLC_TICK_INVALID;
                let duration = *length;

                if *time != VLC_TICK_INVALID
                    && (self.time != *time || (self.position - *position).abs() > f64::EPSILON)
                {
                    self.time = *time;
                    self.position = *position;
                    system_date = player.now_tick;
                    changed = true;
                    player.events.push(VlcPlayerEvent::PositionChanged {
                        time: self.time,
                        position: self.position,
                    });
                    self.handle_a_to_b_loop(player, false);
                }

                if self.length != duration {
                    self.length = duration;
                    player
                        .events
                        .push(VlcPlayerEvent::LengthChanged(self.length));
                    changed = true;
                }

                if self.live != *live {
                    self.live = *live;
                    changed = true;
                }

                if self.normal_time != *normal_time {
                    self.normal_time = *normal_time;
                    changed = true;
                }

                if changed {
                    let point = VlcPlayerTimerPoint {
                        position: self.position,
                        rate: self.rate,
                        ts: self.time,
                        length: self.length,
                        live: self.live,
                        system_date,
                    };
                    player.side_effects.push(PlayerSideEffect::TimerUpdate {
                        es_source: None,
                        es_source_is_master: false,
                        point,
                        normal_time: self.normal_time,
                        frame_rate: 0,
                        frame_rate_base: 0,
                        start_offset: player.start_offset,
                    });
                    player.side_effects.push(PlayerSideEffect::SignalAtoBLoop);
                }
            }
            VlcInputEvent::Program(prgm) => {
                self.handle_program_event(player, prgm);
            }
            VlcInputEvent::Es(es) => {
                self.handle_es_event(player, es);
            }
            VlcInputEvent::Title(title) => {
                self.handle_title_event(player, title);
            }
            VlcInputEvent::Chapter { title, seekpoint } => {
                self.handle_chapter_event(player, *title, *seekpoint);
            }
            VlcInputEvent::Record(rec) => {
                self.recording = *rec;
                player
                    .events
                    .push(VlcPlayerEvent::RecordingChanged(self.recording));
            }
            VlcInputEvent::Statistics(stats) => {
                self.stats = *stats;
                player
                    .events
                    .push(VlcPlayerEvent::StatisticsChanged(self.stats));
            }
            VlcInputEvent::Signal { quality, strength } => {
                self.signal_quality = *quality;
                self.signal_strength = *strength;
                player.events.push(VlcPlayerEvent::SignalChanged {
                    quality: self.signal_quality,
                    strength: self.signal_strength,
                });
            }
            VlcInputEvent::Cache(cache) => {
                if *cache == 0.0_f32 {
                    player.side_effects.push(PlayerSideEffect::TimerEvent {
                        es_source: None,
                        event: VlcPlayerTimerEvent::Discontinuity,
                        system_date: VLC_TICK_INVALID,
                    });
                }
                self.cache = *cache;
                player
                    .events
                    .push(VlcPlayerEvent::BufferingChanged(self.cache));
            }
            VlcInputEvent::Vout(vout) => {
                self.handle_vout_event(player, vout);
            }
            VlcInputEvent::OutputStatePaused { id, paused_date } => {
                player.side_effects.push(PlayerSideEffect::TimerEvent {
                    es_source: Some(*id),
                    event: VlcPlayerTimerEvent::Paused,
                    system_date: *paused_date,
                });
            }
            VlcInputEvent::OutputStateResumed { .. } => {}
            VlcInputEvent::ItemMeta | VlcInputEvent::ItemInfo => {
                player
                    .events
                    .push(VlcPlayerEvent::MediaMetaChanged(self.media_id));
            }
            VlcInputEvent::ItemEpg => {
                player
                    .events
                    .push(VlcPlayerEvent::MediaEpgChanged(self.media_id));
            }
            VlcInputEvent::Subitems => {
                player
                    .events
                    .push(VlcPlayerEvent::MediaSubitemsChanged(self.media_id));
            }
            VlcInputEvent::Dead => {
                player
                    .side_effects
                    .push(PlayerSideEffect::DestructorAddJoinableInput(self.id));
            }
            VlcInputEvent::VbiPage(page) => {
                self.teletext_page = if *page < 999 { *page } else { 100 };
                player
                    .events
                    .push(VlcPlayerEvent::TeletextPageChanged(self.teletext_page));
            }
            VlcInputEvent::VbiTransparency(transparent) => {
                self.teletext_transparent = *transparent;
                player
                    .events
                    .push(VlcPlayerEvent::TeletextTransparencyChanged(
                        self.teletext_transparent,
                    ));
            }
            VlcInputEvent::Attachments { count } => {
                player
                    .events
                    .push(VlcPlayerEvent::MediaAttachmentsAdded {
                        media_id: self.media_id,
                        count: *count,
                    });
            }
            VlcInputEvent::NavFailed(nav_type) => {
                self.navigation_fallback(player, *nav_type);
            }
            VlcInputEvent::MouseLeft => {
                self.mouse_fallback(player);
            }
            VlcInputEvent::FrameNextStatus(status) => {
                self.frame_next_status(player, *status);
            }
            VlcInputEvent::FramePreviousStatus(status) => {
                self.frame_previous_status(player, *status);
            }
            VlcInputEvent::OutputClock { .. } => unreachable!(),
        }

        handled
    }

    /// Select tracks by comma-separated string IDs (`vlc_player_input_SelectTracksByStringIds`).
    pub fn select_tracks_by_string_ids(
        &self,
        player: &mut VlcPlayerContext,
        cat: EsCategory,
        str_ids: &str,
    ) {
        player.controls.push(InputControl::SetEsCatIds {
            cat,
            str_ids: str_ids.to_string(),
        });
    }

    /// Return comma-separated stable string IDs of user-selected tracks (`vlc_player_input_GetSelectedTrackStringIds`).
    pub fn get_selected_track_string_ids(&self, cat: EsCategory) -> Option<String> {
        let vec = self.get_track_vector(cat)?;
        let mut out = String::new();
        let mut first_track = true;
        for t in vec {
            if t.selected_by_user && t.t.str_id_stable {
                if let Some(ref str_id) = t.t.str_id {
                    if !first_track {
                        out.push(',');
                    }
                    out.push_str(str_id);
                    first_track = false;
                }
            }
        }
        if first_track { None } else { Some(out) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_delay_exponential_backoff_and_cap() {
        assert_eq!(VlcPlayerInput::compute_retry_delay(0), 0);
        assert_eq!(VlcPlayerInput::compute_retry_delay(4), 0);
        assert_eq!(VlcPlayerInput::compute_retry_delay(5), vlc_tick_from_ms(100));
        assert_eq!(VlcPlayerInput::compute_retry_delay(6), vlc_tick_from_ms(200));
        assert_eq!(VlcPlayerInput::compute_retry_delay(7), vlc_tick_from_ms(400));
        assert_eq!(VlcPlayerInput::compute_retry_delay(8), vlc_tick_from_ms(800));
        assert_eq!(
            VlcPlayerInput::compute_retry_delay(9),
            vlc_tick_from_ms(1600)
        );
        assert_eq!(
            VlcPlayerInput::compute_retry_delay(10),
            vlc_tick_from_ms(3200)
        );
        assert_eq!(
            VlcPlayerInput::compute_retry_delay(20),
            vlc_tick_from_ms(3200)
        );
    }

    #[test]
    fn state_machine_stopping_error_vs_user_precedence() {
        let mut player = VlcPlayerContext::default();
        let mut input = VlcPlayerInput::new(&mut player, 1, 10).unwrap();
        player.active_input_id = Some(input.id);
        player.started = true;
        input.start().unwrap();

        input.handle_input_event(
            &mut player,
            &VlcInputEvent::State {
                value: InputState::Opening,
                date: VLC_TICK_INVALID,
            },
        );
        assert_eq!(player.global_state, VlcPlayerState::Started);

        input.handle_input_event(
            &mut player,
            &VlcInputEvent::State {
                value: InputState::Playing,
                date: vlc_tick_from_ms(50),
            },
        );
        assert_eq!(player.global_state, VlcPlayerState::Playing);
        assert!(input.playing);

        // Error while started transitions via END_S / STOPPING with Error reason.
        input.handle_input_event(
            &mut player,
            &VlcInputEvent::State {
                value: InputState::Error,
                date: VLC_TICK_INVALID,
            },
        );
        assert_eq!(input.error, VlcPlayerError::Generic);

        input.handle_input_event(
            &mut player,
            &VlcInputEvent::State {
                value: InputState::End,
                date: VLC_TICK_INVALID,
            },
        );
        assert_eq!(input.state, VlcPlayerState::Stopping);
        assert!(matches!(
            player.events.last(),
            Some(VlcPlayerEvent::StateChanged(VlcPlayerState::Stopped))
                | Some(VlcPlayerEvent::StateChanged(VlcPlayerState::Stopping))
                | Some(VlcPlayerEvent::StoppingCurrentMedia {
                    reason: VlcPlayerMediaStoppingReason::Error,
                    ..
                })
        ));
        assert!(player.events.iter().any(|e| matches!(
            e,
            VlcPlayerEvent::StoppingCurrentMedia {
                media_id: 10,
                reason: VlcPlayerMediaStoppingReason::Error,
            }
        )));
    }

    #[test]
    fn teletext_page_bcd_and_menu_lifecycle() {
        let mut player = VlcPlayerContext::default();
        let mut input = VlcPlayerInput::new(&mut player, 2, 20).unwrap();

        let fmt = VlcPlayerTrackFmt {
            cat: EsCategory::Spu,
            codec: VLC_CODEC_TELETEXT,
            teletext_magazine: 8,
            teletext_page: 0x88,
        };
        input.handle_input_event(
            &mut player,
            &VlcInputEvent::Es(VlcInputEsEvent {
                action: VlcInputEsAction::Added,
                id: 101,
                str_id: Some("spu/1".to_string()),
                str_id_stable: true,
                title: "Teletext".to_string(),
                fmt: fmt.clone(),
                forced: false,
                vout_order: VlcVoutOrder::None,
            }),
        );
        assert_eq!(input.teletext_source_es_id, Some(101));

        input.handle_input_event(
            &mut player,
            &VlcInputEvent::Es(VlcInputEsEvent {
                action: VlcInputEsAction::Selected,
                id: 101,
                str_id: Some("spu/1".to_string()),
                str_id_stable: true,
                title: "Teletext".to_string(),
                fmt,
                forced: true,
                vout_order: VlcVoutOrder::None,
            }),
        );
        assert!(input.teletext_enabled);
        assert_eq!(input.teletext_page, 888);
        assert_eq!(
            input.get_selected_track_string_ids(EsCategory::Spu),
            Some("spu/1".to_string())
        );

        // VBI page >= 999 resets to 100.
        input.handle_input_event(&mut player, &VlcInputEvent::VbiPage(1200));
        assert_eq!(input.teletext_page, 100);
    }

    #[test]
    fn seek_a_to_b_loop_and_eof_repeat() {
        let mut player = VlcPlayerContext {
            repeat: 1,
            now_tick: vlc_tick_from_sec(5),
            ..Default::default()
        };
        let mut input = VlcPlayerInput::new(&mut player, 3, 30).unwrap();
        player.active_input_id = Some(input.id);
        input.capabilities = VLC_PLAYER_CAP_SEEK;
        input.abloop_state[0] = VlcPlayerAbLoopState {
            time: vlc_tick_from_sec(2),
            pos: 0.2,
            set: true,
        };
        input.abloop_state[1] = VlcPlayerAbLoopState {
            time: vlc_tick_from_sec(10),
            pos: 0.8,
            set: true,
        };

        input.position = 0.8;
        input.seek_by_pos(
            &mut player,
            0.5,
            VlcPlayerSeekSpeed::Fast,
            VlcPlayerWhence::Relative,
        );
        assert!(matches!(
            player.controls.last(),
            Some(InputControl::SetPosition {
                position,
                fast_seek: true
            }) if (*position - 1.0).abs() < f64::EPSILON
        ));

        // EOF triggers A-B loop jump when loop is active.
        assert!(input.handle_input_event(&mut player, &VlcInputEvent::Eof));
        assert!(matches!(
            player.side_effects.last(),
            Some(PlayerSideEffect::SetTime(t)) if *t == vlc_tick_from_sec(2)
        ));

        // Disable A-B loop -> EOF falls through to repeat.
        input.abloop_state[1].set = false;
        assert!(input.handle_input_event(&mut player, &VlcInputEvent::Eof));
        assert_eq!(input.repeat, 0);
        assert!(matches!(
            player.controls.last(),
            Some(InputControl::ResetPosition)
        ));
    }

    #[test]
    fn program_selection_and_navigation_fallback() {
        let mut player = VlcPlayerContext {
            short_jump_size_sec: 15,
            ..Default::default()
        };
        let mut input = VlcPlayerInput::new(&mut player, 4, 40).unwrap();
        player.active_input_id = Some(input.id);
        input.time = vlc_tick_from_sec(30);

        input.handle_input_event(
            &mut player,
            &VlcInputEvent::Program(VlcInputProgramEvent::Added {
                id: 1,
                title: "Prog 1".to_string(),
            }),
        );
        input.handle_input_event(
            &mut player,
            &VlcInputEvent::Program(VlcInputProgramEvent::Added {
                id: 2,
                title: "Prog 2".to_string(),
            }),
        );
        input.handle_input_event(
            &mut player,
            &VlcInputEvent::Program(VlcInputProgramEvent::Selected { id: 2 }),
        );
        assert!(!input.program_vector[0].selected);
        assert!(input.program_vector[1].selected);

        input.handle_input_event(
            &mut player,
            &VlcInputEvent::NavFailed(InputNavType::Left),
        );
        assert!(matches!(
            player.controls.last(),
            Some(InputControl::SetTime {
                time,
                fast_seek: false
            }) if *time == vlc_tick_from_sec(15)
        ));
    }

    #[test]
    fn ml_title_and_position_restore() {
        let mut player = VlcPlayerContext::default();
        let mut input = VlcPlayerInput::new(&mut player, 5, 50).unwrap();
        input.ml.restore = VlcRestorePoint::Title;
        input.ml.current_title = 1;
        input.ml.pos = 0.42;

        let titles = vec![
            VlcPlayerTitle {
                name: "Title 0".to_string(),
                length: vlc_tick_from_sec(60),
                flags: 0,
                chapters: Vec::new(),
            },
            VlcPlayerTitle {
                name: "Title 1".to_string(),
                length: vlc_tick_from_sec(120),
                flags: 0,
                chapters: Vec::new(),
            },
        ];

        input.handle_input_event(
            &mut player,
            &VlcInputEvent::Title(VlcInputTitleEvent::NewList { titles }),
        );
        assert_eq!(input.ml.restore, VlcRestorePoint::Position);
        assert!(player
            .side_effects
            .contains(&PlayerSideEffect::SelectTitleIdx(1)));

        input.handle_input_event(
            &mut player,
            &VlcInputEvent::Title(VlcInputTitleEvent::Selected { selected_idx: 1 }),
        );
        assert_eq!(input.title_selected, 1);
        assert_eq!(input.ml.restore, VlcRestorePoint::None);
        assert!(matches!(
            player.controls.last(),
            Some(InputControl::SetPosition {
                position,
                fast_seek: false
            }) if (*position - 0.42_f32 as f64).abs() < 1e-6
        ));
    }
}
