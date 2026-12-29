//! Pure-Rust port of `videolan/vlc` `src/player/player.c` (Player implementation).
//!
//! Upstream provenance:
//! - Source file: `src/player/player.c` (and companion declarations in `src/player/player.h`
//!   and `include/vlc_player.h`) from `videolan/vlc`.
//! - Copyright © 2018-2019 VLC authors and VideoLAN.
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// Player capability: can seek (`VLC_PLAYER_CAP_SEEK`).
pub const VLC_PLAYER_CAP_SEEK: u32 = 1 << 0;
/// Player capability: can pause (`VLC_PLAYER_CAP_PAUSE`).
pub const VLC_PLAYER_CAP_PAUSE: u32 = 1 << 1;
/// Player capability: can change the playback rate (`VLC_PLAYER_CAP_CHANGE_RATE`).
pub const VLC_PLAYER_CAP_CHANGE_RATE: u32 = 1 << 2;
/// Player capability: can seek backward (`VLC_PLAYER_CAP_REWIND`).
pub const VLC_PLAYER_CAP_REWIND: u32 = 1 << 3;

/// Title flag: title is a menu (`VLC_PLAYER_TITLE_MENU`).
pub const VLC_PLAYER_TITLE_MENU: u32 = 0x01;
/// Title flag: title is interactive (`VLC_PLAYER_TITLE_INTERACTIVE`).
pub const VLC_PLAYER_TITLE_INTERACTIVE: u32 = 0x02;
/// Title flag: title is the main title (`VLC_PLAYER_TITLE_MAIN`).
pub const VLC_PLAYER_TITLE_MAIN: u32 = 0x04;

/// Teletext key: Red (`VLC_PLAYER_TELETEXT_KEY_RED`).
pub const VLC_PLAYER_TELETEXT_KEY_RED: u32 = (b'r' as u32) << 16;
/// Teletext key: Green (`VLC_PLAYER_TELETEXT_KEY_GREEN`).
pub const VLC_PLAYER_TELETEXT_KEY_GREEN: u32 = (b'g' as u32) << 16;
/// Teletext key: Yellow (`VLC_PLAYER_TELETEXT_KEY_YELLOW`).
pub const VLC_PLAYER_TELETEXT_KEY_YELLOW: u32 = (b'y' as u32) << 16;
/// Teletext key: Blue (`VLC_PLAYER_TELETEXT_KEY_BLUE`).
pub const VLC_PLAYER_TELETEXT_KEY_BLUE: u32 = (b'b' as u32) << 16;
/// Teletext key: Index (`VLC_PLAYER_TELETEXT_KEY_INDEX`).
pub const VLC_PLAYER_TELETEXT_KEY_INDEX: u32 = (b'i' as u32) << 16;

/// Minimum sentinel tick matching C `VLC_TICK_MIN` (`INT64_MIN`).
pub const VLC_TICK_MIN: VlcTick = i64::MIN;
/// Maximum sentinel tick matching C `VLC_TICK_MAX` (`INT64_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Threshold for temporizing rapid EOS loops (`VLC_PLAYER_EOS_BURST_THRESHOLD`).
pub const VLC_PLAYER_EOS_BURST_THRESHOLD: VlcTick = vlc_tick_from_ms(250);

/// Minimum and maximum subtitle text scale percentages.
pub const SUBTITLE_TEXT_SCALE_MIN: u32 = 10;
pub const SUBTITLE_TEXT_SCALE_MAX: u32 = 500;
pub const SUBTITLE_TEXT_SCALE_DEFAULT: u32 = 100;

/// Discrete playback speed steps used by `vlc_player_IncrementRate` / `vlc_player_DecrementRate`.
pub const PLAYER_RATES: [f32; 17] = [
    1.0 / 64.0,
    1.0 / 32.0,
    1.0 / 16.0,
    1.0 / 8.0,
    1.0 / 4.0,
    1.0 / 3.0,
    1.0 / 2.0,
    2.0 / 3.0,
    1.0,
    3.0 / 2.0,
    2.0,
    3.0,
    4.0,
    8.0,
    16.0,
    32.0,
    64.0,
];

/// Player lock type (`enum vlc_player_lock_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PlayerLockType {
    #[default]
    Normal,
    Reentrant,
}

/// Player state (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Player error state (`enum vlc_player_error`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PlayerError {
    #[default]
    None,
    Generic,
}

/// Seek speed mode (`enum vlc_player_seek_speed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PlayerSeekSpeed {
    #[default]
    Precise,
    Fast,
}

/// Seek or delay positioning reference (`enum vlc_player_whence`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PlayerWhence {
    #[default]
    Absolute,
    Relative,
}

/// Menu / viewpoint navigation action (`enum vlc_player_nav`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PlayerNav {
    Activate,
    Up,
    Down,
    Left,
    Right,
    Popup,
    Menu,
}

/// A-to-B loop state (`enum vlc_player_abloop`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PlayerABLoop {
    #[default]
    None,
    A,
    B,
}

/// Track selection policy (`enum vlc_player_select_policy`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PlayerSelectPolicy {
    #[default]
    Exclusive,
    Simultaneous,
}

/// Video output assignment order (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VoutOrder {
    #[default]
    Primary,
    Secondary,
}

/// List mutation notification kind (`enum vlc_player_list_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PlayerListAction {
    Added,
    Removed,
    Updated,
}

/// Slave input media category (`enum slave_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SlaveType {
    Generic,
    Spu,
}

/// Elementary stream identifier (`vlc_es_id_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct EsId {
    pub id: u64,
    pub str_id: String,
    pub cat: EsCategory,
}

impl EsId {
    pub fn new(id: u64, str_id: impl Into<String>, cat: EsCategory) -> Self {
        Self {
            id,
            str_id: str_id.into(),
            cat,
        }
    }

    pub fn cat(&self) -> EsCategory {
        self.cat
    }

    pub fn str_id(&self) -> &str {
        &self.str_id
    }
}

/// Input slave descriptor (`input_item_slave_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemSlave {
    pub uri: String,
    pub slave_type: SlaveType,
    pub priority: u32,
    pub forced: bool,
}

/// Media item (`input_item_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub slaves: Vec<InputItemSlave>,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            slaves: Vec::new(),
            meta: VlcMeta::new(),
        }
    }
}

/// External renderer descriptor (`vlc_renderer_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RendererItem {
    pub name: String,
    pub type_name: String,
}

/// Player program entry (`struct vlc_player_program`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerProgram {
    pub group_id: i32,
    pub name: String,
    pub selected: bool,
    pub scrambled: bool,
}

/// Player track entry (`struct vlc_player_track` + `struct vlc_player_track_priv`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerTrack {
    pub es_id: EsId,
    pub name: String,
    pub codec: VlcFourcc,
    pub selected: bool,
    pub delay: VlcTick,
    pub vout_id: Option<u64>,
    pub vout_order: VoutOrder,
    pub selected_by_user: bool,
}

impl PlayerTrack {
    pub fn new(es_id: EsId, name: impl Into<String>, codec: VlcFourcc) -> Self {
        Self {
            es_id,
            name: name.into(),
            codec,
            selected: false,
            delay: VLC_TICK_MAX,
            vout_id: None,
            vout_order: VoutOrder::Primary,
            selected_by_user: false,
        }
    }
}

/// Chapter entry (`struct vlc_player_chapter`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerChapter {
    pub name: String,
    pub time: VlcTick,
}

/// Title entry (`struct vlc_player_title`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerTitle {
    pub name: String,
    pub length: VlcTick,
    pub flags: u32,
    pub chapters: Vec<PlayerChapter>,
}

/// 360° viewpoint orientation (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Viewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

/// Input playback statistics (`struct input_stats_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct InputStats {
    pub read_packets: u64,
    pub read_bytes: u64,
    pub demux_read_packets: u64,
    pub demux_read_bytes: u64,
    pub decoded_audio: u64,
    pub decoded_video: u64,
    pub displayed_pictures: u64,
    pub late_pictures: u64,
    pub lost_pictures: u64,
    pub played_abuffers: u64,
    pub lost_abuffers: u64,
}

/// A-to-B loop endpoint state.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ABLoopCursor {
    pub time: VlcTick,
    pub pos: f64,
    pub set: bool,
}

impl Default for ABLoopCursor {
    fn default() -> Self {
        Self {
            time: VLC_TICK_INVALID,
            pos: 0.0,
            set: false,
        }
    }
}

/// Input control command pushed to the input thread (`input_ControlPush*`).
#[derive(Debug, Clone, PartialEq)]
pub enum InputControl {
    SetProgramId(i32),
    SetEs(EsId),
    UnsetEs(EsId),
    RestartEs(EsId),
    SetEsList {
        cat: EsCategory,
        ids: Vec<EsId>,
    },
    SetVbiPage {
        id: EsId,
        page: u32,
    },
    SetVbiTransparency {
        id: EsId,
        enabled: bool,
    },
    SetTitle(usize),
    SetTitleNext,
    SetTitlePrev,
    SetSeekpoint(usize),
    SetSeekpointNext,
    SetSeekpointPrev,
    AddSlave(InputItemSlave),
    SetSubsFps(f32),
    SetState(PlayerState),
    SetFrameNext,
    SetFramePrevious,
    SetRate(f32),
    SetPosition {
        pos: f64,
        fast: bool,
    },
    SetTime {
        time: VlcTick,
        fast: bool,
    },
    SetRenderer(Option<RendererItem>),
    Nav(PlayerNav),
    UpdateViewpoint {
        viewpoint: Viewpoint,
        whence: PlayerWhence,
    },
    SetRecordState {
        enabled: bool,
        dir_path: Option<String>,
    },
    SetEsCatDelay {
        cat: EsCategory,
        delay: VlcTick,
    },
    SetEsDelay {
        es_id: EsId,
        delay: VlcTick,
    },
    Stop,
}

/// OSD widget icon (`vlc_osd_widget_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum OsdIcon {
    Play,
    Pause,
}

/// Timer interpolation point (`struct vlc_player_timer_point`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TimerPoint {
    pub position: f64,
    pub rate: f64,
    pub ts: VlcTick,
    pub length: VlcTick,
    pub system_date: VlcTick,
}

impl TimerPoint {
    /// Interpolates timestamp and position at `system_now` following VLC's timer logic.
    pub fn interpolate(&self, system_now: VlcTick) -> (VlcTick, f64) {
        if self.ts == VLC_TICK_INVALID || self.system_date == VLC_TICK_INVALID {
            return (self.ts, self.position);
        }
        let elapsed = system_now.saturating_sub(self.system_date);
        let ts = self.ts.saturating_add((elapsed as f64 * self.rate) as VlcTick);
        let pos = if self.length > 0 && self.length != VLC_TICK_INVALID {
            (ts as f64 / self.length as f64).clamp(0.0, 1.0)
        } else {
            self.position
        };
        (ts, pos)
    }
}

/// Player timer state (`struct vlc_player_timer`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayerTimerState {
    pub point: Option<TimerPoint>,
    pub seeking: bool,
    pub seek_ts: VlcTick,
    pub seek_position: f64,
    pub pause_date: VlcTick,
    pub input_live: bool,
    pub input_length: VlcTick,
}

/// Player event emitted to registered listeners (`struct vlc_player_cbs` + OSD notifications).
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    CurrentMediaChanged(Option<InputItem>),
    PlaybackRestoreQueried,
    StateChanged(PlayerState),
    ErrorChanged(PlayerError),
    RateChanged(f32),
    CapabilitiesChanged {
        old_caps: u32,
        new_caps: u32,
    },
    PositionChanged {
        time: VlcTick,
        pos: f64,
    },
    LengthChanged(VlcTick),
    AssociatedSubsFpsChanged(f32),
    RendererChanged(Option<RendererItem>),
    AtoBLoopChanged {
        abloop: PlayerABLoop,
        time: VlcTick,
        pos: f64,
    },
    CategoryDelayChanged {
        cat: EsCategory,
        delay: VlcTick,
    },
    TrackDelayChanged {
        es_id: EsId,
        delay: VlcTick,
    },
    CorkChanged(i64),
    OsdMessage(String),
    OsdIcon(OsdIcon),
    OsdPosition {
        time: VlcTick,
        pos: f64,
    },
    OsdProgram(String),
    OsdTrack {
        es_id: EsId,
        selected: bool,
    },
    OsdTracks {
        selected: Vec<EsId>,
        unselected: Option<EsId>,
    },
}

/// Listener registration handle (`vlc_player_listener_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlayerListenerId(pub u64);

/// Internal input session state (`struct vlc_player_input`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerInput {
    pub id: u64,
    pub media: InputItem,
    pub started: bool,
    pub playing: bool,
    pub eof_held: bool,
    pub eof_released: bool,
    pub state: PlayerState,
    pub error: PlayerError,
    pub rate: f32,
    pub capabilities: u32,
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
    /// Per-category delays indexed by `EsCategory` (`Unknown..Data`).
    pub cat_delays: [VlcTick; 5],
    pub programs: Vec<PlayerProgram>,
    pub video_tracks: Vec<PlayerTrack>,
    pub audio_tracks: Vec<PlayerTrack>,
    pub spu_tracks: Vec<PlayerTrack>,
    pub teletext_source: Option<EsId>,
    pub titles: Vec<PlayerTitle>,
    pub title_selected: usize,
    pub chapter_selected: usize,
    pub teletext_enabled: bool,
    pub teletext_transparent: bool,
    pub teletext_page: u32,
    pub abloop_state: [ABLoopCursor; 2],
    pub delay_restore: bool,
    pub repeat: u32,
    pub viewpoint: Viewpoint,
    pub vars: HashMap<String, VlcValue>,
    pub pushed_controls: Vec<InputControl>,
    pub ml_states_updated: bool,
}

impl PlayerInput {
    /// Creates a new input wrapper for `media` (`vlc_player_input_New`).
    pub fn new(id: u64, media: InputItem, rate: f32) -> Self {
        Self {
            id,
            media,
            started: false,
            playing: false,
            eof_held: false,
            eof_released: false,
            state: PlayerState::Stopped,
            error: PlayerError::None,
            rate,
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
            cat_delays: [0; 5],
            programs: Vec::new(),
            video_tracks: Vec::new(),
            audio_tracks: Vec::new(),
            spu_tracks: Vec::new(),
            teletext_source: None,
            titles: Vec::new(),
            title_selected: 0,
            chapter_selected: 0,
            teletext_enabled: false,
            teletext_transparent: false,
            teletext_page: 0,
            abloop_state: [ABLoopCursor::default(), ABLoopCursor::default()],
            delay_restore: false,
            repeat: 0,
            viewpoint: Viewpoint::default(),
            vars: HashMap::new(),
            pushed_controls: Vec::new(),
            ml_states_updated: false,
        }
    }

    /// Returns an immutable slice of tracks for `cat` (`vlc_player_input_GetTrackVector`).
    pub fn track_vector(&self, cat: EsCategory) -> Option<&[PlayerTrack]> {
        match cat {
            EsCategory::Video => Some(&self.video_tracks),
            EsCategory::Audio => Some(&self.audio_tracks),
            EsCategory::Spu => Some(&self.spu_tracks),
            EsCategory::Unknown | EsCategory::Data => None,
        }
    }

    /// Returns a mutable vector of tracks for `cat`.
    pub fn track_vector_mut(&mut self, cat: EsCategory) -> Option<&mut Vec<PlayerTrack>> {
        match cat {
            EsCategory::Video => Some(&mut self.video_tracks),
            EsCategory::Audio => Some(&mut self.audio_tracks),
            EsCategory::Spu => Some(&mut self.spu_tracks),
            EsCategory::Unknown | EsCategory::Data => None,
        }
    }

    /// Finds a track by its `EsId` (`vlc_player_input_FindTrackById`).
    pub fn find_track_by_id(&self, id: &EsId) -> Option<(usize, &PlayerTrack)> {
        let vec = self.track_vector(id.cat)?;
        vec.iter().enumerate().find(|(_, t)| &t.es_id == id)
    }

    /// Finds a mutable track by its `EsId`.
    pub fn find_track_by_id_mut(&mut self, id: &EsId) -> Option<(usize, &mut PlayerTrack)> {
        let vec = self.track_vector_mut(id.cat)?;
        vec.iter_mut().enumerate().find(|(_, t)| &t.es_id == id)
    }

    /// Selects tracks matching a comma-separated string ID list
    /// (`vlc_player_input_SelectTracksByStringIds`).
    pub fn select_tracks_by_string_ids(&mut self, cat: EsCategory, str_ids: Option<&str>) {
        let Some(str_ids) = str_ids else {
            return;
        };
        let requested: Vec<&str> = if str_ids.is_empty() {
            Vec::new()
        } else {
            str_ids.split(',').collect()
        };
        let mut selected_ids = Vec::new();
        if let Some(tracks) = self.track_vector_mut(cat) {
            for track in tracks.iter_mut() {
                let matched = requested.contains(&track.es_id.str_id());
                track.selected = matched;
                if matched {
                    selected_ids.push(track.es_id.clone());
                }
            }
        }
        self.pushed_controls.push(InputControl::SetEsList {
            cat,
            ids: selected_ids,
        });
    }

    /// Computes current media playback time (`vlc_player_input_GetTime`).
    pub fn get_time(&self, _seeking: bool, _system_now: VlcTick) -> VlcTick {
        self.time
    }

    /// Computes current media playback position in `[0.0, 1.0]` (`vlc_player_input_GetPos`).
    pub fn get_pos(&self, _seeking: bool, _system_now: VlcTick) -> f64 {
        self.position
    }

    /// Pushes a seek-by-position control (`vlc_player_input_SeekByPos`).
    pub fn seek_by_pos(&mut self, position: f64, speed: PlayerSeekSpeed, whence: PlayerWhence) {
        let target = match whence {
            PlayerWhence::Absolute => position.clamp(0.0, 1.0),
            PlayerWhence::Relative => (self.position + position).clamp(0.0, 1.0),
        };
        self.position = target;
        if self.length != VLC_TICK_INVALID && self.length > 0 {
            self.time = VLC_TICK_0 + ((target * self.length as f64) as VlcTick);
        }
        self.eof_held = false;
        self.pushed_controls.push(InputControl::SetPosition {
            pos: target,
            fast: speed == PlayerSeekSpeed::Fast,
        });
    }

    /// Pushes a seek-by-time control (`vlc_player_input_SeekByTime`).
    pub fn seek_by_time(&mut self, time: VlcTick, speed: PlayerSeekSpeed, whence: PlayerWhence) {
        let base = if self.time == VLC_TICK_INVALID {
            VLC_TICK_0
        } else {
            self.time
        };
        let mut target = match whence {
            PlayerWhence::Absolute => time,
            PlayerWhence::Relative => base.saturating_add(time),
        };
        if target < VLC_TICK_0 {
            target = VLC_TICK_0;
        }
        if self.length != VLC_TICK_INVALID && target > self.length {
            target = self.length;
        }
        self.time = target;
        if self.length != VLC_TICK_INVALID && self.length > 0 {
            self.position = (target as f64 / self.length as f64).clamp(0.0, 1.0);
        }
        self.eof_held = false;
        self.pushed_controls.push(InputControl::SetTime {
            time: target,
            fast: speed == PlayerSeekSpeed::Fast,
        });
    }

    /// Updates viewpoint (`vlc_player_input_UpdateViewpoint`).
    pub fn update_viewpoint(&mut self, viewpoint: Viewpoint, whence: PlayerWhence) {
        match whence {
            PlayerWhence::Absolute => self.viewpoint = viewpoint,
            PlayerWhence::Relative => {
                self.viewpoint.yaw += viewpoint.yaw;
                self.viewpoint.pitch += viewpoint.pitch;
                self.viewpoint.roll += viewpoint.roll;
                self.viewpoint.fov += viewpoint.fov;
            }
        }
        self.pushed_controls
            .push(InputControl::UpdateViewpoint { viewpoint, whence });
    }

    /// Handles an A-to-B loop iteration when B boundary is reached (`vlc_player_input_HandleAtoBLoop`).
    pub fn handle_a_to_b_loop(&mut self, forced: bool) -> bool {
        if !self.abloop_state[0].set || !self.abloop_state[1].set {
            return false;
        }
        let b_time = self.abloop_state[1].time;
        let past_b = if b_time != VLC_TICK_INVALID {
            self.time != VLC_TICK_INVALID && self.time >= b_time
        } else {
            self.position >= self.abloop_state[1].pos
        };
        if !forced && !past_b {
            return false;
        }
        if self.abloop_state[0].time != VLC_TICK_INVALID {
            self.seek_by_time(
                self.abloop_state[0].time,
                PlayerSeekSpeed::Precise,
                PlayerWhence::Absolute,
            );
        } else {
            self.seek_by_pos(
                self.abloop_state[0].pos,
                PlayerSeekSpeed::Precise,
                PlayerWhence::Absolute,
            );
        }
        true
    }
}

/// Mainloop destructor queues (`player->mainloop` in `player.h` / `player.c`).
#[derive(Debug, Default)]
pub struct MainloopQueues {
    pub stop_inputs: VecDeque<PlayerInput>,
    pub stopping_inputs: VecDeque<PlayerInput>,
    pub joinable_inputs: VecDeque<PlayerInput>,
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

/// Maps `EsCategory` to its VLC player & sout variable names (`cat2vars` in `player.c`).
pub const fn cat_to_vars(cat: EsCategory) -> Option<(&'static str, &'static str)> {
    match cat {
        EsCategory::Video => Some(("video", "sout-video")),
        EsCategory::Audio => Some(("audio", "sout-audio")),
        EsCategory::Spu => Some(("spu", "sout-spu")),
        EsCategory::Unknown | EsCategory::Data => None,
    }
}

/// Checks whether a URI/path carries a recognized subtitle file extension (`subtitles_Filter`).
pub fn is_subtitle_extension(uri: &str) -> bool {
    const SUBTITLE_EXTS: &[&str] = &[
        "aqt", "ass", "cdg", "dks", "dfxp", "idx", "jss", "lrc", "mks", "mpl", "pjs", "psb",
        "rt", "smi", "srt", "ssa", "sub", "sup", "ttml", "txt", "usf", "utf", "vtt",
    ];
    let path_part = uri.split(['?', '#']).next().unwrap_or(uri);
    let Some((_, ext)) = path_part.rsplit_once('.') else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    SUBTITLE_EXTS.contains(&lower.as_str())
}

/// Pure-Rust representation of `vlc_player_t`.
pub struct VlcPlayer {
    pub lock_type: PlayerLockType,
    pub start_paused: bool,
    pub play_and_pause: bool,
    pub pause_on_cork: bool,
    pub corked: bool,
    pub deleting: bool,
    pub releasing_media: bool,
    pub started: bool,

    pub global_state: PlayerState,
    pub media: Option<InputItem>,
    pub next_media: Option<InputItem>,
    pub input: Option<PlayerInput>,

    pub video_string_ids: Option<String>,
    pub audio_string_ids: Option<String>,
    pub sub_string_ids: Option<String>,

    pub renderer: Option<RendererItem>,

    pub last_eos: VlcTick,
    pub eos_burst_count: u32,
    pub repeat: u32,

    pub mainloop: MainloopQueues,
    pub timer: PlayerTimerState,
    pub vars: HashMap<String, VlcValue>,
    pub events: Vec<PlayerEvent>,

    next_input_id: u64,
    next_listener_id: u64,
    listeners: Vec<(PlayerListenerId, Box<dyn FnMut(&PlayerEvent) + Send>)>,
    mock_now: VlcTick,
    has_http_cookies: bool,
    aout_initialized: bool,
}

impl Default for VlcPlayer {
    fn default() -> Self {
        Self::new(PlayerLockType::Normal)
    }
}

impl VlcPlayer {
    /// Creates and initializes a new player instance (`vlc_player_New`).
    pub fn new(lock_type: PlayerLockType) -> Self {
        let mut vars = HashMap::new();

        // player variables
        vars.insert("rate".to_string(), VlcValue::Float(1.0));
        vars.insert("sub-fps".to_string(), VlcValue::Float(0.0));
        vars.insert(
            "sub-text-scale".to_string(),
            VlcValue::Int(SUBTITLE_TEXT_SCALE_DEFAULT as i64),
        );
        vars.insert("demux-filter".to_string(), VlcValue::String(String::new()));

        // aout variables
        vars.insert("audio-filter".to_string(), VlcValue::String(String::new()));
        vars.insert("mute".to_string(), VlcValue::Bool(false));
        vars.insert("corks".to_string(), VlcValue::Int(0));

        // es_out variables
        vars.insert("sout".to_string(), VlcValue::String(String::new()));
        vars.insert("video".to_string(), VlcValue::Bool(true));
        vars.insert("sout-video".to_string(), VlcValue::Bool(false));
        vars.insert("audio".to_string(), VlcValue::Bool(true));
        vars.insert("sout-audio".to_string(), VlcValue::Bool(false));
        vars.insert("spu".to_string(), VlcValue::Bool(true));
        vars.insert("sout-spu".to_string(), VlcValue::Bool(false));
        vars.insert("audio-language".to_string(), VlcValue::String(String::new()));
        vars.insert("sub-language".to_string(), VlcValue::String(String::new()));
        vars.insert("start-paused".to_string(), VlcValue::Bool(false));

        Self {
            lock_type,
            start_paused: false,
            play_and_pause: false,
            pause_on_cork: false,
            corked: false,
            deleting: false,
            releasing_media: false,
            started: false,
            global_state: PlayerState::Stopped,
            media: None,
            next_media: None,
            input: None,
            video_string_ids: None,
            audio_string_ids: None,
            sub_string_ids: None,
            renderer: None,
            last_eos: VLC_TICK_INVALID,
            eos_burst_count: 0,
            repeat: 0,
            mainloop: MainloopQueues::default(),
            timer: PlayerTimerState::default(),
            vars,
            events: Vec::new(),
            next_input_id: 1,
            next_listener_id: 1,
            listeners: Vec::new(),
            mock_now: VLC_TICK_0,
            has_http_cookies: true,
            aout_initialized: true,
        }
    }

    /// Sets the deterministic clock value used for time/timer/deadline queries.
    pub fn set_clock_now(&mut self, now: VlcTick) {
        self.mock_now = now;
    }

    /// Returns the current clock timestamp.
    pub fn clock_now(&self) -> VlcTick {
        self.mock_now
    }

    /// Tears down player resources and drains destructor queues (`vlc_player_Delete`).
    pub fn delete(&mut self) {
        if let Some(input) = self.input.take() {
            self.destructor_add_input(input);
        }
        self.deleting = true;

        while !self.destructor_is_empty() {
            self.process_mainloop_step(self.mock_now);
        }

        self.media = None;
        self.next_media = None;
        self.video_string_ids = None;
        self.audio_string_ids = None;
        self.sub_string_ids = None;
        self.renderer = None;
        self.aout_initialized = false;
        self.has_http_cookies = false;
        self.vars.remove("http-cookies");
    }

    fn send_event(&mut self, event: PlayerEvent) {
        for (_, cb) in &mut self.listeners {
            cb(&event);
        }
        self.events.push(event);
    }

    fn osd_message(&mut self, msg: impl Into<String>) {
        self.send_event(PlayerEvent::OsdMessage(msg.into()));
    }

    fn osd_icon(&mut self, icon: OsdIcon) {
        self.send_event(PlayerEvent::OsdIcon(icon));
    }

    fn osd_track(&mut self, es_id: EsId, selected: bool) {
        self.send_event(PlayerEvent::OsdTrack { es_id, selected });
    }

    fn osd_tracks(&mut self, selected: Vec<EsId>, unselected: Option<EsId>) {
        self.send_event(PlayerEvent::OsdTracks {
            selected,
            unselected,
        });
    }

    fn osd_program(&mut self, name: impl Into<String>) {
        self.send_event(PlayerEvent::OsdProgram(name.into()));
    }

    fn osd_position(&mut self, time: VlcTick, pos: f64) {
        self.send_event(PlayerEvent::OsdPosition { time, pos });
    }

    fn var_get_float(&self, name: &str) -> f32 {
        match self.vars.get(name) {
            Some(VlcValue::Float(v)) => *v,
            _ => 0.0,
        }
    }

    fn var_set_float(&mut self, name: &str, val: f32) {
        self.vars.insert(name.to_string(), VlcValue::Float(val));
    }

    fn var_get_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(v)) => *v,
            _ => false,
        }
    }

    fn var_set_bool(&mut self, name: &str, val: bool) {
        self.vars.insert(name.to_string(), VlcValue::Bool(val));
    }

    fn var_get_int(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }

    fn var_set_int(&mut self, name: &str, val: i64) {
        self.vars.insert(name.to_string(), VlcValue::Int(val));
    }

    fn var_get_string(&self, name: &str) -> String {
        match self.vars.get(name) {
            Some(VlcValue::String(v)) => v.clone(),
            _ => String::new(),
        }
    }

    fn var_set_string(&mut self, name: &str, val: Option<&str>) {
        match val {
            Some(s) => {
                self.vars
                    .insert(name.to_string(), VlcValue::String(s.to_string()));
            }
            None => {
                self.vars
                    .insert(name.to_string(), VlcValue::String(String::new()));
            }
        }
    }

    /// Registers a player event listener (`vlc_player_AddListener`).
    pub fn add_listener<F>(&mut self, cb: F) -> PlayerListenerId
    where
        F: FnMut(&PlayerEvent) + Send + 'static,
    {
        let id = PlayerListenerId(self.next_listener_id);
        self.next_listener_id += 1;
        self.listeners.push((id, Box::new(cb)));
        id
    }

    /// Unregisters a player event listener (`vlc_player_RemoveListener`).
    pub fn remove_listener(&mut self, id: PlayerListenerId) -> bool {
        if let Some(pos) = self.listeners.iter().position(|(lid, _)| *lid == id) {
            self.listeners.remove(pos);
            true
        } else {
            false
        }
    }

    /// Cancels error/EOS burst wait state (`vlc_player_CancelWaitError`).
    fn cancel_wait_error(&mut self) {
        if self.eos_burst_count != 0 {
            self.eos_burst_count = 0;
        }
    }

    fn create_input(&mut self, media: InputItem) -> PlayerInput {
        let id = self.next_input_id;
        self.next_input_id += 1;
        let rate = self.var_get_float("rate");
        let rate = if rate == 0.0 { 1.0 } else { rate };
        let mut input = PlayerInput::new(id, media, rate);
        // Apply remembered track string IDs if set for this media
        if let Some(ids) = self.video_string_ids.as_deref() {
            input.select_tracks_by_string_ids(EsCategory::Video, Some(ids));
        }
        if let Some(ids) = self.audio_string_ids.as_deref() {
            input.select_tracks_by_string_ids(EsCategory::Audio, Some(ids));
        }
        if let Some(ids) = self.sub_string_ids.as_deref() {
            input.select_tracks_by_string_ids(EsCategory::Spu, Some(ids));
        }
        input
    }

    /// Opens `next_media` or clears `media` when `releasing_media` is set (`vlc_player_OpenNextMedia`).
    pub fn open_next_media(&mut self) -> VlcResult<()> {
        debug_assert!(self.input.is_none());

        // Tracks string ids are only remembered for one media
        self.video_string_ids = None;
        self.audio_string_ids = None;
        self.sub_string_ids = None;

        if self.releasing_media {
            debug_assert!(self.media.is_some());
            self.media = None;
            self.releasing_media = false;
        } else {
            let next_media = self
                .next_media
                .take()
                .ok_or_else(|| VlcError::Generic("no next media".to_string()))?;
            self.media = Some(next_media.clone());
            let input = self.create_input(next_media);
            self.input = Some(input);
        }

        let current_media = self.media.clone();
        self.send_event(PlayerEvent::CurrentMediaChanged(current_media));

        if let Some(input) = self.input.as_mut() {
            if input.delay_restore {
                input.delay_restore = false;
                self.send_event(PlayerEvent::PlaybackRestoreQueried);
            }
        }
        Ok(())
    }

    /// Enqueues an input to stop or be joined (`vlc_player_destructor_AddInput`).
    pub fn destructor_add_input(&mut self, mut input: PlayerInput) {
        if input.started {
            input.started = false;
            debug_assert!(!self.has_input_in_stopping(input.id));
            debug_assert!(!self.has_input_in_joinable(input.id));
            self.mainloop.stop_inputs.push_back(input);
        } else {
            debug_assert!(!self.has_input_in_stop(input.id));
            debug_assert!(!self.has_input_in_joinable(input.id));
            self.mainloop.joinable_inputs.push_back(input);
        }
    }

    /// Moves an input to the stopping queue (`vlc_player_destructor_AddStoppingInput`).
    pub fn destructor_add_stopping_input(&mut self, input: PlayerInput) {
        self.mainloop.stop_inputs.retain(|i| i.id != input.id);
        if !self.has_input_in_stopping(input.id) {
            self.mainloop.stopping_inputs.push_back(input);
        }
    }

    /// Moves an input from stopping to joinable (`vlc_player_destructor_AddJoinableInput`).
    pub fn destructor_add_joinable_input(&mut self, input: PlayerInput) {
        self.mainloop.stopping_inputs.retain(|i| i.id != input.id);
        debug_assert!(!input.started);
        self.destructor_add_input(input);
    }

    /// Checks whether all destructor queues are empty (`vlc_player_destructor_IsEmpty`).
    pub fn destructor_is_empty(&self) -> bool {
        self.mainloop.stop_inputs.is_empty()
            && self.mainloop.stopping_inputs.is_empty()
            && self.mainloop.joinable_inputs.is_empty()
    }

    fn has_input_in_stop(&self, id: u64) -> bool {
        self.mainloop.stop_inputs.iter().any(|i| i.id == id)
    }

    fn has_input_in_stopping(&self, id: u64) -> bool {
        self.mainloop.stopping_inputs.iter().any(|i| i.id == id)
    }

    fn has_input_in_joinable(&self, id: u64) -> bool {
        self.mainloop.joinable_inputs.iter().any(|i| i.id == id)
    }

    /// Signals A-to-B loop state update (`vlc_player_SignalAtoBLoop`).
    pub fn signal_a_to_b_loop(&self) -> bool {
        let Some(input) = self.input.as_ref() else {
            return false;
        };
        input.abloop_state[0].set && input.abloop_state[1].set
    }

    /// Computes the next deadline for an active A-to-B loop (`vlc_player_GetAtoBLoopDeadline`).
    pub fn get_a_to_b_loop_deadline(&self, now: VlcTick) -> VlcTick {
        let Some(input) = self.input.as_ref() else {
            return VLC_TICK_MIN;
        };
        if input.pause_date != VLC_TICK_INVALID
            || !input.abloop_state[0].set
            || !input.abloop_state[1].set
        {
            return VLC_TICK_MIN;
        }
        let Some((ts, seeking)) = self.get_timer_point(now) else {
            return VLC_TICK_MIN;
        };
        if seeking {
            return VLC_TICK_MIN;
        }
        let mut b_time = input.abloop_state[1].time;
        if b_time == VLC_TICK_INVALID {
            if input.length == VLC_TICK_INVALID {
                return VLC_TICK_MIN;
            }
            b_time = (input.abloop_state[1].pos * input.length as f64) as VlcTick;
        }
        if input.rate == 0.0 {
            return VLC_TICK_MIN;
        }
        now.saturating_add(((b_time - ts) as f64 / input.rate as f64) as VlcTick)
    }

    /// Queries the timer point at `system_now` (`vlc_player_GetTimerPoint`).
    pub fn get_timer_point(&self, system_now: VlcTick) -> Option<(VlcTick, bool)> {
        let point = self.timer.point?;
        let (ts, _) = point.interpolate(system_now);
        Some((ts, self.timer.seeking))
    }

    /// Advances one iteration of the player mainloop (`vlc_player_mainloop_Thread` body).
    pub fn process_mainloop_step(&mut self, now: VlcTick) -> bool {
        let mut progressed = false;

        let deadline = self.get_a_to_b_loop_deadline(now);
        if deadline != VLC_TICK_MIN && now >= deadline {
            if let Some(input) = self.input.as_mut() {
                if input.handle_a_to_b_loop(true) {
                    progressed = true;
                }
            }
        }

        while let Some(mut input) = self.mainloop.stop_inputs.pop_front() {
            progressed = true;
            input.pushed_controls.push(InputControl::Stop);
            input.state = PlayerState::Stopping;
            self.global_state = PlayerState::Stopping;
            self.send_event(PlayerEvent::StateChanged(PlayerState::Stopping));
            self.mainloop.stopping_inputs.push_back(input);
        }

        // Any input already in stopping_inputs finishes stopping -> moves to joinable_inputs
        while let Some(mut input) = self.mainloop.stopping_inputs.pop_front() {
            progressed = true;
            input.started = false;
            self.mainloop.joinable_inputs.push_back(input);
        }

        while let Some(mut input) = self.mainloop.joinable_inputs.pop_front() {
            progressed = true;
            input.ml_states_updated = true;
            input.state = PlayerState::Stopped;
            self.global_state = PlayerState::Stopped;
            self.send_event(PlayerEvent::StateChanged(PlayerState::Stopped));
        }

        // If pending media exists and queues are drained, open it when not releasing/deleting
        if self.input.is_none()
            && self.destructor_is_empty()
            && (self.releasing_media || self.next_media.is_some())
            && !self.deleting
        {
            let _ = self.open_next_media();
            if self.started && self.input.is_some() {
                let _ = self.start_current_input();
            }
            progressed = true;
        }

        progressed
    }

    // -------------------------------------------------------------------------
    // Programs
    // -------------------------------------------------------------------------

    /// Returns the number of available programs (`vlc_player_GetProgramCount`).
    pub fn get_program_count(&self) -> usize {
        self.input.as_ref().map_or(0, |i| i.programs.len())
    }

    /// Returns the program at `index` (`vlc_player_GetProgramAt`).
    pub fn get_program_at(&self, index: usize) -> Option<&PlayerProgram> {
        let input = self.input.as_ref()?;
        input.programs.get(index)
    }

    /// Finds a program by its group ID (`vlc_player_GetProgram`).
    pub fn get_program(&self, id: i32) -> Option<&PlayerProgram> {
        let input = self.input.as_ref()?;
        input.programs.iter().find(|p| p.group_id == id)
    }

    /// Returns the currently selected program (`vlc_player_GetSelectedProgram`).
    pub fn get_selected_program(&self) -> Option<&PlayerProgram> {
        let input = self.input.as_ref()?;
        input.programs.iter().find(|p| p.selected)
    }

    /// Selects a program by group ID (`vlc_player_SelectProgram`).
    pub fn select_program(&mut self, id: i32) {
        let mut selected_name = None;
        if let Some(input) = self.input.as_mut() {
            input.pushed_controls.push(InputControl::SetProgramId(id));
            for prgm in &mut input.programs {
                prgm.selected = prgm.group_id == id;
                if prgm.selected {
                    selected_name = Some(prgm.name.clone());
                }
            }
        }
        if let Some(name) = selected_name {
            self.osd_program(name);
        }
    }

    fn cycle_program(&mut self, next: bool) {
        let count = self.get_program_count();
        if count == 0 {
            return;
        }
        let mut index = 0usize;
        let mut selected = false;
        for i in 0..count {
            if let Some(prgm) = self.get_program_at(i) {
                if prgm.selected {
                    debug_assert!(!selected);
                    index = i;
                    selected = true;
                }
            }
        }
        if !selected {
            index = 0;
        } else if next && index + 1 == count {
            index = 0;
        } else if !next && index == 0 {
            index = count - 1;
        } else if next {
            index += 1;
        } else {
            index -= 1;
        }

        if let Some(group_id) = self.get_program_at(index).map(|p| p.group_id) {
            self.select_program(group_id);
        }
    }

    /// Selects the next program (`vlc_player_SelectNextProgram`).
    pub fn select_next_program(&mut self) {
        self.cycle_program(true);
    }

    /// Selects the previous program (`vlc_player_SelectPrevProgram`).
    pub fn select_prev_program(&mut self) {
        self.cycle_program(false);
    }

    // -------------------------------------------------------------------------
    // Tracks
    // -------------------------------------------------------------------------

    /// Returns the number of tracks in `cat` (`vlc_player_GetTrackCount`).
    pub fn get_track_count(&self, cat: EsCategory) -> usize {
        self.input
            .as_ref()
            .and_then(|i| i.track_vector(cat))
            .map_or(0, |v| v.len())
    }

    /// Returns the track in `cat` at `index` (`vlc_player_GetTrackAt`).
    pub fn get_track_at(&self, cat: EsCategory, index: usize) -> Option<&PlayerTrack> {
        let vec = self.input.as_ref()?.track_vector(cat)?;
        vec.get(index)
    }

    /// Returns the track matching `id` (`vlc_player_GetTrack`).
    pub fn get_track(&self, id: &EsId) -> Option<&PlayerTrack> {
        let input = self.input.as_ref()?;
        input.find_track_by_id(id).map(|(_, t)| t)
    }

    /// Returns the first selected track in `cat` (`vlc_player_GetSelectedTrack`).
    pub fn get_selected_track(&self, cat: EsCategory) -> Option<&PlayerTrack> {
        let vec = self.input.as_ref()?.track_vector(cat)?;
        vec.iter().find(|t| t.selected)
    }

    /// Returns the vout ID and order associated with `es_id` (`vlc_player_GetEsIdVout`).
    pub fn get_es_id_vout(&self, es_id: &EsId) -> Option<(u64, VoutOrder)> {
        let track = self.get_track(es_id)?;
        track.vout_id.map(|vout| (vout, track.vout_order))
    }

    /// Returns the `EsId` associated with `vout_id` (`vlc_player_GetEsIdFromVout`).
    pub fn get_es_id_from_vout(&self, vout_id: u64) -> Option<&EsId> {
        let input = self.input.as_ref()?;
        const CATS: [EsCategory; 3] = [EsCategory::Video, EsCategory::Spu, EsCategory::Audio];
        for cat in CATS {
            if let Some(vec) = input.track_vector(cat) {
                for track in vec {
                    if track.vout_id == Some(vout_id) {
                        return Some(&track.es_id);
                    }
                }
            }
        }
        None
    }

    /// Selects a list of tracks in `cat`, respecting per-category concurrency limits
    /// (`vlc_player_SelectEsIdList`).
    pub fn select_es_id_list(&mut self, cat: EsCategory, es_id_list: &[EsId]) -> usize {
        let max_tracks = match cat {
            EsCategory::Unknown | EsCategory::Data => 0,
            EsCategory::Video => usize::MAX,
            EsCategory::Audio => 1,
            EsCategory::Spu => 2,
        };
        if max_tracks == 0 {
            return 0;
        }
        let Some(input) = self.input.as_mut() else {
            return 0;
        };

        let mut selected_ids = Vec::new();
        for es_id in es_id_list {
            if selected_ids.len() >= max_tracks {
                break;
            }
            if es_id.cat() == cat {
                selected_ids.push(es_id.clone());
            }
        }

        if let Some(tracks) = input.track_vector_mut(cat) {
            for track in tracks.iter_mut() {
                track.selected = selected_ids.contains(&track.es_id);
            }
        }

        input.pushed_controls.push(InputControl::SetEsList {
            cat,
            ids: selected_ids.clone(),
        });

        let track_count = selected_ids.len();
        self.osd_tracks(selected_ids, None);
        track_count
    }

    fn get_es_id_list(&self, cat: EsCategory, first_id: Option<&EsId>) -> Option<Vec<EsId>> {
        let count = self.get_track_count(cat);
        if count == 0 {
            return None;
        }
        let mut list = Vec::new();
        if let Some(id) = first_id {
            list.push(id.clone());
        }
        for i in 0..count {
            if let Some(track) = self.get_track_at(cat, i) {
                if track.selected && first_id != Some(&track.es_id) {
                    list.push(track.es_id.clone());
                }
            }
        }
        Some(list)
    }

    /// Selects a track by `EsId` using `policy` (`vlc_player_SelectEsId`).
    pub fn select_es_id(&mut self, id: &EsId, policy: PlayerSelectPolicy) -> usize {
        if self.input.is_none() {
            return 0;
        }
        if policy == PlayerSelectPolicy::Exclusive {
            if let Some(input) = self.input.as_mut() {
                if let Some(tracks) = input.track_vector_mut(id.cat) {
                    for track in tracks.iter_mut() {
                        track.selected = &track.es_id == id;
                    }
                }
                input.pushed_controls.push(InputControl::SetEs(id.clone()));
            }
            self.osd_track(id.clone(), true);
            return 1;
        }

        let cat = id.cat();
        let Some(es_id_list) = self.get_es_id_list(cat, Some(id)) else {
            return 0;
        };
        self.select_es_id_list(cat, &es_id_list)
    }

    /// Sets preferred track string IDs for `cat` and applies them if an input is open
    /// (`vlc_player_SelectTracksByStringIds`).
    pub fn select_tracks_by_string_ids(&mut self, cat: EsCategory, str_ids: Option<&str>) {
        let stored = str_ids.map(str::to_string);
        match cat {
            EsCategory::Video => self.video_string_ids = stored,
            EsCategory::Audio => self.audio_string_ids = stored,
            EsCategory::Spu => self.sub_string_ids = stored,
            EsCategory::Unknown | EsCategory::Data => return,
        }
        if let Some(input) = self.input.as_mut() {
            input.select_tracks_by_string_ids(cat, str_ids);
        }
    }

    /// Cycles through tracks in `cat` (`vlc_player_CycleTrack`).
    pub fn cycle_track(&mut self, cat: EsCategory, vout_order: VoutOrder, next: bool) {
        let count = self.get_track_count(cat);
        if count == 0 {
            return;
        }

        let mut keep_id: Option<EsId> = None;
        let mut selected_count = 0usize;
        let mut cycle_index = if next { count - 1 } else { count };

        for i in 0..count {
            if selected_count >= 2 {
                break;
            }
            let Some(track) = self.get_track_at(cat, i) else {
                continue;
            };
            if track.selected {
                let order = track.vout_order;
                if order == vout_order {
                    cycle_index = i;
                } else {
                    keep_id = Some(track.es_id.clone());
                }
                selected_count += 1;
            }
        }

        let mut cycle_id: Option<EsId> = None;
        for _ in 0..count {
            cycle_index = if next {
                (cycle_index + 1) % count
            } else {
                (cycle_index + count - 1) % count
            };

            if ((next && cycle_index == 0) || (!next && cycle_index + 1 == count))
                && ((selected_count == 1 && vout_order == VoutOrder::Primary)
                    || (selected_count == 2 && vout_order == VoutOrder::Secondary))
            {
                break;
            }

            if let Some(track) = self.get_track_at(cat, cycle_index) {
                if !track.selected {
                    cycle_id = Some(track.es_id.clone());
                    break;
                }
            }
        }

        let mut slots = if vout_order == VoutOrder::Secondary {
            [keep_id, cycle_id]
        } else {
            [cycle_id, keep_id]
        };
        if slots[0].is_none() {
            slots = [slots[1].take(), None];
        }
        let es_ids: Vec<EsId> = slots.into_iter().flatten().collect();
        self.select_es_id_list(cat, &es_ids);
    }

    /// Selects the next track (`vlc_player_SelectNextTrack`).
    pub fn select_next_track(&mut self, cat: EsCategory, vout_order: VoutOrder) {
        self.cycle_track(cat, vout_order, true);
    }

    /// Selects the previous track (`vlc_player_SelectPrevTrack`).
    pub fn select_prev_track(&mut self, cat: EsCategory, vout_order: VoutOrder) {
        self.cycle_track(cat, vout_order, false);
    }

    /// Unselects a track (`vlc_player_UnselectEsId`).
    pub fn unselect_es_id(&mut self, id: &EsId) {
        let Some(input) = self.input.as_mut() else {
            return;
        };
        if let Some(tracks) = input.track_vector_mut(id.cat) {
            for track in tracks.iter_mut() {
                if &track.es_id == id {
                    track.selected = false;
                }
            }
        }
        input.pushed_controls.push(InputControl::UnsetEs(id.clone()));

        let cat = id.cat();
        if let Some(selected_es) = self.get_es_id_list(cat, None) {
            self.osd_tracks(selected_es, Some(id.clone()));
        }
    }

    /// Unselects all tracks in `cat` (`vlc_player_UnselectTrackCategory`).
    pub fn unselect_track_category(&mut self, cat: EsCategory) {
        let selected: Vec<EsId> = (0..self.get_track_count(cat))
            .filter_map(|i| {
                let t = self.get_track_at(cat, i)?;
                if t.selected { Some(t.es_id.clone()) } else { None }
            })
            .collect();
        for es_id in selected {
            self.unselect_es_id(&es_id);
        }
    }

    /// Restarts a track (`vlc_player_RestartEsId`).
    pub fn restart_es_id(&mut self, id: &EsId) {
        if let Some(input) = self.input.as_mut() {
            input
                .pushed_controls
                .push(InputControl::RestartEs(id.clone()));
        }
    }

    /// Sets preferred language for `cat` (`vlc_player_SelectCategoryLanguage`).
    pub fn select_category_language(&mut self, cat: EsCategory, lang: Option<&str>) -> VlcResult<()> {
        match cat {
            EsCategory::Audio => {
                self.var_set_string("audio-language", lang);
                Ok(())
            }
            EsCategory::Spu => {
                self.var_set_string("sub-language", lang);
                Ok(())
            }
            _ => Err(VlcError::InvalidArg(
                "only Audio and Spu support category language".to_string(),
            )),
        }
    }

    /// Gets preferred language for `cat` (`vlc_player_GetCategoryLanguage`).
    pub fn get_category_language(&self, cat: EsCategory) -> VlcResult<String> {
        match cat {
            EsCategory::Audio => Ok(self.var_get_string("audio-language")),
            EsCategory::Spu => Ok(self.var_get_string("sub-language")),
            _ => Err(VlcError::InvalidArg(
                "only Audio and Spu support category language".to_string(),
            )),
        }
    }

    // -------------------------------------------------------------------------
    // Teletext
    // -------------------------------------------------------------------------

    /// Enables or disables teletext (`vlc_player_SetTeletextEnabled`).
    pub fn set_teletext_enabled(&mut self, enabled: bool) {
        let Some(es_id) = self.input.as_ref().and_then(|i| i.teletext_source.clone()) else {
            return;
        };
        if let Some(input) = self.input.as_mut() {
            input.teletext_enabled = enabled;
        }
        if enabled {
            self.select_es_id(&es_id, PlayerSelectPolicy::Exclusive);
        } else {
            self.unselect_es_id(&es_id);
        }
    }

    /// Selects a teletext page or key (`vlc_player_SelectTeletextPage`).
    pub fn select_teletext_page(&mut self, page: u32) {
        let Some(input) = self.input.as_mut() else {
            return;
        };
        let Some(id) = input.teletext_source.clone() else {
            return;
        };
        input.teletext_page = page;
        input
            .pushed_controls
            .push(InputControl::SetVbiPage { id, page });
    }

    /// Enables or disables teletext transparency (`vlc_player_SetTeletextTransparency`).
    pub fn set_teletext_transparency(&mut self, enabled: bool) {
        let Some(input) = self.input.as_mut() else {
            return;
        };
        let Some(id) = input.teletext_source.clone() else {
            return;
        };
        input.teletext_transparent = enabled;
        input
            .pushed_controls
            .push(InputControl::SetVbiTransparency { id, enabled });
    }

    /// Returns whether a teletext menu is present (`vlc_player_HasTeletextMenu`).
    pub fn has_teletext_menu(&self) -> bool {
        self.input
            .as_ref()
            .is_some_and(|i| i.teletext_source.is_some())
    }

    /// Returns whether teletext is enabled (`vlc_player_IsTeletextEnabled`).
    pub fn is_teletext_enabled(&self) -> bool {
        if let Some(input) = self.input.as_ref() {
            if input.teletext_enabled {
                debug_assert!(input.teletext_source.is_some());
                return true;
            }
        }
        false
    }

    /// Returns the active teletext page (`vlc_player_GetTeletextPage`).
    pub fn get_teletext_page(&self) -> u32 {
        if self.is_teletext_enabled() {
            self.input.as_ref().map_or(0, |i| i.teletext_page)
        } else {
            0
        }
    }

    /// Returns whether teletext transparency is enabled (`vlc_player_IsTeletextTransparent`).
    pub fn is_teletext_transparent(&self) -> bool {
        self.is_teletext_enabled()
            && self.input.as_ref().is_some_and(|i| i.teletext_transparent)
    }

    // -------------------------------------------------------------------------
    // Titles & Chapters
    // -------------------------------------------------------------------------

    /// Returns the title list of the current media (`vlc_player_GetTitleList`).
    pub fn get_title_list(&self) -> Option<&[PlayerTitle]> {
        self.input.as_ref().map(|i| i.titles.as_slice())
    }

    /// Returns the selected title index (`vlc_player_GetSelectedTitleIdx`).
    pub fn get_selected_title_idx(&self) -> Option<usize> {
        let input = self.input.as_ref()?;
        if input.titles.is_empty() {
            None
        } else {
            Some(input.title_selected)
        }
    }

    /// Selects a title by index (`vlc_player_SelectTitleIdx`).
    pub fn select_title_idx(&mut self, index: usize) {
        if let Some(input) = self.input.as_mut() {
            if index < input.titles.len() {
                input.title_selected = index;
                input.chapter_selected = 0;
            }
            input.pushed_controls.push(InputControl::SetTitle(index));
        }
    }

    /// Selects a title by name/equality (`vlc_player_SelectTitle`).
    pub fn select_title(&mut self, title: &PlayerTitle) {
        let idx = self
            .input
            .as_ref()
            .and_then(|i| i.titles.iter().position(|t| t == title));
        if let Some(idx) = idx {
            self.select_title_idx(idx);
        }
    }

    /// Selects a chapter within a matching title (`vlc_player_SelectChapter`).
    pub fn select_chapter(&mut self, title: &PlayerTitle, chapter_idx: usize) {
        let idx = self
            .input
            .as_ref()
            .and_then(|i| i.titles.iter().position(|t| t == title));
        if let Some(idx) = idx {
            if Some(idx) == self.get_selected_title_idx() {
                self.select_chapter_idx(chapter_idx);
            }
        }
    }

    /// Selects the next title (`vlc_player_SelectNextTitle`).
    pub fn select_next_title(&mut self) {
        let Some(input) = self.input.as_mut() else {
            return;
        };
        if input.title_selected + 1 < input.titles.len() {
            input.title_selected += 1;
            input.chapter_selected = 0;
        }
        input.pushed_controls.push(InputControl::SetTitleNext);
        self.osd_message("Next title");
    }

    /// Selects the previous title (`vlc_player_SelectPrevTitle`).
    pub fn select_prev_title(&mut self) {
        let Some(input) = self.input.as_mut() else {
            return;
        };
        if input.title_selected > 0 {
            input.title_selected -= 1;
            input.chapter_selected = 0;
        }
        input.pushed_controls.push(InputControl::SetTitlePrev);
        self.osd_message("Previous title");
    }

    /// Returns the selected chapter index (`vlc_player_GetSelectedChapterIdx`).
    pub fn get_selected_chapter_idx(&self) -> Option<usize> {
        let input = self.input.as_ref()?;
        let title = input.titles.get(input.title_selected)?;
        if title.chapters.is_empty() {
            None
        } else {
            Some(input.chapter_selected)
        }
    }

    fn chapter_time(input: &PlayerInput, index: usize) -> Option<VlcTick> {
        let title = input.titles.get(input.title_selected)?;
        title.chapters.get(index).map(|c| c.time)
    }

    fn update_chapter_seek_state(&mut self, index: usize) {
        let Some(input) = self.input.as_ref() else {
            return;
        };
        let Some(mut time) = Self::chapter_time(input, index) else {
            return;
        };
        if time < 0 {
            return;
        }
        if time < VLC_TICK_0 {
            time = VLC_TICK_0;
        }
        self.timer.seeking = true;
        self.timer.seek_ts = time;
        self.timer.seek_position = -1.0;
    }

    /// Selects a chapter by index (`vlc_player_SelectChapterIdx`).
    pub fn select_chapter_idx(&mut self, index: usize) {
        if self.input.is_none() {
            return;
        }
        self.update_chapter_seek_state(index);
        if let Some(input) = self.input.as_mut() {
            if let Some(title) = input.titles.get(input.title_selected) {
                if index < title.chapters.len() {
                    input.chapter_selected = index;
                }
            }
            input.pushed_controls.push(InputControl::SetSeekpoint(index));
        }
        self.osd_message(format!("Chapter {index}"));
    }

    /// Selects the next chapter (`vlc_player_SelectNextChapter`).
    pub fn select_next_chapter(&mut self) {
        let Some(next_idx) = self
            .input
            .as_ref()
            .map(|i| i.chapter_selected.saturating_add(1))
        else {
            return;
        };
        self.update_chapter_seek_state(next_idx);
        if let Some(input) = self.input.as_mut() {
            if let Some(title) = input.titles.get(input.title_selected) {
                if next_idx < title.chapters.len() {
                    input.chapter_selected = next_idx;
                }
            }
            input.pushed_controls.push(InputControl::SetSeekpointNext);
        }
        self.osd_message("Next chapter");
    }

    /// Selects the previous chapter (`vlc_player_SelectPrevChapter`).
    pub fn select_prev_chapter(&mut self) {
        let Some(input) = self.input.as_ref() else {
            return;
        };
        let index = input.chapter_selected;
        let ch_time = Self::chapter_time(input, index);
        let cur_time = input.get_time(true, self.mock_now);
        let restart_current = match ch_time {
            Some(t) if t >= 0 => cur_time >= t.saturating_add(vlc_tick_from_sec(3)),
            _ => false,
        };
        if restart_current {
            self.update_chapter_seek_state(index);
        } else if index > 0 {
            self.update_chapter_seek_state(index - 1);
        }
        if let Some(input) = self.input.as_mut() {
            if !restart_current && index > 0 {
                input.chapter_selected = index - 1;
            }
            input.pushed_controls.push(InputControl::SetSeekpointPrev);
        }
        self.osd_message("Previous chapter");
    }

    // -------------------------------------------------------------------------
    // Media management & Playback control
    // -------------------------------------------------------------------------

    fn invalidate_next_media(&mut self) {
        self.next_media = None;
    }

    /// Sets the current media (`vlc_player_SetCurrentMedia`).
    pub fn set_current_media(&mut self, media: Option<InputItem>) -> VlcResult<()> {
        self.cancel_wait_error();
        self.invalidate_next_media();

        if let Some(m) = media {
            self.next_media = Some(m);
            self.releasing_media = false;
        } else if self.media.is_some() {
            self.releasing_media = true;
        } else {
            return Ok(());
        }

        if let Some(mut input) = self.input.take() {
            if self.next_media.is_some() && input.eof_held {
                input.eof_held = false;
                input.eof_released = true;
                input
                    .pushed_controls
                    .push(InputControl::SetState(PlayerState::Playing));
                self.input = Some(input);
                return Ok(());
            }
            self.destructor_add_input(input);
        }

        if !self.destructor_is_empty() {
            return Ok(());
        }

        self.open_next_media()
    }

    /// Sets the next media (`vlc_player_SetNextMedia`).
    pub fn set_next_media(&mut self, media: Option<InputItem>) {
        self.next_media = media;
    }

    /// Returns the next media (`vlc_player_GetNextMedia`).
    pub fn get_next_media(&self) -> Option<&InputItem> {
        self.next_media.as_ref()
    }

    /// Returns the current media (`vlc_player_GetCurrentMedia`).
    pub fn get_current_media(&self) -> Option<&InputItem> {
        self.media.as_ref()
    }

    /// Adds an associated external media slave (`vlc_player_AddAssociatedMedia`).
    pub fn add_associated_media(
        &mut self,
        cat: EsCategory,
        uri: &str,
        select: bool,
        notify: bool,
        check_ext: bool,
    ) -> VlcResult<()> {
        if self.input.is_none() || uri.is_empty() {
            return Err(VlcError::Generic(
                "missing active input or empty uri".to_string(),
            ));
        }
        let slave_type = match cat {
            EsCategory::Spu => SlaveType::Spu,
            _ => SlaveType::Generic,
        };
        if check_ext && slave_type == SlaveType::Spu && !is_subtitle_extension(uri) {
            return Err(VlcError::Generic(
                "uri does not match subtitle extension filter".to_string(),
            ));
        }

        let slave = InputItemSlave {
            uri: uri.to_string(),
            slave_type,
            priority: 4, // SLAVE_PRIORITY_USER
            forced: select,
        };
        if let Some(media) = self.media.as_mut() {
            media.slaves.push(slave.clone());
        }
        if let Some(input) = self.input.as_mut() {
            input.media.slaves.push(slave.clone());
            input.pushed_controls.push(InputControl::AddSlave(slave));
        }
        if notify {
            match slave_type {
                SlaveType::Generic => self.osd_message("Slave added"),
                SlaveType::Spu => self.osd_message("Subtitle slave added"),
            }
        }
        Ok(())
    }

    /// Sets associated subtitle FPS (`vlc_player_SetAssociatedSubsFPS`).
    pub fn set_associated_subs_fps(&mut self, fps: f32) {
        self.var_set_float("sub-fps", fps);
        if let Some(input) = self.input.as_mut() {
            input.pushed_controls.push(InputControl::SetSubsFps(fps));
        }
        self.send_event(PlayerEvent::AssociatedSubsFpsChanged(fps));
    }

    /// Returns associated subtitle FPS (`vlc_player_GetAssociatedSubsFPS`).
    pub fn get_associated_subs_fps(&self) -> f32 {
        self.var_get_float("sub-fps")
    }

    fn start_current_input(&mut self) -> VlcResult<()> {
        let start_paused = self.start_paused;
        let Some(input) = self.input.as_mut() else {
            return Err(VlcError::Generic("missing input".to_string()));
        };
        debug_assert!(!input.started);
        if start_paused {
            input
                .vars
                .insert("start-paused".to_string(), VlcValue::Bool(true));
        }
        input.started = true;
        input.state = if start_paused {
            PlayerState::Paused
        } else {
            PlayerState::Started
        };
        self.started = true;
        self.global_state = input.state;
        self.send_event(PlayerEvent::StateChanged(self.global_state));
        self.osd_icon(OsdIcon::Play);
        Ok(())
    }

    /// Starts playback of the current media (`vlc_player_Start`).
    pub fn start(&mut self) -> VlcResult<()> {
        self.cancel_wait_error();
        if self.started {
            return Ok(());
        }

        if !self.destructor_is_empty() {
            if self.next_media.is_some() {
                self.started = true;
                return Ok(());
            } else if let Some(media) = self.media.clone() {
                self.started = true;
                self.next_media = Some(media);
                self.releasing_media = false;
                return Ok(());
            } else {
                return Err(VlcError::Generic("no media to start".to_string()));
            }
        }

        if self.media.is_none() {
            if self.next_media.is_some() {
                self.open_next_media()?;
            } else {
                return Err(VlcError::Generic("no media set".to_string()));
            }
        }

        if self.input.is_none() {
            let media = self
                .media
                .clone()
                .ok_or_else(|| VlcError::Generic("missing media".to_string()))?;
            let input = self.create_input(media);
            self.input = Some(input);
        }

        self.start_current_input()
    }

    /// Stops playback of the current media (`vlc_player_Stop`).
    pub fn stop(&mut self) -> VlcResult<()> {
        self.cancel_wait_error();
        self.invalidate_next_media();

        if self.input.is_none() || !self.started {
            return Err(VlcError::Generic("player is not started".to_string()));
        }
        self.started = false;
        if let Some(input) = self.input.take() {
            self.destructor_add_input(input);
        }
        Ok(())
    }

    /// Sets whether playback should start paused (`vlc_player_SetStartPaused`).
    pub fn set_start_paused(&mut self, start_paused: bool) {
        self.start_paused = start_paused;
    }

    /// Enables or disables play-and-pause at EOF (`vlc_player_SetPlayAndPause`).
    pub fn set_play_and_pause(&mut self, play_and_pause: bool) {
        self.play_and_pause = play_and_pause;
    }

    /// Sets media repeat count (`vlc_player_SetRepeatCount`).
    pub fn set_repeat_count(&mut self, repeat_count: u32) {
        self.repeat = repeat_count;
    }

    fn set_pause(&mut self, pause: bool) {
        let Some(input) = self.input.as_mut() else {
            return;
        };
        if !input.started {
            return;
        }
        let target_state = if pause {
            PlayerState::Paused
        } else {
            PlayerState::Playing
        };
        input.state = target_state;
        if pause {
            input.pause_date = self.mock_now;
        } else {
            input.pause_date = VLC_TICK_INVALID;
        }
        input
            .pushed_controls
            .push(InputControl::SetState(target_state));
        self.global_state = target_state;
        self.send_event(PlayerEvent::StateChanged(target_state));
        self.osd_icon(if pause { OsdIcon::Pause } else { OsdIcon::Play });
    }

    /// Pauses playback (`vlc_player_Pause`).
    pub fn pause(&mut self) {
        self.set_pause(true);
    }

    /// Resumes playback (`vlc_player_Resume`).
    pub fn resume(&mut self) {
        self.set_pause(false);
    }

    /// Toggles pause when started (`vlc_player_TogglePause`).
    pub fn toggle_pause(&mut self) {
        if self.is_started() {
            if self.is_paused() {
                self.resume();
            } else {
                self.pause();
            }
        }
    }

    /// Advances to the next video frame (`vlc_player_NextVideoFrame`).
    pub fn next_video_frame(&mut self) {
        if let Some(input) = self.input.as_mut() {
            input.pushed_controls.push(InputControl::SetFrameNext);
        }
    }

    /// Steps to the previous video frame (`vlc_player_PreviousVideoFrame`).
    pub fn previous_video_frame(&mut self) {
        if let Some(input) = self.input.as_mut() {
            input.eof_held = false;
            input.pushed_controls.push(InputControl::SetFramePrevious);
        }
    }

    /// Returns the player state (`vlc_player_GetState`).
    pub fn get_state(&self) -> PlayerState {
        self.global_state
    }

    /// Returns true if started/playing/paused (`vlc_player_IsStarted`).
    pub fn is_started(&self) -> bool {
        matches!(
            self.global_state,
            PlayerState::Started | PlayerState::Playing | PlayerState::Paused
        )
    }

    /// Returns true if paused (`vlc_player_IsPaused`).
    pub fn is_paused(&self) -> bool {
        self.global_state == PlayerState::Paused
    }

    /// Returns the current error state (`vlc_player_GetError`).
    pub fn get_error(&self) -> PlayerError {
        self.input
            .as_ref()
            .map_or(PlayerError::None, |i| i.error)
    }

    /// Returns the current input capability bitmask (`vlc_player_GetCapabilities`).
    pub fn get_capabilities(&self) -> u32 {
        self.input.as_ref().map_or(0, |i| i.capabilities)
    }

    /// Returns whether seeking is supported (`vlc_player_CanSeek`).
    pub fn can_seek(&self) -> bool {
        (self.get_capabilities() & VLC_PLAYER_CAP_SEEK) != 0
    }

    /// Returns whether pausing is supported (`vlc_player_CanPause`).
    pub fn can_pause(&self) -> bool {
        (self.get_capabilities() & VLC_PLAYER_CAP_PAUSE) != 0
    }

    /// Returns whether changing playback rate is supported (`vlc_player_CanChangeRate`).
    pub fn can_change_rate(&self) -> bool {
        (self.get_capabilities() & VLC_PLAYER_CAP_CHANGE_RATE) != 0
    }

    /// Returns whether rewinding is supported (`vlc_player_CanRewind`).
    pub fn can_rewind(&self) -> bool {
        (self.get_capabilities() & VLC_PLAYER_CAP_REWIND) != 0
    }

    /// Returns the playback rate (`vlc_player_GetRate`).
    pub fn get_rate(&self) -> f32 {
        if let Some(input) = self.input.as_ref() {
            input.rate
        } else {
            self.var_get_float("rate")
        }
    }

    /// Changes the playback rate (`vlc_player_ChangeRate`).
    pub fn change_rate(&mut self, rate: f32) {
        if rate == 0.0 || !rate.is_finite() {
            return;
        }
        self.var_set_float("rate", rate);
        if let Some(input) = self.input.as_mut() {
            input.rate = rate;
            input.pushed_controls.push(InputControl::SetRate(rate));
            self.osd_message(format!("Speed: {rate:.2}x"));
        } else {
            self.send_event(PlayerEvent::RateChanged(rate));
        }
    }

    fn change_rate_offset(&mut self, increment: bool) {
        let mut rate = self.get_rate() * if increment { 1.1 } else { 0.9 };
        for i in 0..PLAYER_RATES.len() {
            if (increment && PLAYER_RATES[i] > rate)
                || (!increment && PLAYER_RATES[i] >= rate && i > 0)
            {
                rate = if increment {
                    PLAYER_RATES[i]
                } else {
                    PLAYER_RATES[i - 1]
                };
                break;
            }
        }
        self.change_rate(rate);
    }

    /// Increments playback rate to the next preset (`vlc_player_IncrementRate`).
    pub fn increment_rate(&mut self) {
        self.change_rate_offset(true);
    }

    /// Decrements playback rate to the previous preset (`vlc_player_DecrementRate`).
    pub fn decrement_rate(&mut self) {
        self.change_rate_offset(false);
    }

    /// Returns current media duration (`vlc_player_GetLength`).
    pub fn get_length(&self) -> VlcTick {
        self.input
            .as_ref()
            .map_or(VLC_TICK_INVALID, |i| i.length)
    }

    /// Returns current playback time (`vlc_player_GetTime`).
    pub fn get_time(&self) -> VlcTick {
        let Some(input) = self.input.as_ref() else {
            return VLC_TICK_INVALID;
        };
        input.get_time(false, self.mock_now)
    }

    /// Returns current playback position in `[0.0, 1.0]` or `-1.0` (`vlc_player_GetPosition`).
    pub fn get_position(&self) -> f64 {
        let Some(input) = self.input.as_ref() else {
            return -1.0;
        };
        input.get_pos(false, self.mock_now)
    }

    /// Displays the current playback position on OSD (`vlc_player_DisplayPosition`).
    pub fn display_position(&mut self) {
        let Some(input) = self.input.as_ref() else {
            return;
        };
        let time = input.get_time(false, self.mock_now);
        let pos = input.get_pos(false, self.mock_now);
        self.osd_position(time, pos);
    }

    /// Seeks by normalized position (`vlc_player_SeekByPos`).
    pub fn seek_by_pos(&mut self, position: f64, speed: PlayerSeekSpeed, whence: PlayerWhence) {
        if let Some(input) = self.input.as_mut() {
            input.seek_by_pos(position, speed, whence);
        }
    }

    /// Seeks by timestamp (`vlc_player_SeekByTime`).
    pub fn seek_by_time(&mut self, time: VlcTick, speed: PlayerSeekSpeed, whence: PlayerWhence) {
        if let Some(input) = self.input.as_mut() {
            input.seek_by_time(time, speed, whence);
        }
    }

    /// Sets absolute position precisely (`vlc_player_SetPosition`).
    pub fn set_position(&mut self, position: f64) {
        self.seek_by_pos(position, PlayerSeekSpeed::Precise, PlayerWhence::Absolute);
    }

    /// Sets absolute time precisely (`vlc_player_SetTime`).
    pub fn set_time(&mut self, time: VlcTick) {
        self.seek_by_time(time, PlayerSeekSpeed::Precise, PlayerWhence::Absolute);
    }

    // -------------------------------------------------------------------------
    // Renderer
    // -------------------------------------------------------------------------

    /// Sets or clears the external renderer (`vlc_player_SetRenderer`).
    pub fn set_renderer(&mut self, renderer: Option<RendererItem>) {
        self.renderer = renderer.clone();
        if let Some(input) = self.input.as_mut() {
            input
                .pushed_controls
                .push(InputControl::SetRenderer(renderer.clone()));
        }
        self.send_event(PlayerEvent::RendererChanged(renderer));
    }

    /// Returns the current external renderer (`vlc_player_GetRenderer`).
    pub fn get_renderer(&self) -> Option<&RendererItem> {
        self.renderer.as_ref()
    }

    // -------------------------------------------------------------------------
    // A-to-B Loop
    // -------------------------------------------------------------------------

    /// Configures A or B marker or clears the A-to-B loop (`vlc_player_SetAtoBLoop`).
    pub fn set_a_to_b_loop(&mut self, mut abloop: PlayerABLoop) -> VlcResult<()> {
        if self.input.is_none() {
            return Err(VlcError::InvalidArg("no active input".to_string()));
        }

        let mut time = self.get_time();
        let mut pos = self.get_position();
        let can_seek = self.can_seek();
        let mut res = Ok(());
        let mut seek_to_time: Option<VlcTick> = None;
        let mut seek_to_pos: Option<f64> = None;

        {
            let input = self.input.as_mut().expect("checked is_some above");
            match abloop {
                PlayerABLoop::A => {
                    if input.abloop_state[1].set {
                        return Err(VlcError::Generic("B point already set".to_string()));
                    }
                    input.abloop_state[0] = ABLoopCursor {
                        time,
                        pos,
                        set: true,
                    };
                }
                PlayerABLoop::B => {
                    if !can_seek {
                        input.abloop_state[0].set = false;
                        return Err(VlcError::Generic("stream is not seekable".to_string()));
                    }
                    if !input.abloop_state[0].set {
                        return Err(VlcError::Generic("A point not set".to_string()));
                    }
                    input.abloop_state[1] = ABLoopCursor {
                        time,
                        pos,
                        set: true,
                    };
                    if input.abloop_state[0].time != VLC_TICK_INVALID && time != VLC_TICK_INVALID {
                        if time > input.abloop_state[0].time {
                            seek_to_time = Some(input.abloop_state[0].time);
                        } else {
                            abloop = PlayerABLoop::None;
                            res = Err(VlcError::Generic("A time must precede B time".to_string()));
                        }
                    } else if pos > input.abloop_state[0].pos {
                        seek_to_pos = Some(input.abloop_state[0].pos);
                    } else {
                        abloop = PlayerABLoop::None;
                        res = Err(VlcError::Generic(
                            "A position must precede B position".to_string(),
                        ));
                    }
                    if abloop == PlayerABLoop::None {
                        input.abloop_state[0].set = false;
                        input.abloop_state[1].set = false;
                        time = VLC_TICK_INVALID;
                        pos = 0.0;
                    }
                }
                PlayerABLoop::None => {
                    input.abloop_state[0].set = false;
                    input.abloop_state[1].set = false;
                    time = VLC_TICK_INVALID;
                    pos = 0.0;
                }
            }
        }

        if let Some(t) = seek_to_time {
            self.set_time(t);
        } else if let Some(p) = seek_to_pos {
            self.set_position(p);
        }

        self.send_event(PlayerEvent::AtoBLoopChanged { abloop, time, pos });
        res
    }

    /// Sets explicit A and B loop timestamps (`vlc_player_SetAtoBLoopTime`).
    pub fn set_a_to_b_loop_time(&mut self, a_time: VlcTick, b_time: VlcTick) -> VlcResult<()> {
        if a_time < 0
            || b_time < 0
            || a_time == VLC_TICK_INVALID
            || b_time == VLC_TICK_INVALID
            || b_time <= a_time
        {
            return Err(VlcError::InvalidArg("invalid A-to-B loop times".to_string()));
        }
        let Some(input) = self.input.as_mut() else {
            return Err(VlcError::InvalidArg("no active input".to_string()));
        };

        input.abloop_state[0] = ABLoopCursor {
            time: a_time,
            pos: 0.0,
            set: true,
        };
        input.abloop_state[1] = ABLoopCursor {
            time: b_time,
            pos: 0.0,
            set: true,
        };

        let current = input.get_time(false, self.mock_now);
        if current == VLC_TICK_INVALID || current < a_time || current > b_time {
            self.set_time(a_time);
        }

        self.send_event(PlayerEvent::AtoBLoopChanged {
            abloop: PlayerABLoop::A,
            time: a_time,
            pos: 0.0,
        });
        self.send_event(PlayerEvent::AtoBLoopChanged {
            abloop: PlayerABLoop::B,
            time: b_time,
            pos: 0.0,
        });
        Ok(())
    }

    /// Sets explicit A and B loop positions (`vlc_player_SetAtoBLoopPosition`).
    pub fn set_a_to_b_loop_position(&mut self, a_pos: f64, b_pos: f64) -> VlcResult<()> {
        if !(0.0..=1.0).contains(&a_pos)
            || !(0.0..=1.0).contains(&b_pos)
            || b_pos <= a_pos
        {
            return Err(VlcError::InvalidArg(
                "invalid A-to-B loop positions".to_string(),
            ));
        }
        let Some(input) = self.input.as_mut() else {
            return Err(VlcError::InvalidArg("no active input".to_string()));
        };

        input.abloop_state[0] = ABLoopCursor {
            time: VLC_TICK_INVALID,
            pos: a_pos,
            set: true,
        };
        input.abloop_state[1] = ABLoopCursor {
            time: VLC_TICK_INVALID,
            pos: b_pos,
            set: true,
        };

        let current = input.get_pos(false, self.mock_now);
        if current < a_pos || current > b_pos {
            self.set_position(a_pos);
        }

        self.send_event(PlayerEvent::AtoBLoopChanged {
            abloop: PlayerABLoop::A,
            time: VLC_TICK_INVALID,
            pos: a_pos,
        });
        self.send_event(PlayerEvent::AtoBLoopChanged {
            abloop: PlayerABLoop::B,
            time: VLC_TICK_INVALID,
            pos: b_pos,
        });
        Ok(())
    }

    /// Resets the A-to-B loop (`vlc_player_ResetAtoBLoop`).
    pub fn reset_a_to_b_loop(&mut self) -> VlcResult<()> {
        if self.input.is_none() || !self.can_seek() {
            return Err(VlcError::Generic(
                "cannot reset A-to-B loop without seekable input".to_string(),
            ));
        }
        if let Some(input) = self.input.as_mut() {
            input.abloop_state[0] = ABLoopCursor::default();
            input.abloop_state[1] = ABLoopCursor::default();
        }
        self.send_event(PlayerEvent::AtoBLoopChanged {
            abloop: PlayerABLoop::None,
            time: VLC_TICK_INVALID,
            pos: 0.0,
        });
        Ok(())
    }

    /// Queries the current A-to-B loop state and endpoints (`vlc_player_GetAtoBLoop`).
    pub fn get_a_to_b_loop(
        &self,
    ) -> (
        PlayerABLoop,
        Option<(VlcTick, f64)>,
        Option<(VlcTick, f64)>,
    ) {
        let Some(input) = self.input.as_ref() else {
            return (PlayerABLoop::None, None, None);
        };
        if !self.can_seek() || !input.abloop_state[0].set {
            return (PlayerABLoop::None, None, None);
        }
        let a = (input.abloop_state[0].time, input.abloop_state[0].pos);
        if !input.abloop_state[1].set {
            return (PlayerABLoop::A, Some(a), None);
        }
        let b = (input.abloop_state[1].time, input.abloop_state[1].pos);
        (PlayerABLoop::B, Some(a), Some(b))
    }

    // -------------------------------------------------------------------------
    // Navigation, Viewpoint, Recording
    // -------------------------------------------------------------------------

    /// Sends a menu/viewpoint navigation command (`vlc_player_Navigate`).
    pub fn navigate(&mut self, nav: PlayerNav) {
        if let Some(input) = self.input.as_mut() {
            input.pushed_controls.push(InputControl::Nav(nav));
        }
    }

    /// Updates the 360° viewpoint (`vlc_player_UpdateViewpoint`).
    pub fn update_viewpoint(&mut self, viewpoint: Viewpoint, whence: PlayerWhence) {
        if let Some(input) = self.input.as_mut() {
            input.update_viewpoint(viewpoint, whence);
        }
    }

    /// Returns whether recording is active (`vlc_player_IsRecording`).
    pub fn is_recording(&self) -> bool {
        self.input.as_ref().is_some_and(|i| i.recording)
    }

    /// Enables or disables recording (`vlc_player_SetRecordingEnabled`).
    pub fn set_recording_enabled(&mut self, enable: bool, dir_path: Option<&str>) {
        let Some(input) = self.input.as_mut() else {
            return;
        };
        input.recording = enable;
        input.pushed_controls.push(InputControl::SetRecordState {
            enabled: enable,
            dir_path: dir_path.map(str::to_string),
        });
        self.osd_message(if enable {
            "Recording"
        } else {
            "Recording done"
        });
    }

    /// Toggles recording (`vlc_player_ToggleRecording`).
    pub fn toggle_recording(&mut self) {
        let enable = !self.is_recording();
        self.set_recording_enabled(enable, None);
    }

    // -------------------------------------------------------------------------
    // Category & Track Delays
    // -------------------------------------------------------------------------

    fn cat_index(cat: EsCategory) -> Option<usize> {
        match cat {
            EsCategory::Video => Some(1),
            EsCategory::Audio => Some(2),
            EsCategory::Spu => Some(3),
            EsCategory::Unknown | EsCategory::Data => None,
        }
    }

    /// Sets category-level delay (`vlc_player_SetCategoryDelay`).
    pub fn set_category_delay(
        &mut self,
        cat: EsCategory,
        delay: VlcTick,
        whence: PlayerWhence,
    ) -> VlcResult<()> {
        let Some(idx) = Self::cat_index(cat) else {
            return Err(VlcError::Generic("unsupported category for delay".to_string()));
        };
        let Some(input) = self.input.as_mut() else {
            return Err(VlcError::Generic("no active input".to_string()));
        };

        let new_delay = if whence == PlayerWhence::Absolute {
            input.cat_delays[idx] = delay;
            delay
        } else {
            input.cat_delays[idx] = input.cat_delays[idx].saturating_add(delay);
            input.cat_delays[idx]
        };

        input.pushed_controls.push(InputControl::SetEsCatDelay {
            cat,
            delay: new_delay,
        });

        let cat_name = es_format_category_to_string(cat).unwrap_or("Unknown");
        let ms = ms_from_vlc_tick(new_delay);
        self.osd_message(format!("{cat_name} delay: {ms} ms"));
        self.send_event(PlayerEvent::CategoryDelayChanged {
            cat,
            delay: new_delay,
        });
        Ok(())
    }

    /// Returns category-level delay (`vlc_player_GetCategoryDelay`).
    pub fn get_category_delay(&self, cat: EsCategory) -> VlcTick {
        let Some(input) = self.input.as_ref() else {
            return 0;
        };
        if cat != EsCategory::Audio && cat != EsCategory::Spu {
            return 0;
        }
        Self::cat_index(cat).map_or(0, |idx| input.cat_delays[idx])
    }

    /// Sets delay on a specific track (`vlc_player_SetEsIdDelay`).
    pub fn set_es_id_delay(
        &mut self,
        es_id: &EsId,
        delay: VlcTick,
        whence: PlayerWhence,
    ) -> VlcResult<()> {
        let Some(input) = self.input.as_mut() else {
            return Err(VlcError::Generic("no active input".to_string()));
        };
        let (track_name, new_delay) = {
            let Some((_, track)) = input.find_track_by_id_mut(es_id) else {
                return Err(VlcError::Generic("track not found".to_string()));
            };
            if track.es_id.cat != EsCategory::Audio && track.es_id.cat != EsCategory::Spu {
                return Err(VlcError::Generic(
                    "only Audio and Spu track delays are supported".to_string(),
                ));
            }
            if whence == PlayerWhence::Absolute {
                track.delay = delay;
            } else {
                if track.delay == VLC_TICK_MAX {
                    track.delay = 0;
                }
                track.delay = track.delay.saturating_add(delay);
            }
            (track.name.clone(), track.delay)
        };

        input.pushed_controls.push(InputControl::SetEsDelay {
            es_id: es_id.clone(),
            delay: new_delay,
        });
        if new_delay != VLC_TICK_MAX {
            let ms = ms_from_vlc_tick(new_delay);
            self.osd_message(format!("{track_name} delay: {ms} ms"));
        }
        self.send_event(PlayerEvent::TrackDelayChanged {
            es_id: es_id.clone(),
            delay: new_delay,
        });
        Ok(())
    }

    /// Returns delay of a specific track (`vlc_player_GetEsIdDelay`).
    pub fn get_es_id_delay(&self, es_id: &EsId) -> VlcTick {
        let Some(input) = self.input.as_ref() else {
            return 0;
        };
        input
            .find_track_by_id(es_id)
            .map_or(VLC_TICK_MAX, |(_, t)| t.delay)
    }

    // -------------------------------------------------------------------------
    // Track Category Enablement & Subtitle Scale
    // -------------------------------------------------------------------------

    /// Enables or disables a track category (`vlc_player_SetTrackCategoryEnabled`).
    pub fn set_track_category_enabled(&mut self, cat: EsCategory, enabled: bool) {
        let Some((var, sout_var)) = cat_to_vars(cat) else {
            return;
        };
        self.var_set_bool(var, enabled);
        self.var_set_bool(sout_var, enabled);

        if let Some(input) = self.input.as_mut() {
            input.vars.insert(var.to_string(), VlcValue::Bool(enabled));
            input
                .vars
                .insert(sout_var.to_string(), VlcValue::Bool(enabled));
        }
        if self.input.is_some() && !enabled {
            self.unselect_track_category(cat);
        }
    }

    /// Checks whether a track category is enabled (`vlc_player_IsTrackCategoryEnabled`).
    pub fn is_track_category_enabled(&self, cat: EsCategory) -> bool {
        let Some((var, _)) = cat_to_vars(cat) else {
            return false;
        };
        self.var_get_bool(var)
    }

    /// Sets subtitle text scale percentage in `[10, 500]` (`vlc_player_SetSubtitleTextScale`).
    pub fn set_subtitle_text_scale(&mut self, scale: u32) -> VlcResult<()> {
        if !(SUBTITLE_TEXT_SCALE_MIN..=SUBTITLE_TEXT_SCALE_MAX).contains(&scale) {
            return Err(VlcError::InvalidArg(
                "subtitle text scale must be in 10..=500".to_string(),
            ));
        }
        self.var_set_int("sub-text-scale", scale as i64);
        Ok(())
    }

    /// Gets subtitle text scale percentage (`vlc_player_GetSubtitleTextScale`).
    pub fn get_subtitle_text_scale(&self) -> u32 {
        self.var_get_int("sub-text-scale").clamp(0, u32::MAX as i64) as u32
    }

    // -------------------------------------------------------------------------
    // Signal, Statistics & Corks
    // -------------------------------------------------------------------------

    /// Returns `(quality, strength)` signal metrics (`vlc_player_GetSignal`).
    pub fn get_signal(&self) -> VlcResult<(f32, f32)> {
        if let Some(input) = self.input.as_ref() {
            if input.signal_quality >= 0.0 && input.signal_strength >= 0.0 {
                return Ok((input.signal_quality, input.signal_strength));
            }
        }
        Err(VlcError::Generic("signal metrics unavailable".to_string()))
    }

    /// Returns input statistics (`vlc_player_GetStatistics`).
    pub fn get_statistics(&self) -> Option<&InputStats> {
        self.input.as_ref().map(|i| &i.stats)
    }

    /// Configures automatic pause/resume on audio cork events (`vlc_player_SetPauseOnCork`).
    pub fn set_pause_on_cork(&mut self, enabled: bool) {
        self.pause_on_cork = enabled;
    }

    /// Handles audio cork state transitions (`vlc_player_CorkCallback`).
    pub fn on_cork_change(&mut self, new_cork: i64) {
        let old_cork = self.var_get_int("corks");
        if old_cork == new_cork {
            return;
        }
        self.var_set_int("corks", new_cork);

        if self.pause_on_cork {
            if new_cork != 0 {
                self.corked = matches!(
                    self.global_state,
                    PlayerState::Playing | PlayerState::Started
                );
                if self.corked {
                    self.pause();
                }
            } else if self.corked {
                self.resume();
                self.corked = false;
            }
        } else {
            self.send_event(PlayerEvent::CorkChanged(new_cork));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_media_lifecycle_and_state_transitions() {
        let mut player = VlcPlayer::new(PlayerLockType::Normal);
        assert_eq!(player.get_state(), PlayerState::Stopped);
        assert!(!player.is_started());
        assert!(player.start().is_err());

        let item1 = InputItem::new("file:///movie1.mkv", "Movie 1");
        player.set_current_media(Some(item1)).unwrap();
        assert_eq!(
            player.get_current_media().map(|m| m.uri.as_str()),
            Some("file:///movie1.mkv")
        );

        player.start().unwrap();
        assert_eq!(player.get_state(), PlayerState::Started);
        assert!(player.is_started());

        player.pause();
        assert_eq!(player.get_state(), PlayerState::Paused);
        assert!(player.is_paused());

        player.resume();
        assert_eq!(player.get_state(), PlayerState::Playing);

        player.stop().unwrap();
        assert!(!player.destructor_is_empty());
        player.process_mainloop_step(vlc_tick_from_sec(1));
        assert_eq!(player.get_state(), PlayerState::Stopped);
        assert!(player.destructor_is_empty());
    }

    #[test]
    fn test_rate_presets_and_cork_handling() {
        let mut player = VlcPlayer::new(PlayerLockType::Reentrant);
        assert!((player.get_rate() - 1.0).abs() < f32::EPSILON);

        player.increment_rate();
        assert!((player.get_rate() - 1.5).abs() < f32::EPSILON);

        player.decrement_rate();
        assert!((player.get_rate() - 1.0).abs() < f32::EPSILON);

        // Zero rate must be ignored
        player.change_rate(0.0);
        assert!((player.get_rate() - 1.0).abs() < f32::EPSILON);

        // Cork pause/resume behavior
        player
            .set_current_media(Some(InputItem::new("file:///audio.flac", "Audio")))
            .unwrap();
        player.start().unwrap();
        player.set_pause_on_cork(true);
        player.on_cork_change(1);
        assert_eq!(player.get_state(), PlayerState::Paused);
        assert!(player.corked);

        player.on_cork_change(0);
        assert_eq!(player.get_state(), PlayerState::Playing);
        assert!(!player.corked);
    }

    #[test]
    fn test_track_selection_cycling_and_delays() {
        let mut player = VlcPlayer::new(PlayerLockType::Normal);
        player
            .set_current_media(Some(InputItem::new("file:///video.mp4", "Video")))
            .unwrap();

        let spu1 = EsId::new(1, "spu/0", EsCategory::Spu);
        let spu2 = EsId::new(2, "spu/1", EsCategory::Spu);
        let spu3 = EsId::new(3, "spu/2", EsCategory::Spu);
        let codec = VlcFourcc::from_bytes(*b"subt");
        if let Some(input) = player.input.as_mut() {
            input.spu_tracks = vec![
                PlayerTrack::new(spu1.clone(), "English", codec),
                PlayerTrack::new(spu2.clone(), "French", codec),
                PlayerTrack::new(spu3.clone(), "Spanish", codec),
            ];
        }

        // Cycle forward from none -> selects first, then second, then unselects at end
        player.select_next_track(EsCategory::Spu, VoutOrder::Primary);
        assert!(player.get_track(&spu1).unwrap().selected);
        player.select_next_track(EsCategory::Spu, VoutOrder::Primary);
        assert!(!player.get_track(&spu1).unwrap().selected);
        assert!(player.get_track(&spu2).unwrap().selected);

        // Simultaneous selection caps SPU at 2 tracks
        let selected_count =
            player.select_es_id_list(EsCategory::Spu, &[spu1.clone(), spu2.clone(), spu3.clone()]);
        assert_eq!(selected_count, 2);
        assert!(player.get_track(&spu1).unwrap().selected);
        assert!(player.get_track(&spu2).unwrap().selected);
        assert!(!player.get_track(&spu3).unwrap().selected);

        // Category and per-track delays
        player
            .set_category_delay(
                EsCategory::Spu,
                vlc_tick_from_ms(250),
                PlayerWhence::Absolute,
            )
            .unwrap();
        player
            .set_category_delay(
                EsCategory::Spu,
                vlc_tick_from_ms(-50),
                PlayerWhence::Relative,
            )
            .unwrap();
        assert_eq!(
            player.get_category_delay(EsCategory::Spu),
            vlc_tick_from_ms(200)
        );

        player
            .set_es_id_delay(&spu1, vlc_tick_from_ms(120), PlayerWhence::Relative)
            .unwrap();
        assert_eq!(player.get_es_id_delay(&spu1), vlc_tick_from_ms(120));
    }

    #[test]
    fn test_a_to_b_loop_and_deadline() {
        let mut player = VlcPlayer::new(PlayerLockType::Normal);
        player
            .set_current_media(Some(InputItem::new("file:///loop.mp4", "Loop")))
            .unwrap();
        if let Some(input) = player.input.as_mut() {
            input.capabilities = VLC_PLAYER_CAP_SEEK | VLC_PLAYER_CAP_PAUSE;
            input.length = vlc_tick_from_sec(120);
            input.time = vlc_tick_from_sec(30);
            input.position = 0.25;
        }
        player.timer.point = Some(TimerPoint {
            position: 0.25,
            rate: 1.0,
            ts: vlc_tick_from_sec(30),
            length: vlc_tick_from_sec(120),
            system_date: vlc_tick_from_sec(100),
        });

        assert!(player.set_a_to_b_loop_time(vlc_tick_from_sec(40), vlc_tick_from_sec(20)).is_err());
        player
            .set_a_to_b_loop_time(vlc_tick_from_sec(10), vlc_tick_from_sec(40))
            .unwrap();

        let (state, a, b) = player.get_a_to_b_loop();
        assert_eq!(state, PlayerABLoop::B);
        assert_eq!(a, Some((vlc_tick_from_sec(10), 0.0)));
        assert_eq!(b, Some((vlc_tick_from_sec(40), 0.0)));

        // Seeked back to A because current time (30s) was >= A (10s) -> wait: 30s is inside [10s, 40s],
        // so time stays 30s and deadline at system_now=100s is 100s + (40s - 30s)/1.0 = 110s.
        let deadline = player.get_a_to_b_loop_deadline(vlc_tick_from_sec(100));
        assert_eq!(deadline, vlc_tick_from_sec(110));

        player.reset_a_to_b_loop().unwrap();
        assert_eq!(player.get_a_to_b_loop().0, PlayerABLoop::None);
    }

    #[test]
    fn test_subtitle_scale_and_associated_media_filter() {
        let mut player = VlcPlayer::new(PlayerLockType::Normal);
        player
            .set_current_media(Some(InputItem::new("file:///film.mp4", "Film")))
            .unwrap();

        assert!(player.set_subtitle_text_scale(5).is_err());
        assert!(player.set_subtitle_text_scale(600).is_err());
        player.set_subtitle_text_scale(150).unwrap();
        assert_eq!(player.get_subtitle_text_scale(), 150);

        assert!(player
            .add_associated_media(EsCategory::Spu, "file:///subs.exe", true, true, true)
            .is_err());
        player
            .add_associated_media(EsCategory::Spu, "file:///subs.srt", true, true, true)
            .unwrap();
        assert_eq!(player.get_current_media().unwrap().slaves.len(), 1);
    }
}
