//! Pure-Rust port of `videolan/vlc` `include/vlc_player.h`.
//!
//! Upstream file: `include/vlc_player.h` (VLC Player API)
//! Copyright (C) 2018 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};

use crate::prelude::*;

// ============================================================================
// Constants & Bitflags
// ============================================================================

/// Player capability: can seek (`VLC_PLAYER_CAP_SEEK`).
pub const VLC_PLAYER_CAP_SEEK: u32 = 1 << 0;
/// Player capability: can pause (`VLC_PLAYER_CAP_PAUSE`).
pub const VLC_PLAYER_CAP_PAUSE: u32 = 1 << 1;
/// Player capability: can change the playback rate (`VLC_PLAYER_CAP_CHANGE_RATE`).
pub const VLC_PLAYER_CAP_CHANGE_RATE: u32 = 1 << 2;
/// Player capability: can seek back / rewind (`VLC_PLAYER_CAP_REWIND`).
pub const VLC_PLAYER_CAP_REWIND: u32 = 1 << 3;

/// Player teletext key: Red (`VLC_PLAYER_TELETEXT_KEY_RED`).
pub const VLC_PLAYER_TELETEXT_KEY_RED: u32 = (b'r' as u32) << 16;
/// Player teletext key: Green (`VLC_PLAYER_TELETEXT_KEY_GREEN`).
pub const VLC_PLAYER_TELETEXT_KEY_GREEN: u32 = (b'g' as u32) << 16;
/// Player teletext key: Yellow (`VLC_PLAYER_TELETEXT_KEY_YELLOW`).
pub const VLC_PLAYER_TELETEXT_KEY_YELLOW: u32 = (b'y' as u32) << 16;
/// Player teletext key: Blue (`VLC_PLAYER_TELETEXT_KEY_BLUE`).
pub const VLC_PLAYER_TELETEXT_KEY_BLUE: u32 = (b'b' as u32) << 16;
/// Player teletext key: Index (`VLC_PLAYER_TELETEXT_KEY_INDEX`).
pub const VLC_PLAYER_TELETEXT_KEY_INDEX: u32 = (b'i' as u32) << 16;

/// Title flag: the title is a menu (`VLC_PLAYER_TITLE_MENU`).
pub const VLC_PLAYER_TITLE_MENU: u32 = 0x01;
/// Title flag: the title is interactive (`VLC_PLAYER_TITLE_INTERACTIVE`).
pub const VLC_PLAYER_TITLE_INTERACTIVE: u32 = 0x02;
/// Title flag: the title is the main one (`VLC_PLAYER_TITLE_MAIN`).
pub const VLC_PLAYER_TITLE_MAIN: u32 = 0x04;

/// Sentinel delay value (`INT64_MAX` in C) indicating no per-track delay is set.
pub const VLC_PLAYER_DELAY_NONE: VlcTick = i64::MAX;

/// Minimum subtitle text scaling factor (`10%`).
pub const VLC_PLAYER_SUBTITLE_TEXT_SCALE_MIN: u32 = 10;
/// Maximum subtitle text scaling factor (`500%`).
pub const VLC_PLAYER_SUBTITLE_TEXT_SCALE_MAX: u32 = 500;
/// Default subtitle text scaling factor (`100%`).
pub const VLC_PLAYER_SUBTITLE_TEXT_SCALE_DEFAULT: u32 = 100;

/// Minimum valid teletext page number (`]0; 888]`).
pub const VLC_PLAYER_TELETEXT_PAGE_MIN: u32 = 1;
/// Maximum valid teletext page number (`]0; 888]`).
pub const VLC_PLAYER_TELETEXT_PAGE_MAX: u32 = 888;

/// Minimum player audio volume (`0.0`).
pub const VLC_PLAYER_VOLUME_MIN: f32 = 0.0;
/// Maximum player audio volume (`2.0`).
pub const VLC_PLAYER_VOLUME_MAX: f32 = 2.0;

// ============================================================================
// Enumerations
// ============================================================================

/// Player lock type (`enum vlc_player_lock_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerLockType {
    /// Normal non-reentrant lock.
    #[default]
    Normal,
    /// Reentrant lock: each `lock` must be matched by an `unlock`.
    Reentrant,
}

pub type vlc_player_lock_type = VlcPlayerLockType;
pub const VLC_PLAYER_LOCK_NORMAL: VlcPlayerLockType = VlcPlayerLockType::Normal;
pub const VLC_PLAYER_LOCK_REENTRANT: VlcPlayerLockType = VlcPlayerLockType::Reentrant;

/// State of the player (`enum vlc_player_state`).
///
/// During normal playback, transitions occur in order:
/// `Stopped` -> `Started` -> `Playing` -> `Stopping` -> `Stopped`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    /// The player is stopped (initial state, or after `Stopping`).
    #[default]
    Stopped,
    /// The player is started (triggered by `start()`).
    Started,
    /// The player is playing (triggered by `resume()` or internal transition from `Started`).
    Playing,
    /// The player is paused (triggered by `pause()`).
    Paused,
    /// The player is stopping (triggered by `stop()`, `set_current_media()`, or EOS/error).
    Stopping,
}

pub type vlc_player_state = VlcPlayerState;
pub const VLC_PLAYER_STATE_STOPPED: VlcPlayerState = VlcPlayerState::Stopped;
pub const VLC_PLAYER_STATE_STARTED: VlcPlayerState = VlcPlayerState::Started;
pub const VLC_PLAYER_STATE_PLAYING: VlcPlayerState = VlcPlayerState::Playing;
pub const VLC_PLAYER_STATE_PAUSED: VlcPlayerState = VlcPlayerState::Paused;
pub const VLC_PLAYER_STATE_STOPPING: VlcPlayerState = VlcPlayerState::Stopping;

/// Error state of the player (`enum vlc_player_error`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerError {
    #[default]
    None,
    Generic,
}

pub type vlc_player_error = VlcPlayerError;
pub const VLC_PLAYER_ERROR_NONE: VlcPlayerError = VlcPlayerError::None;
pub const VLC_PLAYER_ERROR_GENERIC: VlcPlayerError = VlcPlayerError::Generic;

/// Seek speed type (`enum vlc_player_seek_speed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerSeekSpeed {
    /// Do a precise seek.
    #[default]
    Precise,
    /// Do a fast seek.
    Fast,
}

pub type vlc_player_seek_speed = VlcPlayerSeekSpeed;
pub const VLC_PLAYER_SEEK_PRECISE: VlcPlayerSeekSpeed = VlcPlayerSeekSpeed::Precise;
pub const VLC_PLAYER_SEEK_FAST: VlcPlayerSeekSpeed = VlcPlayerSeekSpeed::Fast;

/// Player seek/delay directive (`enum vlc_player_whence`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerWhence {
    /// Given absolute time/position.
    #[default]
    Absolute,
    /// Current position +/- the given time/position.
    Relative,
}

pub type vlc_player_whence = VlcPlayerWhence;
pub const VLC_PLAYER_WHENCE_ABSOLUTE: VlcPlayerWhence = VlcPlayerWhence::Absolute;
pub const VLC_PLAYER_WHENCE_RELATIVE: VlcPlayerWhence = VlcPlayerWhence::Relative;

/// Menu (VCD/DVD/BD) and viewpoint navigation actions (`enum vlc_player_nav`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerNav {
    /// Activate the navigation item selected.
    Activate,
    /// Select a navigation item above or move the viewpoint up.
    Up,
    /// Select a navigation item under or move the viewpoint down.
    Down,
    /// Select a navigation item on the left or move the viewpoint left.
    Left,
    /// Select a navigation item on the right or move the viewpoint right.
    Right,
    /// Activate the popup Menu (for BD).
    Popup,
    /// Activate disc Root Menu.
    Menu,
}

pub type vlc_player_nav = VlcPlayerNav;
pub const VLC_PLAYER_NAV_ACTIVATE: VlcPlayerNav = VlcPlayerNav::Activate;
pub const VLC_PLAYER_NAV_UP: VlcPlayerNav = VlcPlayerNav::Up;
pub const VLC_PLAYER_NAV_DOWN: VlcPlayerNav = VlcPlayerNav::Down;
pub const VLC_PLAYER_NAV_LEFT: VlcPlayerNav = VlcPlayerNav::Left;
pub const VLC_PLAYER_NAV_RIGHT: VlcPlayerNav = VlcPlayerNav::Right;
pub const VLC_PLAYER_NAV_POPUP: VlcPlayerNav = VlcPlayerNav::Popup;
pub const VLC_PLAYER_NAV_MENU: VlcPlayerNav = VlcPlayerNav::Menu;

/// A to B loop state (`enum vlc_player_abloop`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerAbLoop {
    #[default]
    None,
    A,
    B,
}

pub type vlc_player_abloop = VlcPlayerAbLoop;
pub const VLC_PLAYER_ABLOOP_NONE: VlcPlayerAbLoop = VlcPlayerAbLoop::None;
pub const VLC_PLAYER_ABLOOP_A: VlcPlayerAbLoop = VlcPlayerAbLoop::A;
pub const VLC_PLAYER_ABLOOP_B: VlcPlayerAbLoop = VlcPlayerAbLoop::B;

/// Reason why the current media is stopping (`enum vlc_player_media_stopping_reason`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerMediaStoppingReason {
    /// The media is stopping because of an error.
    Error,
    /// The media reached the end of stream.
    Eos,
    /// The media is stopping because of a user request.
    User,
}

pub type vlc_player_media_stopping_reason = VlcPlayerMediaStoppingReason;
pub const VLC_PLAYER_MEDIA_STOPPING_ERROR: VlcPlayerMediaStoppingReason =
    VlcPlayerMediaStoppingReason::Error;
pub const VLC_PLAYER_MEDIA_STOPPING_EOS: VlcPlayerMediaStoppingReason =
    VlcPlayerMediaStoppingReason::Eos;
pub const VLC_PLAYER_MEDIA_STOPPING_USER: VlcPlayerMediaStoppingReason =
    VlcPlayerMediaStoppingReason::User;

/// Restore playback position policy (`enum vlc_player_restore_playback_pos`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerRestorePlaybackPos {
    #[default]
    Never,
    Ask,
    Always,
}

pub type vlc_player_restore_playback_pos = VlcPlayerRestorePlaybackPos;
pub const VLC_PLAYER_RESTORE_PLAYBACK_POS_NEVER: VlcPlayerRestorePlaybackPos =
    VlcPlayerRestorePlaybackPos::Never;
pub const VLC_PLAYER_RESTORE_PLAYBACK_POS_ASK: VlcPlayerRestorePlaybackPos =
    VlcPlayerRestorePlaybackPos::Ask;
pub const VLC_PLAYER_RESTORE_PLAYBACK_POS_ALWAYS: VlcPlayerRestorePlaybackPos =
    VlcPlayerRestorePlaybackPos::Always;

/// Player track selection policy (`enum vlc_player_select_policy`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerSelectPolicy {
    /// Only one track per category is selected; disables all other tracks in the category.
    #[default]
    Exclusive,
    /// Select multiple tracks for one category (1 audio, up to 2 subtitles, multiple video).
    Simultaneous,
}

pub type vlc_player_select_policy = VlcPlayerSelectPolicy;
pub const VLC_PLAYER_SELECT_EXCLUSIVE: VlcPlayerSelectPolicy = VlcPlayerSelectPolicy::Exclusive;
pub const VLC_PLAYER_SELECT_SIMULTANEOUS: VlcPlayerSelectPolicy =
    VlcPlayerSelectPolicy::Simultaneous;

/// Player metadata measurement option (`enum vlc_player_metadata_option`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerMetadataOption {
    /// Momentary loudness measurement (very low CPU usage).
    LoudnessMomentary,
    /// All loudness measurements (high CPU usage).
    LoudnessFull,
}

pub type vlc_player_metadata_option = VlcPlayerMetadataOption;
pub const VLC_PLAYER_METADATA_LOUDNESS_MOMENTARY: VlcPlayerMetadataOption =
    VlcPlayerMetadataOption::LoudnessMomentary;
pub const VLC_PLAYER_METADATA_LOUDNESS_FULL: VlcPlayerMetadataOption =
    VlcPlayerMetadataOption::LoudnessFull;

/// Action of `on_vout_changed` callback (`enum vlc_player_vout_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerVoutAction {
    Started,
    Stopped,
}

pub type vlc_player_vout_action = VlcPlayerVoutAction;
pub const VLC_PLAYER_VOUT_STARTED: VlcPlayerVoutAction = VlcPlayerVoutAction::Started;
pub const VLC_PLAYER_VOUT_STOPPED: VlcPlayerVoutAction = VlcPlayerVoutAction::Stopped;

/// Action of `on_track_list_changed` and `on_program_list_changed` (`enum vlc_player_list_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerListAction {
    Added,
    Removed,
    Updated,
}

pub type vlc_player_list_action = VlcPlayerListAction;
pub const VLC_PLAYER_LIST_ADDED: VlcPlayerListAction = VlcPlayerListAction::Added;
pub const VLC_PLAYER_LIST_REMOVED: VlcPlayerListAction = VlcPlayerListAction::Removed;
pub const VLC_PLAYER_LIST_UPDATED: VlcPlayerListAction = VlcPlayerListAction::Updated;

/// Video output order (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    Primary,
    Secondary,
}

pub type vlc_vout_order = VlcVoutOrder;

// ============================================================================
// Self-Contained Supporting Media / ES / Output Types
// ============================================================================

/// Parent VLC object descriptor (`vlc_object_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcObject {
    pub name: String,
}

pub type vlc_object_t = VlcObject;

/// Elementary stream identifier (`vlc_es_id_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcEsId {
    pub id: u64,
    pub str_id: String,
    pub category: EsCategory,
}

impl VlcEsId {
    pub fn new(id: u64, str_id: impl Into<String>, category: EsCategory) -> Self {
        Self {
            id,
            str_id: str_id.into(),
            category,
        }
    }

    pub fn str_id(&self) -> &str {
        &self.str_id
    }

    pub fn category(&self) -> EsCategory {
        self.category
    }
}

pub type vlc_es_id_t = VlcEsId;

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub language: Option<String>,
    pub description: Option<String>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            bitrate: 0,
            language: None,
            description: None,
        }
    }
}

pub type es_format_t = EsFormat;

/// Media attachment (`input_attachment_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

pub type input_attachment_t = InputAttachment;

/// Input media item (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

pub type input_item_t = InputItem;

/// Tree node of media subitems (`input_item_node_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemNode {
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

pub type input_item_node_t = InputItemNode;

/// Playback statistics (`struct input_stats_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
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

pub type input_stats_t = InputStats;

/// 360/VR viewpoint orientation (`vlc_viewpoint_t`).
#[derive(Debug, Clone, Copy, PartialEq)]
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
            fov: 80.0,
        }
    }
}

pub type vlc_viewpoint_t = VlcViewpoint;

/// EBU R128 loudness measurements (`struct vlc_audio_loudness`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct VlcAudioLoudness {
    pub loudness_momentary: f64,
    pub loudness_shortterm: f64,
    pub loudness_integrated: f64,
    pub loudness_range: f64,
    pub truepeak: f64,
}

pub type vlc_audio_loudness = VlcAudioLoudness;

/// External renderer item (`vlc_renderer_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcRendererItem {
    pub name: String,
    pub type_name: String,
    pub icon_uri: Option<String>,
    pub flags: u32,
}

pub type vlc_renderer_item_t = VlcRendererItem;

/// Audio output state (`audio_output_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct AudioOutput {
    pub volume: f32,
    pub muted: bool,
    pub device: String,
    pub enabled_filters: Vec<String>,
}

impl Default for AudioOutput {
    fn default() -> Self {
        Self {
            volume: 1.0,
            muted: false,
            device: "default".to_owned(),
            enabled_filters: Vec::new(),
        }
    }
}

pub type audio_output_t = AudioOutput;

/// Video output state (`vout_thread_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoutThread {
    pub id: u64,
    pub order: VlcVoutOrder,
    pub fullscreen: bool,
    pub wallpaper_mode: bool,
    pub snapshots_taken: u64,
    pub osd_messages: Vec<String>,
}

impl Default for VoutThread {
    fn default() -> Self {
        Self {
            id: 1,
            order: VlcVoutOrder::Primary,
            fullscreen: false,
            wallpaper_mode: false,
            snapshots_taken: 0,
            osd_messages: Vec::new(),
        }
    }
}

pub type vout_thread_t = VoutThread;

// ============================================================================
// Player Domain Structures
// ============================================================================

/// Player chapter structure (`struct vlc_player_chapter`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerChapter {
    /// Chapter name.
    pub name: String,
    /// Position of this chapter.
    pub time: VlcTick,
}

pub type vlc_player_chapter = VlcPlayerChapter;

/// Player title structure (`struct vlc_player_title`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerTitle {
    /// Title name.
    pub name: String,
    /// Length of the title.
    pub length: VlcTick,
    /// Bit flag of `VLC_PLAYER_TITLE_MENU`, `VLC_PLAYER_TITLE_INTERACTIVE`, `VLC_PLAYER_TITLE_MAIN`.
    pub flags: u32,
    /// Chapters within this title.
    pub chapters: Vec<VlcPlayerChapter>,
}

impl VlcPlayerTitle {
    pub fn chapter_count(&self) -> usize {
        self.chapters.len()
    }
}

pub type vlc_player_title = VlcPlayerTitle;

/// Reference-counted list of `VlcPlayerTitle` (`vlc_player_title_list`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcPlayerTitleList {
    titles: Arc<Vec<VlcPlayerTitle>>,
}

impl VlcPlayerTitleList {
    pub fn new(titles: Vec<VlcPlayerTitle>) -> Self {
        Self {
            titles: Arc::new(titles),
        }
    }

    pub fn hold(&self) -> Self {
        Self {
            titles: Arc::clone(&self.titles),
        }
    }

    pub fn count(&self) -> usize {
        self.titles.len()
    }

    pub fn get_at(&self, idx: usize) -> Option<&VlcPlayerTitle> {
        self.titles.get(idx)
    }

    pub fn as_slice(&self) -> &[VlcPlayerTitle] {
        &self.titles
    }
}

pub type vlc_player_title_list = VlcPlayerTitleList;

/// Hold a title list (`vlc_player_title_list_Hold`).
pub fn vlc_player_title_list_Hold(titles: &VlcPlayerTitleList) -> VlcPlayerTitleList {
    titles.hold()
}

/// Release a title list (`vlc_player_title_list_Release`).
pub fn vlc_player_title_list_Release(_titles: VlcPlayerTitleList) {}

/// Get the number of titles in a list (`vlc_player_title_list_GetCount`).
pub fn vlc_player_title_list_GetCount(titles: &VlcPlayerTitleList) -> usize {
    titles.count()
}

/// Get the title at a given index (`vlc_player_title_list_GetAt`).
pub fn vlc_player_title_list_GetAt(
    titles: &VlcPlayerTitleList,
    idx: usize,
) -> Option<&VlcPlayerTitle> {
    titles.get_at(idx)
}

/// Player program structure (`struct vlc_player_program`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerProgram {
    /// ID used for `select_program()`.
    pub group_id: i32,
    /// Program name.
    pub name: String,
    /// True if the program is selected.
    pub selected: bool,
    /// True if the program is scrambled.
    pub scrambled: bool,
}

pub type vlc_player_program = VlcPlayerProgram;

/// Duplicate a program (`vlc_player_program_Dup`).
pub fn vlc_player_program_Dup(prgm: &VlcPlayerProgram) -> VlcPlayerProgram {
    prgm.clone()
}

/// Delete a duplicated program (`vlc_player_program_Delete`).
pub fn vlc_player_program_Delete(_prgm: VlcPlayerProgram) {}

/// Player track structure (`struct vlc_player_track`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerTrack {
    /// ID used for player actions such as `select_es_id()`.
    pub es_id: Arc<VlcEsId>,
    /// Track name.
    pub name: String,
    /// Elementary stream format.
    pub fmt: EsFormat,
    /// True if the track is selected.
    pub selected: bool,
}

pub type vlc_player_track = VlcPlayerTrack;

/// Duplicate a track (`vlc_player_track_Dup`).
pub fn vlc_player_track_Dup(track: &VlcPlayerTrack) -> VlcPlayerTrack {
    track.clone()
}

/// Delete a duplicated track (`vlc_player_track_Delete`).
pub fn vlc_player_track_Delete(_track: VlcPlayerTrack) {}

// ============================================================================
// Timer Point & SMPTE Timecode
// ============================================================================

/// Player timer point (`struct vlc_player_timer_point`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VlcPlayerTimerPoint {
    /// Position in `[0.0; 1.0]`.
    pub position: f64,
    /// Playback rate.
    pub rate: f64,
    /// Valid time `>= VLC_TICK_0` or `VLC_TICK_INVALID`.
    pub ts: VlcTick,
    /// Valid length `>= VLC_TICK_0` or `VLC_TICK_INVALID`.
    pub length: VlcTick,
    /// If true, `length` represents the seek range and `position` is within it.
    pub live: bool,
    /// System date of this record (`i64::MAX` means clock was paused).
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

pub type vlc_player_timer_point = VlcPlayerTimerPoint;

/// Player SMPTE timecode (`struct vlc_player_timer_smpte_timecode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlcPlayerTimerSmpteTimecode {
    /// Hours `[0; n]`.
    pub hours: u32,
    /// Minutes `[0; 59]`.
    pub minutes: u32,
    /// Seconds `[0; 59]`.
    pub seconds: u32,
    /// Frame number `[0; n]`.
    pub frames: u32,
    /// Maximum number of digits needed to display the frame number.
    pub frame_resolution: u32,
    /// True if the source is NTSC 29.97fps or 59.94fps DF.
    pub drop_frame: bool,
}

impl VlcPlayerTimerSmpteTimecode {
    /// Formats the SMPTE timecode as `HH:MM:SS:FF` (or `HH:MM:SS;FF` for drop-frame).
    pub fn format(&self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        let width = self.frame_resolution.max(2) as usize;
        format!(
            "{:02}:{:02}:{:02}{}{:0width$}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

pub type vlc_player_timer_smpte_timecode = VlcPlayerTimerSmpteTimecode;

/// Interpolate the last timer value to `system_now` (`vlc_player_timer_point_Interpolate`).
///
/// Returns `(interpolated_ts, interpolated_pos)` on success, or `Err(VlcError)` if
/// the point timestamp is invalid or the interpolated timestamp is before `VLC_TICK_0`.
pub fn vlc_player_timer_point_Interpolate(
    point: &VlcPlayerTimerPoint,
    system_now: VlcTick,
) -> VlcResult<(VlcTick, f64)> {
    if point.ts == VLC_TICK_INVALID {
        return Err(VlcError::InvalidArg("timer point has invalid ts".to_owned()));
    }
    if point.system_date == i64::MAX {
        return Ok((point.ts, point.position.clamp(0.0, 1.0)));
    }

    let elapsed_sys = system_now.saturating_sub(point.system_date);
    let media_delta = ((elapsed_sys as f64) * point.rate) as i64;
    let out_ts = point.ts.saturating_add(media_delta);
    if out_ts < VLC_TICK_0 {
        return Err(VlcError::Generic(
            "interpolated timestamp is before VLC_TICK_0".to_owned(),
        ));
    }

    let out_pos = if point.length != VLC_TICK_INVALID && point.length > 0 {
        (point.position + (media_delta as f64) / (point.length as f64)).clamp(0.0, 1.0)
    } else {
        point.position.clamp(0.0, 1.0)
    };

    Ok((out_ts, out_pos))
}

/// Get the absolute system date of the next interval (`vlc_player_timer_point_GetNextIntervalDate`).
pub fn vlc_player_timer_point_GetNextIntervalDate(
    point: &VlcPlayerTimerPoint,
    system_now: VlcTick,
    interpolated_ts: VlcTick,
    next_interval: VlcTick,
) -> VlcTick {
    if point.system_date == i64::MAX
        || point.rate <= 0.0
        || next_interval <= 0
        || interpolated_ts < VLC_TICK_0
    {
        return VLC_TICK_INVALID;
    }

    let media_ts = interpolated_ts - VLC_TICK_0;
    let rem_in_interval = media_ts.rem_euclid(next_interval);
    let media_delta = next_interval - rem_in_interval;
    let sys_delta = ((media_delta as f64) / point.rate).ceil() as VlcTick;
    system_now.saturating_add(sys_delta)
}

// ============================================================================
// Listener IDs & Callback Traits
// ============================================================================

macro_rules! define_listener_id {
    ($rust_name:ident, $c_name:ident) => {
        #[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
        pub struct $rust_name(pub u64);
        pub type $c_name = $rust_name;
    };
}

define_listener_id!(VlcPlayerListenerId, vlc_player_listener_id);
define_listener_id!(VlcPlayerMetadataListenerId, vlc_player_metadata_listener_id);
define_listener_id!(VlcPlayerAoutListenerId, vlc_player_aout_listener_id);
define_listener_id!(VlcPlayerVoutListenerId, vlc_player_vout_listener_id);
define_listener_id!(VlcPlayerTimerId, vlc_player_timer_id);

/// Metadata listener callbacks (`union vlc_player_metadata_cbs`).
pub trait VlcPlayerMetadataCallbacks: Send + Sync {
    fn on_momentary_loudness_changed(&self, _date: VlcTick, _momentary_loudness: f64) {}
    fn on_loudness_changed(&self, _date: VlcTick, _loudness: &VlcAudioLoudness) {}
}

/// Typed union mirror for `union vlc_player_metadata_cbs`.
pub enum VlcPlayerMetadataCbs {
    Momentary(Arc<dyn Fn(VlcTick, f64) + Send + Sync>),
    Full(Arc<dyn Fn(VlcTick, &VlcAudioLoudness) + Send + Sync>),
}

impl VlcPlayerMetadataCallbacks for VlcPlayerMetadataCbs {
    fn on_momentary_loudness_changed(&self, date: VlcTick, momentary_loudness: f64) {
        if let Self::Momentary(cb) = self {
            cb(date, momentary_loudness);
        }
    }

    fn on_loudness_changed(&self, date: VlcTick, loudness: &VlcAudioLoudness) {
        if let Self::Full(cb) = self {
            cb(date, loudness);
        }
    }
}

/// Audio output callbacks (`struct vlc_player_aout_cbs`).
pub trait VlcPlayerAoutCallbacks: Send + Sync {
    fn on_volume_changed(&self, _aout: &AudioOutput, _new_volume: f32) {}
    fn on_mute_changed(&self, _aout: &AudioOutput, _new_muted: bool) {}
    fn on_device_changed(&self, _aout: &AudioOutput, _device: &str) {}
}

/// Video output callbacks (`struct vlc_player_vout_cbs`).
pub trait VlcPlayerVoutCallbacks: Send + Sync {
    fn on_fullscreen_changed(&self, _vout: Option<&VoutThread>, _enabled: bool) {}
    fn on_wallpaper_mode_changed(&self, _vout: Option<&VoutThread>, _enabled: bool) {}
}

/// Main player event callbacks (`struct vlc_player_cbs`).
pub trait VlcPlayerCallbacks: Send + Sync {
    fn on_current_media_changed(&self, _player: &VlcPlayer, _new_media: Option<&InputItem>) {}
    fn on_state_changed(&self, _player: &VlcPlayer, _new_state: VlcPlayerState) {}
    fn on_error_changed(&self, _player: &VlcPlayer, _error: VlcPlayerError) {}
    fn on_buffering_changed(&self, _player: &VlcPlayer, _new_buffering: f32) {}
    fn on_rate_changed(&self, _player: &VlcPlayer, _new_rate: f32) {}
    fn on_capabilities_changed(&self, _player: &VlcPlayer, _old_caps: u32, _new_caps: u32) {}
    fn on_position_changed(&self, _player: &VlcPlayer, _new_time: VlcTick, _new_pos: f64) {}
    fn on_length_changed(&self, _player: &VlcPlayer, _new_length: VlcTick) {}
    fn on_track_list_changed(
        &self,
        _player: &VlcPlayer,
        _action: VlcPlayerListAction,
        _track: &VlcPlayerTrack,
    ) {
    }
    fn on_track_selection_changed(
        &self,
        _player: &VlcPlayer,
        _unselected_id: Option<&VlcEsId>,
        _selected_id: Option<&VlcEsId>,
    ) {
    }
    fn on_track_delay_changed(&self, _player: &VlcPlayer, _es_id: &VlcEsId, _delay: VlcTick) {}
    fn on_program_list_changed(
        &self,
        _player: &VlcPlayer,
        _action: VlcPlayerListAction,
        _prgm: &VlcPlayerProgram,
    ) {
    }
    fn on_program_selection_changed(
        &self,
        _player: &VlcPlayer,
        _unselected_id: i32,
        _selected_id: i32,
    ) {
    }
    fn on_titles_changed(&self, _player: &VlcPlayer, _titles: Option<&VlcPlayerTitleList>) {}
    fn on_title_selection_changed(
        &self,
        _player: &VlcPlayer,
        _new_title: &VlcPlayerTitle,
        _new_idx: usize,
    ) {
    }
    fn on_chapter_selection_changed(
        &self,
        _player: &VlcPlayer,
        _title: &VlcPlayerTitle,
        _title_idx: usize,
        _new_chapter: &VlcPlayerChapter,
        _new_chapter_idx: usize,
    ) {
    }
    fn on_teletext_menu_changed(&self, _player: &VlcPlayer, _has_teletext_menu: bool) {}
    fn on_teletext_enabled_changed(&self, _player: &VlcPlayer, _enabled: bool) {}
    fn on_teletext_page_changed(&self, _player: &VlcPlayer, _new_page: u32) {}
    fn on_teletext_transparency_changed(&self, _player: &VlcPlayer, _enabled: bool) {}
    fn on_category_delay_changed(
        &self,
        _player: &VlcPlayer,
        _cat: EsCategory,
        _new_delay: VlcTick,
    ) {
    }
    fn on_associated_subs_fps_changed(&self, _player: &VlcPlayer, _subs_fps: f32) {}
    fn on_renderer_changed(
        &self,
        _player: &VlcPlayer,
        _new_item: Option<&VlcRendererItem>,
    ) {
    }
    fn on_recording_changed(&self, _player: &VlcPlayer, _recording: bool) {}
    fn on_signal_changed(&self, _player: &VlcPlayer, _quality: f32, _strength: f32) {}
    fn on_statistics_changed(&self, _player: &VlcPlayer, _stats: &InputStats) {}
    fn on_atobloop_changed(
        &self,
        _player: &VlcPlayer,
        _new_state: VlcPlayerAbLoop,
        _time: VlcTick,
        _pos: f64,
    ) {
    }
    fn on_media_meta_changed(&self, _player: &VlcPlayer, _media: &InputItem) {}
    fn on_media_epg_changed(&self, _player: &VlcPlayer, _media: &InputItem) {}
    fn on_media_subitems_changed(&self, _player: &VlcPlayer, _media: &InputItem, _subitems: &InputItemNode) {}
    fn on_media_attachments_added(
        &self,
        _player: &VlcPlayer,
        _media: &InputItem,
        _attachments: &[InputAttachment],
    ) {
    }
    fn on_vout_changed(
        &self,
        _player: &VlcPlayer,
        _action: VlcPlayerVoutAction,
        _vout: &VoutThread,
        _order: VlcVoutOrder,
        _es_id: Option<&VlcEsId>,
    ) {
    }
    fn on_cork_changed(&self, _player: &VlcPlayer, _cork_count: u32) {}
    fn on_playback_restore_queried(&self, _player: &VlcPlayer) {}
    fn on_stopping_current_media(
        &self,
        _player: &VlcPlayer,
        _current_media: &InputItem,
        _stopping_reason: VlcPlayerMediaStoppingReason,
    ) {
    }
    fn on_next_frame_status(&self, _player: &VlcPlayer, _status: i32) {}
    fn on_prev_frame_status(&self, _player: &VlcPlayer, _status: i32) {}
}

/// Player timer callbacks (`struct vlc_player_timer_cbs`).
pub trait VlcPlayerTimerCallbacks: Send + Sync {
    fn on_update(&self, value: &VlcPlayerTimerPoint);
    fn on_paused(&self, _system_date: VlcTick) {}
    fn on_seek(&self, _value: Option<&VlcPlayerTimerPoint>) {}
}

/// Player SMPTE timer callbacks (`struct vlc_player_timer_smpte_cbs`).
pub trait VlcPlayerTimerSmpteCallbacks: Send + Sync {
    fn on_update(&self, tc: &VlcPlayerTimerSmpteTimecode);
    fn on_paused(&self, _system_date: VlcTick) {}
    fn on_seek(&self, _value: Option<&VlcPlayerTimerPoint>) {}
}

// ============================================================================
// Player Core State & Engine (`vlc_player_t`)
// ============================================================================

#[derive(Debug, Default)]
struct PlayerLockState {
    owner: Option<ThreadId>,
    depth: usize,
}

struct RegisteredTimer {
    id: u64,
    min_period: VlcTick,
    last_update_date: VlcTick,
    cbs: Arc<dyn VlcPlayerTimerCallbacks>,
}

struct RegisteredSmpteTimer {
    id: u64,
    cbs: Arc<dyn VlcPlayerTimerSmpteCallbacks>,
}

struct RegisteredMetadataListener {
    id: u64,
    option: VlcPlayerMetadataOption,
    cbs: Arc<dyn VlcPlayerMetadataCallbacks>,
}

struct PlayerInner {
    parent: Option<VlcObject>,
    lock_type: VlcPlayerLockType,

    start_paused: bool,
    play_and_pause: bool,
    repeat_count: u32,
    remaining_repeats: u32,
    pause_on_cork: bool,
    cork_count: u32,

    state: VlcPlayerState,
    error: VlcPlayerError,
    capabilities: u32,
    rate: f32,

    current_media: Option<Arc<InputItem>>,
    next_media: Option<Arc<InputItem>>,

    length: VlcTick,
    time: VlcTick,
    position: f64,
    pending_seek_time: Option<VlcTick>,
    pending_seek_pos: Option<f64>,

    abloop_state: VlcPlayerAbLoop,
    abloop_a_time: VlcTick,
    abloop_a_pos: f64,
    abloop_b_time: VlcTick,
    abloop_b_pos: f64,

    viewpoint: VlcViewpoint,
    recording: bool,
    recording_dir: Option<String>,
    associated_medias: Vec<(EsCategory, String)>,

    signal_valid: bool,
    signal_quality: f32,
    signal_strength: f32,
    stats: InputStats,

    titles: Option<VlcPlayerTitleList>,
    selected_title_idx: Option<usize>,
    selected_chapter_idx: Option<usize>,

    programs: Vec<VlcPlayerProgram>,

    tracks: Vec<VlcPlayerTrack>,
    track_delays: HashMap<u64, VlcTick>,
    category_delays: HashMap<EsCategory, VlcTick>,
    category_enabled: HashMap<EsCategory, bool>,
    category_languages: HashMap<EsCategory, String>,
    preferred_track_str_ids: HashMap<EsCategory, String>,
    subtitle_text_scale: u32,
    associated_subs_fps: f32,

    has_teletext_menu: bool,
    teletext_enabled: bool,
    teletext_page: u32,
    teletext_transparent: bool,

    renderer: Option<Arc<VlcRendererItem>>,

    aout: Option<AudioOutput>,
    vouts: Vec<VoutThread>,
    vout_fullscreen: bool,
    vout_wallpaper_mode: bool,

    listeners: Vec<(u64, Arc<dyn VlcPlayerCallbacks>)>,
    metadata_listeners: Vec<RegisteredMetadataListener>,
    aout_listeners: Vec<(u64, Arc<dyn VlcPlayerAoutCallbacks>)>,
    vout_listeners: Vec<(u64, Arc<dyn VlcPlayerVoutCallbacks>)>,
    timers: Vec<RegisteredTimer>,
    smpte_timers: Vec<RegisteredSmpteTimer>,
}

impl PlayerInner {
    fn new(parent: Option<VlcObject>, lock_type: VlcPlayerLockType) -> Self {
        let mut category_enabled = HashMap::new();
        category_enabled.insert(EsCategory::Video, true);
        category_enabled.insert(EsCategory::Audio, true);
        category_enabled.insert(EsCategory::Spu, true);

        let mut category_delays = HashMap::new();
        category_delays.insert(EsCategory::Audio, 0);
        category_delays.insert(EsCategory::Spu, 0);

        Self {
            parent,
            lock_type,
            start_paused: false,
            play_and_pause: false,
            repeat_count: 0,
            remaining_repeats: 0,
            pause_on_cork: false,
            cork_count: 0,
            state: VlcPlayerState::Stopped,
            error: VlcPlayerError::None,
            capabilities: VLC_PLAYER_CAP_SEEK | VLC_PLAYER_CAP_PAUSE | VLC_PLAYER_CAP_CHANGE_RATE,
            rate: 1.0,
            current_media: None,
            next_media: None,
            length: VLC_TICK_INVALID,
            time: VLC_TICK_INVALID,
            position: -1.0,
            pending_seek_time: None,
            pending_seek_pos: None,
            abloop_state: VlcPlayerAbLoop::None,
            abloop_a_time: VLC_TICK_INVALID,
            abloop_a_pos: -1.0,
            abloop_b_time: VLC_TICK_INVALID,
            abloop_b_pos: -1.0,
            viewpoint: VlcViewpoint::default(),
            recording: false,
            recording_dir: None,
            associated_medias: Vec::new(),
            signal_valid: false,
            signal_quality: 0.0,
            signal_strength: 0.0,
            stats: InputStats::default(),
            titles: None,
            selected_title_idx: None,
            selected_chapter_idx: None,
            programs: Vec::new(),
            tracks: Vec::new(),
            track_delays: HashMap::new(),
            category_delays,
            category_enabled,
            category_languages: HashMap::new(),
            preferred_track_str_ids: HashMap::new(),
            subtitle_text_scale: VLC_PLAYER_SUBTITLE_TEXT_SCALE_DEFAULT,
            associated_subs_fps: 0.0,
            has_teletext_menu: false,
            teletext_enabled: false,
            teletext_page: 100,
            teletext_transparent: false,
            renderer: None,
            aout: Some(AudioOutput::default()),
            vouts: vec![VoutThread::default()],
            vout_fullscreen: false,
            vout_wallpaper_mode: false,
            listeners: Vec::new(),
            metadata_listeners: Vec::new(),
            aout_listeners: Vec::new(),
            vout_listeners: Vec::new(),
            timers: Vec::new(),
            smpte_timers: Vec::new(),
        }
    }

    fn snapshot_listeners(&self) -> Vec<Arc<dyn VlcPlayerCallbacks>> {
        self.listeners.iter().map(|(_, cb)| Arc::clone(cb)).collect()
    }

    fn snapshot_aout_listeners(&self) -> Vec<Arc<dyn VlcPlayerAoutCallbacks>> {
        self.aout_listeners
            .iter()
            .map(|(_, cb)| Arc::clone(cb))
            .collect()
    }

    fn snapshot_vout_listeners(&self) -> Vec<Arc<dyn VlcPlayerVoutCallbacks>> {
        self.vout_listeners
            .iter()
            .map(|(_, cb)| Arc::clone(cb))
            .collect()
    }
}

/// VLC player instance (`vlc_player_t`).
pub struct VlcPlayer {
    user_lock: Mutex<PlayerLockState>,
    user_lock_cv: Condvar,
    inner: Mutex<PlayerInner>,
    next_listener_id: AtomicU64,
}

pub type vlc_player_t = VlcPlayer;

impl VlcPlayer {
    /// Create a new player instance (`vlc_player_New`).
    pub fn new(parent: Option<VlcObject>, lock_type: VlcPlayerLockType) -> Arc<Self> {
        Arc::new(Self {
            user_lock: Mutex::new(PlayerLockState::default()),
            user_lock_cv: Condvar::new(),
            inner: Mutex::new(PlayerInner::new(parent, lock_type)),
            next_listener_id: AtomicU64::new(1),
        })
    }

    /// Lock the player (`vlc_player_Lock`).
    pub fn lock(&self) {
        let me = thread::current().id();
        let lock_type = self.inner.lock().map(|g| g.lock_type).unwrap_or_default();
        let mut guard = self
            .user_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        loop {
            match guard.owner {
                None => {
                    guard.owner = Some(me);
                    guard.depth = 1;
                    return;
                }
                Some(owner) if owner == me && lock_type == VlcPlayerLockType::Reentrant => {
                    guard.depth += 1;
                    return;
                }
                Some(_) => {
                    guard = self
                        .user_lock_cv
                        .wait(guard)
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                }
            }
        }
    }

    /// Unlock the player (`vlc_player_Unlock`).
    pub fn unlock(&self) {
        let me = thread::current().id();
        let mut guard = self
            .user_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.owner == Some(me) && guard.depth > 0 {
            guard.depth -= 1;
            if guard.depth == 0 {
                guard.owner = None;
                self.user_lock_cv.notify_one();
            }
        }
    }

    /// Wait on an external condition variable while temporarily releasing the player lock
    /// (`vlc_player_CondWait`).
    pub fn cond_wait<'a, T>(
        &self,
        cond: &Condvar,
        guard: std::sync::MutexGuard<'a, T>,
    ) -> std::sync::MutexGuard<'a, T> {
        self.unlock();
        let new_guard = cond
            .wait(guard)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.lock();
        new_guard
    }

    pub fn parent(&self) -> Option<VlcObject> {
        self.inner.lock().ok().and_then(|g| g.parent.clone())
    }

    /// Ask to start in a paused state (`vlc_player_SetStartPaused`).
    pub fn set_start_paused(&self, start_paused: bool) {
        if let Ok(mut g) = self.inner.lock() {
            g.start_paused = start_paused;
        }
    }

    /// Pause when reaching EOF (`vlc_player_SetPlayAndPause`).
    pub fn set_play_and_pause(&self, play_and_pause: bool) {
        if let Ok(mut g) = self.inner.lock() {
            g.play_and_pause = play_and_pause;
        }
    }

    /// Repeat playback when reaching EOF (`vlc_player_SetRepeatCount`).
    pub fn set_repeat_count(&self, repeat_count: u32) {
        if let Ok(mut g) = self.inner.lock() {
            g.repeat_count = repeat_count;
            g.remaining_repeats = repeat_count;
        }
    }

    /// Enable or disable automatic pause/resume on cork events (`vlc_player_SetPauseOnCork`).
    pub fn set_pause_on_cork(&self, enabled: bool) {
        if let Ok(mut g) = self.inner.lock() {
            g.pause_on_cork = enabled;
        }
    }

    // ------------------------------------------------------------------------
    // Media & Playback Control
    // ------------------------------------------------------------------------

    /// Set the current media (`vlc_player_SetCurrentMedia`).
    pub fn set_current_media(&self, media: Option<InputItem>) -> VlcResult<()> {
        let new_arc = media.map(Arc::new);
        let listeners;
        let old_state;
        let stopping_media;

        {
            let mut g = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
            old_state = g.state;
            stopping_media = g.current_media.clone();

            g.next_media = None;
            g.error = VlcPlayerError::None;
            g.abloop_state = VlcPlayerAbLoop::None;
            g.abloop_a_time = VLC_TICK_INVALID;
            g.abloop_a_pos = -1.0;
            g.abloop_b_time = VLC_TICK_INVALID;
            g.abloop_b_pos = -1.0;
            g.pending_seek_time = None;
            g.pending_seek_pos = None;

            if old_state != VlcPlayerState::Stopped {
                g.state = VlcPlayerState::Stopping;
            }
            g.current_media = new_arc.clone();
            g.length = new_arc
                .as_ref()
                .map(|m| m.duration)
                .unwrap_or(VLC_TICK_INVALID);
            g.time = VLC_TICK_INVALID;
            g.position = -1.0;
            if old_state != VlcPlayerState::Stopped {
                g.state = VlcPlayerState::Stopped;
            }
            listeners = g.snapshot_listeners();
        }

        if old_state != VlcPlayerState::Stopped {
            if let Some(prev) = stopping_media.as_deref() {
                for cb in &listeners {
                    cb.on_stopping_current_media(self, prev, VlcPlayerMediaStoppingReason::User);
                }
            }
            for cb in &listeners {
                cb.on_state_changed(self, VlcPlayerState::Stopping);
                cb.on_state_changed(self, VlcPlayerState::Stopped);
            }
        }

        for cb in &listeners {
            cb.on_current_media_changed(self, new_arc.as_deref());
        }
        Ok(())
    }

    /// Set the next media (`vlc_player_SetNextMedia`).
    pub fn set_next_media(&self, media: Option<InputItem>) {
        if let Ok(mut g) = self.inner.lock() {
            g.next_media = media.map(Arc::new);
        }
    }

    /// Get the current media (`vlc_player_GetCurrentMedia` / `vlc_player_HoldCurrentMedia`).
    pub fn get_current_media(&self) -> Option<Arc<InputItem>> {
        self.inner.lock().ok().and_then(|g| g.current_media.clone())
    }

    /// Get the next media (`vlc_player_GetNextMedia`).
    pub fn get_next_media(&self) -> Option<Arc<InputItem>> {
        self.inner.lock().ok().and_then(|g| g.next_media.clone())
    }

    /// Start playback of the current (or queued next) media (`vlc_player_Start`).
    pub fn start(&self) -> VlcResult<()> {
        let listeners;
        let promoted_media;
        let target_state;
        let initial_time;
        let initial_pos;

        {
            let mut g = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
            if g.current_media.is_none() {
                if let Some(next) = g.next_media.take() {
                    g.current_media = Some(next.clone());
                    g.length = next.duration;
                    promoted_media = Some(next);
                } else {
                    return Err(VlcError::NoObj);
                }
            } else {
                promoted_media = None;
            }

            if g.state != VlcPlayerState::Stopped {
                return Err(VlcError::Generic("player is not stopped".to_owned()));
            }

            g.error = VlcPlayerError::None;
            g.remaining_repeats = g.repeat_count;
            g.state = VlcPlayerState::Started;
            target_state = if g.start_paused {
                VlcPlayerState::Paused
            } else {
                VlcPlayerState::Playing
            };
            g.state = target_state;

            if let Some(t) = g.pending_seek_time.take() {
                g.time = t;
                if g.length > 0 && t >= VLC_TICK_0 {
                    g.position = ((t - VLC_TICK_0) as f64 / g.length as f64).clamp(0.0, 1.0);
                }
            } else if let Some(p) = g.pending_seek_pos.take() {
                g.position = p.clamp(0.0, 1.0);
                if g.length > 0 {
                    g.time = VLC_TICK_0 + (g.position * g.length as f64) as VlcTick;
                }
            } else {
                g.time = VLC_TICK_0;
                g.position = 0.0;
            }

            initial_time = g.time;
            initial_pos = g.position;
            listeners = g.snapshot_listeners();
        }

        if let Some(media) = promoted_media.as_deref() {
            for cb in &listeners {
                cb.on_current_media_changed(self, Some(media));
            }
        }

        for cb in &listeners {
            cb.on_state_changed(self, VlcPlayerState::Started);
            cb.on_buffering_changed(self, 0.0);
            cb.on_buffering_changed(self, 1.0);
            cb.on_state_changed(self, target_state);
            cb.on_position_changed(self, initial_time, initial_pos);
        }
        Ok(())
    }

    /// Stop playback of the current media (`vlc_player_Stop`).
    pub fn stop(&self) -> VlcResult<()> {
        let listeners;
        let current_media;

        {
            let mut g = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
            if g.state == VlcPlayerState::Stopped || g.state == VlcPlayerState::Stopping {
                return Err(VlcError::Generic("player already stopped or stopping".to_owned()));
            }
            current_media = g.current_media.clone();
            g.state = VlcPlayerState::Stopping;
            listeners = g.snapshot_listeners();
        }

        if let Some(media) = current_media.as_deref() {
            for cb in &listeners {
                cb.on_stopping_current_media(self, media, VlcPlayerMediaStoppingReason::User);
            }
        }
        for cb in &listeners {
            cb.on_state_changed(self, VlcPlayerState::Stopping);
        }

        {
            let mut g = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
            g.state = VlcPlayerState::Stopped;
            g.time = VLC_TICK_INVALID;
            g.position = -1.0;
        }
        for cb in &listeners {
            cb.on_state_changed(self, VlcPlayerState::Stopped);
        }
        Ok(())
    }

    /// Complete an internal end-of-stream transition (handles `repeat_count`, `play_and_pause`,
    /// and gapless `next_media` transition).
    pub fn notify_eos(&self) {
        let listeners;
        let mut next_media_promoted = None;
        let mut stopping_media = None;
        let mut next_state = None;

        let mut repeat_hit = false;

        {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if g.state != VlcPlayerState::Playing && g.state != VlcPlayerState::Started {
                return;
            }
            if g.remaining_repeats > 0 {
                g.remaining_repeats -= 1;
                g.time = VLC_TICK_0;
                g.position = 0.0;
                repeat_hit = true;
                listeners = g.snapshot_listeners();
            } else if g.play_and_pause {
                g.state = VlcPlayerState::Paused;
                next_state = Some(VlcPlayerState::Paused);
                listeners = g.snapshot_listeners();
            } else if let Some(next) = g.next_media.take() {
                // Gapless transition: stay in Playing state, emit stopping + media changed.
                stopping_media = g.current_media.clone();
                g.current_media = Some(next.clone());
                g.length = next.duration;
                g.time = VLC_TICK_0;
                g.position = 0.0;
                next_media_promoted = Some(next);
                listeners = g.snapshot_listeners();
            } else {
                stopping_media = g.current_media.clone();
                g.state = VlcPlayerState::Stopped;
                g.time = VLC_TICK_INVALID;
                g.position = -1.0;
                next_state = Some(VlcPlayerState::Stopped);
                listeners = g.snapshot_listeners();
            }
        }

        if repeat_hit {
            for cb in &listeners {
                cb.on_position_changed(self, VLC_TICK_0, 0.0);
            }
            return;
        }

        if let Some(prev) = stopping_media.as_deref() {
            for cb in &listeners {
                cb.on_stopping_current_media(self, prev, VlcPlayerMediaStoppingReason::Eos);
            }
        }
        if let Some(next) = next_media_promoted.as_deref() {
            for cb in &listeners {
                cb.on_current_media_changed(self, Some(next));
            }
            return;
        }
        if let Some(state) = next_state {
            if state == VlcPlayerState::Stopped {
                for cb in &listeners {
                    cb.on_state_changed(self, VlcPlayerState::Stopping);
                    cb.on_state_changed(self, VlcPlayerState::Stopped);
                }
            } else {
                for cb in &listeners {
                    cb.on_state_changed(self, state);
                }
            }
        }
    }

    /// Pause playback (`vlc_player_Pause`).
    pub fn pause(&self) {
        let listeners;
        {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if (g.capabilities & VLC_PLAYER_CAP_PAUSE) == 0 {
                return;
            }
            if g.state != VlcPlayerState::Playing && g.state != VlcPlayerState::Started {
                return;
            }
            g.state = VlcPlayerState::Paused;
            listeners = g.snapshot_listeners();
        }
        for cb in &listeners {
            cb.on_state_changed(self, VlcPlayerState::Paused);
        }
    }

    /// Resume playback from pause (`vlc_player_Resume`).
    pub fn resume(&self) {
        let listeners;
        {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if g.state != VlcPlayerState::Paused {
                return;
            }
            g.state = VlcPlayerState::Playing;
            listeners = g.snapshot_listeners();
        }
        for cb in &listeners {
            cb.on_state_changed(self, VlcPlayerState::Playing);
        }
    }

    /// Pause and step to the next video frame (`vlc_player_NextVideoFrame`).
    pub fn next_video_frame(&self) {
        let (listeners, status, became_paused) = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if !matches!(
                g.state,
                VlcPlayerState::Playing | VlcPlayerState::Paused | VlcPlayerState::Started
            ) {
                (g.snapshot_listeners(), -22, false) // -EINVAL
            } else if (g.capabilities & VLC_PLAYER_CAP_PAUSE) == 0 {
                (g.snapshot_listeners(), -95, false) // -ENOTSUP
            } else if g.state != VlcPlayerState::Paused {
                g.state = VlcPlayerState::Paused;
                (g.snapshot_listeners(), -11, true) // -EAGAIN on first call (pausing)
            } else {
                (g.snapshot_listeners(), 0, false)
            }
        };

        if became_paused {
            for cb in &listeners {
                cb.on_state_changed(self, VlcPlayerState::Paused);
            }
        }
        for cb in &listeners {
            cb.on_next_frame_status(self, status);
        }
    }

    /// Pause and step to the previous video frame (`vlc_player_PreviousVideoFrame`).
    pub fn previous_video_frame(&self) {
        let (listeners, status, became_paused) = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if !matches!(
                g.state,
                VlcPlayerState::Playing | VlcPlayerState::Paused | VlcPlayerState::Started
            ) {
                (g.snapshot_listeners(), -22, false) // -EINVAL
            } else if (g.capabilities & (VLC_PLAYER_CAP_PAUSE | VLC_PLAYER_CAP_SEEK))
                != (VLC_PLAYER_CAP_PAUSE | VLC_PLAYER_CAP_SEEK)
            {
                (g.snapshot_listeners(), -95, false) // -ENOTSUP
            } else if g.state != VlcPlayerState::Paused {
                g.state = VlcPlayerState::Paused;
                (g.snapshot_listeners(), -11, true) // -EAGAIN on first call
            } else if g.time <= VLC_TICK_0 {
                (g.snapshot_listeners(), -34, false) // -ERANGE
            } else {
                (g.snapshot_listeners(), 0, false)
            }
        };

        if became_paused {
            for cb in &listeners {
                cb.on_state_changed(self, VlcPlayerState::Paused);
            }
        }
        for cb in &listeners {
            cb.on_prev_frame_status(self, status);
        }
    }

    /// Get the state of the player (`vlc_player_GetState`).
    pub fn get_state(&self) -> VlcPlayerState {
        self.inner.lock().map(|g| g.state).unwrap_or_default()
    }

    /// Get the error state of the player (`vlc_player_GetError`).
    pub fn get_error(&self) -> VlcPlayerError {
        self.inner.lock().map(|g| g.error).unwrap_or_default()
    }

    /// Set an error state (e.g. decoder/input failure) and transition to stopped.
    pub fn report_error(&self) {
        let (listeners, media, was_started) = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            g.error = VlcPlayerError::Generic;
            let was_started = g.state != VlcPlayerState::Stopped;
            let media = g.current_media.clone();
            g.state = VlcPlayerState::Stopped;
            (g.snapshot_listeners(), media, was_started)
        };
        for cb in &listeners {
            cb.on_error_changed(self, VlcPlayerError::Generic);
        }
        if was_started {
            if let Some(m) = media.as_deref() {
                for cb in &listeners {
                    cb.on_stopping_current_media(self, m, VlcPlayerMediaStoppingReason::Error);
                }
            }
            for cb in &listeners {
                cb.on_state_changed(self, VlcPlayerState::Stopping);
                cb.on_state_changed(self, VlcPlayerState::Stopped);
            }
        }
    }

    /// Get player capabilities (`vlc_player_GetCapabilities`).
    pub fn get_capabilities(&self) -> u32 {
        self.inner.lock().map(|g| g.capabilities).unwrap_or(0)
    }

    /// Update player capabilities and notify listeners.
    pub fn set_capabilities(&self, new_caps: u32) {
        let (listeners, old_caps) = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let old_caps = g.capabilities;
            if old_caps == new_caps {
                return;
            }
            g.capabilities = new_caps;
            (g.snapshot_listeners(), old_caps)
        };
        for cb in &listeners {
            cb.on_capabilities_changed(self, old_caps, new_caps);
        }
    }

    /// Get the playback rate (`vlc_player_GetRate`).
    pub fn get_rate(&self) -> f32 {
        self.inner.lock().map(|g| g.rate).unwrap_or(1.0)
    }

    /// Change the playback rate (`vlc_player_ChangeRate`).
    pub fn change_rate(&self, rate: f32) {
        if !rate.is_finite() || rate <= 0.0 {
            return;
        }
        let clamped = rate.clamp(0.03125, 64.0);
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if (g.capabilities & VLC_PLAYER_CAP_CHANGE_RATE) == 0 {
                return;
            }
            if (g.rate - clamped).abs() < f32::EPSILON {
                return;
            }
            g.rate = clamped;
            g.snapshot_listeners()
        };
        for cb in &listeners {
            cb.on_rate_changed(self, clamped);
        }
    }

    /// Increment playback rate (`vlc_player_IncrementRate`).
    pub fn increment_rate(&self) {
        const STEPS: [f32; 13] = [
            0.03, 0.06, 0.125, 0.25, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 8.0, 16.0, 32.0,
        ];
        let cur = self.get_rate();
        let next = STEPS
            .iter()
            .copied()
            .find(|&s| s > cur + 1e-4)
            .unwrap_or(64.0);
        self.change_rate(next);
    }

    /// Decrement playback rate (`vlc_player_DecrementRate`).
    pub fn decrement_rate(&self) {
        const STEPS: [f32; 13] = [
            0.03, 0.06, 0.125, 0.25, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 8.0, 16.0, 32.0,
        ];
        let cur = self.get_rate();
        let prev = STEPS
            .iter()
            .rev()
            .copied()
            .find(|&s| s < cur - 1e-4)
            .unwrap_or(0.03125);
        self.change_rate(prev);
    }

    /// Get the length of the current media (`vlc_player_GetLength`).
    pub fn get_length(&self) -> VlcTick {
        self.inner
            .lock()
            .map(|g| g.length)
            .unwrap_or(VLC_TICK_INVALID)
    }

    /// Update the length of the current media and notify listeners.
    pub fn set_length(&self, new_length: VlcTick) {
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            g.length = new_length;
            g.snapshot_listeners()
        };
        for cb in &listeners {
            cb.on_length_changed(self, new_length);
        }
    }

    /// Get the time of the current media (`vlc_player_GetTime`).
    pub fn get_time(&self) -> VlcTick {
        self.inner
            .lock()
            .map(|g| g.time)
            .unwrap_or(VLC_TICK_INVALID)
    }

    /// Get the position of the current media (`vlc_player_GetPosition`).
    pub fn get_position(&self) -> f64 {
        self.inner.lock().map(|g| g.position).unwrap_or(-1.0)
    }

    /// Seek the current media by position (`vlc_player_SeekByPos`).
    pub fn seek_by_pos(
        &self,
        position: f64,
        _speed: VlcPlayerSeekSpeed,
        whence: VlcPlayerWhence,
    ) {
        if !position.is_finite() {
            return;
        }
        let (listeners, new_time, new_pos, started) = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if g.state == VlcPlayerState::Stopped {
                let target = match whence {
                    VlcPlayerWhence::Absolute => position.clamp(0.0, 1.0),
                    VlcPlayerWhence::Relative => {
                        (g.pending_seek_pos.unwrap_or(0.0) + position).clamp(0.0, 1.0)
                    }
                };
                g.pending_seek_pos = Some(target);
                g.pending_seek_time = None;
                return;
            }
            if (g.capabilities & VLC_PLAYER_CAP_SEEK) == 0 {
                return;
            }
            let base = if g.position >= 0.0 { g.position } else { 0.0 };
            let target = match whence {
                VlcPlayerWhence::Absolute => position.clamp(0.0, 1.0),
                VlcPlayerWhence::Relative => (base + position).clamp(0.0, 1.0),
            };
            g.position = target;
            if g.length != VLC_TICK_INVALID && g.length > 0 {
                g.time = VLC_TICK_0 + (target * g.length as f64) as VlcTick;
            }
            (g.snapshot_listeners(), g.time, g.position, true)
        };

        if started {
            for cb in &listeners {
                cb.on_position_changed(self, new_time, new_pos);
            }
        }
    }

    /// Seek the current media by time (`vlc_player_SeekByTime`).
    pub fn seek_by_time(
        &self,
        time: VlcTick,
        _speed: VlcPlayerSeekSpeed,
        whence: VlcPlayerWhence,
    ) {
        let (listeners, new_time, new_pos, started) = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if g.state == VlcPlayerState::Stopped {
                let target = match whence {
                    VlcPlayerWhence::Absolute => time.max(VLC_TICK_0),
                    VlcPlayerWhence::Relative => g
                        .pending_seek_time
                        .unwrap_or(VLC_TICK_0)
                        .saturating_add(time)
                        .max(VLC_TICK_0),
                };
                g.pending_seek_time = Some(target);
                g.pending_seek_pos = None;
                return;
            }
            if (g.capabilities & VLC_PLAYER_CAP_SEEK) == 0
                || g.length == VLC_TICK_INVALID
                || g.length <= 0
            {
                return;
            }
            let max_time = VLC_TICK_0.saturating_add(g.length);
            let base = if g.time >= VLC_TICK_0 {
                g.time
            } else {
                VLC_TICK_0
            };
            let target = match whence {
                VlcPlayerWhence::Absolute => time.clamp(VLC_TICK_0, max_time),
                VlcPlayerWhence::Relative => base.saturating_add(time).clamp(VLC_TICK_0, max_time),
            };
            g.time = target;
            g.position = ((target - VLC_TICK_0) as f64 / g.length as f64).clamp(0.0, 1.0);
            (g.snapshot_listeners(), g.time, g.position, true)
        };

        if started {
            for cb in &listeners {
                cb.on_position_changed(self, new_time, new_pos);
            }
        }
    }

    /// Display the player position on the vout OSD (`vlc_player_DisplayPosition`).
    pub fn display_position(&self) {
        let text = {
            let g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if g.time != VLC_TICK_INVALID && g.time >= VLC_TICK_0 {
                let secs = sec_from_vlc_tick(g.time - VLC_TICK_0);
                format!("{:02}:{:02}:{:02}", secs / 3600, (secs / 60) % 60, secs % 60)
            } else if g.position >= 0.0 {
                format!("{:.1}%", g.position * 100.0)
            } else {
                return;
            }
        };
        self.osd_message(&text);
    }

    // ------------------------------------------------------------------------
    // A to B Loop
    // ------------------------------------------------------------------------

    /// Set A or B cursor of the A-to-B loop from current playback time/pos
    /// (`vlc_player_SetAtoBLoop`).
    pub fn set_atob_loop(&self, abloop: VlcPlayerAbLoop) -> VlcResult<()> {
        let (listeners, state, time, pos) = {
            let mut g = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
            match abloop {
                VlcPlayerAbLoop::None => {
                    g.abloop_state = VlcPlayerAbLoop::None;
                    g.abloop_a_time = VLC_TICK_INVALID;
                    g.abloop_a_pos = -1.0;
                    g.abloop_b_time = VLC_TICK_INVALID;
                    g.abloop_b_pos = -1.0;
                    (g.snapshot_listeners(), VlcPlayerAbLoop::None, VLC_TICK_INVALID, -1.0)
                }
                VlcPlayerAbLoop::A => {
                    if g.state == VlcPlayerState::Stopped || g.position < 0.0 {
                        return Err(VlcError::InvalidArg("cannot set A without active playback".to_owned()));
                    }
                    g.abloop_state = VlcPlayerAbLoop::A;
                    g.abloop_a_time = g.time;
                    g.abloop_a_pos = g.position;
                    g.abloop_b_time = VLC_TICK_INVALID;
                    g.abloop_b_pos = -1.0;
                    (g.snapshot_listeners(), VlcPlayerAbLoop::A, g.abloop_a_time, g.abloop_a_pos)
                }
                VlcPlayerAbLoop::B => {
                    if g.abloop_state != VlcPlayerAbLoop::A {
                        return Err(VlcError::InvalidArg("A cursor must be set before B".to_owned()));
                    }
                    let valid_time = g.time != VLC_TICK_INVALID
                        && g.abloop_a_time != VLC_TICK_INVALID
                        && g.time > g.abloop_a_time;
                    let valid_pos = g.position > g.abloop_a_pos;
                    if !valid_time && !valid_pos {
                        return Err(VlcError::InvalidArg("B must be strictly after A".to_owned()));
                    }
                    g.abloop_state = VlcPlayerAbLoop::B;
                    g.abloop_b_time = g.time;
                    g.abloop_b_pos = g.position;
                    (g.snapshot_listeners(), VlcPlayerAbLoop::B, g.abloop_b_time, g.abloop_b_pos)
                }
            }
        };
        for cb in &listeners {
            cb.on_atobloop_changed(self, state, time, pos);
        }
        Ok(())
    }

    /// Enable A-to-B loop by explicit start and end time (`vlc_player_SetAtoBLoopTime`).
    pub fn set_atob_loop_time(&self, a_time: VlcTick, b_time: VlcTick) -> VlcResult<()> {
        if a_time < VLC_TICK_0 || b_time <= a_time {
            return Err(VlcError::InvalidArg("invalid A-to-B loop times".to_owned()));
        }
        let (listeners, b_pos) = {
            let mut g = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
            let (a_pos, b_pos) = if g.length > 0 {
                (
                    ((a_time - VLC_TICK_0) as f64 / g.length as f64).clamp(0.0, 1.0),
                    ((b_time - VLC_TICK_0) as f64 / g.length as f64).clamp(0.0, 1.0),
                )
            } else {
                (-1.0, -1.0)
            };
            g.abloop_state = VlcPlayerAbLoop::B;
            g.abloop_a_time = a_time;
            g.abloop_a_pos = a_pos;
            g.abloop_b_time = b_time;
            g.abloop_b_pos = b_pos;
            (g.snapshot_listeners(), b_pos)
        };
        for cb in &listeners {
            cb.on_atobloop_changed(self, VlcPlayerAbLoop::B, b_time, b_pos);
        }
        Ok(())
    }

    /// Enable A-to-B loop by explicit start and end position (`vlc_player_SetAtoBLoopPosition`).
    pub fn set_atob_loop_position(&self, a_pos: f64, b_pos: f64) -> VlcResult<()> {
        if !a_pos.is_finite()
            || !b_pos.is_finite()
            || a_pos < 0.0
            || b_pos > 1.0
            || b_pos <= a_pos
        {
            return Err(VlcError::InvalidArg(
                "invalid A-to-B loop positions".to_owned(),
            ));
        }
        let (listeners, b_time) = {
            let mut g = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
            let (a_time, b_time) = if g.length > 0 {
                (
                    VLC_TICK_0 + (a_pos * g.length as f64) as VlcTick,
                    VLC_TICK_0 + (b_pos * g.length as f64) as VlcTick,
                )
            } else {
                (VLC_TICK_INVALID, VLC_TICK_INVALID)
            };
            g.abloop_state = VlcPlayerAbLoop::B;
            g.abloop_a_time = a_time;
            g.abloop_a_pos = a_pos;
            g.abloop_b_time = b_time;
            g.abloop_b_pos = b_pos;
            (g.snapshot_listeners(), b_time)
        };
        for cb in &listeners {
            cb.on_atobloop_changed(self, VlcPlayerAbLoop::B, b_time, b_pos);
        }
        Ok(())
    }

    /// Reset/remove A-to-B loop (`vlc_player_ResetAtoBLoop`).
    pub fn reset_atob_loop(&self) -> VlcResult<()> {
        self.set_atob_loop(VlcPlayerAbLoop::None)
    }

    /// Get A-to-B loop status (`vlc_player_GetAtoBLoop`).
    ///
    /// Returns `(state, a_time, a_pos, b_time, b_pos)`.
    pub fn get_atob_loop(&self) -> (VlcPlayerAbLoop, VlcTick, f64, VlcTick, f64) {
        self.inner
            .lock()
            .map(|g| {
                (
                    g.abloop_state,
                    g.abloop_a_time,
                    g.abloop_a_pos,
                    g.abloop_b_time,
                    g.abloop_b_pos,
                )
            })
            .unwrap_or((
                VlcPlayerAbLoop::None,
                VLC_TICK_INVALID,
                -1.0,
                VLC_TICK_INVALID,
                -1.0,
            ))
    }

    // ------------------------------------------------------------------------
    // Navigation, Viewpoint, Recording, Associated Media, Signal, Stats
    // ------------------------------------------------------------------------

    /// Navigate DVD/Bluray menus or viewpoint (`vlc_player_Navigate`).
    pub fn navigate(&self, nav: VlcPlayerNav) {
        if let Ok(mut g) = self.inner.lock() {
            const STEP_DEG: f32 = 5.0;
            match nav {
                VlcPlayerNav::Up => g.viewpoint.pitch += STEP_DEG,
                VlcPlayerNav::Down => g.viewpoint.pitch -= STEP_DEG,
                VlcPlayerNav::Left => g.viewpoint.yaw -= STEP_DEG,
                VlcPlayerNav::Right => g.viewpoint.yaw += STEP_DEG,
                VlcPlayerNav::Activate | VlcPlayerNav::Popup | VlcPlayerNav::Menu => {}
            }
        }
    }

    /// Update the 360/VR viewpoint (`vlc_player_UpdateViewpoint`).
    pub fn update_viewpoint(&self, viewpoint: &VlcViewpoint, whence: VlcPlayerWhence) {
        if let Ok(mut g) = self.inner.lock() {
            match whence {
                VlcPlayerWhence::Absolute => g.viewpoint = *viewpoint,
                VlcPlayerWhence::Relative => {
                    g.viewpoint.yaw += viewpoint.yaw;
                    g.viewpoint.pitch += viewpoint.pitch;
                    g.viewpoint.roll += viewpoint.roll;
                    g.viewpoint.fov = (g.viewpoint.fov + viewpoint.fov).clamp(20.0, 150.0);
                }
            }
        }
    }

    /// Get current viewpoint.
    pub fn get_viewpoint(&self) -> VlcViewpoint {
        self.inner.lock().map(|g| g.viewpoint).unwrap_or_default()
    }

    /// Check if the player is recording (`vlc_player_IsRecording`).
    pub fn is_recording(&self) -> bool {
        self.inner.lock().map(|g| g.recording).unwrap_or(false)
    }

    /// Enable or disable recording (`vlc_player_SetRecordingEnabled`).
    pub fn set_recording_enabled(&self, enabled: bool, dir_path: Option<&str>) {
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if g.recording == enabled {
                return;
            }
            if enabled && g.recording_dir.is_none() {
                g.recording_dir = dir_path.map(str::to_owned);
            }
            g.recording = enabled;
            g.snapshot_listeners()
        };
        for cb in &listeners {
            cb.on_recording_changed(self, enabled);
        }
    }

    /// Add an associated (external) media (`vlc_player_AddAssociatedMedia`).
    pub fn add_associated_media(
        &self,
        cat: EsCategory,
        uri: &str,
        select: bool,
        notify: bool,
        check_ext: bool,
    ) -> VlcResult<()> {
        if uri.is_empty() || (cat != EsCategory::Spu && cat != EsCategory::Unknown) {
            return Err(VlcError::InvalidArg("invalid associated media category or uri".to_owned()));
        }
        if check_ext && cat == EsCategory::Spu {
            let lower = uri.to_ascii_lowercase();
            let valid_ext = [".srt", ".ass", ".ssa", ".vtt", ".sub", ".idx", ".smi"]
                .iter()
                .any(|ext| lower.ends_with(ext));
            if !valid_ext {
                return Err(VlcError::Unsupported(format!(
                    "unrecognized subtitle extension: {uri}"
                )));
            }
        }
        let new_id = self.next_listener_id.fetch_add(1, Ordering::Relaxed);
        let es_id = Arc::new(VlcEsId::new(
            new_id,
            format!("ext/{}/{}", match cat { EsCategory::Spu => "spu", _ => "unknown" }, new_id),
            if cat == EsCategory::Unknown { EsCategory::Spu } else { cat },
        ));
        let track = VlcPlayerTrack {
            es_id: Arc::clone(&es_id),
            name: uri.to_owned(),
            fmt: EsFormat {
                category: es_id.category,
                ..EsFormat::default()
            },
            selected: false,
        };
        let listeners = {
            let mut g = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
            g.associated_medias.push((cat, uri.to_owned()));
            g.tracks.push(track.clone());
            g.snapshot_listeners()
        };
        for cb in &listeners {
            cb.on_track_list_changed(self, VlcPlayerListAction::Added, &track);
        }
        if select {
            self.select_es_id(&es_id, VlcPlayerSelectPolicy::Exclusive);
        }
        if notify {
            self.osd_message(&format!("Added external media: {uri}"));
        }
        Ok(())
    }

    /// Get signal quality and strength (`vlc_player_GetSignal`).
    pub fn get_signal(&self) -> VlcResult<(f32, f32)> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
        if g.signal_valid {
            Ok((g.signal_quality, g.signal_strength))
        } else {
            Err(VlcError::Generic("signal unavailable".to_owned()))
        }
    }

    /// Update signal quality and strength.
    pub fn set_signal(&self, quality: f32, strength: f32) {
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            g.signal_valid = true;
            g.signal_quality = quality;
            g.signal_strength = strength;
            g.snapshot_listeners()
        };
        for cb in &listeners {
            cb.on_signal_changed(self, quality, strength);
        }
    }

    /// Get playback statistics (`vlc_player_GetStatistics`).
    pub fn get_statistics(&self) -> Option<InputStats> {
        let g = self.inner.lock().ok()?;
        if g.current_media.is_some() {
            Some(g.stats)
        } else {
            None
        }
    }

    /// Restore previous playback position (`vlc_player_RestorePlaybackPos`).
    pub fn restore_playback_pos(&self) {
        self.seek_by_pos(0.0, VlcPlayerSeekSpeed::Fast, VlcPlayerWhence::Absolute);
    }

    /// Deprecated V4L2 object accessor (`vlc_player_GetV4l2Object`).
    pub fn get_v4l2_object(&self) -> Option<VlcObject> {
        None
    }

    // ------------------------------------------------------------------------
    // Title and Chapter Control
    // ------------------------------------------------------------------------

    /// Set the title list for the current media and emit `on_titles_changed`.
    pub fn set_titles(&self, titles: Option<VlcPlayerTitleList>) {
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            g.titles = titles.clone();
            g.selected_title_idx = None;
            g.selected_chapter_idx = None;
            g.snapshot_listeners()
        };
        for cb in &listeners {
            cb.on_titles_changed(self, titles.as_ref());
        }
    }

    /// Get the title list (`vlc_player_GetTitleList`).
    pub fn get_title_list(&self) -> Option<VlcPlayerTitleList> {
        self.inner.lock().ok().and_then(|g| g.titles.clone())
    }

    /// Get the selected title index (`vlc_player_GetSelectedTitleIdx`).
    pub fn get_selected_title_idx(&self) -> isize {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.selected_title_idx)
            .map(|i| i as isize)
            .unwrap_or(-1)
    }

    /// Select a title by index (`vlc_player_SelectTitleIdx`).
    pub fn select_title_idx(&self, index: usize) {
        let (listeners, selected_title) = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let Some(list) = g.titles.as_ref() else {
                return;
            };
            let Some(title) = list.get_at(index).cloned() else {
                return;
            };
            g.selected_title_idx = Some(index);
            g.selected_chapter_idx = if title.chapters.is_empty() {
                None
            } else {
                Some(0)
            };
            (g.snapshot_listeners(), title)
        };
        for cb in &listeners {
            cb.on_title_selection_changed(self, &selected_title, index);
        }
    }

    /// Select a title (`vlc_player_SelectTitle`).
    pub fn select_title(&self, title: &VlcPlayerTitle) {
        let idx = self
            .inner
            .lock()
            .ok()
            .and_then(|g| {
                g.titles
                    .as_ref()
                    .and_then(|l| l.as_slice().iter().position(|t| t == title))
            });
        if let Some(idx) = idx {
            self.select_title_idx(idx);
        }
    }

    /// Select a chapter for a given title (`vlc_player_SelectChapter`).
    pub fn select_chapter(&self, title: &VlcPlayerTitle, chapter_idx: usize) {
        let title_idx = self.inner.lock().ok().and_then(|g| {
            g.titles
                .as_ref()
                .and_then(|l| l.as_slice().iter().position(|t| t == title))
        });
        let Some(title_idx) = title_idx else {
            return;
        };
        if self.get_selected_title_idx() != title_idx as isize {
            self.select_title_idx(title_idx);
        }
        self.select_chapter_idx(chapter_idx);
    }

    /// Select the next title (`vlc_player_SelectNextTitle`).
    pub fn select_next_title(&self) {
        let next_idx = {
            let g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let count = g.titles.as_ref().map(|t| t.count()).unwrap_or(0);
            if count == 0 {
                return;
            }
            match g.selected_title_idx {
                Some(i) if i + 1 < count => i + 1,
                None => 0,
                _ => return,
            }
        };
        self.select_title_idx(next_idx);
    }

    /// Select the previous title (`vlc_player_SelectPrevTitle`).
    pub fn select_prev_title(&self) {
        let prev_idx = {
            let g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            match g.selected_title_idx {
                Some(i) if i > 0 => i - 1,
                _ => return,
            }
        };
        self.select_title_idx(prev_idx);
    }

    /// Get the selected chapter index (`vlc_player_GetSelectedChapterIdx`).
    pub fn get_selected_chapter_idx(&self) -> isize {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.selected_chapter_idx)
            .map(|i| i as isize)
            .unwrap_or(-1)
    }

    /// Select a chapter index (`vlc_player_SelectChapterIdx`).
    pub fn select_chapter_idx(&self, index: usize) {
        let (listeners, title, title_idx, chapter) = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let Some(title_idx) = g.selected_title_idx else {
                return;
            };
            let Some(list) = g.titles.as_ref() else {
                return;
            };
            let Some(title) = list.get_at(title_idx).cloned() else {
                return;
            };
            let Some(chapter) = title.chapters.get(index).cloned() else {
                return;
            };
            g.selected_chapter_idx = Some(index);
            if chapter.time >= VLC_TICK_0 {
                g.time = chapter.time;
            }
            (g.snapshot_listeners(), title, title_idx, chapter)
        };
        for cb in &listeners {
            cb.on_chapter_selection_changed(self, &title, title_idx, &chapter, index);
        }
    }

    /// Select the next chapter (`vlc_player_SelectNextChapter`).
    pub fn select_next_chapter(&self) {
        let next_idx = {
            let g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let Some(title_idx) = g.selected_title_idx else {
                return;
            };
            let Some(title) = g.titles.as_ref().and_then(|l| l.get_at(title_idx)) else {
                return;
            };
            let count = title.chapters.len();
            if count == 0 {
                return;
            }
            match g.selected_chapter_idx {
                Some(i) if i + 1 < count => i + 1,
                None => 0,
                _ => return,
            }
        };
        self.select_chapter_idx(next_idx);
    }

    /// Select the previous chapter (`vlc_player_SelectPrevChapter`).
    pub fn select_prev_chapter(&self) {
        let prev_idx = {
            let g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            match g.selected_chapter_idx {
                Some(i) if i > 0 => i - 1,
                _ => return,
            }
        };
        self.select_chapter_idx(prev_idx);
    }

    // ------------------------------------------------------------------------
    // Program Control
    // ------------------------------------------------------------------------

    /// Add or replace the list of available programs.
    pub fn add_program(&self, prgm: VlcPlayerProgram) {
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            g.programs.push(prgm.clone());
            g.snapshot_listeners()
        };
        for cb in &listeners {
            cb.on_program_list_changed(self, VlcPlayerListAction::Added, &prgm);
        }
    }

    /// Get the number of programs (`vlc_player_GetProgramCount`).
    pub fn get_program_count(&self) -> usize {
        self.inner.lock().map(|g| g.programs.len()).unwrap_or(0)
    }

    /// Get the program at a specific index (`vlc_player_GetProgramAt`).
    pub fn get_program_at(&self, index: usize) -> Option<VlcPlayerProgram> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.programs.get(index).cloned())
    }

    /// Get a program by group ID (`vlc_player_GetProgram`).
    pub fn get_program(&self, group_id: i32) -> Option<VlcPlayerProgram> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.programs.iter().find(|p| p.group_id == group_id).cloned())
    }

    /// Select a program by group ID (`vlc_player_SelectProgram`).
    pub fn select_program(&self, group_id: i32) {
        let (listeners, unselected_id, selected_id) = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let prev = g
                .programs
                .iter()
                .find(|p| p.selected)
                .map(|p| p.group_id)
                .unwrap_or(-1);
            let mut found = false;
            for p in &mut g.programs {
                if p.group_id == group_id {
                    p.selected = true;
                    found = true;
                } else {
                    p.selected = false;
                }
            }
            let sel = if found { group_id } else { -1 };
            if prev == sel {
                return;
            }
            (g.snapshot_listeners(), prev, sel)
        };
        for cb in &listeners {
            cb.on_program_selection_changed(self, unselected_id, selected_id);
        }
    }

    /// Select the next program (`vlc_player_SelectNextProgram`).
    pub fn select_next_program(&self) {
        let target_id = {
            let g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if g.programs.is_empty() {
                return;
            }
            let cur = g.programs.iter().position(|p| p.selected);
            let next_idx = match cur {
                Some(i) => (i + 1) % g.programs.len(),
                None => 0,
            };
            g.programs[next_idx].group_id
        };
        self.select_program(target_id);
    }

    /// Select the previous program (`vlc_player_SelectPrevProgram`).
    pub fn select_prev_program(&self) {
        let target_id = {
            let g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if g.programs.is_empty() {
                return;
            }
            let cur = g.programs.iter().position(|p| p.selected);
            let prev_idx = match cur {
                Some(0) | None => g.programs.len() - 1,
                Some(i) => i - 1,
            };
            g.programs[prev_idx].group_id
        };
        self.select_program(target_id);
    }

    // ------------------------------------------------------------------------
    // Track Control
    // ------------------------------------------------------------------------

    /// Register a track in the player's track list and notify listeners.
    pub fn add_track(&self, track: VlcPlayerTrack) {
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            g.tracks.push(track.clone());
            g.snapshot_listeners()
        };
        for cb in &listeners {
            cb.on_track_list_changed(self, VlcPlayerListAction::Added, &track);
        }
    }

    /// Remove a track by `VlcEsId` and notify listeners.
    pub fn remove_track(&self, es_id: &VlcEsId) {
        let (listeners, removed) = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let Some(pos) = g.tracks.iter().position(|t| *t.es_id == *es_id) else {
                return;
            };
            let removed = g.tracks.remove(pos);
            g.track_delays.remove(&es_id.id);
            (g.snapshot_listeners(), removed)
        };
        for cb in &listeners {
            cb.on_track_list_changed(self, VlcPlayerListAction::Removed, &removed);
        }
    }

    /// Get the number of tracks for an ES category (`vlc_player_GetTrackCount`).
    pub fn get_track_count(&self, cat: EsCategory) -> usize {
        self.inner
            .lock()
            .map(|g| g.tracks.iter().filter(|t| t.fmt.category == cat).count())
            .unwrap_or(0)
    }

    /// Get the track at a specific index for an ES category (`vlc_player_GetTrackAt`).
    pub fn get_track_at(&self, cat: EsCategory, index: usize) -> Option<VlcPlayerTrack> {
        self.inner.lock().ok().and_then(|g| {
            g.tracks
                .iter()
                .filter(|t| t.fmt.category == cat)
                .nth(index)
                .cloned()
        })
    }

    /// Get a track from an ES identifier (`vlc_player_GetTrack`).
    pub fn get_track(&self, es_id: &VlcEsId) -> Option<VlcPlayerTrack> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.tracks.iter().find(|t| *t.es_id == *es_id).cloned())
    }

    /// Get the video output used by an ES identifier (`vlc_player_GetEsIdVout`).
    pub fn get_es_id_vout(&self, es_id: &VlcEsId) -> Option<(VoutThread, VlcVoutOrder)> {
        let g = self.inner.lock().ok()?;
        let track = g.tracks.iter().find(|t| *t.es_id == *es_id)?;
        if !track.selected || !matches!(track.fmt.category, EsCategory::Video | EsCategory::Spu) {
            return None;
        }
        g.vouts.first().map(|v| (v.clone(), v.order))
    }

    /// Get the ES identifier associated with a video output (`vlc_player_GetEsIdFromVout`).
    pub fn get_es_id_from_vout(&self, vout: &VoutThread) -> Option<Arc<VlcEsId>> {
        let g = self.inner.lock().ok()?;
        if !g.vouts.iter().any(|v| v.id == vout.id) {
            return None;
        }
        g.tracks
            .iter()
            .find(|t| t.selected && t.fmt.category == EsCategory::Video)
            .map(|t| Arc::clone(&t.es_id))
    }

    /// Select tracks by comma-separated string IDs (`vlc_player_SelectTracksByStringIds`).
    pub fn select_tracks_by_string_ids(&self, cat: EsCategory, str_ids: Option<&str>) {
        let ids: Vec<Arc<VlcEsId>> = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            match str_ids {
                None => {
                    g.preferred_track_str_ids.remove(&cat);
                    return;
                }
                Some(raw) => {
                    g.preferred_track_str_ids.insert(cat, raw.to_owned());
                    let wanted: HashSet<&str> =
                        raw.split(',').filter(|s| !s.is_empty()).collect();
                    g.tracks
                        .iter()
                        .filter(|t| {
                            t.fmt.category == cat && wanted.contains(t.es_id.str_id.as_str())
                        })
                        .map(|t| Arc::clone(&t.es_id))
                        .collect()
                }
            }
        };
        let refs: Vec<&VlcEsId> = ids.iter().map(|a| a.as_ref()).collect();
        self.select_es_id_list(cat, &refs);
    }

    /// Select a track from an ES identifier (`vlc_player_SelectEsId`).
    pub fn select_es_id(&self, es_id: &VlcEsId, policy: VlcPlayerSelectPolicy) -> u32 {
        let (listeners, unselected_ids, newly_selected, selected_count) = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return 0,
            };
            let Some(target_idx) = g.tracks.iter().position(|t| *t.es_id == *es_id) else {
                return 0;
            };
            let cat = g.tracks[target_idx].fmt.category;
            if !*g.category_enabled.get(&cat).unwrap_or(&true) {
                return 0;
            }
            if g.tracks[target_idx].selected {
                let count = g
                    .tracks
                    .iter()
                    .filter(|t| t.fmt.category == cat && t.selected)
                    .count() as u32;
                return count;
            }

            let max_allowed = match (policy, cat) {
                (VlcPlayerSelectPolicy::Exclusive, _) => 1,
                (VlcPlayerSelectPolicy::Simultaneous, EsCategory::Audio) => 1,
                (VlcPlayerSelectPolicy::Simultaneous, EsCategory::Spu) => 2,
                (VlcPlayerSelectPolicy::Simultaneous, _) => usize::MAX,
            };

            let mut unselected = Vec::new();
            let currently_selected_indices: Vec<usize> = g
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| t.fmt.category == cat && t.selected)
                .map(|(i, _)| i)
                .collect();

            if currently_selected_indices.len() >= max_allowed {
                let to_drop = currently_selected_indices.len() + 1 - max_allowed;
                for &idx in currently_selected_indices.iter().take(to_drop) {
                    g.tracks[idx].selected = false;
                    unselected.push(Arc::clone(&g.tracks[idx].es_id));
                }
            }

            g.tracks[target_idx].selected = true;
            let sel_id = Arc::clone(&g.tracks[target_idx].es_id);
            let count = g
                .tracks
                .iter()
                .filter(|t| t.fmt.category == cat && t.selected)
                .count() as u32;
            (g.snapshot_listeners(), unselected, sel_id, count)
        };

        if unselected_ids.is_empty() {
            for cb in &listeners {
                cb.on_track_selection_changed(self, None, Some(newly_selected.as_ref()));
            }
        } else {
            for (i, unsel) in unselected_ids.iter().enumerate() {
                let sel_opt = if i == 0 {
                    Some(newly_selected.as_ref())
                } else {
                    None
                };
                for cb in &listeners {
                    cb.on_track_selection_changed(self, Some(unsel.as_ref()), sel_opt);
                }
            }
        }
        selected_count
    }

    /// Select multiple tracks from a list of ES identifiers (`vlc_player_SelectEsIdList`).
    pub fn select_es_id_list(&self, cat: EsCategory, es_id_list: &[&VlcEsId]) -> u32 {
        let wanted: HashSet<u64> = es_id_list
            .iter()
            .filter(|id| id.category == cat)
            .map(|id| id.id)
            .collect();

        let (listeners, changes, selected_count) = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return 0,
            };
            if !*g.category_enabled.get(&cat).unwrap_or(&true) {
                return 0;
            }

            let mut changes: Vec<(Option<Arc<VlcEsId>>, Option<Arc<VlcEsId>>)> = Vec::new();
            for t in &mut g.tracks {
                if t.fmt.category != cat {
                    continue;
                }
                let should_select = wanted.contains(&t.es_id.id);
                if t.selected && !should_select {
                    t.selected = false;
                    changes.push((Some(Arc::clone(&t.es_id)), None));
                } else if !t.selected && should_select {
                    t.selected = true;
                    changes.push((None, Some(Arc::clone(&t.es_id))));
                }
            }
            let count = g
                .tracks
                .iter()
                .filter(|t| t.fmt.category == cat && t.selected)
                .count() as u32;
            (g.snapshot_listeners(), changes, count)
        };

        for (unsel, sel) in &changes {
            for cb in &listeners {
                cb.on_track_selection_changed(self, unsel.as_deref(), sel.as_deref());
            }
        }
        selected_count
    }

    /// Cycle through the tracks of a category (`vlc_player_CycleTrack`).
    ///
    /// Mirrors VLC semantics: if the last track (when `next == true`) or first track
    /// (when `next == false`) is selected, disables it; on the next call selects the first/last.
    pub fn cycle_track(&self, cat: EsCategory, _vout_order: VlcVoutOrder, next: bool) {
        let action: Option<(bool, Arc<VlcEsId>)> = {
            let g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let cat_tracks: Vec<(usize, &VlcPlayerTrack)> = g
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| t.fmt.category == cat)
                .collect();
            if cat_tracks.is_empty() {
                return;
            }
            let sel_pos = cat_tracks.iter().position(|(_, t)| t.selected);
            match (sel_pos, next) {
                (None, true) => Some((true, Arc::clone(&cat_tracks[0].1.es_id))),
                (None, false) => Some((true, Arc::clone(&cat_tracks[cat_tracks.len() - 1].1.es_id))),
                (Some(i), true) if i + 1 < cat_tracks.len() => {
                    Some((true, Arc::clone(&cat_tracks[i + 1].1.es_id)))
                }
                (Some(i), true) => Some((false, Arc::clone(&cat_tracks[i].1.es_id))),
                (Some(i), false) if i > 0 => Some((true, Arc::clone(&cat_tracks[i - 1].1.es_id))),
                (Some(i), false) => Some((false, Arc::clone(&cat_tracks[i].1.es_id))),
            }
        };

        if let Some((select, id)) = action {
            if select {
                self.select_es_id(&id, VlcPlayerSelectPolicy::Exclusive);
            } else {
                self.unselect_es_id(&id);
            }
        }
    }

    /// Unselect a track (`vlc_player_UnselectEsId`).
    pub fn unselect_es_id(&self, es_id: &VlcEsId) {
        let (listeners, unsel) = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let Some(t) = g.tracks.iter_mut().find(|t| *t.es_id == *es_id) else {
                return;
            };
            if !t.selected {
                return;
            }
            t.selected = false;
            let id = Arc::clone(&t.es_id);
            (g.snapshot_listeners(), id)
        };
        for cb in &listeners {
            cb.on_track_selection_changed(self, Some(unsel.as_ref()), None);
        }
    }

    /// Restart a track (`vlc_player_RestartEsId`).
    pub fn restart_es_id(&self, es_id: &VlcEsId) {
        let (listeners, id_opt) = {
            let g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let id = g
                .tracks
                .iter()
                .find(|t| *t.es_id == *es_id && t.selected)
                .map(|t| Arc::clone(&t.es_id));
            (g.snapshot_listeners(), id)
        };
        if let Some(id) = id_opt {
            for cb in &listeners {
                cb.on_track_selection_changed(self, Some(id.as_ref()), Some(id.as_ref()));
            }
        }
    }

    /// Select preferred language for an ES category (`vlc_player_SelectCategoryLanguage`).
    pub fn select_category_language(&self, cat: EsCategory, lang: Option<&str>) {
        if let Ok(mut g) = self.inner.lock() {
            match lang {
                Some(l) => {
                    g.category_languages.insert(cat, l.to_owned());
                }
                None => {
                    g.category_languages.remove(&cat);
                }
            }
        }
    }

    /// Get preferred language for an ES category (`vlc_player_GetCategoryLanguage`).
    pub fn get_category_language(&self, cat: EsCategory) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.category_languages.get(&cat).cloned())
    }

    /// Enable or disable a track category (`vlc_player_SetTrackCategoryEnabled`).
    pub fn set_track_category_enabled(&self, cat: EsCategory, enabled: bool) {
        let mut to_unselect = Vec::new();
        if let Ok(mut g) = self.inner.lock() {
            g.category_enabled.insert(cat, enabled);
            if !enabled {
                for t in &g.tracks {
                    if t.fmt.category == cat && t.selected {
                        to_unselect.push(Arc::clone(&t.es_id));
                    }
                }
            }
        }
        for id in to_unselect {
            self.unselect_es_id(&id);
        }
    }

    /// Check if a track category is enabled (`vlc_player_IsTrackCategoryEnabled`).
    pub fn is_track_category_enabled(&self, cat: EsCategory) -> bool {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.category_enabled.get(&cat).copied())
            .unwrap_or(true)
    }

    /// Set subtitle text scaling factor in `[10; 500]` (`vlc_player_SetSubtitleTextScale`).
    pub fn set_subtitle_text_scale(&self, scale: u32) {
        if let Ok(mut g) = self.inner.lock() {
            g.subtitle_text_scale = scale.clamp(
                VLC_PLAYER_SUBTITLE_TEXT_SCALE_MIN,
                VLC_PLAYER_SUBTITLE_TEXT_SCALE_MAX,
            );
        }
    }

    /// Get subtitle text scaling factor (`vlc_player_GetSubtitleTextScale`).
    pub fn get_subtitle_text_scale(&self) -> u32 {
        self.inner
            .lock()
            .map(|g| g.subtitle_text_scale)
            .unwrap_or(VLC_PLAYER_SUBTITLE_TEXT_SCALE_DEFAULT)
    }

    // ------------------------------------------------------------------------
    // Tracks Synchronisation (Delay)
    // ------------------------------------------------------------------------

    /// Get the delay of an ES category (`vlc_player_GetCategoryDelay`).
    pub fn get_category_delay(&self, cat: EsCategory) -> VlcTick {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.category_delays.get(&cat).copied())
            .unwrap_or(0)
    }

    /// Set the delay of an ES category (`vlc_player_SetCategoryDelay`).
    pub fn set_category_delay(
        &self,
        cat: EsCategory,
        delay: VlcTick,
        whence: VlcPlayerWhence,
    ) -> VlcResult<()> {
        if !matches!(cat, EsCategory::Audio | EsCategory::Spu) {
            return Err(VlcError::Unsupported(
                "category delay is only supported for Audio and Spu".to_owned(),
            ));
        }
        let (listeners, new_delay) = {
            let mut g = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
            let current = *g.category_delays.get(&cat).unwrap_or(&0);
            let updated = match whence {
                VlcPlayerWhence::Absolute => delay,
                VlcPlayerWhence::Relative => current.saturating_add(delay),
            };
            g.category_delays.insert(cat, updated);
            (g.snapshot_listeners(), updated)
        };
        for cb in &listeners {
            cb.on_category_delay_changed(self, cat, new_delay);
        }
        Ok(())
    }

    /// Get the delay of a specific track (`vlc_player_GetEsIdDelay`).
    /// Returns `VLC_PLAYER_DELAY_NONE` (`i64::MAX`) if no per-track delay is set.
    pub fn get_es_id_delay(&self, es_id: &VlcEsId) -> VlcTick {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.track_delays.get(&es_id.id).copied())
            .unwrap_or(VLC_PLAYER_DELAY_NONE)
    }

    /// Set the delay of a specific track (`vlc_player_SetEsIdDelay`).
    pub fn set_es_id_delay(
        &self,
        es_id: &VlcEsId,
        delay: VlcTick,
        whence: VlcPlayerWhence,
    ) -> VlcResult<()> {
        if !matches!(es_id.category, EsCategory::Audio | EsCategory::Spu) {
            return Err(VlcError::Unsupported(
                "track delay is only supported for Audio and Spu".to_owned(),
            ));
        }
        let (listeners, final_delay) = {
            let mut g = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
            let updated = if delay == VLC_PLAYER_DELAY_NONE {
                g.track_delays.remove(&es_id.id);
                VLC_PLAYER_DELAY_NONE
            } else {
                let base = g
                    .track_delays
                    .get(&es_id.id)
                    .copied()
                    .unwrap_or_else(|| *g.category_delays.get(&es_id.category).unwrap_or(&0));
                let val = match whence {
                    VlcPlayerWhence::Absolute => delay,
                    VlcPlayerWhence::Relative => base.saturating_add(delay),
                };
                g.track_delays.insert(es_id.id, val);
                val
            };
            (g.snapshot_listeners(), updated)
        };
        for cb in &listeners {
            cb.on_track_delay_changed(self, es_id, final_delay);
        }
        Ok(())
    }

    /// Set associated subtitle FPS (`vlc_player_SetAssociatedSubsFPS`).
    pub fn set_associated_subs_fps(&self, fps: f32) {
        if !fps.is_finite() || fps < 0.0 {
            return;
        }
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            g.associated_subs_fps = fps;
            g.snapshot_listeners()
        };
        for cb in &listeners {
            cb.on_associated_subs_fps_changed(self, fps);
        }
    }

    /// Get associated subtitle FPS (`vlc_player_GetAssociatedSubsFPS`).
    pub fn get_associated_subs_fps(&self) -> f32 {
        self.inner
            .lock()
            .map(|g| g.associated_subs_fps)
            .unwrap_or(0.0)
    }

    // ------------------------------------------------------------------------
    // Teletext Control
    // ------------------------------------------------------------------------

    /// Set teletext menu availability and notify listeners.
    pub fn set_has_teletext_menu(&self, has_menu: bool) {
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            g.has_teletext_menu = has_menu;
            g.snapshot_listeners()
        };
        for cb in &listeners {
            cb.on_teletext_menu_changed(self, has_menu);
        }
    }

    /// Check if media has a teletext menu (`vlc_player_HasTeletextMenu`).
    pub fn has_teletext_menu(&self) -> bool {
        self.inner
            .lock()
            .map(|g| g.has_teletext_menu)
            .unwrap_or(false)
    }

    /// Enable or disable teletext (`vlc_player_SetTeletextEnabled`).
    pub fn set_teletext_enabled(&self, enabled: bool) {
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if !g.has_teletext_menu || g.teletext_enabled == enabled {
                return;
            }
            g.teletext_enabled = enabled;
            g.snapshot_listeners()
        };
        for cb in &listeners {
            cb.on_teletext_enabled_changed(self, enabled);
        }
    }

    /// Check if teletext is enabled (`vlc_player_IsTeletextEnabled`).
    pub fn is_teletext_enabled(&self) -> bool {
        self.inner
            .lock()
            .map(|g| g.teletext_enabled)
            .unwrap_or(false)
    }

    /// Select a teletext page `]0; 888]` or teletext key (`vlc_player_SelectTeletextPage`).
    pub fn select_teletext_page(&self, page: u32) {
        let is_key = matches!(
            page,
            VLC_PLAYER_TELETEXT_KEY_RED
                | VLC_PLAYER_TELETEXT_KEY_GREEN
                | VLC_PLAYER_TELETEXT_KEY_YELLOW
                | VLC_PLAYER_TELETEXT_KEY_BLUE
                | VLC_PLAYER_TELETEXT_KEY_INDEX
        );
        let is_page = (VLC_PLAYER_TELETEXT_PAGE_MIN..=VLC_PLAYER_TELETEXT_PAGE_MAX).contains(&page);
        if !is_key && !is_page {
            return;
        }
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if !g.has_teletext_menu {
                return;
            }
            if is_page {
                g.teletext_page = page;
            } else if page == VLC_PLAYER_TELETEXT_KEY_INDEX {
                g.teletext_page = 100;
            }
            g.snapshot_listeners()
        };
        for cb in &listeners {
            cb.on_teletext_page_changed(self, page);
        }
    }

    /// Get the current teletext page (`vlc_player_GetTeletextPage`).
    pub fn get_teletext_page(&self) -> u32 {
        self.inner.lock().map(|g| g.teletext_page).unwrap_or(100)
    }

    /// Enable or disable teletext transparency (`vlc_player_SetTeletextTransparency`).
    pub fn set_teletext_transparency(&self, enabled: bool) {
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if !g.has_teletext_menu || g.teletext_transparent == enabled {
                return;
            }
            g.teletext_transparent = enabled;
            g.snapshot_listeners()
        };
        for cb in &listeners {
            cb.on_teletext_transparency_changed(self, enabled);
        }
    }

    /// Check if teletext is transparent (`vlc_player_IsTeletextTransparent`).
    pub fn is_teletext_transparent(&self) -> bool {
        self.inner
            .lock()
            .map(|g| g.teletext_transparent)
            .unwrap_or(false)
    }

    // ------------------------------------------------------------------------
    // External Renderer Control
    // ------------------------------------------------------------------------

    /// Set the renderer (`vlc_player_SetRenderer`).
    pub fn set_renderer(&self, renderer: Option<VlcRendererItem>) {
        let arc_item = renderer.map(Arc::new);
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            g.renderer = arc_item.clone();
            g.snapshot_listeners()
        };
        for cb in &listeners {
            cb.on_renderer_changed(self, arc_item.as_deref());
        }
    }

    /// Get the renderer (`vlc_player_GetRenderer`).
    pub fn get_renderer(&self) -> Option<Arc<VlcRendererItem>> {
        self.inner.lock().ok().and_then(|g| g.renderer.clone())
    }

    // ------------------------------------------------------------------------
    // Metadata Listeners
    // ------------------------------------------------------------------------

    /// Add a metadata listener (`vlc_player_AddMetadataListener`).
    pub fn add_metadata_listener(
        &self,
        option: VlcPlayerMetadataOption,
        cbs: Arc<dyn VlcPlayerMetadataCallbacks>,
    ) -> VlcPlayerMetadataListenerId {
        let id = self.next_listener_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut g) = self.inner.lock() {
            g.metadata_listeners
                .push(RegisteredMetadataListener { id, option, cbs });
        }
        VlcPlayerMetadataListenerId(id)
    }

    /// Remove a metadata listener (`vlc_player_RemoveMetadataListener`).
    pub fn remove_metadata_listener(&self, listener_id: VlcPlayerMetadataListenerId) {
        if let Ok(mut g) = self.inner.lock() {
            g.metadata_listeners.retain(|l| l.id != listener_id.0);
        }
    }

    /// Emit a loudness update to matching metadata listeners.
    pub fn emit_loudness(&self, date: VlcTick, loudness: &VlcAudioLoudness) {
        let listeners: Vec<(VlcPlayerMetadataOption, Arc<dyn VlcPlayerMetadataCallbacks>)> = {
            let g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            g.metadata_listeners
                .iter()
                .map(|l| (l.option, Arc::clone(&l.cbs)))
                .collect()
        };
        for (opt, cb) in listeners {
            match opt {
                VlcPlayerMetadataOption::LoudnessMomentary => {
                    cb.on_momentary_loudness_changed(date, loudness.loudness_momentary);
                }
                VlcPlayerMetadataOption::LoudnessFull => {
                    cb.on_loudness_changed(date, loudness);
                }
            }
        }
    }

    // ------------------------------------------------------------------------
    // Audio Output Control
    // ------------------------------------------------------------------------

    /// Hold/get the main audio output (`vlc_player_aout_Hold`).
    pub fn aout_hold(&self) -> Option<AudioOutput> {
        self.inner.lock().ok().and_then(|g| g.aout.clone())
    }

    /// Reset the main audio output (`vlc_player_aout_Reset`).
    pub fn aout_reset(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.aout = Some(AudioOutput::default());
        }
    }

    /// Add an aout listener (`vlc_player_aout_AddListener`).
    pub fn aout_add_listener(
        &self,
        cbs: Arc<dyn VlcPlayerAoutCallbacks>,
    ) -> VlcPlayerAoutListenerId {
        let id = self.next_listener_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut g) = self.inner.lock() {
            g.aout_listeners.push((id, cbs));
        }
        VlcPlayerAoutListenerId(id)
    }

    /// Remove an aout listener (`vlc_player_aout_RemoveListener`).
    pub fn aout_remove_listener(&self, listener_id: VlcPlayerAoutListenerId) {
        if let Ok(mut g) = self.inner.lock() {
            g.aout_listeners.retain(|(id, _)| *id != listener_id.0);
        }
    }

    /// Get audio volume (`vlc_player_aout_GetVolume`).
    pub fn aout_get_volume(&self) -> f32 {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.aout.as_ref().map(|a| a.volume))
            .unwrap_or(-1.0)
    }

    /// Set audio volume in `[0.0; 2.0]` (`vlc_player_aout_SetVolume`).
    pub fn aout_set_volume(&self, volume: f32) -> VlcResult<()> {
        if !volume.is_finite() {
            return Err(VlcError::InvalidArg("non-finite volume".to_owned()));
        }
        let clamped = volume.clamp(VLC_PLAYER_VOLUME_MIN, VLC_PLAYER_VOLUME_MAX);
        let (listeners, aout) = {
            let mut g = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
            let Some(aout) = g.aout.as_mut() else {
                return Err(VlcError::Generic("no audio output".to_owned()));
            };
            aout.volume = clamped;
            let snapshot = aout.clone();
            (g.snapshot_aout_listeners(), snapshot)
        };
        for cb in &listeners {
            cb.on_volume_changed(&aout, clamped);
        }
        Ok(())
    }

    /// Increment or decrement audio volume (`vlc_player_aout_IncrementVolume`).
    pub fn aout_increment_volume(&self, steps: i32) -> VlcResult<f32> {
        let cur = self.aout_get_volume();
        if cur < 0.0 {
            return Err(VlcError::Generic("no audio output".to_owned()));
        }
        const VOLUME_STEP: f32 = 0.05;
        let next = (cur + (steps as f32) * VOLUME_STEP)
            .clamp(VLC_PLAYER_VOLUME_MIN, VLC_PLAYER_VOLUME_MAX);
        self.aout_set_volume(next)?;
        Ok(next)
    }

    /// Check mute state: `Ok(true)` if muted, `Ok(false)` if not, `Err` if no aout
    /// (`vlc_player_aout_IsMuted`).
    pub fn aout_is_muted(&self) -> i32 {
        match self.inner.lock().ok().and_then(|g| g.aout.as_ref().map(|a| a.muted)) {
            Some(true) => 1,
            Some(false) => 0,
            None => -1,
        }
    }

    /// Mute or unmute audio output (`vlc_player_aout_Mute`).
    pub fn aout_mute(&self, mute: bool) -> VlcResult<()> {
        let (listeners, aout) = {
            let mut g = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
            let Some(aout) = g.aout.as_mut() else {
                return Err(VlcError::Generic("no audio output".to_owned()));
            };
            aout.muted = mute;
            let snapshot = aout.clone();
            (g.snapshot_aout_listeners(), snapshot)
        };
        for cb in &listeners {
            cb.on_mute_changed(&aout, mute);
        }
        Ok(())
    }

    /// Enable or disable an audio filter (`vlc_player_aout_EnableFilter`).
    pub fn aout_enable_filter(&self, name: &str, add: bool) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
        let Some(aout) = g.aout.as_mut() else {
            return Err(VlcError::Generic("no audio output".to_owned()));
        };
        if add {
            if !aout.enabled_filters.iter().any(|f| f == name) {
                aout.enabled_filters.push(name.to_owned());
            }
        } else {
            aout.enabled_filters.retain(|f| f != name);
        }
        Ok(())
    }

    // ------------------------------------------------------------------------
    // Video Output Control
    // ------------------------------------------------------------------------

    /// Hold the main video output (`vlc_player_vout_Hold`).
    pub fn vout_hold(&self) -> Option<VoutThread> {
        self.inner.lock().ok().and_then(|g| g.vouts.first().cloned())
    }

    /// Hold all video outputs (`vlc_player_vout_HoldAll`).
    pub fn vout_hold_all(&self) -> Vec<VoutThread> {
        self.inner
            .lock()
            .map(|g| g.vouts.clone())
            .unwrap_or_default()
    }

    /// Add a vout listener (`vlc_player_vout_AddListener`).
    pub fn vout_add_listener(
        &self,
        cbs: Arc<dyn VlcPlayerVoutCallbacks>,
    ) -> VlcPlayerVoutListenerId {
        let id = self.next_listener_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut g) = self.inner.lock() {
            g.vout_listeners.push((id, cbs));
        }
        VlcPlayerVoutListenerId(id)
    }

    /// Remove a vout listener (`vlc_player_vout_RemoveListener`).
    pub fn vout_remove_listener(&self, listener_id: VlcPlayerVoutListenerId) {
        if let Ok(mut g) = self.inner.lock() {
            g.vout_listeners.retain(|(id, _)| *id != listener_id.0);
        }
    }

    /// Check fullscreen state (`vlc_player_vout_IsFullscreen`).
    pub fn vout_is_fullscreen(&self) -> bool {
        self.inner
            .lock()
            .map(|g| g.vout_fullscreen)
            .unwrap_or(false)
    }

    /// Set fullscreen state (`vlc_player_vout_SetFullscreen`).
    pub fn vout_set_fullscreen(&self, enabled: bool) {
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            g.vout_fullscreen = enabled;
            for v in &mut g.vouts {
                v.fullscreen = enabled;
            }
            g.snapshot_vout_listeners()
        };
        for cb in &listeners {
            cb.on_fullscreen_changed(None, enabled);
        }
    }

    /// Check wallpaper mode state (`vlc_player_vout_IsWallpaperModeEnabled`).
    pub fn vout_is_wallpaper_mode_enabled(&self) -> bool {
        self.inner
            .lock()
            .map(|g| g.vout_wallpaper_mode)
            .unwrap_or(false)
    }

    /// Set wallpaper mode (`vlc_player_vout_SetWallpaperModeEnabled`).
    pub fn vout_set_wallpaper_mode_enabled(&self, enabled: bool) {
        let listeners = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            g.vout_wallpaper_mode = enabled;
            for v in &mut g.vouts {
                v.wallpaper_mode = enabled;
            }
            g.snapshot_vout_listeners()
        };
        for cb in &listeners {
            cb.on_wallpaper_mode_changed(None, enabled);
        }
    }

    /// Take a snapshot on all vouts (`vlc_player_vout_Snapshot`).
    pub fn vout_snapshot(&self) {
        if let Ok(mut g) = self.inner.lock() {
            for v in &mut g.vouts {
                v.snapshots_taken = v.snapshots_taken.saturating_add(1);
            }
        }
    }

    /// Display an OSD message on all vouts (`vlc_player_osd_Message`).
    pub fn osd_message(&self, msg: &str) {
        if let Ok(mut g) = self.inner.lock() {
            for v in &mut g.vouts {
                v.osd_messages.push(msg.to_owned());
            }
        }
    }

    // ------------------------------------------------------------------------
    // Player Event Listeners & Timers
    // ------------------------------------------------------------------------

    /// Add a player event listener (`vlc_player_AddListener`).
    pub fn add_listener(&self, cbs: Arc<dyn VlcPlayerCallbacks>) -> VlcPlayerListenerId {
        let id = self.next_listener_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut g) = self.inner.lock() {
            g.listeners.push((id, cbs));
        }
        VlcPlayerListenerId(id)
    }

    /// Remove a player event listener (`vlc_player_RemoveListener`).
    pub fn remove_listener(&self, listener_id: VlcPlayerListenerId) {
        if let Ok(mut g) = self.inner.lock() {
            g.listeners.retain(|(id, _)| *id != listener_id.0);
        }
    }

    /// Add a player timer (`vlc_player_AddTimer`).
    pub fn add_timer(
        &self,
        min_period: VlcTick,
        cbs: Arc<dyn VlcPlayerTimerCallbacks>,
    ) -> VlcPlayerTimerId {
        let id = self.next_listener_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut g) = self.inner.lock() {
            g.timers.push(RegisteredTimer {
                id,
                min_period,
                last_update_date: VLC_TICK_INVALID,
                cbs,
            });
        }
        VlcPlayerTimerId(id)
    }

    /// Add a player SMPTE timer (`vlc_player_AddSmpteTimer`).
    pub fn add_smpte_timer(&self, cbs: Arc<dyn VlcPlayerTimerSmpteCallbacks>) -> VlcPlayerTimerId {
        let id = self.next_listener_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut g) = self.inner.lock() {
            g.smpte_timers.push(RegisteredSmpteTimer { id, cbs });
        }
        VlcPlayerTimerId(id)
    }

    /// Remove a player timer (`vlc_player_RemoveTimer`).
    pub fn remove_timer(&self, timer_id: VlcPlayerTimerId) {
        if let Ok(mut g) = self.inner.lock() {
            g.timers.retain(|t| t.id != timer_id.0);
            g.smpte_timers.retain(|t| t.id != timer_id.0);
        }
    }

    /// Dispatch a timer point update, honoring each timer's `min_period` throttling.
    pub fn dispatch_timer_update(&self, point: &VlcPlayerTimerPoint) {
        let targets: Vec<Arc<dyn VlcPlayerTimerCallbacks>> = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let mut out = Vec::new();
            for t in &mut g.timers {
                let allow = t.min_period == VLC_TICK_INVALID
                    || t.last_update_date == VLC_TICK_INVALID
                    || point.system_date == i64::MAX
                    || point.system_date.saturating_sub(t.last_update_date) >= t.min_period;
                if allow {
                    if point.system_date != i64::MAX {
                        t.last_update_date = point.system_date;
                    }
                    out.push(Arc::clone(&t.cbs));
                }
            }
            out
        };
        for cb in targets {
            cb.on_update(point);
        }
    }

    /// Dispatch a SMPTE timecode update.
    pub fn dispatch_smpte_update(&self, tc: &VlcPlayerTimerSmpteTimecode) {
        let targets: Vec<Arc<dyn VlcPlayerTimerSmpteCallbacks>> = {
            let g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            g.smpte_timers.iter().map(|t| Arc::clone(&t.cbs)).collect()
        };
        for cb in targets {
            cb.on_update(tc);
        }
    }
}

// ============================================================================
// Free Functions & Inline Helpers Mirroring `vlc_player.h`
// ============================================================================

pub fn vlc_player_New(parent: Option<VlcObject>, lock_type: VlcPlayerLockType) -> Arc<VlcPlayer> {
    VlcPlayer::new(parent, lock_type)
}

pub fn vlc_player_Delete(player: Arc<VlcPlayer>) {
    if vlc_player_GetState(&player) != VlcPlayerState::Stopped {
        let _ = player.stop();
    }
    drop(player);
}

pub fn vlc_player_Lock(player: &VlcPlayer) {
    player.lock();
}

pub fn vlc_player_Unlock(player: &VlcPlayer) {
    player.unlock();
}

pub fn vlc_player_CondWait<'a, T>(
    player: &VlcPlayer,
    cond: &Condvar,
    guard: std::sync::MutexGuard<'a, T>,
) -> std::sync::MutexGuard<'a, T> {
    player.cond_wait(cond, guard)
}

pub fn vlc_player_SetStartPaused(player: &VlcPlayer, start_paused: bool) {
    player.set_start_paused(start_paused);
}

pub fn vlc_player_SetPlayAndPause(player: &VlcPlayer, play_and_pause: bool) {
    player.set_play_and_pause(play_and_pause);
}

pub fn vlc_player_SetRepeatCount(player: &VlcPlayer, repeat_count: u32) {
    player.set_repeat_count(repeat_count);
}

pub fn vlc_player_SetPauseOnCork(player: &VlcPlayer, enabled: bool) {
    player.set_pause_on_cork(enabled);
}

pub fn vlc_player_SetCurrentMedia(player: &VlcPlayer, media: Option<InputItem>) -> VlcResult<()> {
    player.set_current_media(media)
}

pub fn vlc_player_SetNextMedia(player: &VlcPlayer, media: Option<InputItem>) {
    player.set_next_media(media);
}

pub fn vlc_player_GetCurrentMedia(player: &VlcPlayer) -> Option<Arc<InputItem>> {
    player.get_current_media()
}

pub fn vlc_player_GetNextMedia(player: &VlcPlayer) -> Option<Arc<InputItem>> {
    player.get_next_media()
}

pub fn vlc_player_HoldCurrentMedia(player: &VlcPlayer) -> Option<Arc<InputItem>> {
    vlc_player_GetCurrentMedia(player)
}

pub fn vlc_player_Start(player: &VlcPlayer) -> VlcResult<()> {
    player.start()
}

pub fn vlc_player_Stop(player: &VlcPlayer) -> VlcResult<()> {
    player.stop()
}

pub fn vlc_player_Pause(player: &VlcPlayer) {
    player.pause();
}

pub fn vlc_player_Resume(player: &VlcPlayer) {
    player.resume();
}

pub fn vlc_player_NextVideoFrame(player: &VlcPlayer) {
    player.next_video_frame();
}

pub fn vlc_player_PreviousVideoFrame(player: &VlcPlayer) {
    player.previous_video_frame();
}

pub fn vlc_player_GetState(player: &VlcPlayer) -> VlcPlayerState {
    player.get_state()
}

pub fn vlc_player_GetError(player: &VlcPlayer) -> VlcPlayerError {
    player.get_error()
}

pub fn vlc_player_IsStarted(player: &VlcPlayer) -> bool {
    matches!(
        vlc_player_GetState(player),
        VlcPlayerState::Started | VlcPlayerState::Playing | VlcPlayerState::Paused
    )
}

pub fn vlc_player_IsPaused(player: &VlcPlayer) -> bool {
    vlc_player_GetState(player) == VlcPlayerState::Paused
}

pub fn vlc_player_TogglePause(player: &VlcPlayer) {
    if vlc_player_IsStarted(player) {
        if vlc_player_IsPaused(player) {
            vlc_player_Resume(player);
        } else {
            vlc_player_Pause(player);
        }
    }
}

pub fn vlc_player_GetCapabilities(player: &VlcPlayer) -> u32 {
    player.get_capabilities()
}

pub fn vlc_player_CanSeek(player: &VlcPlayer) -> bool {
    (vlc_player_GetCapabilities(player) & VLC_PLAYER_CAP_SEEK) != 0
}

pub fn vlc_player_CanPause(player: &VlcPlayer) -> bool {
    (vlc_player_GetCapabilities(player) & VLC_PLAYER_CAP_PAUSE) != 0
}

pub fn vlc_player_CanChangeRate(player: &VlcPlayer) -> bool {
    (vlc_player_GetCapabilities(player) & VLC_PLAYER_CAP_CHANGE_RATE) != 0
}

pub fn vlc_player_CanRewind(player: &VlcPlayer) -> bool {
    (vlc_player_GetCapabilities(player) & VLC_PLAYER_CAP_REWIND) != 0
}

pub fn vlc_player_GetRate(player: &VlcPlayer) -> f32 {
    player.get_rate()
}

pub fn vlc_player_ChangeRate(player: &VlcPlayer, rate: f32) {
    player.change_rate(rate);
}

pub fn vlc_player_IncrementRate(player: &VlcPlayer) {
    player.increment_rate();
}

pub fn vlc_player_DecrementRate(player: &VlcPlayer) {
    player.decrement_rate();
}

pub fn vlc_player_GetLength(player: &VlcPlayer) -> VlcTick {
    player.get_length()
}

pub fn vlc_player_GetTime(player: &VlcPlayer) -> VlcTick {
    player.get_time()
}

pub fn vlc_player_GetPosition(player: &VlcPlayer) -> f64 {
    player.get_position()
}

pub fn vlc_player_SeekByPos(
    player: &VlcPlayer,
    position: f64,
    speed: VlcPlayerSeekSpeed,
    whence: VlcPlayerWhence,
) {
    player.seek_by_pos(position, speed, whence);
}

pub fn vlc_player_SeekByTime(
    player: &VlcPlayer,
    time: VlcTick,
    speed: VlcPlayerSeekSpeed,
    whence: VlcPlayerWhence,
) {
    player.seek_by_time(time, speed, whence);
}

pub fn vlc_player_SetPosition(player: &VlcPlayer, position: f64) {
    vlc_player_SeekByPos(
        player,
        position,
        VlcPlayerSeekSpeed::Precise,
        VlcPlayerWhence::Absolute,
    );
}

pub fn vlc_player_SetPositionFast(player: &VlcPlayer, position: f64) {
    vlc_player_SeekByPos(
        player,
        position,
        VlcPlayerSeekSpeed::Fast,
        VlcPlayerWhence::Absolute,
    );
}

pub fn vlc_player_JumpPos(player: &VlcPlayer, jumppos: f64) {
    vlc_player_SeekByPos(
        player,
        jumppos,
        VlcPlayerSeekSpeed::Precise,
        VlcPlayerWhence::Relative,
    );
}

pub fn vlc_player_SetTime(player: &VlcPlayer, time: VlcTick) {
    vlc_player_SeekByTime(
        player,
        time,
        VlcPlayerSeekSpeed::Precise,
        VlcPlayerWhence::Absolute,
    );
}

pub fn vlc_player_SetTimeFast(player: &VlcPlayer, time: VlcTick) {
    vlc_player_SeekByTime(
        player,
        time,
        VlcPlayerSeekSpeed::Fast,
        VlcPlayerWhence::Absolute,
    );
}

pub fn vlc_player_JumpTime(player: &VlcPlayer, jumptime: VlcTick) {
    vlc_player_SeekByTime(
        player,
        jumptime,
        VlcPlayerSeekSpeed::Precise,
        VlcPlayerWhence::Relative,
    );
}

pub fn vlc_player_DisplayPosition(player: &VlcPlayer) {
    player.display_position();
}

pub fn vlc_player_SetAtoBLoop(player: &VlcPlayer, abloop: VlcPlayerAbLoop) -> VlcResult<()> {
    player.set_atob_loop(abloop)
}

pub fn vlc_player_SetAtoBLoopTime(
    player: &VlcPlayer,
    a_time: VlcTick,
    b_time: VlcTick,
) -> VlcResult<()> {
    player.set_atob_loop_time(a_time, b_time)
}

pub fn vlc_player_SetAtoBLoopPosition(
    player: &VlcPlayer,
    a_pos: f64,
    b_pos: f64,
) -> VlcResult<()> {
    player.set_atob_loop_position(a_pos, b_pos)
}

pub fn vlc_player_ResetAtoBLoop(player: &VlcPlayer) -> VlcResult<()> {
    player.reset_atob_loop()
}

pub fn vlc_player_GetAtoBLoop(player: &VlcPlayer) -> (VlcPlayerAbLoop, VlcTick, f64, VlcTick, f64) {
    player.get_atob_loop()
}

pub fn vlc_player_Navigate(player: &VlcPlayer, nav: VlcPlayerNav) {
    player.navigate(nav);
}

pub fn vlc_player_UpdateViewpoint(
    player: &VlcPlayer,
    viewpoint: &VlcViewpoint,
    whence: VlcPlayerWhence,
) {
    player.update_viewpoint(viewpoint, whence);
}

pub fn vlc_player_IsRecording(player: &VlcPlayer) -> bool {
    player.is_recording()
}

pub fn vlc_player_SetRecordingEnabled(
    player: &VlcPlayer,
    enabled: bool,
    dir_path: Option<&str>,
) {
    player.set_recording_enabled(enabled, dir_path);
}

pub fn vlc_player_ToggleRecording(player: &VlcPlayer) {
    vlc_player_SetRecordingEnabled(player, !vlc_player_IsRecording(player), None);
}

pub fn vlc_player_AddAssociatedMedia(
    player: &VlcPlayer,
    cat: EsCategory,
    uri: &str,
    select: bool,
    notify: bool,
    check_ext: bool,
) -> VlcResult<()> {
    player.add_associated_media(cat, uri, select, notify, check_ext)
}

pub fn vlc_player_GetSignal(player: &VlcPlayer) -> VlcResult<(f32, f32)> {
    player.get_signal()
}

pub fn vlc_player_GetStatistics(player: &VlcPlayer) -> Option<InputStats> {
    player.get_statistics()
}

pub fn vlc_player_RestorePlaybackPos(player: &VlcPlayer) {
    player.restore_playback_pos();
}

pub fn vlc_player_GetV4l2Object(player: &VlcPlayer) -> Option<VlcObject> {
    player.get_v4l2_object()
}

pub fn vlc_player_GetTitleList(player: &VlcPlayer) -> Option<VlcPlayerTitleList> {
    player.get_title_list()
}

pub fn vlc_player_GetSelectedTitleIdx(player: &VlcPlayer) -> isize {
    player.get_selected_title_idx()
}

pub fn vlc_player_GetSelectedTitle(player: &VlcPlayer) -> Option<VlcPlayerTitle> {
    let titles = vlc_player_GetTitleList(player)?;
    let selected_idx = vlc_player_GetSelectedTitleIdx(player);
    if selected_idx < 0 {
        return None;
    }
    vlc_player_title_list_GetAt(&titles, selected_idx as usize).cloned()
}

pub fn vlc_player_SelectTitleIdx(player: &VlcPlayer, index: usize) {
    player.select_title_idx(index);
}

pub fn vlc_player_SelectTitle(player: &VlcPlayer, title: &VlcPlayerTitle) {
    player.select_title(title);
}

pub fn vlc_player_SelectChapter(
    player: &VlcPlayer,
    title: &VlcPlayerTitle,
    chapter_idx: usize,
) {
    player.select_chapter(title, chapter_idx);
}

pub fn vlc_player_SelectNextTitle(player: &VlcPlayer) {
    player.select_next_title();
}

pub fn vlc_player_SelectPrevTitle(player: &VlcPlayer) {
    player.select_prev_title();
}

pub fn vlc_player_GetSelectedChapterIdx(player: &VlcPlayer) -> isize {
    player.get_selected_chapter_idx()
}

pub fn vlc_player_GetSelectedChapter(player: &VlcPlayer) -> Option<VlcPlayerChapter> {
    let title = vlc_player_GetSelectedTitle(player)?;
    if title.chapters.is_empty() {
        return None;
    }
    let chapter_idx = vlc_player_GetSelectedChapterIdx(player);
    if chapter_idx >= 0 {
        title.chapters.get(chapter_idx as usize).cloned()
    } else {
        None
    }
}

pub fn vlc_player_SelectChapterIdx(player: &VlcPlayer, index: usize) {
    player.select_chapter_idx(index);
}

pub fn vlc_player_SelectNextChapter(player: &VlcPlayer) {
    player.select_next_chapter();
}

pub fn vlc_player_SelectPrevChapter(player: &VlcPlayer) {
    player.select_prev_chapter();
}

pub fn vlc_player_GetProgramCount(player: &VlcPlayer) -> usize {
    player.get_program_count()
}

pub fn vlc_player_GetProgramAt(player: &VlcPlayer, index: usize) -> Option<VlcPlayerProgram> {
    player.get_program_at(index)
}

pub fn vlc_player_GetProgram(player: &VlcPlayer, group_id: i32) -> Option<VlcPlayerProgram> {
    player.get_program(group_id)
}

pub fn vlc_player_SelectProgram(player: &VlcPlayer, group_id: i32) {
    player.select_program(group_id);
}

pub fn vlc_player_SelectNextProgram(player: &VlcPlayer) {
    player.select_next_program();
}

pub fn vlc_player_SelectPrevProgram(player: &VlcPlayer) {
    player.select_prev_program();
}

pub fn vlc_player_GetSelectedProgram(player: &VlcPlayer) -> Option<VlcPlayerProgram> {
    let count = vlc_player_GetProgramCount(player);
    for i in 0..count {
        if let Some(program) = vlc_player_GetProgramAt(player, i) {
            if program.selected {
                return Some(program);
            }
        }
    }
    None
}

pub fn vlc_player_GetTrackCount(player: &VlcPlayer, cat: EsCategory) -> usize {
    player.get_track_count(cat)
}

pub fn vlc_player_GetTrackAt(
    player: &VlcPlayer,
    cat: EsCategory,
    index: usize,
) -> Option<VlcPlayerTrack> {
    player.get_track_at(cat, index)
}

pub fn vlc_player_GetVideoTrackCount(player: &VlcPlayer) -> usize {
    vlc_player_GetTrackCount(player, EsCategory::Video)
}

pub fn vlc_player_GetVideoTrackAt(player: &VlcPlayer, index: usize) -> Option<VlcPlayerTrack> {
    vlc_player_GetTrackAt(player, EsCategory::Video, index)
}

pub fn vlc_player_GetAudioTrackCount(player: &VlcPlayer) -> usize {
    vlc_player_GetTrackCount(player, EsCategory::Audio)
}

pub fn vlc_player_GetAudioTrackAt(player: &VlcPlayer, index: usize) -> Option<VlcPlayerTrack> {
    vlc_player_GetTrackAt(player, EsCategory::Audio, index)
}

pub fn vlc_player_GetSubtitleTrackCount(player: &VlcPlayer) -> usize {
    vlc_player_GetTrackCount(player, EsCategory::Spu)
}

pub fn vlc_player_GetSubtitleTrackAt(player: &VlcPlayer, index: usize) -> Option<VlcPlayerTrack> {
    vlc_player_GetTrackAt(player, EsCategory::Spu, index)
}

pub fn vlc_player_GetTrack(player: &VlcPlayer, es_id: &VlcEsId) -> Option<VlcPlayerTrack> {
    player.get_track(es_id)
}

pub fn vlc_player_GetEsIdVout(
    player: &VlcPlayer,
    es_id: &VlcEsId,
) -> Option<(VoutThread, VlcVoutOrder)> {
    player.get_es_id_vout(es_id)
}

pub fn vlc_player_GetEsIdFromVout(player: &VlcPlayer, vout: &VoutThread) -> Option<Arc<VlcEsId>> {
    player.get_es_id_from_vout(vout)
}

pub fn vlc_player_GetSelectedTrack(player: &VlcPlayer, cat: EsCategory) -> Option<VlcPlayerTrack> {
    let count = vlc_player_GetTrackCount(player, cat);
    for i in 0..count {
        if let Some(track) = vlc_player_GetTrackAt(player, cat, i) {
            if track.selected {
                return Some(track);
            }
        }
    }
    None
}

pub fn vlc_player_SelectTracksByStringIds(
    player: &VlcPlayer,
    cat: EsCategory,
    str_ids: Option<&str>,
) {
    player.select_tracks_by_string_ids(cat, str_ids);
}

pub fn vlc_player_SelectEsId(
    player: &VlcPlayer,
    es_id: &VlcEsId,
    policy: VlcPlayerSelectPolicy,
) -> u32 {
    player.select_es_id(es_id, policy)
}

pub fn vlc_player_SelectTrack(
    player: &VlcPlayer,
    track: &VlcPlayerTrack,
    policy: VlcPlayerSelectPolicy,
) -> u32 {
    vlc_player_SelectEsId(player, &track.es_id, policy)
}

pub fn vlc_player_SelectEsIdList(
    player: &VlcPlayer,
    cat: EsCategory,
    es_id_list: &[&VlcEsId],
) -> u32 {
    player.select_es_id_list(cat, es_id_list)
}

pub fn vlc_player_CycleTrack(
    player: &VlcPlayer,
    cat: EsCategory,
    vout_order: VlcVoutOrder,
    next: bool,
) {
    player.cycle_track(cat, vout_order, next);
}

pub fn vlc_player_SelectNextTrack(
    player: &VlcPlayer,
    cat: EsCategory,
    vout_order: VlcVoutOrder,
) {
    vlc_player_CycleTrack(player, cat, vout_order, true);
}

pub fn vlc_player_SelectPrevTrack(
    player: &VlcPlayer,
    cat: EsCategory,
    vout_order: VlcVoutOrder,
) {
    vlc_player_CycleTrack(player, cat, vout_order, false);
}

pub fn vlc_player_UnselectEsId(player: &VlcPlayer, es_id: &VlcEsId) {
    player.unselect_es_id(es_id);
}

pub fn vlc_player_UnselectTrack(player: &VlcPlayer, track: &VlcPlayerTrack) {
    vlc_player_UnselectEsId(player, &track.es_id);
}

pub fn vlc_player_UnselectTrackCategory(player: &VlcPlayer, cat: EsCategory) {
    let count = vlc_player_GetTrackCount(player, cat);
    let mut selected = Vec::new();
    for i in 0..count {
        if let Some(track) = vlc_player_GetTrackAt(player, cat, i) {
            if track.selected {
                selected.push(track);
            }
        }
    }
    for track in selected {
        vlc_player_UnselectTrack(player, &track);
    }
}

pub fn vlc_player_RestartEsId(player: &VlcPlayer, es_id: &VlcEsId) {
    player.restart_es_id(es_id);
}

pub fn vlc_player_RestartTrack(player: &VlcPlayer, track: &VlcPlayerTrack) {
    vlc_player_RestartEsId(player, &track.es_id);
}

pub fn vlc_player_RestartTrackCategory(player: &VlcPlayer, cat: EsCategory) {
    let count = vlc_player_GetTrackCount(player, cat);
    for i in 0..count {
        if let Some(track) = vlc_player_GetTrackAt(player, cat, i) {
            if track.selected {
                vlc_player_RestartTrack(player, &track);
            }
        }
    }
}

pub fn vlc_player_SelectCategoryLanguage(
    player: &VlcPlayer,
    cat: EsCategory,
    lang: Option<&str>,
) {
    player.select_category_language(cat, lang);
}

pub fn vlc_player_GetCategoryLanguage(player: &VlcPlayer, cat: EsCategory) -> Option<String> {
    player.get_category_language(cat)
}

pub fn vlc_player_SelectAudioLanguage(player: &VlcPlayer, lang: Option<&str>) {
    vlc_player_SelectCategoryLanguage(player, EsCategory::Audio, lang);
}

pub fn vlc_player_SelectSubtitleLanguage(player: &VlcPlayer, lang: Option<&str>) {
    vlc_player_SelectCategoryLanguage(player, EsCategory::Spu, lang);
}

pub fn vlc_player_SetTrackCategoryEnabled(player: &VlcPlayer, cat: EsCategory, enabled: bool) {
    player.set_track_category_enabled(cat, enabled);
}

pub fn vlc_player_IsTrackCategoryEnabled(player: &VlcPlayer, cat: EsCategory) -> bool {
    player.is_track_category_enabled(cat)
}

pub fn vlc_player_SetVideoEnabled(player: &VlcPlayer, enabled: bool) {
    vlc_player_SetTrackCategoryEnabled(player, EsCategory::Video, enabled);
}

pub fn vlc_player_IsVideoEnabled(player: &VlcPlayer) -> bool {
    vlc_player_IsTrackCategoryEnabled(player, EsCategory::Video)
}

pub fn vlc_player_SetAudioEnabled(player: &VlcPlayer, enabled: bool) {
    vlc_player_SetTrackCategoryEnabled(player, EsCategory::Audio, enabled);
}

pub fn vlc_player_IsAudioEnabled(player: &VlcPlayer) -> bool {
    vlc_player_IsTrackCategoryEnabled(player, EsCategory::Audio)
}

pub fn vlc_player_SetSubtitleEnabled(player: &VlcPlayer, enabled: bool) {
    vlc_player_SetTrackCategoryEnabled(player, EsCategory::Spu, enabled);
}

pub fn vlc_player_IsSubtitleEnabled(player: &VlcPlayer) -> bool {
    vlc_player_IsTrackCategoryEnabled(player, EsCategory::Spu)
}

pub fn vlc_player_ToggleSubtitle(player: &VlcPlayer) {
    let enabled = !vlc_player_IsSubtitleEnabled(player);
    vlc_player_SetSubtitleEnabled(player, enabled);
}

pub fn vlc_player_SetSubtitleTextScale(player: &VlcPlayer, scale: u32) {
    player.set_subtitle_text_scale(scale);
}

pub fn vlc_player_GetSubtitleTextScale(player: &VlcPlayer) -> u32 {
    player.get_subtitle_text_scale()
}

pub fn vlc_player_GetCategoryDelay(player: &VlcPlayer, cat: EsCategory) -> VlcTick {
    player.get_category_delay(cat)
}

pub fn vlc_player_SetCategoryDelay(
    player: &VlcPlayer,
    cat: EsCategory,
    delay: VlcTick,
    whence: VlcPlayerWhence,
) -> VlcResult<()> {
    player.set_category_delay(cat, delay, whence)
}

pub fn vlc_player_GetEsIdDelay(player: &VlcPlayer, es_id: &VlcEsId) -> VlcTick {
    player.get_es_id_delay(es_id)
}

pub fn vlc_player_SetEsIdDelay(
    player: &VlcPlayer,
    es_id: &VlcEsId,
    delay: VlcTick,
    whence: VlcPlayerWhence,
) -> VlcResult<()> {
    player.set_es_id_delay(es_id, delay, whence)
}

pub fn vlc_player_GetAudioDelay(player: &VlcPlayer) -> VlcTick {
    vlc_player_GetCategoryDelay(player, EsCategory::Audio)
}

pub fn vlc_player_SetAudioDelay(
    player: &VlcPlayer,
    delay: VlcTick,
    whence: VlcPlayerWhence,
) {
    let _ = vlc_player_SetCategoryDelay(player, EsCategory::Audio, delay, whence);
}

pub fn vlc_player_GetVideoDelay(player: &VlcPlayer) -> VlcTick {
    vlc_player_GetCategoryDelay(player, EsCategory::Video)
}

pub fn vlc_player_SetVideoDelay(
    player: &VlcPlayer,
    delay: VlcTick,
    whence: VlcPlayerWhence,
) {
    let _ = vlc_player_SetCategoryDelay(player, EsCategory::Video, delay, whence);
}

pub fn vlc_player_GetSubtitleDelay(player: &VlcPlayer) -> VlcTick {
    vlc_player_GetCategoryDelay(player, EsCategory::Spu)
}

pub fn vlc_player_SetSubtitleDelay(
    player: &VlcPlayer,
    delay: VlcTick,
    whence: VlcPlayerWhence,
) {
    let _ = vlc_player_SetCategoryDelay(player, EsCategory::Spu, delay, whence);
}

pub fn vlc_player_SetAssociatedSubsFPS(player: &VlcPlayer, fps: f32) {
    player.set_associated_subs_fps(fps);
}

pub fn vlc_player_GetAssociatedSubsFPS(player: &VlcPlayer) -> f32 {
    player.get_associated_subs_fps()
}

pub fn vlc_player_HasTeletextMenu(player: &VlcPlayer) -> bool {
    player.has_teletext_menu()
}

pub fn vlc_player_SetTeletextEnabled(player: &VlcPlayer, enabled: bool) {
    player.set_teletext_enabled(enabled);
}

pub fn vlc_player_IsTeletextEnabled(player: &VlcPlayer) -> bool {
    player.is_teletext_enabled()
}

pub fn vlc_player_SelectTeletextPage(player: &VlcPlayer, page: u32) {
    player.select_teletext_page(page);
}

pub fn vlc_player_GetTeletextPage(player: &VlcPlayer) -> u32 {
    player.get_teletext_page()
}

pub fn vlc_player_SetTeletextTransparency(player: &VlcPlayer, enabled: bool) {
    player.set_teletext_transparency(enabled);
}

pub fn vlc_player_IsTeletextTransparent(player: &VlcPlayer) -> bool {
    player.is_teletext_transparent()
}

pub fn vlc_player_SetRenderer(player: &VlcPlayer, renderer: Option<VlcRendererItem>) {
    player.set_renderer(renderer);
}

pub fn vlc_player_GetRenderer(player: &VlcPlayer) -> Option<Arc<VlcRendererItem>> {
    player.get_renderer()
}

pub fn vlc_player_AddMetadataListener(
    player: &VlcPlayer,
    option: VlcPlayerMetadataOption,
    cbs: Arc<dyn VlcPlayerMetadataCallbacks>,
) -> VlcPlayerMetadataListenerId {
    player.add_metadata_listener(option, cbs)
}

pub fn vlc_player_RemoveMetadataListener(
    player: &VlcPlayer,
    listener_id: VlcPlayerMetadataListenerId,
) {
    player.remove_metadata_listener(listener_id);
}

pub fn vlc_player_aout_Hold(player: &VlcPlayer) -> Option<AudioOutput> {
    player.aout_hold()
}

pub fn vlc_player_aout_Reset(player: &VlcPlayer) {
    player.aout_reset();
}

pub fn vlc_player_aout_AddListener(
    player: &VlcPlayer,
    cbs: Arc<dyn VlcPlayerAoutCallbacks>,
) -> VlcPlayerAoutListenerId {
    player.aout_add_listener(cbs)
}

pub fn vlc_player_aout_RemoveListener(
    player: &VlcPlayer,
    listener_id: VlcPlayerAoutListenerId,
) {
    player.aout_remove_listener(listener_id);
}

pub fn vlc_player_aout_GetVolume(player: &VlcPlayer) -> f32 {
    player.aout_get_volume()
}

pub fn vlc_player_aout_SetVolume(player: &VlcPlayer, volume: f32) -> VlcResult<()> {
    player.aout_set_volume(volume)
}

pub fn vlc_player_aout_IncrementVolume(player: &VlcPlayer, steps: i32) -> VlcResult<f32> {
    player.aout_increment_volume(steps)
}

pub fn vlc_player_aout_DecrementVolume(player: &VlcPlayer, steps: i32) -> VlcResult<f32> {
    vlc_player_aout_IncrementVolume(player, -steps)
}

pub fn vlc_player_aout_IsMuted(player: &VlcPlayer) -> i32 {
    player.aout_is_muted()
}

pub fn vlc_player_aout_Mute(player: &VlcPlayer, mute: bool) -> VlcResult<()> {
    player.aout_mute(mute)
}

pub fn vlc_player_aout_ToggleMute(player: &VlcPlayer) -> VlcResult<()> {
    vlc_player_aout_Mute(player, vlc_player_aout_IsMuted(player) == 0)
}

pub fn vlc_player_aout_EnableFilter(
    player: &VlcPlayer,
    name: &str,
    add: bool,
) -> VlcResult<()> {
    player.aout_enable_filter(name, add)
}

pub fn vlc_player_vout_Hold(player: &VlcPlayer) -> Option<VoutThread> {
    player.vout_hold()
}

pub fn vlc_player_vout_HoldAll(player: &VlcPlayer) -> Vec<VoutThread> {
    player.vout_hold_all()
}

pub fn vlc_player_vout_AddListener(
    player: &VlcPlayer,
    cbs: Arc<dyn VlcPlayerVoutCallbacks>,
) -> VlcPlayerVoutListenerId {
    player.vout_add_listener(cbs)
}

pub fn vlc_player_vout_RemoveListener(
    player: &VlcPlayer,
    listener_id: VlcPlayerVoutListenerId,
) {
    player.vout_remove_listener(listener_id);
}

pub fn vlc_player_vout_IsFullscreen(player: &VlcPlayer) -> bool {
    player.vout_is_fullscreen()
}

pub fn vlc_player_vout_SetFullscreen(player: &VlcPlayer, enabled: bool) {
    player.vout_set_fullscreen(enabled);
}

pub fn vlc_player_vout_ToggleFullscreen(player: &VlcPlayer) {
    vlc_player_vout_SetFullscreen(player, !vlc_player_vout_IsFullscreen(player));
}

pub fn vlc_player_vout_IsWallpaperModeEnabled(player: &VlcPlayer) -> bool {
    player.vout_is_wallpaper_mode_enabled()
}

pub fn vlc_player_vout_SetWallpaperModeEnabled(player: &VlcPlayer, enabled: bool) {
    player.vout_set_wallpaper_mode_enabled(enabled);
}

pub fn vlc_player_vout_ToggleWallpaperMode(player: &VlcPlayer) {
    vlc_player_vout_SetWallpaperModeEnabled(
        player,
        !vlc_player_vout_IsWallpaperModeEnabled(player),
    );
}

pub fn vlc_player_vout_Snapshot(player: &VlcPlayer) {
    player.vout_snapshot();
}

pub fn vlc_player_osd_Message(player: &VlcPlayer, msg: &str) {
    player.osd_message(msg);
}

pub fn vlc_player_AddListener(
    player: &VlcPlayer,
    cbs: Arc<dyn VlcPlayerCallbacks>,
) -> VlcPlayerListenerId {
    player.add_listener(cbs)
}

pub fn vlc_player_RemoveListener(player: &VlcPlayer, listener_id: VlcPlayerListenerId) {
    player.remove_listener(listener_id);
}

pub fn vlc_player_AddTimer(
    player: &VlcPlayer,
    min_period: VlcTick,
    cbs: Arc<dyn VlcPlayerTimerCallbacks>,
) -> VlcPlayerTimerId {
    player.add_timer(min_period, cbs)
}

pub fn vlc_player_AddSmpteTimer(
    player: &VlcPlayer,
    cbs: Arc<dyn VlcPlayerTimerSmpteCallbacks>,
) -> VlcPlayerTimerId {
    player.add_smpte_timer(cbs)
}

pub fn vlc_player_RemoveTimer(player: &VlcPlayer, timer: VlcPlayerTimerId) {
    player.remove_timer(timer);
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    struct StateRecorder {
        states: StdMutex<Vec<VlcPlayerState>>,
        media_changes: StdMutex<Vec<Option<String>>>,
    }

    impl StateRecorder {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                states: StdMutex::new(Vec::new()),
                media_changes: StdMutex::new(Vec::new()),
            })
        }
    }

    impl VlcPlayerCallbacks for StateRecorder {
        fn on_current_media_changed(&self, _player: &VlcPlayer, new_media: Option<&InputItem>) {
            self.media_changes
                .lock()
                .unwrap()
                .push(new_media.map(|m| m.uri.clone()));
        }

        fn on_state_changed(&self, _player: &VlcPlayer, new_state: VlcPlayerState) {
            self.states.lock().unwrap().push(new_state);
        }
    }

    #[test]
    fn state_machine_and_gapless_playback_transitions() {
        let player = vlc_player_New(None, VLC_PLAYER_LOCK_REENTRANT);
        let rec = StateRecorder::new();
        let lid = vlc_player_AddListener(&player, rec.clone());

        assert_eq!(vlc_player_GetState(&player), VLC_PLAYER_STATE_STOPPED);
        assert!(!vlc_player_IsStarted(&player));

        let mut item1 = InputItem::new("file:///movie1.mkv", "Movie 1");
        item1.duration = vlc_tick_from_sec(120);
        vlc_player_SetCurrentMedia(&player, Some(item1)).unwrap();
        vlc_player_Start(&player).unwrap();
        assert!(vlc_player_IsStarted(&player));
        assert_eq!(vlc_player_GetState(&player), VLC_PLAYER_STATE_PLAYING);

        vlc_player_TogglePause(&player);
        assert!(vlc_player_IsPaused(&player));
        vlc_player_TogglePause(&player);
        assert_eq!(vlc_player_GetState(&player), VLC_PLAYER_STATE_PLAYING);

        // Queue next media for gapless transition at EOS.
        let mut item2 = InputItem::new("file:///movie2.mkv", "Movie 2");
        item2.duration = vlc_tick_from_sec(60);
        vlc_player_SetNextMedia(&player, Some(item2));
        player.notify_eos();
        assert_eq!(vlc_player_GetState(&player), VLC_PLAYER_STATE_PLAYING);
        assert_eq!(
            vlc_player_HoldCurrentMedia(&player).unwrap().uri,
            "file:///movie2.mkv"
        );

        vlc_player_Stop(&player).unwrap();
        assert_eq!(vlc_player_GetState(&player), VLC_PLAYER_STATE_STOPPED);

        let recorded_states = rec.states.lock().unwrap().clone();
        assert_eq!(
            recorded_states,
            vec![
                VLC_PLAYER_STATE_STARTED,
                VLC_PLAYER_STATE_PLAYING,
                VLC_PLAYER_STATE_PAUSED,
                VLC_PLAYER_STATE_PLAYING,
                VLC_PLAYER_STATE_STOPPING,
                VLC_PLAYER_STATE_STOPPED,
            ]
        );
        let recorded_media = rec.media_changes.lock().unwrap().clone();
        assert_eq!(
            recorded_media,
            vec![
                Some("file:///movie1.mkv".to_owned()),
                Some("file:///movie2.mkv".to_owned()),
            ]
        );

        vlc_player_RemoveListener(&player, lid);
    }

    #[test]
    fn track_selection_policy_and_cycling() {
        let player = vlc_player_New(None, VLC_PLAYER_LOCK_NORMAL);
        let sub0 = Arc::new(VlcEsId::new(1, "spu/0", EsCategory::Spu));
        let sub1 = Arc::new(VlcEsId::new(2, "spu/1", EsCategory::Spu));
        let sub2 = Arc::new(VlcEsId::new(3, "spu/2", EsCategory::Spu));

        for (idx, id) in [&sub0, &sub1, &sub2].iter().enumerate() {
            player.add_track(VlcPlayerTrack {
                es_id: Arc::clone(id),
                name: format!("Subtitle {idx}"),
                fmt: EsFormat {
                    category: EsCategory::Spu,
                    ..EsFormat::default()
                },
                selected: false,
            });
        }

        // Simultaneous policy allows up to 2 subtitle tracks.
        assert_eq!(
            vlc_player_SelectEsId(&player, &sub0, VLC_PLAYER_SELECT_SIMULTANEOUS),
            1
        );
        assert_eq!(
            vlc_player_SelectEsId(&player, &sub1, VLC_PLAYER_SELECT_SIMULTANEOUS),
            2
        );
        // Selecting a 3rd simultaneously evicts the oldest (sub0), keeping count at 2.
        assert_eq!(
            vlc_player_SelectEsId(&player, &sub2, VLC_PLAYER_SELECT_SIMULTANEOUS),
            2
        );
        assert!(!vlc_player_GetTrack(&player, &sub0).unwrap().selected);
        assert!(vlc_player_GetTrack(&player, &sub1).unwrap().selected);
        assert!(vlc_player_GetTrack(&player, &sub2).unwrap().selected);

        // Unselect all and verify CycleTrack wrap-around (none -> 0 -> 1 -> 2 -> none -> 0).
        vlc_player_UnselectTrackCategory(&player, EsCategory::Spu);
        assert!(vlc_player_GetSelectedTrack(&player, EsCategory::Spu).is_none());

        vlc_player_SelectNextTrack(&player, EsCategory::Spu, VlcVoutOrder::Primary);
        assert_eq!(
            *vlc_player_GetSelectedTrack(&player, EsCategory::Spu)
                .unwrap()
                .es_id,
            *sub0
        );
        vlc_player_SelectNextTrack(&player, EsCategory::Spu, VlcVoutOrder::Primary);
        vlc_player_SelectNextTrack(&player, EsCategory::Spu, VlcVoutOrder::Primary);
        assert_eq!(
            *vlc_player_GetSelectedTrack(&player, EsCategory::Spu)
                .unwrap()
                .es_id,
            *sub2
        );
        vlc_player_SelectNextTrack(&player, EsCategory::Spu, VlcVoutOrder::Primary);
        assert!(vlc_player_GetSelectedTrack(&player, EsCategory::Spu).is_none());
    }

    #[test]
    fn ab_loop_titles_chapters_and_controls() {
        let player = vlc_player_New(None, VLC_PLAYER_LOCK_REENTRANT);
        let mut item = InputItem::new("file:///disc.iso", "Disc");
        item.duration = vlc_tick_from_sec(100);
        vlc_player_SetCurrentMedia(&player, Some(item)).unwrap();
        vlc_player_Start(&player).unwrap();

        // A-to-B loop validation & state.
        assert!(vlc_player_SetAtoBLoop(&player, VLC_PLAYER_ABLOOP_B).is_err());
        assert!(
            vlc_player_SetAtoBLoopTime(&player, vlc_tick_from_sec(20), vlc_tick_from_sec(10))
                .is_err()
        );
        vlc_player_SetAtoBLoopTime(&player, vlc_tick_from_sec(10), vlc_tick_from_sec(25)).unwrap();
        let (st, a_t, a_p, b_t, b_p) = vlc_player_GetAtoBLoop(&player);
        assert_eq!(st, VLC_PLAYER_ABLOOP_B);
        assert_eq!(a_t, vlc_tick_from_sec(10));
        assert_eq!(b_t, vlc_tick_from_sec(25));
        assert!((a_p - 0.1).abs() < 1e-6);
        assert!((b_p - 0.25).abs() < 1e-6);
        vlc_player_ResetAtoBLoop(&player).unwrap();
        assert_eq!(vlc_player_GetAtoBLoop(&player).0, VLC_PLAYER_ABLOOP_NONE);

        // Titles & chapters.
        let titles = VlcPlayerTitleList::new(vec![VlcPlayerTitle {
            name: "Main Feature".to_owned(),
            length: vlc_tick_from_sec(100),
            flags: VLC_PLAYER_TITLE_MAIN,
            chapters: vec![
                VlcPlayerChapter {
                    name: "Intro".to_owned(),
                    time: VLC_TICK_0,
                },
                VlcPlayerChapter {
                    name: "Act I".to_owned(),
                    time: vlc_tick_from_sec(30),
                },
            ],
        }]);
        player.set_titles(Some(titles));
        vlc_player_SelectTitleIdx(&player, 0);
        assert_eq!(vlc_player_GetSelectedTitle(&player).unwrap().name, "Main Feature");
        vlc_player_SelectNextChapter(&player);
        assert_eq!(vlc_player_GetSelectedChapter(&player).unwrap().name, "Act I");

        // Subtitle scale clamping and teletext constants.
        vlc_player_SetSubtitleTextScale(&player, 999);
        assert_eq!(vlc_player_GetSubtitleTextScale(&player), 500);
        vlc_player_SetSubtitleTextScale(&player, 1);
        assert_eq!(vlc_player_GetSubtitleTextScale(&player), 10);

        player.set_has_teletext_menu(true);
        vlc_player_SelectTeletextPage(&player, 250);
        assert_eq!(vlc_player_GetTeletextPage(&player), 250);
        vlc_player_SelectTeletextPage(&player, VLC_PLAYER_TELETEXT_KEY_INDEX);
        assert_eq!(vlc_player_GetTeletextPage(&player), 100);
        assert_eq!(VLC_PLAYER_TELETEXT_KEY_RED, (b'r' as u32) << 16);
    }

    #[test]
    fn timer_interpolation_and_next_interval() {
        let point = VlcPlayerTimerPoint {
            position: 0.25,
            rate: 2.0,
            ts: VLC_TICK_0 + vlc_tick_from_sec(10),
            length: vlc_tick_from_sec(40),
            live: false,
            system_date: 1_000_000,
        };

        // 1.5s elapsed in system time at 2.0x rate => +3.0s media time => 13.0s.
        let system_now = 2_500_000;
        let (ts, pos) = vlc_player_timer_point_Interpolate(&point, system_now).unwrap();
        assert_eq!(ts, VLC_TICK_0 + vlc_tick_from_sec(13));
        assert!((pos - 0.325).abs() < 1e-6);

        // Next 1s media boundary from 13.0s is 14.0s (+1s media / 2.0 rate = +0.5s sys).
        let next_sys = vlc_player_timer_point_GetNextIntervalDate(
            &point,
            system_now,
            ts,
            vlc_tick_from_sec(1),
        );
        assert_eq!(next_sys, 3_000_000);

        // Paused timer point (system_date == i64::MAX) returns exact stored ts/pos.
        let paused = VlcPlayerTimerPoint {
            system_date: i64::MAX,
            ..point
        };
        let (pts, ppos) = vlc_player_timer_point_Interpolate(&paused, 9_999_999).unwrap();
        assert_eq!(pts, point.ts);
        assert!((ppos - 0.25).abs() < 1e-6);
        assert_eq!(
            vlc_player_timer_point_GetNextIntervalDate(&paused, 9_999_999, pts, CLOCK_FREQ),
            VLC_TICK_INVALID
        );

        // Invalid/negative interpolated timestamp returns Err.
        assert!(vlc_player_timer_point_Interpolate(&point, -50_000_000).is_err());
    }

    #[test]
    fn category_and_es_delays_plus_aout_vout() {
        let player = vlc_player_New(None, VLC_PLAYER_LOCK_NORMAL);
        assert!(vlc_player_SetCategoryDelay(
            &player,
            EsCategory::Video,
            vlc_tick_from_ms(100),
            VLC_PLAYER_WHENCE_ABSOLUTE
        )
        .is_err());
        vlc_player_SetAudioDelay(&player, vlc_tick_from_ms(150), VLC_PLAYER_WHENCE_ABSOLUTE);
        vlc_player_SetAudioDelay(&player, vlc_tick_from_ms(-50), VLC_PLAYER_WHENCE_RELATIVE);
        assert_eq!(vlc_player_GetAudioDelay(&player), vlc_tick_from_ms(100));

        let aud = VlcEsId::new(10, "audio/0", EsCategory::Audio);
        assert_eq!(vlc_player_GetEsIdDelay(&player, &aud), VLC_PLAYER_DELAY_NONE);
        vlc_player_SetEsIdDelay(
            &player,
            &aud,
            vlc_tick_from_ms(200),
            VLC_PLAYER_WHENCE_ABSOLUTE,
        )
        .unwrap();
        assert_eq!(vlc_player_GetEsIdDelay(&player, &aud), vlc_tick_from_ms(200));
        vlc_player_SetEsIdDelay(
            &player,
            &aud,
            VLC_PLAYER_DELAY_NONE,
            VLC_PLAYER_WHENCE_ABSOLUTE,
        )
        .unwrap();
        assert_eq!(vlc_player_GetEsIdDelay(&player, &aud), VLC_PLAYER_DELAY_NONE);

        // Volume & mute & fullscreen toggles.
        vlc_player_aout_SetVolume(&player, 1.5).unwrap();
        assert!((vlc_player_aout_GetVolume(&player) - 1.5).abs() < 1e-6);
        vlc_player_aout_ToggleMute(&player).unwrap();
        assert_eq!(vlc_player_aout_IsMuted(&player), 1);

        vlc_player_vout_ToggleFullscreen(&player);
        assert!(vlc_player_vout_IsFullscreen(&player));
        vlc_player_vout_ToggleWallpaperMode(&player);
        assert!(vlc_player_vout_IsWallpaperModeEnabled(&player));
    }

    #[test]
    fn cond_wait_and_es_id_vout_lookup() {
        let player = vlc_player_New(None, VLC_PLAYER_LOCK_NORMAL);

        // Verify vlc_player_GetEsIdVout for unselected vs selected video track.
        let vid = Arc::new(VlcEsId::new(42, "video/0", EsCategory::Video));
        player.add_track(VlcPlayerTrack {
            es_id: Arc::clone(&vid),
            name: "Main Video".to_owned(),
            fmt: EsFormat {
                category: EsCategory::Video,
                ..EsFormat::default()
            },
            selected: false,
        });
        assert!(vlc_player_GetEsIdVout(&player, &vid).is_none());
        assert_eq!(
            vlc_player_SelectEsId(&player, &vid, VLC_PLAYER_SELECT_EXCLUSIVE),
            1
        );
        let (vout, order) = vlc_player_GetEsIdVout(&player, &vid).unwrap();
        assert_eq!(order, VlcVoutOrder::Primary);
        assert_eq!(vout.order, VlcVoutOrder::Primary);
        assert_eq!(*vlc_player_GetEsIdFromVout(&player, &vout).unwrap(), *vid);

        // Verify vlc_player_CondWait temporarily releases player lock and preserves guard lifetime.
        let state = Arc::new((StdMutex::new(false), Condvar::new()));
        let state_bg = Arc::clone(&state);
        let player_bg = Arc::clone(&player);

        vlc_player_Lock(&player);
        let bg = thread::spawn(move || {
            vlc_player_Lock(&player_bg);
            vlc_player_Unlock(&player_bg);
            let mut ready = state_bg.0.lock().unwrap();
            *ready = true;
            state_bg.1.notify_one();
        });

        let mut ready = state.0.lock().unwrap();
        while !*ready {
            ready = vlc_player_CondWait(&player, &state.1, ready);
        }
        assert!(*ready);
        drop(ready);
        vlc_player_Unlock(&player);
        bg.join().unwrap();
    }
}
