//! Pure-Rust port of `videolan/vlc` `lib/media_player.c` (and coupled definitions
//! from `lib/media_player_internal.h` and `include/vlc/libvlc_media_player.h`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `lib/media_player.c`
//! - Copyright (C) 2005-2015 VLC authors and VideoLAN
//! - Copyright (C) 2020-2026 Alexandre Janniaux <ajanni@videolabs.io>
//! - Authors: Clément Stenac <zorglub@videolan.org>
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)
//!
//! This module implements LibVLC media player lifecycle, reentrant locking and
//! condition signaling, VLC variable setup and vout/aout callback switching,
//! playback/seek/rate/A-B loop controls, title/chapter/track/program management,
//! equalizer configuration, media roles, recording, and high-precision watch-time
//! interpolation in 100% self-contained safe Rust.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

use crate::prelude::*;

/// Reserved ES ID constant (`ES_INIT` in `lib/media_player.c`; `-1` is reserved for deselect).
pub const ES_INIT: i32 = -2;

/// Maximum number of equalizer bands (`EQZ_BANDS_MAX` in `equalizer_presets.h`).
pub const EQZ_BANDS_MAX: usize = 10;

/// Maximum formatted size of one equalizer band value `" %.07f"` (`EQZ_BAND_VALUE_SIZE`).
pub const EQZ_BAND_VALUE_SIZE: usize = 12;

/// Number of built-in equalizer presets (`NB_PRESETS` in `equalizer_presets.h`).
pub const NB_EQZ_PRESETS: usize = 18;

/// Subpicture region alignment flags (`SUBPICTURE_ALIGN_*` in `include/vlc_subpicture.h`).
pub const SUBPICTURE_ALIGN_LEFT: u8 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: u8 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: u8 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: u8 = 0x8;
pub const SUBPICTURE_ALIGN_MASK: u8 =
    SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM;

/// Title flags (`VLC_PLAYER_TITLE_*` and `libvlc_title_*`).
pub const LIBVLC_TITLE_MENU: u32 = 0x01;
pub const LIBVLC_TITLE_INTERACTIVE: u32 = 0x02;
pub const VLC_PLAYER_TITLE_MENU: u32 = 0x01;
pub const VLC_PLAYER_TITLE_INTERACTIVE: u32 = 0x02;
pub const VLC_PLAYER_TITLE_MAIN: u32 = 0x04;

/// Core player capability bitflags (`VLC_PLAYER_CAP_*` in `include/vlc_player.h`).
pub const VLC_PLAYER_CAP_SEEK: u32 = 1 << 0;
pub const VLC_PLAYER_CAP_PAUSE: u32 = 1 << 1;
pub const VLC_PLAYER_CAP_CHANGE_RATE: u32 = 1 << 2;
pub const VLC_PLAYER_CAP_REWIND: u32 = 1 << 3;

/// LibVLC time in microseconds (`libvlc_time_t`).
pub type LibvlcTime = i64;

/// Convert core `VlcTick` to LibVLC microsecond time (`libvlc_time_from_vlc_tick`).
#[inline]
pub const fn libvlc_time_from_vlc_tick(time: VlcTick) -> LibvlcTime {
    // CLOCK_FREQ is 1_000_000 in crate::prelude, so ticks == microseconds.
    (time / (CLOCK_FREQ / 1_000_000)) as LibvlcTime
}

/// Convert LibVLC microsecond time to core `VlcTick` (`vlc_tick_from_libvlc_time`).
#[inline]
pub const fn vlc_tick_from_libvlc_time(time: LibvlcTime) -> VlcTick {
    time.saturating_mul(CLOCK_FREQ / 1_000_000)
}

/// LibVLC media/player state (`libvlc_state_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcState {
    #[default]
    NothingSpecial = 0,
    Opening = 1,
    Playing = 2,
    Paused = 3,
    Stopped = 4,
    Stopping = 5,
    Error = 6,
}

/// Core player state (`enum vlc_player_state`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped = 0,
    Started = 1,
    Playing = 2,
    Paused = 3,
    Stopping = 4,
}

/// Map core `VlcPlayerState` to `LibvlcState` (`libvlc_state_from_player`).
#[inline]
pub const fn libvlc_state_from_player(state: VlcPlayerState) -> LibvlcState {
    match state {
        VlcPlayerState::Stopped => LibvlcState::Stopped,
        VlcPlayerState::Stopping => LibvlcState::Stopping,
        VlcPlayerState::Started => LibvlcState::Opening,
        VlcPlayerState::Playing => LibvlcState::Playing,
        VlcPlayerState::Paused => LibvlcState::Paused,
    }
}

/// Core player error state (`enum vlc_player_error`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerError {
    #[default]
    None = 0,
    Generic = 1,
}

/// Media stopping reason in core player (`enum vlc_player_media_stopping_reason`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerMediaStoppingReason {
    Error = 0,
    Eos = 1,
    User = 2,
}

/// LibVLC media stopping reason (`libvlc_stopping_reason_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcStoppingReason {
    Error = 0,
    Eos = 1,
    User = 2,
}

/// LibVLC player capability bits (`libvlc_capability_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcCapability {
    Seek = 0x01,
    Pause = 0x02,
    ChangeRate = 0x04,
    Rewind = 0x08,
}

/// Core player list action (`enum vlc_player_list_action`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerListAction {
    Added = 0,
    Removed = 1,
    Updated = 2,
}

/// LibVLC list action (`libvlc_list_action_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcListAction {
    Added = 0,
    Removed = 1,
    Updated = 2,
}

/// LibVLC track type (`libvlc_track_type_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcTrackType {
    #[default]
    Unknown = -1,
    Audio = 0,
    Video = 1,
    Text = 2,
}

/// Convert core `EsCategory` to `LibvlcTrackType` (`track_type_from_cat`).
#[inline]
pub const fn track_type_from_cat(cat: EsCategory) -> LibvlcTrackType {
    match cat {
        EsCategory::Video => LibvlcTrackType::Video,
        EsCategory::Audio => LibvlcTrackType::Audio,
        EsCategory::Spu => LibvlcTrackType::Text,
        EsCategory::Unknown | EsCategory::Data => LibvlcTrackType::Unknown,
    }
}

/// Convert `LibvlcTrackType` to core `EsCategory` (`libvlc_track_type_to_escat`).
#[inline]
pub const fn libvlc_track_type_to_escat(ty: LibvlcTrackType) -> EsCategory {
    match ty {
        LibvlcTrackType::Audio => EsCategory::Audio,
        LibvlcTrackType::Video => EsCategory::Video,
        LibvlcTrackType::Text => EsCategory::Spu,
        LibvlcTrackType::Unknown => EsCategory::Unknown,
    }
}

/// Seek speed (`enum vlc_player_seek_speed`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerSeekSpeed {
    #[default]
    Precise = 0,
    Fast = 1,
}

/// Seek/delay whence (`enum vlc_player_whence`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerWhence {
    #[default]
    Absolute = 0,
    Relative = 1,
}

/// Track selection policy (`enum vlc_player_select_policy`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerSelectPolicy {
    #[default]
    Exclusive = 0,
    Simultaneous = 1,
}

/// Vout action (`enum vlc_player_vout_action`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerVoutAction {
    Started = 0,
    Stopped = 1,
}

/// Core A-to-B loop state (`enum vlc_player_abloop`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerAbloop {
    #[default]
    None = 0,
    A = 1,
    B = 2,
}

/// LibVLC A-to-B loop state (`libvlc_abloop_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcAbloop {
    #[default]
    None = 0,
    A = 1,
    B = 2,
}

/// Core player navigation directive (`enum vlc_player_nav`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerNav {
    Activate = 0,
    Up = 1,
    Down = 2,
    Left = 3,
    Right = 4,
    Popup = 5,
    Menu = 6,
}

/// Navigation lookup table matching `libvlc_media_player_navigate()`.
pub const VLC_PLAYER_NAV_MAP: [VlcPlayerNav; 6] = [
    VlcPlayerNav::Activate,
    VlcPlayerNav::Up,
    VlcPlayerNav::Down,
    VlcPlayerNav::Left,
    VlcPlayerNav::Right,
    VlcPlayerNav::Popup,
];

/// LibVLC video title / OSD position (`libvlc_position_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcPosition {
    Disable = -1,
    Center = 0,
    Left = 1,
    Right = 2,
    Top = 3,
    TopLeft = 4,
    TopRight = 5,
    Bottom = 6,
    BottomLeft = 7,
    BottomRight = 8,
}

/// Lookup table mapping `LibvlcPosition` (`0..=8`) to `SUBPICTURE_ALIGN_*` bitmasks
/// (`position_subpicture_alignment` in `lib/media_player.c`).
pub const POSITION_SUBPICTURE_ALIGNMENT: [u8; 9] = [
    0,                                               // center
    SUBPICTURE_ALIGN_LEFT,                           // left
    SUBPICTURE_ALIGN_RIGHT,                          // right
    SUBPICTURE_ALIGN_TOP,                            // top
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,    // top_left
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,   // top_right
    SUBPICTURE_ALIGN_BOTTOM,                         // bottom
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT, // bottom_left
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT, // bottom_right
];

/// Video rendering engine (`libvlc_video_engine_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcVideoEngine {
    #[default]
    Disable = 0,
    OpenGl = 1,
    Gles2 = 2,
    D3d11 = 3,
    D3d9 = 4,
    Anw = 5,
}

/// Media slave type (`libvlc_media_slave_type_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcMediaSlaveType {
    Subtitle = 0,
    Audio = 1,
}

/// Media parsed status (`libvlc_media_parsed_status_t`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcMediaParsedStatus {
    #[default]
    None = 0,
    Skipped = 1,
    Failed = 2,
    Timeout = 3,
    Done = 4,
}

/// Media player roles (`libvlc_media_player_role_t`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcMediaPlayerRole {
    #[default]
    None = 0,
    Music = 1,
    Video = 2,
    Communication = 3,
    Game = 4,
    Notification = 5,
    Animation = 6,
    Production = 7,
    Accessibility = 8,
    Test = 9,
}

/// Role strings table (`roles` in `lib/media_player.c`).
pub const ROLES: [&str; 10] = [
    "",
    "music",
    "video",
    "communication",
    "game",
    "notification",
    "animation",
    "production",
    "accessibility",
    "test",
];

/// Video color spaces (`libvlc_video_color_space_t` & `video_color_space_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcVideoColorSpace {
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoColorSpace {
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

/// Video transfer functions (`libvlc_video_transfer_func_t` & `video_transfer_func_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcVideoTransferFunc {
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    Pq = 6,
    Smpte240 = 7,
    Hlg = 8,
}

#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoTransferFunc {
    Undef = 0,
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    SmpteSt2084 = 6,
    Smpte240 = 7,
    Hlg = 8,
}

/// Video color primaries (`libvlc_video_color_primaries_t` & `video_color_primaries_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcVideoColorPrimaries {
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Bt470M = 6,
}

#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoColorPrimaries {
    Undef = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Fcc1953 = 6,
}

// Compile-time invariants mirroring all `static_assert` checks in `lib/media_player.c`.
const _: () = {
    assert!(VlcPlayerMediaStoppingReason::Error as i32 == LibvlcStoppingReason::Error as i32);
    assert!(VlcPlayerMediaStoppingReason::Eos as i32 == LibvlcStoppingReason::Eos as i32);
    assert!(VlcPlayerMediaStoppingReason::User as i32 == LibvlcStoppingReason::User as i32);

    assert!(VLC_PLAYER_CAP_SEEK == LibvlcCapability::Seek as u32);
    assert!(VLC_PLAYER_CAP_PAUSE == LibvlcCapability::Pause as u32);
    assert!(VLC_PLAYER_CAP_CHANGE_RATE == LibvlcCapability::ChangeRate as u32);
    assert!(VLC_PLAYER_CAP_REWIND == LibvlcCapability::Rewind as u32);

    assert!(VlcPlayerListAction::Added as i32 == LibvlcListAction::Added as i32);
    assert!(VlcPlayerListAction::Removed as i32 == LibvlcListAction::Removed as i32);
    assert!(VlcPlayerListAction::Updated as i32 == LibvlcListAction::Updated as i32);

    assert!(LibvlcVideoEngine::Disable as i32 == 0);

    assert!(LibvlcVideoColorSpace::Bt601 as i32 == VideoColorSpace::Bt601 as i32);
    assert!(LibvlcVideoColorSpace::Bt709 as i32 == VideoColorSpace::Bt709 as i32);
    assert!(LibvlcVideoColorSpace::Bt2020 as i32 == VideoColorSpace::Bt2020 as i32);

    assert!(LibvlcVideoTransferFunc::Linear as i32 == VideoTransferFunc::Linear as i32);
    assert!(LibvlcVideoTransferFunc::Srgb as i32 == VideoTransferFunc::Srgb as i32);
    assert!(LibvlcVideoTransferFunc::Bt470Bg as i32 == VideoTransferFunc::Bt470Bg as i32);
    assert!(LibvlcVideoTransferFunc::Bt470M as i32 == VideoTransferFunc::Bt470M as i32);
    assert!(LibvlcVideoTransferFunc::Bt709 as i32 == VideoTransferFunc::Bt709 as i32);
    assert!(LibvlcVideoTransferFunc::Pq as i32 == VideoTransferFunc::SmpteSt2084 as i32);
    assert!(LibvlcVideoTransferFunc::Smpte240 as i32 == VideoTransferFunc::Smpte240 as i32);
    assert!(LibvlcVideoTransferFunc::Hlg as i32 == VideoTransferFunc::Hlg as i32);

    assert!(LibvlcVideoColorPrimaries::Bt601_525 as i32 == VideoColorPrimaries::Bt601_525 as i32);
    assert!(LibvlcVideoColorPrimaries::Bt601_625 as i32 == VideoColorPrimaries::Bt601_625 as i32);
    assert!(LibvlcVideoColorPrimaries::Bt709 as i32 == VideoColorPrimaries::Bt709 as i32);
    assert!(LibvlcVideoColorPrimaries::Bt2020 as i32 == VideoColorPrimaries::Bt2020 as i32);
    assert!(LibvlcVideoColorPrimaries::DciP3 as i32 == VideoColorPrimaries::DciP3 as i32);
    assert!(LibvlcVideoColorPrimaries::Bt470M as i32 == VideoColorPrimaries::Fcc1953 as i32);

    assert!(LibvlcAbloop::None as i32 == VlcPlayerAbloop::None as i32);
    assert!(LibvlcAbloop::A as i32 == VlcPlayerAbloop::A as i32);
    assert!(LibvlcAbloop::B as i32 == VlcPlayerAbloop::B as i32);
};

/// Title description (`libvlc_title_description_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcTitleDescription {
    pub i_duration: LibvlcTime,
    pub psz_name: Option<String>,
    pub i_flags: u32,
}

/// Core player chapter (`struct vlc_player_chapter`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerChapter {
    pub name: String,
    pub time: VlcTick,
}

/// Core player title (`struct vlc_player_title`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerTitle {
    pub name: String,
    pub length: VlcTick,
    pub flags: u32,
    pub chapters: Vec<VlcPlayerChapter>,
}

impl LibvlcTitleDescription {
    /// Convert from core `VlcPlayerTitle` (`LIBVLC_TITLE_FROM_VLC`).
    pub fn from_vlc_title(title: &VlcPlayerTitle) -> Self {
        Self {
            i_duration: libvlc_time_from_vlc_tick(title.length),
            psz_name: Some(title.name.clone()),
            i_flags: title.flags,
        }
    }
}

/// Chapter description (`libvlc_chapter_description_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcChapterDescription {
    pub i_time_offset: LibvlcTime,
    pub i_duration: LibvlcTime,
    pub psz_name: Option<String>,
}

impl LibvlcChapterDescription {
    /// Convert from core `VlcPlayerChapter` (`LIBVLC_CHAPTER_FROM_VLC`, duration 0).
    pub fn from_vlc_chapter(chapter: &VlcPlayerChapter) -> Self {
        Self {
            i_time_offset: libvlc_time_from_vlc_tick(chapter.time),
            i_duration: 0,
            psz_name: Some(chapter.name.clone()),
        }
    }
}

/// Core player program (`struct vlc_player_program`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerProgram {
    pub group_id: i32,
    pub name: String,
    pub selected: bool,
    pub scrambled: bool,
}

/// LibVLC player program (`libvlc_player_program_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcPlayerProgram {
    pub i_group_id: i32,
    pub psz_name: String,
    pub b_selected: bool,
    pub b_scrambled: bool,
}

impl LibvlcPlayerProgram {
    /// Construct from core `VlcPlayerProgram` (`libvlc_player_program_new`).
    pub fn from_vlc_program(program: &VlcPlayerProgram) -> Self {
        Self {
            i_group_id: program.group_id,
            psz_name: program.name.clone(),
            b_selected: program.selected,
            b_scrambled: program.scrambled,
        }
    }
}

/// Snapshot list of programs (`libvlc_player_programlist_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibvlcPlayerProgramlist {
    programs: Vec<LibvlcPlayerProgram>,
}

impl LibvlcPlayerProgramlist {
    pub fn count(&self) -> usize {
        self.programs.len()
    }

    pub fn at(&self, index: usize) -> Option<&LibvlcPlayerProgram> {
        self.programs.get(index)
    }

    pub fn iter(&self) -> std::slice::Iter<'_, LibvlcPlayerProgram> {
        self.programs.iter()
    }
}

/// Core player track (`struct vlc_player_track`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerTrack {
    pub es_id: String,
    pub id_stable: bool,
    pub cat: EsCategory,
    pub name: String,
    pub selected: bool,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub bitrate: u32,
    pub language: Option<String>,
    pub description: Option<String>,
}

/// LibVLC media track snapshot (`libvlc_media_track_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcMediaTrack {
    pub i_codec: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub i_type: LibvlcTrackType,
    pub i_bitrate: u32,
    pub psz_language: Option<String>,
    pub psz_description: Option<String>,
    pub psz_id: String,
    pub id_stable: bool,
    pub psz_name: String,
    pub selected: bool,
}

impl LibvlcMediaTrack {
    pub fn from_player_track(track: &VlcPlayerTrack) -> Self {
        Self {
            i_codec: track.codec,
            i_original_fourcc: track.original_fourcc,
            i_type: track_type_from_cat(track.cat),
            i_bitrate: track.bitrate,
            psz_language: track.language.clone(),
            psz_description: track.description.clone(),
            psz_id: track.es_id.clone(),
            id_stable: track.id_stable,
            psz_name: track.name.clone(),
            selected: track.selected,
        }
    }
}

/// Snapshot list of media tracks (`libvlc_media_tracklist_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibvlcMediaTracklist {
    tracks: Vec<LibvlcMediaTrack>,
}

impl LibvlcMediaTracklist {
    pub fn count(&self) -> usize {
        self.tracks.len()
    }

    pub fn at(&self, index: usize) -> Option<&LibvlcMediaTrack> {
        self.tracks.get(index)
    }

    pub fn iter(&self) -> std::slice::Iter<'_, LibvlcMediaTrack> {
        self.tracks.iter()
    }
}

/// Media slave descriptor attached to a media player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaSlaveEntry {
    pub slave_type: LibvlcMediaSlaveType,
    pub cat: EsCategory,
    pub uri: String,
    pub selected: bool,
}

/// Equalizer preset descriptor (`eqz_preset_t` in `equalizer_presets.h`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct EqualizerPreset {
    pub name: &'static str,
    pub i_band: usize,
    pub f_preamp: f32,
    pub f_amp: [f32; EQZ_BANDS_MAX],
}

/// VLC frequency table (10 bands, Hz).
pub const VLC_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    60.0, 170.0, 310.0, 600.0, 1000.0, 3000.0, 6000.0, 12000.0, 14000.0, 16000.0,
];

/// ISO frequency table (10 bands, Hz).
pub const ISO_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Built-in equalizer presets (`eqz_preset_10b`).
pub const EQZ_PRESET_10B: [EqualizerPreset; NB_EQZ_PRESETS] = [
    EqualizerPreset {
        name: "flat",
        i_band: 10,
        f_preamp: 12.0,
        f_amp: [0.0; 10],
    },
    EqualizerPreset {
        name: "classical",
        i_band: 10,
        f_preamp: 12.0,
        f_amp: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -7.2, -7.2, -7.2, -9.6],
    },
    EqualizerPreset {
        name: "club",
        i_band: 10,
        f_preamp: 6.0,
        f_amp: [0.0, 0.0, 8.0, 5.6, 5.6, 5.6, 3.2, 0.0, 0.0, 0.0],
    },
    EqualizerPreset {
        name: "dance",
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [9.6, 7.2, 2.4, 0.0, 0.0, -5.6, -7.2, -7.2, 0.0, 0.0],
    },
    EqualizerPreset {
        name: "fullbass",
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [-8.0, 9.6, 9.6, 5.6, 1.6, -4.0, -8.0, -10.4, -11.2, -11.2],
    },
    EqualizerPreset {
        name: "fullbasstreble",
        i_band: 10,
        f_preamp: 4.0,
        f_amp: [7.2, 5.6, 0.0, -7.2, -4.8, 1.6, 8.0, 11.2, 12.0, 12.0],
    },
    EqualizerPreset {
        name: "fulltreble",
        i_band: 10,
        f_preamp: 3.0,
        f_amp: [-9.6, -9.6, -9.6, -4.0, 2.4, 11.2, 16.0, 16.0, 16.0, 16.8],
    },
    EqualizerPreset {
        name: "headphones",
        i_band: 10,
        f_preamp: 4.0,
        f_amp: [4.8, 11.2, 5.6, -3.2, -2.4, 1.6, 4.8, 9.6, 12.8, 14.4],
    },
    EqualizerPreset {
        name: "largehall",
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [10.4, 10.4, 5.6, 5.6, 0.0, -4.8, -4.8, -4.8, 0.0, 0.0],
    },
    EqualizerPreset {
        name: "live",
        i_band: 10,
        f_preamp: 7.0,
        f_amp: [-4.8, 0.0, 4.0, 5.6, 5.6, 5.6, 4.0, 2.4, 2.4, 2.4],
    },
    EqualizerPreset {
        name: "party",
        i_band: 10,
        f_preamp: 6.0,
        f_amp: [7.2, 7.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 7.2, 7.2],
    },
    EqualizerPreset {
        name: "pop",
        i_band: 10,
        f_preamp: 6.0,
        f_amp: [-1.6, 4.8, 7.2, 8.0, 5.6, 0.0, -2.4, -2.4, -1.6, -1.6],
    },
    EqualizerPreset {
        name: "reggae",
        i_band: 10,
        f_preamp: 8.0,
        f_amp: [0.0, 0.0, 0.0, -5.6, 0.0, 6.4, 6.4, 0.0, 0.0, 0.0],
    },
    EqualizerPreset {
        name: "rock",
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [8.0, 4.8, -5.6, -8.0, -3.2, 4.0, 8.8, 11.2, 11.2, 11.2],
    },
    EqualizerPreset {
        name: "ska",
        i_band: 10,
        f_preamp: 6.0,
        f_amp: [-2.4, -4.8, -4.0, 0.0, 4.0, 5.6, 8.8, 9.6, 11.2, 9.6],
    },
    EqualizerPreset {
        name: "soft",
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [4.8, 1.6, 0.0, -2.4, 0.0, 4.0, 8.0, 9.6, 11.2, 12.0],
    },
    EqualizerPreset {
        name: "softrock",
        i_band: 10,
        f_preamp: 7.0,
        f_amp: [4.0, 4.0, 2.4, 0.0, -4.0, -5.6, -3.2, 0.0, 2.4, 8.8],
    },
    EqualizerPreset {
        name: "techno",
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [8.0, 5.6, 0.0, -5.6, -4.8, 0.0, 8.0, 9.6, 9.6, 8.8],
    },
];

/// Equalizer state (`struct libvlc_equalizer_t` in `lib/media_player_internal.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibvlcEqualizer {
    pub f_preamp: f32,
    pub f_amp: [f32; EQZ_BANDS_MAX],
}

impl Default for LibvlcEqualizer {
    fn default() -> Self {
        Self::new()
    }
}

impl LibvlcEqualizer {
    /// Create a zeroed equalizer (`libvlc_audio_equalizer_new`).
    pub fn new() -> Self {
        Self {
            f_preamp: 0.0,
            f_amp: [0.0; EQZ_BANDS_MAX],
        }
    }

    /// Create an equalizer from a built-in preset (`libvlc_audio_equalizer_new_from_preset`).
    pub fn new_from_preset(index: usize) -> Option<Self> {
        let preset = EQZ_PRESET_10B.get(index)?;
        Some(Self {
            f_preamp: preset.f_preamp,
            f_amp: preset.f_amp,
        })
    }

    /// Set pre-amplification clamped to `[-20.0, 20.0]` (`libvlc_audio_equalizer_set_preamp`).
    pub fn set_preamp(&mut self, preamp: f32) -> VlcResult<()> {
        if preamp.is_nan() {
            return Err(VlcError::InvalidArg("preamp must not be NaN".into()));
        }
        self.f_preamp = preamp.clamp(-20.0, 20.0);
        Ok(())
    }

    /// Get pre-amplification (`libvlc_audio_equalizer_get_preamp`).
    pub fn get_preamp(&self) -> f32 {
        self.f_preamp
    }

    /// Set amplification at band index, clamped to `[-20.0, 20.0]`.
    pub fn set_amp_at_index(&mut self, amp: f32, band: usize) -> VlcResult<()> {
        let slot = self
            .f_amp
            .get_mut(band)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid equalizer band {band}")))?;
        if amp.is_nan() {
            return Err(VlcError::InvalidArg("amp must not be NaN".into()));
        }
        *slot = amp.clamp(-20.0, 20.0);
        Ok(())
    }

    /// Get amplification at band index, or `f32::NAN` if out of bounds.
    pub fn get_amp_at_index(&self, band: usize) -> f32 {
        self.f_amp.get(band).copied().unwrap_or(f32::NAN)
    }

    /// Format equalizer bands into `" %.07f..."` string with upstream length guard.
    pub fn format_bands_string(&self) -> VlcResult<String> {
        let max_len = EQZ_BANDS_MAX * EQZ_BAND_VALUE_SIZE;
        let mut bands = String::with_capacity(max_len);
        for amp in self.f_amp {
            // Clamp defensively when formatting so output never overflows upstream buffer bound.
            let clamped = if amp.is_finite() {
                amp.clamp(-20.0, 20.0)
            } else {
                0.0
            };
            let _ = write!(&mut bands, " {clamped:.7}");
            if bands.len() > max_len {
                return Err(VlcError::InvalidArg(
                    "formatted equalizer bands exceed buffer capacity".into(),
                ));
            }
        }
        Ok(bands)
    }
}

/// Core player timer point (`struct vlc_player_timer_point`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcPlayerTimerPoint {
    pub position: f64,
    pub rate: f64,
    pub ts: VlcTick,
    pub length: VlcTick,
    pub live: bool,
    pub system_date: VlcTick,
}

/// LibVLC media player timer point (`libvlc_media_player_time_point_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LibvlcMediaPlayerTimePoint {
    pub position: f64,
    pub rate: f64,
    pub ts_us: LibvlcTime,
    pub length_us: LibvlcTime,
    pub system_date_us: LibvlcTime,
}

impl LibvlcMediaPlayerTimePoint {
    /// Convert from core timer point (`PLAYER_TIME_CORE_TO_LIB`).
    pub fn from_core(point: &VlcPlayerTimerPoint) -> Self {
        Self {
            position: point.position,
            rate: point.rate,
            ts_us: libvlc_time_from_vlc_tick(point.ts),
            length_us: libvlc_time_from_vlc_tick(point.length),
            system_date_us: libvlc_time_from_vlc_tick(point.system_date),
        }
    }

    /// Convert to core timer point (`PLAYER_TIME_LIB_TO_CORE`).
    pub fn to_core(&self) -> VlcPlayerTimerPoint {
        VlcPlayerTimerPoint {
            position: self.position,
            rate: self.rate,
            ts: vlc_tick_from_libvlc_time(self.ts_us),
            length: vlc_tick_from_libvlc_time(self.length_us),
            live: false,
            system_date: vlc_tick_from_libvlc_time(self.system_date_us),
        }
    }
}

/// Interpolate a core timer point to `system_now` (`vlc_player_timer_point_Interpolate`).
pub fn vlc_player_timer_point_interpolate(
    point: &VlcPlayerTimerPoint,
    system_now: VlcTick,
) -> VlcResult<(VlcTick, f64)> {
    if system_now <= 0 {
        return Err(VlcError::InvalidArg("system_now must be positive".into()));
    }

    let drift: VlcTick = if point.system_date == i64::MAX {
        0
    } else {
        ((system_now - point.system_date) as f64 * point.rate) as VlcTick
    };

    let mut ts = point.ts;
    let mut pos = point.position;

    if ts != VLC_TICK_INVALID {
        ts = ts.saturating_add(drift);
        if ts < VLC_TICK_0 {
            return Err(VlcError::Generic("interpolated timestamp before VLC_TICK_0".into()));
        }
    }

    if point.length != VLC_TICK_INVALID && !point.live && point.length > 0 {
        pos += drift as f64 / point.length as f64;
        if pos < 0.0 {
            return Err(VlcError::Generic("interpolated position is negative".into()));
        }
        if pos > 1.0 {
            pos = 1.0;
        }
        if ts > point.length {
            ts = point.length;
        }
    }

    Ok((ts, pos))
}

/// Compute the absolute system date of the next interval (`vlc_player_timer_point_GetNextIntervalDate`).
pub fn vlc_player_timer_point_get_next_interval_date(
    point: &VlcPlayerTimerPoint,
    system_now: VlcTick,
    interpolated_ts: VlcTick,
    next_interval: VlcTick,
) -> VlcResult<VlcTick> {
    if system_now <= 0 || next_interval <= 0 || point.rate <= 0.0 {
        return Err(VlcError::InvalidArg(
            "system_now, next_interval, and rate must be positive".into(),
        ));
    }

    let ts_interval = interpolated_ts / next_interval;
    let ts_next_interval = ts_interval.saturating_mul(next_interval).saturating_add(next_interval);
    let delta = ((ts_next_interval - interpolated_ts) as f64 / point.rate) as VlcTick;
    Ok(system_now.saturating_add(delta))
}

/// Interpolate a LibVLC timer point (`libvlc_media_player_time_point_interpolate`).
pub fn libvlc_media_player_time_point_interpolate(
    libpoint: &LibvlcMediaPlayerTimePoint,
    system_now_us: LibvlcTime,
) -> VlcResult<(LibvlcTime, f64)> {
    let point = libpoint.to_core();
    let (out_ts, out_pos) =
        vlc_player_timer_point_interpolate(&point, vlc_tick_from_libvlc_time(system_now_us))?;
    Ok((libvlc_time_from_vlc_tick(out_ts), out_pos))
}

/// Get the date of the next timer interval (`libvlc_media_player_time_point_get_next_date`).
pub fn libvlc_media_player_time_point_get_next_date(
    libpoint: &LibvlcMediaPlayerTimePoint,
    system_now_us: LibvlcTime,
    interpolated_ts_us: LibvlcTime,
    next_interval_us: LibvlcTime,
) -> VlcResult<LibvlcTime> {
    let point = libpoint.to_core();
    let date = vlc_player_timer_point_get_next_interval_date(
        &point,
        vlc_tick_from_libvlc_time(system_now_us),
        vlc_tick_from_libvlc_time(interpolated_ts_us),
        vlc_tick_from_libvlc_time(next_interval_us),
    )?;
    Ok(libvlc_time_from_vlc_tick(date))
}

/// Media descriptor (`libvlc_media_t` / `input_item_t` bridge).
#[derive(Debug)]
pub struct LibvlcMedia {
    pub mrl: String,
    pub meta: Mutex<VlcMeta>,
    parsed_status: AtomicU8,
    pub subitems: Mutex<Vec<String>>,
    pub attachments: Mutex<Vec<String>>,
}

impl LibvlcMedia {
    pub fn new(mrl: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            mrl: mrl.into(),
            meta: Mutex::new(VlcMeta::new()),
            parsed_status: AtomicU8::new(LibvlcMediaParsedStatus::None as u8),
            subitems: Mutex::new(Vec::new()),
            attachments: Mutex::new(Vec::new()),
        })
    }

    pub fn parsed_status(&self) -> LibvlcMediaParsedStatus {
        match self.parsed_status.load(Ordering::Acquire) {
            1 => LibvlcMediaParsedStatus::Skipped,
            2 => LibvlcMediaParsedStatus::Failed,
            3 => LibvlcMediaParsedStatus::Timeout,
            4 => LibvlcMediaParsedStatus::Done,
            _ => LibvlcMediaParsedStatus::None,
        }
    }

    pub(crate) fn try_mark_parsed_done(&self) -> bool {
        self.parsed_status
            .compare_exchange(
                LibvlcMediaParsedStatus::None as u8,
                LibvlcMediaParsedStatus::Done as u8,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    }

    pub fn add_subtree(&self, new_subitems: &[String]) {
        if let Ok(mut guard) = self.subitems.lock() {
            guard.extend(new_subitems.iter().cloned());
        }
    }
}

/// Renderer item (`libvlc_renderer_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcRendererItem {
    pub name: String,
    pub renderer_type: String,
    pub icon_uri: Option<String>,
    pub flags: u32,
}

/// VLC variable store supporting typed `VlcValue` values, address tags, and `DOINHERIT`.
#[derive(Debug, Default, Clone)]
pub struct VlcVarStore {
    vars: HashMap<String, VlcValue>,
    addresses: HashMap<String, Option<usize>>,
}

impl VlcVarStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn create(&mut self, name: &str, default_val: VlcValue) {
        self.vars.entry(name.to_string()).or_insert(default_val);
    }

    pub fn create_inherit(&mut self, name: &str, default_val: VlcValue, parent: &VlcVarStore) {
        let val = parent.vars.get(name).cloned().unwrap_or(default_val);
        self.vars.insert(name.to_string(), val);
    }

    pub fn create_address(&mut self, name: &str) {
        self.addresses.entry(name.to_string()).or_insert(None);
    }

    pub fn set(&mut self, name: &str, val: VlcValue) -> VlcResult<()> {
        if !self.vars.contains_key(name) {
            return Err(VlcError::NoVar);
        }
        self.vars.insert(name.to_string(), val);
        Ok(())
    }

    pub fn set_bool(&mut self, name: &str, val: bool) -> VlcResult<()> {
        self.set(name, VlcValue::Bool(val))
    }

    pub fn set_integer(&mut self, name: &str, val: i64) -> VlcResult<()> {
        self.set(name, VlcValue::Int(val))
    }

    pub fn set_float(&mut self, name: &str, val: f32) -> VlcResult<()> {
        self.set(name, VlcValue::Float(val))
    }

    pub fn set_string(&mut self, name: &str, val: impl Into<String>) -> VlcResult<()> {
        self.set(name, VlcValue::String(val.into()))
    }

    pub fn set_address(&mut self, name: &str, addr: Option<usize>) {
        self.addresses.insert(name.to_string(), addr);
    }

    pub fn get(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    pub fn get_bool(&self, name: &str) -> Option<bool> {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => Some(*b),
            _ => None,
        }
    }

    pub fn get_integer(&self, name: &str) -> Option<i64> {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn get_float(&self, name: &str) -> Option<f32> {
        match self.vars.get(name) {
            Some(VlcValue::Float(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn get_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }

    pub fn get_raw_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn get_address(&self, name: &str) -> Option<usize> {
        self.addresses.get(name).copied().flatten()
    }
}

/// Parent `libvlc_instance_t` representation.
pub struct LibvlcInstance {
    pub vars: Mutex<VlcVarStore>,
    modules: Mutex<HashSet<String>>,
    snapshot_listeners: Mutex<Vec<Arc<dyn Fn(&str) + Send + Sync>>>,
    ref_count: AtomicUsize,
}

impl std::fmt::Debug for LibvlcInstance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibvlcInstance")
            .field("ref_count", &self.ref_count.load(Ordering::Relaxed))
            .finish()
    }
}

impl Default for LibvlcInstance {
    fn default() -> Self {
        Self {
            vars: Mutex::new(VlcVarStore::new()),
            modules: Mutex::new(HashSet::new()),
            snapshot_listeners: Mutex::new(Vec::new()),
            ref_count: AtomicUsize::new(1),
        }
    }
}

impl LibvlcInstance {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn register_module(&self, name: impl Into<String>) {
        if let Ok(mut mods) = self.modules.lock() {
            mods.insert(name.into());
        }
    }

    pub fn module_exists(&self, name: &str) -> bool {
        self.modules
            .lock()
            .map(|mods| mods.contains(name))
            .unwrap_or(false)
    }

    pub fn set_default_var(&self, name: &str, value: VlcValue) {
        if let Ok(mut vars) = self.vars.lock() {
            vars.create(name, value.clone());
            let _ = vars.set(name, value);
        }
    }

    pub fn trigger_snapshot_taken(&self, path: &str) {
        if let Ok(mut vars) = self.vars.lock() {
            vars.create("snapshot-file", VlcValue::String(String::new()));
            let _ = vars.set_string("snapshot-file", path);
        }
        if let Ok(listeners) = self.snapshot_listeners.lock() {
            for cb in listeners.iter() {
                cb(path);
            }
        }
    }

    pub fn retain(self: &Arc<Self>) -> Arc<Self> {
        self.ref_count.fetch_add(1, Ordering::Relaxed);
        Arc::clone(self)
    }
}

/// Event trait corresponding to `struct libvlc_media_player_cbs`.
pub trait LibvlcMediaPlayerCbs: Send + Sync {
    fn version(&self) -> u32 {
        0
    }
    fn on_media_changed(&self, _media: Option<&Arc<LibvlcMedia>>) {}
    fn on_media_stopping(&self, _media: &Arc<LibvlcMedia>, _reason: LibvlcStoppingReason) {}
    fn on_state_changed(&self, _state: LibvlcState) {}
    fn on_buffering_changed(&self, _buffering: f32) {}
    fn on_rate_changed(&self, _rate: f32) {}
    fn on_capabilities_changed(&self, _old_caps: u32, _new_caps: u32) {}
    fn on_position_changed(&self, _time: LibvlcTime, _pos: f64) {}
    fn on_length_changed(&self, _length: LibvlcTime) {}
    fn on_track_list_changed(
        &self,
        _action: LibvlcListAction,
        _track_type: LibvlcTrackType,
        _id: &str,
    ) {
    }
    fn on_track_selection_changed(
        &self,
        _track_type: LibvlcTrackType,
        _unselected_id: Option<&str>,
        _selected_id: Option<&str>,
    ) {
    }
    fn on_program_list_changed(&self, _action: LibvlcListAction, _group_id: i32) {}
    fn on_program_selection_changed(&self, _unselected_group_id: i32, _selected_group_id: i32) {}
    fn on_titles_changed(&self) {}
    fn on_title_selection_changed(&self, _title: &LibvlcTitleDescription, _idx: usize) {}
    fn on_chapter_selection_changed(
        &self,
        _title: &LibvlcTitleDescription,
        _title_idx: usize,
        _chapter: &LibvlcChapterDescription,
        _chapter_idx: usize,
    ) {
    }
    fn on_recording_changed(&self, _recording: bool, _file_path: Option<&str>) {}
    fn on_screenshot_taken(&self, _file_path: &str) {}
    fn on_media_parsed(&self, _media: &Arc<LibvlcMedia>) {}
    fn on_media_meta_changed(&self, _media: &Arc<LibvlcMedia>) {}
    fn on_media_subitems_changed(&self, _media: &Arc<LibvlcMedia>) {}
    fn on_media_attachments_added(&self, _media: Option<&Arc<LibvlcMedia>>, _attachments: &[String]) {}
    fn on_next_frame_status(&self, _status: i32) {}
    fn on_prev_frame_status(&self, _status: i32) {}
    fn on_vout_changed(&self, _vout_count: usize) {}
    fn on_cork_changed(&self, _corked: bool) {}
    fn on_audio_volume_changed(&self, _volume: f32) {}
    fn on_audio_mute_changed(&self, _muted: bool) {}
    fn on_audio_device_changed(&self, _device: &str) {}
}

/// Watch-time callback trait corresponding to `struct libvlc_media_player_watch_time_cbs`.
pub trait LibvlcMediaPlayerWatchTimeCbs: Send + Sync {
    fn version(&self) -> u32 {
        0
    }
    fn on_update(&self, value: &LibvlcMediaPlayerTimePoint);
    fn on_paused(&self, _system_date_us: LibvlcTime) {}
    fn on_seek(&self, _value: Option<&LibvlcMediaPlayerTimePoint>) {}
}

/// Vout integration detach mode (`libvlc_media_player_vout_detach_cb`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum VoutDetachKind {
    VideoCallbacks,
    OutputCallbacks,
    NsObject,
    XWindow,
    Hwnd,
    AndroidContext,
}

/// Vout configuration & default restoration state (`mp->vout` in `media_player_internal.h`).
#[derive(Debug, Default)]
struct VoutConfigState {
    window_detach: Option<VoutDetachKind>,
    default_dec_dev: String,
    default_vout: String,
    default_gl: String,
    default_gles2: String,
    active_vout_count: usize,
}

/// Timer watcher state (`mp->timer` in `media_player_internal.h`).
struct WatchTimeState {
    active: bool,
    min_period: VlcTick,
    cbs: Option<Arc<dyn LibvlcMediaPlayerWatchTimeCbs>>,
    seeking: bool,
}

impl Default for WatchTimeState {
    fn default() -> Self {
        Self {
            active: false,
            min_period: VLC_TICK_INVALID,
            cbs: None,
            seeking: false,
        }
    }
}

/// A-to-B loop state inside the player core.
#[derive(Debug, Clone, Copy, Default)]
struct AbLoopState {
    mode: VlcPlayerAbloop,
    a_tick: VlcTick,
    a_pos: f64,
    b_tick: VlcTick,
    b_pos: f64,
}

/// Core player state machine (`vlc_player_t` subset exercised by `lib/media_player.c`).
struct PlayerCore {
    current_media: Option<Arc<LibvlcMedia>>,
    next_media: Option<Arc<LibvlcMedia>>,
    state: VlcPlayerState,
    error: VlcPlayerError,
    capabilities: u32,
    rate: f32,
    length: VlcTick,
    time: VlcTick,
    position: f64,
    abloop: AbLoopState,
    titles: Vec<VlcPlayerTitle>,
    selected_title_idx: Option<usize>,
    selected_chapter_idx: Option<usize>,
    programs: Vec<VlcPlayerProgram>,
    tracks: Vec<VlcPlayerTrack>,
    slaves: Vec<MediaSlaveEntry>,
    renderer: Option<LibvlcRendererItem>,
    recording: bool,
    cork_count: u32,
    aout_present: bool,
    aout_volume: f32,
    aout_muted: bool,
    aout_device: String,
    aout_vars: VlcVarStore,
    aout_reset_count: usize,
    last_nav: Option<VlcPlayerNav>,
    frame_step_delta: i64,
    vars: VlcVarStore,
    vout: VoutConfigState,
    error_reported: bool,
    timer: WatchTimeState,
    snapshot_registered: bool,
}

impl PlayerCore {
    fn new(instance: &LibvlcInstance) -> Self {
        let inst_vars = instance
            .vars
            .lock()
            .map(|v| v.clone())
            .unwrap_or_default();

        let mut vars = VlcVarStore::new();

        // Input
        vars.create_inherit("rate", VlcValue::Float(1.0), &inst_vars);
        vars.create("sout", VlcValue::String(String::new()));
        vars.create("demux-filter", VlcValue::String(String::new()));

        // Video
        vars.create_inherit("vout", VlcValue::String(String::new()), &inst_vars);
        vars.create("window", VlcValue::String(String::new()));
        vars.create_inherit("gl", VlcValue::String(String::new()), &inst_vars);
        vars.create_inherit("gles2", VlcValue::String(String::new()), &inst_vars);
        vars.create_address("vmem-lock");
        vars.create_address("vmem-unlock");
        vars.create_address("vmem-display");
        vars.create_address("vmem-data");
        vars.create_address("vmem-setup");
        vars.create_address("vmem-cleanup");
        vars.create("vmem-chroma", VlcValue::String(String::new()));
        vars.create("vmem-width", VlcValue::Int(0));
        vars.create("vmem-height", VlcValue::Int(0));
        vars.create("vmem-pitch", VlcValue::Int(0));

        vars.create("vout-cb-type", VlcValue::Int(0));
        vars.create_address("vout-cb-opaque");
        vars.create_address("vout-cb-setup");
        vars.create_address("vout-cb-cleanup");
        vars.create_address("vout-cb-window-cb");
        vars.create_address("vout-cb-update-output");
        vars.create_address("vout-cb-swap");
        vars.create_address("vout-cb-get-proc-address");
        vars.create_address("vout-cb-make-current");
        vars.create_address("vout-cb-metadata");
        vars.create_address("vout-cb-select-plane");

        vars.create_inherit("dec-dev", VlcValue::String(String::new()), &inst_vars);

        let default_gl = vars.get_string("gl").unwrap_or_default();
        let default_gles2 = vars.get_string("gles2").unwrap_or_default();
        let default_vout = vars.get_string("vout").unwrap_or_default();
        let default_dec_dev = vars.get_string("dec-dev").unwrap_or_default();

        vars.create("drawable-xid", VlcValue::Int(0));
        #[cfg(any(target_os = "windows", target_os = "os2"))]
        vars.create("drawable-hwnd", VlcValue::Int(0));
        #[cfg(target_vendor = "apple")]
        vars.create_address("drawable-nsobject");
        #[cfg(target_os = "android")]
        vars.create_address("drawable-androidwindow");

        vars.create("keyboard-events", VlcValue::Bool(true));
        vars.create("mouse-events", VlcValue::Bool(true));

        vars.create("fullscreen", VlcValue::Bool(false));
        vars.create_inherit("autoscale", VlcValue::Bool(true), &inst_vars);
        vars.create_inherit("fit", VlcValue::Int(0), &inst_vars);
        vars.create_inherit("zoom", VlcValue::Float(1.0), &inst_vars);
        vars.create("aspect-ratio", VlcValue::String(String::new()));
        vars.create("crop", VlcValue::String(String::new()));
        vars.create_inherit("deinterlace", VlcValue::Int(-1), &inst_vars);
        vars.create_inherit("deinterlace-mode", VlcValue::String(String::new()), &inst_vars);
        vars.create_inherit("projection-mode", VlcValue::Int(0), &inst_vars);
        vars.create_inherit("video-stereo-mode", VlcValue::Int(0), &inst_vars);

        vars.create("vbi-page", VlcValue::Int(100));

        vars.create_inherit("video-filter", VlcValue::String(String::new()), &inst_vars);
        vars.create_inherit("sub-source", VlcValue::String(String::new()), &inst_vars);
        vars.create_inherit("sub-filter", VlcValue::String(String::new()), &inst_vars);

        vars.create("osd", VlcValue::Bool(false));
        vars.create_inherit("spu-fill", VlcValue::Int(0), &inst_vars);

        let marq_inherit = instance.module_exists("marq");
        vars.create("marq-marquee", VlcValue::String(String::new()));
        for name in [
            "marq-color",
            "marq-opacity",
            "marq-position",
            "marq-refresh",
            "marq-size",
            "marq-timeout",
            "marq-x",
            "marq-y",
        ] {
            if marq_inherit {
                vars.create_inherit(name, VlcValue::Int(0), &inst_vars);
            } else {
                vars.create(name, VlcValue::Int(0));
            }
        }

        let logo_inherit = instance.module_exists("logo");
        vars.create("logo-file", VlcValue::String(String::new()));
        for name in [
            "logo-x",
            "logo-y",
            "logo-delay",
            "logo-repeat",
            "logo-opacity",
            "logo-position",
        ] {
            if logo_inherit {
                vars.create_inherit(name, VlcValue::Int(0), &inst_vars);
            } else {
                vars.create(name, VlcValue::Int(0));
            }
        }

        vars.create("contrast", VlcValue::Float(1.0));
        vars.create("brightness", VlcValue::Float(1.0));
        vars.create("hue", VlcValue::Float(0.0));
        vars.create("saturation", VlcValue::Float(1.0));
        vars.create("gamma", VlcValue::Float(1.0));

        // Audio
        vars.create_inherit("aout", VlcValue::String(String::new()), &inst_vars);
        vars.create("audio-device", VlcValue::String(String::new()));
        vars.create("mute", VlcValue::Bool(false));
        vars.create("volume", VlcValue::Float(1.0));
        vars.create("corks", VlcValue::Int(0));
        vars.create("audio-filter", VlcValue::String(String::new()));
        vars.create_inherit("role", VlcValue::String(String::new()), &inst_vars);
        for addr_var in [
            "amem-data",
            "amem-setup",
            "amem-cleanup",
            "amem-play",
            "amem-pause",
            "amem-resume",
            "amem-flush",
            "amem-drain",
            "amem-set-volume",
        ] {
            vars.create_address(addr_var);
        }
        vars.create("amem-format", VlcValue::String(String::new()));
        vars.create("amem-rate", VlcValue::Int(0));
        vars.create("amem-channels", VlcValue::Int(0));

        // Video Title
        vars.create("video-title-show", VlcValue::Bool(false));
        vars.create("video-title-position", VlcValue::Int(0));
        vars.create("video-title-timeout", VlcValue::Int(0));

        // Equalizer
        vars.create("equalizer-preamp", VlcValue::Float(0.0));
        vars.create("equalizer-vlcfreqs", VlcValue::Bool(true));
        vars.create("equalizer-bands", VlcValue::String(String::new()));
        vars.create("equalizer-preset", VlcValue::String(String::new()));

        // Recording
        vars.create("record-file", VlcValue::String(String::new()));

        let mut aout_vars = VlcVarStore::new();
        aout_vars.create("equalizer-preamp", VlcValue::Float(0.0));
        aout_vars.create("equalizer-bands", VlcValue::String(String::new()));
        aout_vars.create("audio-filter", VlcValue::String(String::new()));

        Self {
            current_media: None,
            next_media: None,
            state: VlcPlayerState::Stopped,
            error: VlcPlayerError::None,
            capabilities: VLC_PLAYER_CAP_SEEK | VLC_PLAYER_CAP_PAUSE | VLC_PLAYER_CAP_CHANGE_RATE,
            rate: 1.0,
            length: VLC_TICK_INVALID,
            time: VLC_TICK_INVALID,
            position: -1.0,
            abloop: AbLoopState::default(),
            titles: Vec::new(),
            selected_title_idx: None,
            selected_chapter_idx: None,
            programs: Vec::new(),
            tracks: Vec::new(),
            slaves: Vec::new(),
            renderer: None,
            recording: false,
            cork_count: 0,
            aout_present: true,
            aout_volume: 1.0,
            aout_muted: false,
            aout_device: String::new(),
            aout_vars,
            aout_reset_count: 0,
            last_nav: None,
            frame_step_delta: 0,
            vars,
            vout: VoutConfigState {
                window_detach: None,
                default_dec_dev,
                default_vout,
                default_gl,
                default_gles2,
                active_vout_count: 0,
            },
            error_reported: false,
            timer: WatchTimeState::default(),
            snapshot_registered: false,
        }
    }

    fn detach_vout(&mut self, kind: VoutDetachKind) {
        match kind {
            VoutDetachKind::VideoCallbacks => {
                for key in ["vmem-lock", "vmem-unlock", "vmem-display", "vmem-data"] {
                    self.vars.set_address(key, None);
                }
                let dec_dev = self.vout.default_dec_dev.clone();
                let vout = self.vout.default_vout.clone();
                let _ = self.vars.set_string("dec-dev", dec_dev);
                let _ = self.vars.set_string("vout", vout);
                let _ = self.vars.set_string("window", "any");
            }
            VoutDetachKind::OutputCallbacks => {
                let dec_dev = self.vout.default_dec_dev.clone();
                let vout = self.vout.default_vout.clone();
                let gl = self.vout.default_gl.clone();
                let gles2 = self.vout.default_gles2.clone();
                let _ = self.vars.set_string("dec-dev", dec_dev);
                let _ = self.vars.set_string("vout", vout);
                let _ = self.vars.set_string("gl", gl);
                let _ = self.vars.set_string("gles2", gles2);
                let _ = self.vars.set_string("window", "any");

                let _ = self
                    .vars
                    .set_integer("vout-cb-type", LibvlcVideoEngine::Disable as i64);
                for key in [
                    "vout-cb-opaque",
                    "vout-cb-setup",
                    "vout-cb-cleanup",
                    "vout-cb-window-cb",
                    "vout-cb-update-output",
                    "vout-cb-swap",
                    "vout-cb-get-proc-address",
                    "vout-cb-make-current",
                    "vout-cb-metadata",
                    "vout-cb-select-plane",
                ] {
                    self.vars.set_address(key, None);
                }
            }
            VoutDetachKind::NsObject => {
                self.vars.set_address("drawable-nsobject", None);
            }
            VoutDetachKind::XWindow => {
                let _ = self.vars.set_string("window", "any");
                let _ = self.vars.set_integer("drawable-xid", 0);
            }
            VoutDetachKind::Hwnd => {
                let _ = self.vars.set_string("window", "any");
                let _ = self.vars.set_integer("drawable-hwnd", 0);
            }
            VoutDetachKind::AndroidContext => {
                self.vars.set_address("drawable-androidwindow", None);
            }
        }
    }

    fn switch_vout(&mut self, next: Option<VoutDetachKind>) {
        if let Some(prev) = self.vout.window_detach.take() {
            self.detach_vout(prev);
        }
        self.vout.window_detach = next;
    }

    fn is_started(&self) -> bool {
        matches!(
            self.state,
            VlcPlayerState::Started | VlcPlayerState::Playing | VlcPlayerState::Paused
        )
    }

    fn is_paused(&self) -> bool {
        self.state == VlcPlayerState::Paused
    }

    fn can_seek(&self) -> bool {
        (self.capabilities & VLC_PLAYER_CAP_SEEK) != 0
    }

    fn can_pause(&self) -> bool {
        (self.capabilities & VLC_PLAYER_CAP_PAUSE) != 0
    }

    fn selected_title(&self) -> Option<&VlcPlayerTitle> {
        self.selected_title_idx.and_then(|idx| self.titles.get(idx))
    }

    fn selected_program(&self) -> Option<&VlcPlayerProgram> {
        self.programs.iter().find(|p| p.selected)
    }
}

/// Safe reentrant lock + condition variable pairing matching VLC's `vlc_player_Lock`
/// and `vlc_player_CondWait`.
struct ReentrantState {
    owner: Option<ThreadId>,
    depth: usize,
    core: PlayerCore,
}

struct ReentrantPlayer {
    mutex: Mutex<ReentrantState>,
    lock_cvar: Condvar,
    wait_cvar: Condvar,
}

impl ReentrantPlayer {
    fn new(core: PlayerCore) -> Self {
        Self {
            mutex: Mutex::new(ReentrantState {
                owner: None,
                depth: 0,
                core,
            }),
            lock_cvar: Condvar::new(),
            wait_cvar: Condvar::new(),
        }
    }

    fn lock(&self) {
        let tid = thread::current().id();
        let mut guard = self.mutex.lock().unwrap_or_else(|e| e.into_inner());
        while guard.owner.is_some() && guard.owner != Some(tid) {
            guard = self.lock_cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        guard.owner = Some(tid);
        guard.depth += 1;
    }

    fn unlock(&self) {
        let tid = thread::current().id();
        let mut guard = self.mutex.lock().unwrap_or_else(|e| e.into_inner());
        if guard.owner == Some(tid) && guard.depth > 0 {
            guard.depth -= 1;
            if guard.depth == 0 {
                guard.owner = None;
                self.lock_cvar.notify_one();
            }
        }
    }

    fn wait(&self) {
        self.wait_timeout_internal(None);
    }

    fn wait_timeout(&self, timeout: Duration) -> bool {
        self.wait_timeout_internal(Some(timeout))
    }

    fn wait_timeout_internal(&self, timeout: Option<Duration>) -> bool {
        let tid = thread::current().id();
        let mut guard = self.mutex.lock().unwrap_or_else(|e| e.into_inner());
        let saved_depth = if guard.owner == Some(tid) && guard.depth > 0 {
            guard.depth
        } else {
            1
        };

        // Release reentrant lock while waiting on wait_cvar.
        guard.owner = None;
        guard.depth = 0;
        self.lock_cvar.notify_one();

        let timed_out = match timeout {
            Some(dur) => {
                let (_g, res) = self
                    .wait_cvar
                    .wait_timeout(guard, dur)
                    .unwrap_or_else(|e| e.into_inner());
                guard = _g;
                res.timed_out()
            }
            None => {
                guard = self.wait_cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
                false
            }
        };

        // Re-acquire reentrant lock before returning.
        while guard.owner.is_some() && guard.owner != Some(tid) {
            guard = self.lock_cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        guard.owner = Some(tid);
        guard.depth = saved_depth;
        !timed_out
    }

    fn signal(&self) {
        self.wait_cvar.notify_all();
    }

    fn with_locked<R>(&self, f: impl FnOnce(&mut PlayerCore) -> R) -> R {
        self.lock();
        let res = {
            let mut guard = self.mutex.lock().unwrap_or_else(|e| e.into_inner());
            f(&mut guard.core)
        };
        self.unlock();
        res
    }
}

/// LibVLC Media Player handle (`libvlc_media_player_t`).
pub struct LibvlcMediaPlayer {
    instance: Arc<LibvlcInstance>,
    cbs: Option<Arc<dyn LibvlcMediaPlayerCbs>>,
    player: ReentrantPlayer,
    rc: AtomicUsize,
    destroyed: AtomicBool,
}

impl LibvlcMediaPlayer {
    /// Create an empty media player (`libvlc_media_player_new`).
    pub fn new(
        instance: Arc<LibvlcInstance>,
        cbs: Option<Arc<dyn LibvlcMediaPlayerCbs>>,
    ) -> VlcResult<Arc<Self>> {
        if let Some(ref cb) = cbs {
            if cb.version() > 0 {
                return Err(VlcError::InvalidArg(format!(
                    "unsupported libvlc_media_player_cbs version {}",
                    cb.version()
                )));
            }
        }

        let _ = instance.retain();
        let mut core = PlayerCore::new(&instance);
        core.snapshot_registered = cbs.is_some();

        let mp = Arc::new(Self {
            instance,
            cbs,
            player: ReentrantPlayer::new(core),
            rc: AtomicUsize::new(1),
            destroyed: AtomicBool::new(false),
        });

        if let Some(ref cb) = mp.cbs {
            let cb_clone = Arc::clone(cb);
            if let Ok(mut listeners) = mp.instance.snapshot_listeners.lock() {
                listeners.push(Arc::new(move |path| {
                    cb_clone.on_screenshot_taken(path);
                }));
            }
        }

        Ok(mp)
    }

    /// Create a media player associated with an initial media (`libvlc_media_player_new_from_media`).
    pub fn new_from_media(
        instance: Arc<LibvlcInstance>,
        media: Arc<LibvlcMedia>,
        cbs: Option<Arc<dyn LibvlcMediaPlayerCbs>>,
    ) -> VlcResult<Arc<Self>> {
        let mp = Self::new(instance, cbs)?;
        mp.set_media(Some(media));
        Ok(mp)
    }

    /// Increment internal refcount (`libvlc_media_player_retain`).
    pub fn retain(self: &Arc<Self>) -> Arc<Self> {
        self.rc.fetch_add(1, Ordering::Relaxed);
        Arc::clone(self)
    }

    /// Decrement internal refcount and run cleanup when reaching 0 (`libvlc_media_player_release`).
    pub fn release(&self) -> bool {
        let prev = self.rc.fetch_sub(1, Ordering::AcqRel);
        if prev == 1 {
            self.destroy_internal();
            true
        } else {
            false
        }
    }

    fn destroy_internal(&self) {
        if self.destroyed.swap(true, Ordering::AcqRel) {
            return;
        }
        self.player.with_locked(|core| {
            core.timer.active = false;
            core.timer.cbs = None;
            core.current_media = None;
            core.next_media = None;
            core.state = VlcPlayerState::Stopped;
            core.vout.default_dec_dev.clear();
            core.vout.default_vout.clear();
            core.vout.default_gl.clear();
            core.vout.default_gles2.clear();
        });
    }

    /// Acquire the reentrant player lock (`libvlc_media_player_lock`).
    pub fn lock(&self) {
        self.player.lock();
    }

    /// Release the reentrant player lock (`libvlc_media_player_unlock`).
    pub fn unlock(&self) {
        self.player.unlock();
    }

    /// Wait on the player condition variable (`libvlc_media_player_wait`).
    pub fn wait(&self) {
        self.player.wait();
    }

    /// Wait on the player condition variable with timeout (safe bounded wait helper).
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        self.player.wait_timeout(timeout)
    }

    /// Signal all waiting threads (`libvlc_media_player_signal`).
    pub fn signal(&self) {
        self.player.signal();
    }

    /// Set current media (`libvlc_media_player_set_media`).
    pub fn set_media(&self, media: Option<Arc<LibvlcMedia>>) {
        let (state, was_error, new_media) = self.player.with_locked(|core| {
            core.current_media = media.clone();
            core.next_media = None;
            let was_err = core.error_reported;
            if media.is_some() && core.error_reported {
                core.error_reported = false;
                core.error = VlcPlayerError::None;
            }
            (core.state, was_err, core.current_media.clone())
        });

        if let Some(ref cbs) = self.cbs {
            cbs.on_media_changed(new_media.as_ref());
            if new_media.is_some() && was_error {
                cbs.on_state_changed(libvlc_state_from_player(state));
            }
        }
    }

    /// Get current media (`libvlc_media_player_get_media`).
    pub fn get_media(&self) -> Option<Arc<LibvlcMedia>> {
        self.player.with_locked(|core| core.current_media.clone())
    }

    /// Set next media (`libvlc_media_player_set_next_media`).
    pub fn set_next_media(&self, media: Option<Arc<LibvlcMedia>>) {
        self.player.with_locked(|core| {
            core.next_media = media;
        });
    }

    /// Get next media (`libvlc_media_player_get_next_media`).
    pub fn get_next_media(&self) -> Option<Arc<LibvlcMedia>> {
        self.player.with_locked(|core| core.next_media.clone())
    }

    /// Start or resume playback (`libvlc_media_player_play`).
    pub fn play(&self) -> VlcResult<()> {
        let transitions = self.player.with_locked(|core| {
            if core.current_media.is_none() {
                if let Some(next) = core.next_media.take() {
                    core.current_media = Some(next);
                } else {
                    return Err(VlcError::Generic("no media set".into()));
                }
            }

            let mut states = Vec::new();
            core.error = VlcPlayerError::None;
            core.error_reported = false;
            if !core.is_started() {
                core.state = VlcPlayerState::Started;
                states.push(libvlc_state_from_player(core.state));
                core.state = VlcPlayerState::Playing;
                states.push(libvlc_state_from_player(core.state));
            } else if core.is_paused() {
                core.state = VlcPlayerState::Playing;
                states.push(libvlc_state_from_player(core.state));
            }
            if core.position < 0.0 {
                core.position = 0.0;
            }
            if core.time == VLC_TICK_INVALID {
                core.time = VLC_TICK_0;
            }
            Ok(states)
        })?;

        if let Some(ref cbs) = self.cbs {
            for state in transitions {
                cbs.on_state_changed(state);
            }
        }
        Ok(())
    }

    /// Pause or resume playback (`libvlc_media_player_set_pause`).
    pub fn set_pause(&self, paused: bool) {
        let transition = self.player.with_locked(|core| {
            let old_state = core.state;
            if paused {
                if core.can_pause() {
                    if core.is_started() {
                        core.state = VlcPlayerState::Paused;
                    }
                } else if core.is_started() {
                    core.state = VlcPlayerState::Stopped;
                }
            } else if core.is_paused() {
                core.state = VlcPlayerState::Playing;
            }
            if core.state != old_state {
                core.error_reported = false;
                Some(libvlc_state_from_player(core.state))
            } else {
                None
            }
        });

        if let (Some(state), Some(cbs)) = (transition, &self.cbs) {
            cbs.on_state_changed(state);
        }
    }

    /// Toggle pause (`libvlc_media_player_pause`).
    pub fn pause(&self) {
        let transition = self.player.with_locked(|core| {
            if !core.is_started() {
                return None;
            }
            core.state = if core.is_paused() {
                VlcPlayerState::Playing
            } else {
                VlcPlayerState::Paused
            };
            core.error_reported = false;
            Some(libvlc_state_from_player(core.state))
        });

        if let (Some(state), Some(cbs)) = (transition, &self.cbs) {
            cbs.on_state_changed(state);
        }
    }

    /// Query whether player is actively playing (`libvlc_media_player_is_playing`).
    pub fn is_playing(&self) -> bool {
        self.player
            .with_locked(|core| core.is_started() && !core.is_paused())
    }

    /// Stop playback asynchronously (`libvlc_media_player_stop_async`).
    pub fn stop_async(&self) -> VlcResult<()> {
        let (stopping_media, state_events) = self.player.with_locked(|core| {
            if !core.is_started() {
                return Err(VlcError::Generic("player is not started".into()));
            }
            let media = core.current_media.clone();
            core.state = VlcPlayerState::Stopping;
            let stopping_state = libvlc_state_from_player(core.state);
            core.state = VlcPlayerState::Stopped;
            let stopped_state = libvlc_state_from_player(core.state);
            core.error_reported = false;
            Ok((media, [stopping_state, stopped_state]))
        })?;

        if let Some(ref cbs) = self.cbs {
            if let Some(ref media) = stopping_media {
                cbs.on_media_stopping(media, LibvlcStoppingReason::User);
            }
            for st in state_events {
                cbs.on_state_changed(st);
            }
        }
        Ok(())
    }

    /// Set external renderer item (`libvlc_media_player_set_renderer`).
    pub fn set_renderer(&self, renderer: Option<LibvlcRendererItem>) -> VlcResult<()> {
        self.player.with_locked(|core| {
            core.renderer = renderer;
        });
        Ok(())
    }

    /// Configure memory video callbacks (`libvlc_video_set_callbacks`).
    pub fn video_set_callbacks(
        &self,
        lock_cb: Option<usize>,
        unlock_cb: Option<usize>,
        display_cb: Option<usize>,
        opaque: Option<usize>,
    ) {
        self.player.with_locked(|core| {
            core.switch_vout(Some(VoutDetachKind::VideoCallbacks));
            core.vars.set_address("vmem-lock", lock_cb);
            core.vars.set_address("vmem-unlock", unlock_cb);
            core.vars.set_address("vmem-display", display_cb);
            core.vars.set_address("vmem-data", opaque);
            let _ = core.vars.set_string("dec-dev", "none");
            let _ = core.vars.set_string("vout", "vmem");
            let _ = core.vars.set_string("window", "dummy");
        });
    }

    /// Configure memory video format callbacks (`libvlc_video_set_format_callbacks`).
    pub fn video_set_format_callbacks(&self, setup: Option<usize>, cleanup: Option<usize>) {
        self.player.with_locked(|core| {
            core.vars.set_address("vmem-setup", setup);
            core.vars.set_address("vmem-cleanup", cleanup);
        });
    }

    /// Configure static memory video format (`libvlc_video_set_format`).
    pub fn video_set_format(&self, chroma: &str, width: u32, height: u32, pitch: u32) {
        self.player.with_locked(|core| {
            let _ = core.vars.set_string("vmem-chroma", chroma);
            let _ = core.vars.set_integer("vmem-width", width as i64);
            let _ = core.vars.set_integer("vmem-height", height as i64);
            let _ = core.vars.set_integer("vmem-pitch", pitch as i64);
        });
    }

    /// Configure GPU/windowless output callbacks (`libvlc_video_set_output_callbacks`).
    #[allow(clippy::too_many_arguments)]
    pub fn video_set_output_callbacks(
        &self,
        engine: LibvlcVideoEngine,
        setup_cb: Option<usize>,
        cleanup_cb: Option<usize>,
        set_window_cb: Option<usize>,
        update_output_cb: Option<usize>,
        swap_cb: Option<usize>,
        make_current_cb: Option<usize>,
        get_proc_address_cb: Option<usize>,
        metadata_cb: Option<usize>,
        select_plane_cb: Option<usize>,
        opaque: Option<usize>,
    ) -> bool {
        self.player.with_locked(|core| {
            if engine == LibvlcVideoEngine::Disable {
                core.switch_vout(None);
                return true;
            }

            core.switch_vout(Some(VoutDetachKind::OutputCallbacks));

            let _ = core.vars.set_string("window", "wextern");

            match engine {
                LibvlcVideoEngine::Gles2 => {
                    let _ = core.vars.set_string("vout", "gles2");
                    let _ = core.vars.set_string("gles2", "vgl");
                }
                LibvlcVideoEngine::OpenGl => {
                    let _ = core.vars.set_string("vout", "gl");
                    let _ = core.vars.set_string("gl", "vgl");
                }
                LibvlcVideoEngine::D3d11 => {
                    let _ = core.vars.set_string("vout", "d3d11drawable");
                    let _ = core.vars.set_string("dec-dev", "d3d11");
                }
                LibvlcVideoEngine::D3d9 => {
                    let _ = core.vars.set_string("vout", "direct3d9");
                    let _ = core.vars.set_string("dec-dev", "d3d9");
                }
                LibvlcVideoEngine::Anw => {
                    let _ = core.vars.set_string("vout", "android-display,any");
                    let _ = core.vars.set_string("dec-dev", "android");
                    let _ = core.vars.set_string("window", "android");
                }
                LibvlcVideoEngine::Disable => unreachable!(),
            }

            let _ = core.vars.set_integer("vout-cb-type", engine as i64);
            core.vars.set_address("vout-cb-opaque", opaque);
            core.vars.set_address("vout-cb-setup", setup_cb);
            core.vars.set_address("vout-cb-cleanup", cleanup_cb);
            core.vars.set_address("vout-cb-window-cb", set_window_cb);
            core.vars.set_address("vout-cb-update-output", update_output_cb);
            core.vars.set_address("vout-cb-swap", swap_cb);
            core.vars
                .set_address("vout-cb-get-proc-address", get_proc_address_cb);
            core.vars.set_address("vout-cb-make-current", make_current_cb);
            core.vars.set_address("vout-cb-metadata", metadata_cb);
            core.vars.set_address("vout-cb-select-plane", select_plane_cb);
            true
        })
    }

    /// Set Apple NSObject drawable (`libvlc_media_player_set_nsobject`).
    pub fn set_nsobject(&self, drawable: Option<usize>) -> VlcResult<()> {
        self.player.with_locked(|core| {
            core.switch_vout(Some(VoutDetachKind::NsObject));
            #[cfg(target_vendor = "apple")]
            {
                core.vars.set_address("drawable-nsobject", drawable);
                Ok(())
            }
            #[cfg(not(target_vendor = "apple"))]
            {
                let _ = drawable;
                let _ = core.vars.set_string("window", "none");
                Err(VlcError::Unsupported(
                    "can't set nsobject: APPLE build required".into(),
                ))
            }
        })
    }

    /// Get Apple NSObject drawable (`libvlc_media_player_get_nsobject`).
    pub fn get_nsobject(&self) -> Option<usize> {
        #[cfg(target_vendor = "apple")]
        {
            self.player
                .with_locked(|core| core.vars.get_address("drawable-nsobject"))
        }
        #[cfg(not(target_vendor = "apple"))]
        {
            None
        }
    }

    /// Set X11 window ID (`libvlc_media_player_set_xwindow`).
    pub fn set_xwindow(&self, drawable: u32) {
        self.player.with_locked(|core| {
            core.switch_vout(Some(VoutDetachKind::XWindow));
            let window = if drawable != 0 { "embed-xid,any" } else { "any" };
            let _ = core.vars.set_string("window", window);
            let _ = core.vars.set_integer("drawable-xid", drawable as i64);
        });
    }

    /// Get X11 window ID (`libvlc_media_player_get_xwindow`).
    pub fn get_xwindow(&self) -> u32 {
        self.player
            .with_locked(|core| core.vars.get_integer("drawable-xid").unwrap_or(0) as u32)
    }

    /// Set Windows HWND drawable (`libvlc_media_player_set_hwnd`).
    pub fn set_hwnd(&self, drawable: Option<usize>) -> VlcResult<()> {
        self.player.with_locked(|core| {
            core.switch_vout(Some(VoutDetachKind::Hwnd));
            #[cfg(any(target_os = "windows", target_os = "os2"))]
            {
                let window = if drawable.is_some() {
                    "embed-hwnd,any"
                } else {
                    "any"
                };
                let _ = core.vars.set_string("window", window);
                let _ = core
                    .vars
                    .set_integer("drawable-hwnd", drawable.unwrap_or(0) as i64);
                Ok(())
            }
            #[cfg(not(any(target_os = "windows", target_os = "os2")))]
            {
                let _ = drawable;
                let _ = core.vars.set_string("window", "none");
                Err(VlcError::Unsupported(
                    "can't set hwnd: WIN32 build required".into(),
                ))
            }
        })
    }

    /// Get Windows HWND drawable (`libvlc_media_player_get_hwnd`).
    pub fn get_hwnd(&self) -> Option<usize> {
        #[cfg(any(target_os = "windows", target_os = "os2"))]
        {
            self.player.with_locked(|core| {
                let raw = core.vars.get_integer("drawable-hwnd").unwrap_or(0);
                if raw == 0 { None } else { Some(raw as usize) }
            })
        }
        #[cfg(not(any(target_os = "windows", target_os = "os2")))]
        {
            None
        }
    }

    /// Set Android window context (`libvlc_media_player_set_android_context`).
    pub fn set_android_context(&self, awindow_handler: Option<usize>) -> VlcResult<()> {
        self.player.with_locked(|core| {
            core.switch_vout(Some(VoutDetachKind::AndroidContext));
            #[cfg(target_os = "android")]
            {
                core.vars
                    .set_address("drawable-androidwindow", awindow_handler);
                Ok(())
            }
            #[cfg(not(target_os = "android"))]
            {
                let _ = awindow_handler;
                let _ = core.vars.set_string("window", "none");
                Err(VlcError::Unsupported(
                    "can't set android context: ANDROID build required".into(),
                ))
            }
        })
    }

    /// Configure memory audio callbacks (`libvlc_audio_set_callbacks`).
    pub fn audio_set_callbacks(
        &self,
        play_cb: Option<usize>,
        pause_cb: Option<usize>,
        resume_cb: Option<usize>,
        flush_cb: Option<usize>,
        drain_cb: Option<usize>,
        opaque: Option<usize>,
    ) {
        self.player.with_locked(|core| {
            core.vars.set_address("amem-play", play_cb);
            core.vars.set_address("amem-pause", pause_cb);
            core.vars.set_address("amem-resume", resume_cb);
            core.vars.set_address("amem-flush", flush_cb);
            core.vars.set_address("amem-drain", drain_cb);
            core.vars.set_address("amem-data", opaque);
            let _ = core.vars.set_string("aout", "amem,none");
            core.aout_reset_count += 1;
        });
    }

    /// Configure memory audio volume callback (`libvlc_audio_set_volume_callback`).
    pub fn audio_set_volume_callback(&self, cb: Option<usize>) {
        self.player.with_locked(|core| {
            core.vars.set_address("amem-set-volume", cb);
            core.aout_reset_count += 1;
        });
    }

    /// Configure memory audio format callbacks (`libvlc_audio_set_format_callbacks`).
    pub fn audio_set_format_callbacks(&self, setup: Option<usize>, cleanup: Option<usize>) {
        self.player.with_locked(|core| {
            core.vars.set_address("amem-setup", setup);
            core.vars.set_address("amem-cleanup", cleanup);
            core.aout_reset_count += 1;
        });
    }

    /// Configure static memory audio format (`libvlc_audio_set_format`).
    pub fn audio_set_format(&self, format: &str, rate: u32, channels: u32) {
        self.player.with_locked(|core| {
            let _ = core.vars.set_string("amem-format", format);
            let _ = core.vars.set_integer("amem-rate", rate as i64);
            let _ = core.vars.set_integer("amem-channels", channels as i64);
            core.aout_reset_count += 1;
        });
    }

    /// Get current media length in microseconds (`libvlc_media_player_get_length`).
    pub fn get_length(&self) -> LibvlcTime {
        self.player.with_locked(|core| {
            if core.length == VLC_TICK_INVALID {
                -1
            } else {
                libvlc_time_from_vlc_tick(core.length)
            }
        })
    }

    /// Get current playback time in microseconds (`libvlc_media_player_get_time`).
    pub fn get_time(&self) -> LibvlcTime {
        self.player.with_locked(|core| {
            if core.time == VLC_TICK_INVALID {
                -1
            } else {
                libvlc_time_from_vlc_tick(core.time)
            }
        })
    }

    fn seek_by_time(&self, i_time: LibvlcTime, _fast: bool, whence: VlcPlayerWhence) -> VlcResult<()> {
        let tick = vlc_tick_from_libvlc_time(i_time);
        let pos_event = self.player.with_locked(|core| {
            let target = match whence {
                VlcPlayerWhence::Absolute => tick.max(0),
                VlcPlayerWhence::Relative => {
                    let base = if core.time == VLC_TICK_INVALID {
                        0
                    } else {
                        core.time
                    };
                    base.saturating_add(tick).max(0)
                }
            };

            let clamped = if core.length > 0 {
                target.min(core.length)
            } else {
                target
            };
            core.time = clamped;
            if core.length > 0 {
                core.position = (clamped as f64 / core.length as f64).clamp(0.0, 1.0);
            }
            (libvlc_time_from_vlc_tick(core.time), core.position)
        });

        if let Some(ref cbs) = self.cbs {
            cbs.on_position_changed(pos_event.0, pos_event.1);
        }
        Ok(())
    }

    /// Set absolute playback time in microseconds (`libvlc_media_player_set_time`).
    pub fn set_time(&self, i_time: LibvlcTime, fast: bool) -> VlcResult<()> {
        self.seek_by_time(i_time, fast, VlcPlayerWhence::Absolute)
    }

    /// Jump relative playback time in microseconds (`libvlc_media_player_jump_time`).
    pub fn jump_time(&self, i_time: LibvlcTime) -> VlcResult<()> {
        self.seek_by_time(i_time, false, VlcPlayerWhence::Relative)
    }

    /// Set normalized playback position in `[0.0, 1.0]` (`libvlc_media_player_set_position`).
    pub fn set_position(&self, position: f64, _fast: bool) -> VlcResult<()> {
        let pos_event = self.player.with_locked(|core| {
            let clamped = if position.is_nan() {
                0.0
            } else {
                position.clamp(0.0, 1.0)
            };
            core.position = clamped;
            if core.length > 0 {
                core.time = (clamped * core.length as f64) as VlcTick;
            }
            let out_time = if core.time == VLC_TICK_INVALID {
                0
            } else {
                libvlc_time_from_vlc_tick(core.time)
            };
            (out_time, core.position)
        });

        if let Some(ref cbs) = self.cbs {
            cbs.on_position_changed(pos_event.0, pos_event.1);
        }
        Ok(())
    }

    /// Get normalized playback position (`libvlc_media_player_get_position`).
    pub fn get_position(&self) -> f64 {
        self.player.with_locked(|core| core.position)
    }

    /// Set A-to-B loop by start/end times (`libvlc_media_player_set_abloop_time`).
    pub fn set_abloop_time(&self, a_time: LibvlcTime, b_time: LibvlcTime) -> VlcResult<()> {
        let mut a_tick = vlc_tick_from_libvlc_time(a_time);
        if a_tick >= 0 {
            a_tick = a_tick.saturating_add(VLC_TICK_0);
        }
        let mut b_tick = vlc_tick_from_libvlc_time(b_time);
        if b_tick >= 0 {
            b_tick = b_tick.saturating_add(VLC_TICK_0);
        }

        if a_tick < VLC_TICK_0 || b_tick < VLC_TICK_0 || b_tick <= a_tick {
            return Err(VlcError::InvalidArg(
                "A-B loop requires 0 <= a_time < b_time".into(),
            ));
        }

        self.player.with_locked(|core| {
            let (a_pos, b_pos) = if core.length > 0 {
                (
                    (a_tick as f64 / core.length as f64).clamp(0.0, 1.0),
                    (b_tick as f64 / core.length as f64).clamp(0.0, 1.0),
                )
            } else {
                (0.0, 0.0)
            };
            core.abloop = AbLoopState {
                mode: VlcPlayerAbloop::B,
                a_tick,
                a_pos,
                b_tick,
                b_pos,
            };
            Ok(())
        })
    }

    /// Set A-to-B loop by start/end positions (`libvlc_media_player_set_abloop_position`).
    pub fn set_abloop_position(&self, a_pos: f64, b_pos: f64) -> VlcResult<()> {
        if !(0.0..=1.0).contains(&a_pos) || !(0.0..=1.0).contains(&b_pos) || b_pos <= a_pos {
            return Err(VlcError::InvalidArg(
                "A-B loop requires 0.0 <= a_pos < b_pos <= 1.0".into(),
            ));
        }

        self.player.with_locked(|core| {
            let (a_tick, b_tick) = if core.length > 0 {
                (
                    ((a_pos * core.length as f64) as VlcTick).saturating_add(VLC_TICK_0),
                    ((b_pos * core.length as f64) as VlcTick).saturating_add(VLC_TICK_0),
                )
            } else {
                (VLC_TICK_INVALID, VLC_TICK_INVALID)
            };
            core.abloop = AbLoopState {
                mode: VlcPlayerAbloop::B,
                a_tick,
                a_pos,
                b_tick,
                b_pos,
            };
            Ok(())
        })
    }

    /// Reset A-to-B loop (`libvlc_media_player_reset_abloop`).
    pub fn reset_abloop(&self) -> VlcResult<()> {
        self.player.with_locked(|core| {
            core.abloop = AbLoopState::default();
            Ok(())
        })
    }

    /// Query A-to-B loop status (`libvlc_media_player_get_abloop`).
    ///
    /// Returns `(status, a_time, a_pos, b_time, b_pos)`.
    pub fn get_abloop(&self) -> (LibvlcAbloop, LibvlcTime, f64, LibvlcTime, f64) {
        self.player.with_locked(|core| {
            let ab = core.abloop;
            let status = match ab.mode {
                VlcPlayerAbloop::None => LibvlcAbloop::None,
                VlcPlayerAbloop::A => LibvlcAbloop::A,
                VlcPlayerAbloop::B => LibvlcAbloop::B,
            };
            let a_time = if ab.a_tick == VLC_TICK_INVALID {
                -1
            } else {
                libvlc_time_from_vlc_tick(ab.a_tick)
            };
            let b_time = if ab.b_tick == VLC_TICK_INVALID {
                -1
            } else {
                libvlc_time_from_vlc_tick(ab.b_tick)
            };
            (status, a_time, ab.a_pos, b_time, ab.b_pos)
        })
    }

    /// Select chapter index (`libvlc_media_player_set_chapter`).
    pub fn set_chapter(&self, chapter: i32) {
        if chapter < 0 {
            return;
        }
        let event = self.player.with_locked(|core| {
            let title_idx = core.selected_title_idx?;
            let title = core.titles.get(title_idx)?;
            let ch_idx = chapter as usize;
            let ch = title.chapters.get(ch_idx)?;
            core.selected_chapter_idx = Some(ch_idx);
            Some((
                LibvlcTitleDescription::from_vlc_title(title),
                title_idx,
                LibvlcChapterDescription::from_vlc_chapter(ch),
                ch_idx,
            ))
        });

        if let (Some((t_desc, t_idx, c_desc, c_idx)), Some(cbs)) = (event, &self.cbs) {
            cbs.on_chapter_selection_changed(&t_desc, t_idx, &c_desc, c_idx);
        }
    }

    /// Get selected chapter index or `-1` (`libvlc_media_player_get_chapter`).
    pub fn get_chapter(&self) -> i32 {
        self.player
            .with_locked(|core| core.selected_chapter_idx.map(|i| i as i32).unwrap_or(-1))
    }

    /// Get chapter count of current title or `-1` (`libvlc_media_player_get_chapter_count`).
    pub fn get_chapter_count(&self) -> i32 {
        self.player.with_locked(|core| {
            core.selected_title()
                .map(|t| t.chapters.len() as i32)
                .unwrap_or(-1)
        })
    }

    /// Get chapter count for a specific title index or `-1` (`libvlc_media_player_get_chapter_count_for_title`).
    pub fn get_chapter_count_for_title(&self, i_title: i32) -> i32 {
        if i_title < 0 {
            return -1;
        }
        self.player.with_locked(|core| {
            core.titles
                .get(i_title as usize)
                .map(|t| t.chapters.len() as i32)
                .unwrap_or(-1)
        })
    }

    /// Select title index (`libvlc_media_player_set_title`).
    pub fn set_title(&self, i_title: usize) {
        let event = self.player.with_locked(|core| {
            let title = core.titles.get(i_title)?;
            core.selected_title_idx = Some(i_title);
            core.selected_chapter_idx = if title.chapters.is_empty() {
                None
            } else {
                Some(0)
            };
            Some((LibvlcTitleDescription::from_vlc_title(title), i_title))
        });

        if let (Some((t_desc, t_idx)), Some(cbs)) = (event, &self.cbs) {
            cbs.on_title_selection_changed(&t_desc, t_idx);
        }
    }

    /// Get selected title index or `-1` (`libvlc_media_player_get_title`).
    pub fn get_title(&self) -> i32 {
        self.player
            .with_locked(|core| core.selected_title_idx.map(|i| i as i32).unwrap_or(-1))
    }

    /// Get title count or `-1` (`libvlc_media_player_get_title_count`).
    pub fn get_title_count(&self) -> i32 {
        self.player.with_locked(|core| {
            if core.titles.is_empty() && core.current_media.is_none() {
                -1
            } else {
                core.titles.len() as i32
            }
        })
    }

    /// Get full title descriptions (`libvlc_media_player_get_full_title_descriptions`).
    pub fn get_full_title_descriptions(&self) -> VlcResult<Vec<LibvlcTitleDescription>> {
        self.player.with_locked(|core| {
            if core.titles.is_empty() && core.current_media.is_none() {
                return Err(VlcError::NotFound("no title list available".into()));
            }
            Ok(core
                .titles
                .iter()
                .map(LibvlcTitleDescription::from_vlc_title)
                .collect())
        })
    }

    /// Get full chapter descriptions for a title (or current title if `< 0`).
    /// (`libvlc_media_player_get_full_chapter_descriptions`).
    pub fn get_full_chapter_descriptions(
        &self,
        chapters_of_title: i32,
    ) -> VlcResult<Vec<LibvlcChapterDescription>> {
        self.player.with_locked(|core| {
            let title_idx = if chapters_of_title < 0 {
                core.selected_title_idx
                    .ok_or_else(|| VlcError::NotFound("no title selected".into()))?
            } else {
                chapters_of_title as usize
            };

            let title = core
                .titles
                .get(title_idx)
                .ok_or_else(|| VlcError::NotFound("title index out of bounds".into()))?;

            let count = title.chapters.len();
            let mut descs = Vec::with_capacity(count);
            for (i, chapter) in title.chapters.iter().enumerate() {
                let chapter_end = if i + 1 < count {
                    title.chapters[i + 1].time
                } else {
                    title.length
                };
                let time_offset = libvlc_time_from_vlc_tick(chapter.time);
                let duration = libvlc_time_from_vlc_tick(chapter_end).saturating_sub(time_offset);
                descs.push(LibvlcChapterDescription {
                    i_time_offset: time_offset,
                    i_duration: duration,
                    psz_name: Some(chapter.name.clone()),
                });
            }
            Ok(descs)
        })
    }

    /// Advance to next chapter (`libvlc_media_player_next_chapter`).
    pub fn next_chapter(&self) {
        let next_idx = self.player.with_locked(|core| {
            let title = core.selected_title()?;
            let curr = core.selected_chapter_idx?;
            if curr + 1 < title.chapters.len() {
                Some((curr + 1) as i32)
            } else {
                None
            }
        });
        if let Some(idx) = next_idx {
            self.set_chapter(idx);
        }
    }

    /// Go back to previous chapter (`libvlc_media_player_previous_chapter`).
    pub fn previous_chapter(&self) {
        let prev_idx = self.player.with_locked(|core| {
            let _title = core.selected_title()?;
            let curr = core.selected_chapter_idx?;
            curr.checked_sub(1).map(|i| i as i32)
        });
        if let Some(idx) = prev_idx {
            self.set_chapter(idx);
        }
    }

    /// Set playback rate (`libvlc_media_player_set_rate`).
    pub fn set_rate(&self, rate: f32) -> VlcResult<()> {
        if !rate.is_finite() || rate <= 0.0 {
            return Err(VlcError::InvalidArg("rate must be positive and finite".into()));
        }
        let changed = self.player.with_locked(|core| {
            let prev = core.rate;
            core.rate = rate;
            let _ = core.vars.set_float("rate", rate);
            (prev - rate).abs() > f32::EPSILON
        });
        if changed {
            if let Some(ref cbs) = self.cbs {
                cbs.on_rate_changed(rate);
            }
        }
        Ok(())
    }

    /// Get playback rate (`libvlc_media_player_get_rate`).
    pub fn get_rate(&self) -> f32 {
        self.player.with_locked(|core| core.rate)
    }

    /// Get current media player state (`libvlc_media_player_get_state`).
    pub fn get_state(&self) -> LibvlcState {
        self.player.with_locked(|core| {
            if core.error != VlcPlayerError::None {
                LibvlcState::Error
            } else {
                libvlc_state_from_player(core.state)
            }
        })
    }

    /// Get active vout count (`libvlc_media_player_has_vout`).
    pub fn has_vout(&self) -> usize {
        self.player.with_locked(|core| core.vout.active_vout_count)
    }

    /// Check if media is seekable (`libvlc_media_player_is_seekable`).
    pub fn is_seekable(&self) -> bool {
        self.player.with_locked(|core| core.can_seek())
    }

    /// Navigate menu or 360 viewpoint (`libvlc_media_player_navigate`).
    pub fn navigate(&self, navigate: usize) {
        let Some(&nav) = VLC_PLAYER_NAV_MAP.get(navigate) else {
            return;
        };
        self.player.with_locked(|core| {
            core.last_nav = Some(nav);
        });
    }

    /// Check if playback can pause (`libvlc_media_player_can_pause`).
    pub fn can_pause(&self) -> bool {
        self.player.with_locked(|core| core.can_pause())
    }

    /// Check if selected program is scrambled (`libvlc_media_player_program_scrambled`).
    pub fn program_scrambled(&self) -> bool {
        self.player
            .with_locked(|core| core.selected_program().is_some_and(|p| p.scrambled))
    }

    /// Step to next video frame (`libvlc_media_player_next_frame`).
    pub fn next_frame(&self) {
        let status = self.player.with_locked(|core| {
            if !core.is_started() {
                -22 // -EINVAL
            } else if !core.can_pause() {
                -95 // -ENOTSUP
            } else {
                let first_pause = !core.is_paused();
                core.state = VlcPlayerState::Paused;
                core.frame_step_delta += 1;
                if first_pause { -11 /* -EAGAIN */ } else { 0 }
            }
        });
        if let Some(ref cbs) = self.cbs {
            cbs.on_next_frame_status(status);
        }
    }

    /// Step to previous video frame (`libvlc_media_player_previous_frame`).
    pub fn previous_frame(&self) {
        let status = self.player.with_locked(|core| {
            if !core.is_started() {
                -22 // -EINVAL
            } else if !core.can_pause() || !core.can_seek() {
                -95 // -ENOTSUP
            } else {
                let first_pause = !core.is_paused();
                core.state = VlcPlayerState::Paused;
                core.frame_step_delta -= 1;
                if first_pause { -11 /* -EAGAIN */ } else { 0 }
            }
        });
        if let Some(ref cbs) = self.cbs {
            cbs.on_prev_frame_status(status);
        }
    }

    /// Configure video title display overlay (`libvlc_media_player_set_video_title_display`).
    pub fn set_video_title_display(&self, position: LibvlcPosition, timeout: u32) {
        self.player.with_locked(|core| {
            if position != LibvlcPosition::Disable {
                let align = POSITION_SUBPICTURE_ALIGNMENT[position as usize];
                let _ = core.vars.set_bool("video-title-show", true);
                let _ = core.vars.set_integer("video-title-position", align as i64);
                let _ = core.vars.set_integer("video-title-timeout", timeout as i64);
            } else {
                let _ = core.vars.set_bool("video-title-show", false);
            }
        });
    }

    /// Get snapshot of tracks by type and selection filter (`libvlc_media_player_get_tracklist`).
    pub fn get_tracklist(&self, ty: LibvlcTrackType, selected: bool) -> LibvlcMediaTracklist {
        self.player.with_locked(|core| {
            let cat = libvlc_track_type_to_escat(ty);
            let tracks = core
                .tracks
                .iter()
                .filter(|t| t.cat == cat && (!selected || t.selected))
                .map(LibvlcMediaTrack::from_player_track)
                .collect();
            LibvlcMediaTracklist { tracks }
        })
    }

    /// Get first selected track of a given type (`libvlc_media_player_get_selected_track`).
    pub fn get_selected_track(&self, ty: LibvlcTrackType) -> Option<LibvlcMediaTrack> {
        self.player.with_locked(|core| {
            let cat = libvlc_track_type_to_escat(ty);
            core.tracks
                .iter()
                .find(|t| t.cat == cat && t.selected)
                .map(LibvlcMediaTrack::from_player_track)
        })
    }

    /// Lookup a track by string ES ID (`libvlc_media_player_get_track_from_id`).
    pub fn get_track_from_id(&self, id: &str) -> Option<LibvlcMediaTrack> {
        self.player.with_locked(|core| {
            let cats = [EsCategory::Video, EsCategory::Audio, EsCategory::Spu];
            for cat in cats {
                if let Some(track) = core.tracks.iter().find(|t| t.cat == cat && t.es_id == id) {
                    return Some(LibvlcMediaTrack::from_player_track(track));
                }
            }
            None
        })
    }

    /// Exclusively select one track (`libvlc_media_player_select_track`).
    pub fn select_track(&self, track: &LibvlcMediaTrack) {
        let events = self.player.with_locked(|core| {
            let cat = libvlc_track_type_to_escat(track.i_type);
            let mut unselected: Option<String> = None;
            let mut selected: Option<String> = None;
            for t in &mut core.tracks {
                if t.cat == cat {
                    if t.es_id == track.psz_id {
                        if !t.selected {
                            t.selected = true;
                            selected = Some(t.es_id.clone());
                        }
                    } else if t.selected {
                        t.selected = false;
                        unselected = Some(t.es_id.clone());
                    }
                }
            }
            (track_type_from_cat(cat), unselected, selected)
        });

        if let Some(ref cbs) = self.cbs {
            if events.0 != LibvlcTrackType::Unknown && (events.1.is_some() || events.2.is_some()) {
                cbs.on_track_selection_changed(
                    events.0,
                    events.1.as_deref(),
                    events.2.as_deref(),
                );
            }
        }
    }

    /// Unselect all tracks for a given track type (`libvlc_media_player_unselect_track_type`).
    pub fn unselect_track_type(&self, ty: LibvlcTrackType) {
        let unselected = self.player.with_locked(|core| {
            let cat = libvlc_track_type_to_escat(ty);
            let mut removed = Vec::new();
            for t in &mut core.tracks {
                if t.cat == cat && t.selected {
                    t.selected = false;
                    removed.push(t.es_id.clone());
                }
            }
            removed
        });

        if let Some(ref cbs) = self.cbs {
            if ty != LibvlcTrackType::Unknown {
                for id in unselected {
                    cbs.on_track_selection_changed(ty, Some(&id), None);
                }
            }
        }
    }

    /// Select multiple tracks for one category (`libvlc_media_player_select_tracks`).
    pub fn select_tracks(&self, ty: LibvlcTrackType, tracks: &[&LibvlcMediaTrack]) {
        let ids: HashSet<&str> = tracks.iter().map(|t| t.psz_id.as_str()).collect();
        self.select_tracks_by_id_set(ty, &ids);
    }

    /// Select tracks by comma-delimited string IDs (`libvlc_media_player_select_tracks_by_ids`).
    ///
    /// Passing `None` leaves current selection unchanged; passing `Some("")` or unknown IDs
    /// unselects all tracks of that category.
    pub fn select_tracks_by_ids(&self, ty: LibvlcTrackType, ids: Option<&str>) {
        let Some(raw) = ids else {
            return;
        };
        let set: HashSet<&str> = raw.split(',').filter(|s| !s.is_empty()).collect();
        self.select_tracks_by_id_set(ty, &set);
    }

    fn select_tracks_by_id_set(&self, ty: LibvlcTrackType, ids: &HashSet<&str>) {
        let (unselected, selected) = self.player.with_locked(|core| {
            let cat = libvlc_track_type_to_escat(ty);
            let mut unsel = Vec::new();
            let mut sel = Vec::new();
            for t in &mut core.tracks {
                if t.cat != cat {
                    continue;
                }
                let want = ids.contains(t.es_id.as_str());
                if t.selected && !want {
                    t.selected = false;
                    unsel.push(t.es_id.clone());
                } else if !t.selected && want {
                    t.selected = true;
                    sel.push(t.es_id.clone());
                }
            }
            (unsel, sel)
        });

        if let Some(ref cbs) = self.cbs {
            if ty != LibvlcTrackType::Unknown {
                for id in unselected {
                    cbs.on_track_selection_changed(ty, Some(&id), None);
                }
                for id in selected {
                    cbs.on_track_selection_changed(ty, None, Some(&id));
                }
            }
        }
    }

    /// Add an external subtitle or audio slave (`libvlc_media_player_add_slave`).
    pub fn add_slave(
        &self,
        slave_type: LibvlcMediaSlaveType,
        uri: &str,
        select: bool,
    ) -> VlcResult<()> {
        if uri.is_empty() {
            return Err(VlcError::InvalidArg("slave uri cannot be empty".into()));
        }
        let cat = match slave_type {
            LibvlcMediaSlaveType::Subtitle => EsCategory::Spu,
            LibvlcMediaSlaveType::Audio => EsCategory::Audio,
        };
        self.player.with_locked(|core| {
            core.slaves.push(MediaSlaveEntry {
                slave_type,
                cat,
                uri: uri.to_string(),
                selected: select,
            });
            Ok(())
        })
    }

    /// Apply or disable equalizer settings (`libvlc_media_player_set_equalizer`).
    pub fn set_equalizer(&self, equalizer: Option<&LibvlcEqualizer>) -> VlcResult<()> {
        let formatted_bands = match equalizer {
            Some(eq) => Some((eq.f_preamp, eq.format_bands_string()?)),
            None => None,
        };

        self.player.with_locked(|core| {
            let filter_val = if formatted_bands.is_some() {
                "equalizer"
            } else {
                ""
            };

            if let Some((preamp, ref bands)) = formatted_bands {
                let _ = core.vars.set_float("equalizer-preamp", preamp);
                let _ = core.vars.set_string("equalizer-bands", bands.clone());
            }
            let _ = core.vars.set_string("audio-filter", filter_val);

            if core.aout_present {
                if let Some((preamp, ref bands)) = formatted_bands {
                    let _ = core.aout_vars.set_float("equalizer-preamp", preamp);
                    let _ = core.aout_vars.set_string("equalizer-bands", bands.clone());
                }
                let _ = core.aout_vars.set_string("audio-filter", filter_val);
            }
            Ok(())
        })
    }

    /// Select program by group ID (`libvlc_media_player_select_program_id`).
    pub fn select_program_id(&self, program_id: i32) {
        let (unselected_id, selected_id) = self.player.with_locked(|core| {
            let mut prev = -1;
            let mut next = -1;
            for p in &mut core.programs {
                if p.selected {
                    prev = p.group_id;
                    p.selected = false;
                }
                if p.group_id == program_id {
                    p.selected = true;
                    next = p.group_id;
                }
            }
            (prev, next)
        });

        if let Some(ref cbs) = self.cbs {
            if unselected_id != -1 || selected_id != -1 {
                cbs.on_program_selection_changed(unselected_id, selected_id);
            }
        }
    }

    /// Get selected program (`libvlc_media_player_get_selected_program`).
    pub fn get_selected_program(&self) -> Option<LibvlcPlayerProgram> {
        self.player
            .with_locked(|core| core.selected_program().map(LibvlcPlayerProgram::from_vlc_program))
    }

    /// Get program by group ID (`libvlc_media_player_get_program_from_id`).
    pub fn get_program_from_id(&self, group_id: i32) -> Option<LibvlcPlayerProgram> {
        self.player.with_locked(|core| {
            core.programs
                .iter()
                .find(|p| p.group_id == group_id)
                .map(LibvlcPlayerProgram::from_vlc_program)
        })
    }

    /// Get snapshot list of all programs (`libvlc_media_player_get_programlist`).
    pub fn get_programlist(&self) -> Option<LibvlcPlayerProgramlist> {
        self.player.with_locked(|core| {
            if core.programs.is_empty() {
                return None;
            }
            let programs = core
                .programs
                .iter()
                .map(LibvlcPlayerProgram::from_vlc_program)
                .collect();
            Some(LibvlcPlayerProgramlist { programs })
        })
    }

    /// Set media player role (`libvlc_media_player_set_role`).
    pub fn set_role(&self, role: usize) -> VlcResult<()> {
        let role_str = ROLES
            .get(role)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown media role {role}")))?;
        self.player
            .with_locked(|core| core.vars.set_string("role", *role_str))
    }

    /// Get media player role (`libvlc_media_player_get_role`).
    pub fn get_role(&self) -> i32 {
        self.player.with_locked(|core| {
            let Some(val) = core.vars.get_raw_string("role") else {
                return 0;
            };
            ROLES
                .iter()
                .position(|&r| r == val)
                .map(|i| i as i32)
                .unwrap_or(-1)
        })
    }

    /// Enable or disable stream recording (`libvlc_media_player_record`).
    pub fn record(&self, enable: bool, dir_path: Option<&str>) {
        let notify = self.player.with_locked(|core| {
            let prev = core.recording;
            core.recording = enable;
            if enable {
                if let Some(path) = dir_path {
                    let _ = core.vars.set_string("record-file", path);
                }
            }
            let file_path = if !enable {
                core.vars.get_string("record-file")
            } else {
                None
            };
            (prev != enable, file_path)
        });

        if notify.0 {
            if let Some(ref cbs) = self.cbs {
                cbs.on_recording_changed(enable, notify.1.as_deref());
            }
        }
    }

    /// Register high-precision watch-time callbacks (`libvlc_media_player_watch_time`).
    pub fn watch_time(
        &self,
        min_period_us: LibvlcTime,
        cbs: Arc<dyn LibvlcMediaPlayerWatchTimeCbs>,
    ) -> VlcResult<()> {
        if cbs.version() > 0 {
            return Err(VlcError::InvalidArg(format!(
                "unsupported watch_time_cbs version {}",
                cbs.version()
            )));
        }
        self.player.with_locked(|core| {
            if core.timer.active {
                return Err(VlcError::Generic(
                    "libvlc_media_player_watch_time error: already watching for events".into(),
                ));
            }
            core.timer.active = true;
            core.timer.min_period = vlc_tick_from_libvlc_time(min_period_us);
            core.timer.cbs = Some(cbs);
            core.timer.seeking = false;
            Ok(())
        })
    }

    /// Unregister watch-time callbacks (`libvlc_media_player_unwatch_time`).
    pub fn unwatch_time(&self) {
        self.player.with_locked(|core| {
            core.timer.active = false;
            core.timer.cbs = None;
            core.timer.seeking = false;
        });
    }

    /// Dispatch a core timer update (`player_timer_on_update` in `lib/media_player.c`).
    pub fn dispatch_timer_update(&self, point: &VlcPlayerTimerPoint) {
        let cb = self.player.with_locked(|core| {
            if !core.timer.active || core.timer.seeking {
                return None;
            }
            core.timer.cbs.clone()
        });
        if let Some(cb) = cb {
            let libpoint = LibvlcMediaPlayerTimePoint::from_core(point);
            cb.on_update(&libpoint);
        }
    }

    /// Dispatch a core timer pause (`player_timer_on_paused`).
    pub fn dispatch_timer_paused(&self, system_date: VlcTick) {
        let cb = self
            .player
            .with_locked(|core| if core.timer.active { core.timer.cbs.clone() } else { None });
        if let Some(cb) = cb {
            cb.on_paused(libvlc_time_from_vlc_tick(system_date));
        }
    }

    /// Dispatch a core timer seek (`player_timer_on_seek`).
    pub fn dispatch_timer_seek(&self, point: Option<&VlcPlayerTimerPoint>) {
        let cb = self.player.with_locked(|core| {
            if !core.timer.active {
                return None;
            }
            core.timer.seeking = point.is_some();
            core.timer.cbs.clone()
        });
        if let Some(cb) = cb {
            let libpoint = point.map(LibvlcMediaPlayerTimePoint::from_core);
            cb.on_seek(libpoint.as_ref());
        }
    }

    /// Seed or update core player state and emit corresponding LibVLC callbacks
    /// (mirrors internal `vlc_player_cbs` + `vlc_player_aout_cbs` dispatch).
    pub fn notify_length_changed(&self, new_length: VlcTick) {
        self.player.with_locked(|core| {
            core.length = new_length;
        });
        if let Some(ref cbs) = self.cbs {
            cbs.on_length_changed(libvlc_time_from_vlc_tick(new_length));
        }
    }

    pub fn notify_buffering_changed(&self, buffering: f32) {
        if let Some(ref cbs) = self.cbs {
            cbs.on_buffering_changed(buffering);
        }
    }

    pub fn notify_error_changed(&self, error: VlcPlayerError) {
        let (state, is_err) = self.player.with_locked(|core| {
            core.error = error;
            core.error_reported = error != VlcPlayerError::None;
            let st = match error {
                VlcPlayerError::None => libvlc_state_from_player(core.state),
                VlcPlayerError::Generic => LibvlcState::Error,
            };
            (st, core.error_reported)
        });
        let _ = is_err;
        if let Some(ref cbs) = self.cbs {
            cbs.on_state_changed(state);
        }
    }

    pub fn notify_capabilities_changed(&self, new_caps: u32) {
        let old_caps = self.player.with_locked(|core| {
            let old = core.capabilities;
            core.capabilities = new_caps;
            old
        });
        if let Some(ref cbs) = self.cbs {
            cbs.on_capabilities_changed(old_caps, new_caps);
        }
    }

    pub fn notify_cork_changed(&self, cork_count: u32) {
        self.player.with_locked(|core| {
            core.cork_count = cork_count;
            let _ = core.vars.set_integer("corks", cork_count as i64);
        });
        if cork_count > 1 {
            return;
        }
        if let Some(ref cbs) = self.cbs {
            cbs.on_cork_changed(cork_count == 1);
        }
    }

    pub fn notify_vout_changed(
        &self,
        _action: VlcPlayerVoutAction,
        cat: EsCategory,
        vout_count: usize,
    ) {
        if cat != EsCategory::Video {
            return;
        }
        self.player.with_locked(|core| {
            core.vout.active_vout_count = vout_count;
        });
        if let Some(ref cbs) = self.cbs {
            cbs.on_vout_changed(vout_count);
        }
    }

    pub fn notify_media_meta_changed(&self, media: &Arc<LibvlcMedia>) {
        let newly_parsed = media.try_mark_parsed_done();
        if let Some(ref cbs) = self.cbs {
            if newly_parsed {
                cbs.on_media_parsed(media);
            }
            cbs.on_media_meta_changed(media);
        }
    }

    pub fn notify_media_subitems_changed(&self, media: &Arc<LibvlcMedia>, subitems: &[String]) {
        media.add_subtree(subitems);
        if let Some(ref cbs) = self.cbs {
            cbs.on_media_subitems_changed(media);
        }
    }

    pub fn notify_media_attachments_added(
        &self,
        media: Option<&Arc<LibvlcMedia>>,
        attachments: &[String],
    ) {
        if attachments.is_empty() {
            return;
        }
        if let Some(m) = media {
            if let Ok(mut guard) = m.attachments.lock() {
                guard.extend(attachments.iter().cloned());
            }
        }
        if let Some(ref cbs) = self.cbs {
            cbs.on_media_attachments_added(media, attachments);
        }
    }

    pub fn notify_aout_volume_changed(&self, volume: f32) {
        self.player.with_locked(|core| {
            core.aout_volume = volume;
            let _ = core.vars.set_float("volume", volume);
        });
        if let Some(ref cbs) = self.cbs {
            cbs.on_audio_volume_changed(volume);
        }
    }

    pub fn notify_aout_mute_changed(&self, muted: bool) {
        self.player.with_locked(|core| {
            core.aout_muted = muted;
            let _ = core.vars.set_bool("mute", muted);
        });
        if let Some(ref cbs) = self.cbs {
            cbs.on_audio_mute_changed(muted);
        }
    }

    pub fn notify_aout_device_changed(&self, device: &str) {
        self.player.with_locked(|core| {
            core.aout_device = device.to_string();
            let _ = core.vars.set_string("audio-device", device);
        });
        if let Some(ref cbs) = self.cbs {
            cbs.on_audio_device_changed(device);
        }
    }

    /// Populate tracks for deterministic playback/testing scenarios.
    pub fn set_tracks(&self, tracks: Vec<VlcPlayerTrack>) {
        let added: Vec<(LibvlcTrackType, String)> = tracks
            .iter()
            .map(|t| (track_type_from_cat(t.cat), t.es_id.clone()))
            .collect();
        self.player.with_locked(|core| {
            core.tracks = tracks;
        });
        if let Some(ref cbs) = self.cbs {
            for (ty, id) in added {
                cbs.on_track_list_changed(LibvlcListAction::Added, ty, &id);
            }
        }
    }

    /// Populate titles for deterministic playback/testing scenarios.
    pub fn set_titles(&self, titles: Vec<VlcPlayerTitle>) {
        self.player.with_locked(|core| {
            core.titles = titles;
            core.selected_title_idx = if core.titles.is_empty() { None } else { Some(0) };
            core.selected_chapter_idx = core
                .titles
                .first()
                .and_then(|t| if t.chapters.is_empty() { None } else { Some(0) });
        });
        if let Some(ref cbs) = self.cbs {
            cbs.on_titles_changed();
        }
    }

    /// Populate programs for deterministic playback/testing scenarios.
    pub fn set_programs(&self, programs: Vec<VlcPlayerProgram>) {
        let added: Vec<i32> = programs.iter().map(|p| p.group_id).collect();
        self.player.with_locked(|core| {
            core.programs = programs;
        });
        if let Some(ref cbs) = self.cbs {
            for gid in added {
                cbs.on_program_list_changed(LibvlcListAction::Added, gid);
            }
        }
    }

    /// Read a player variable value (`var_Get*`).
    pub fn get_var(&self, name: &str) -> Option<VlcValue> {
        self.player.with_locked(|core| core.vars.get(name).cloned())
    }

    /// Read a player address variable (`var_GetAddress`).
    pub fn get_var_address(&self, name: &str) -> Option<usize> {
        self.player.with_locked(|core| core.vars.get_address(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct TestEvents {
        states: Mutex<Vec<LibvlcState>>,
        screenshots: Mutex<Vec<String>>,
        parsed_count: AtomicUsize,
        corks: Mutex<Vec<bool>>,
    }

    impl LibvlcMediaPlayerCbs for TestEvents {
        fn on_state_changed(&self, state: LibvlcState) {
            self.states.lock().unwrap().push(state);
        }
        fn on_screenshot_taken(&self, file_path: &str) {
            self.screenshots.lock().unwrap().push(file_path.to_string());
        }
        fn on_media_parsed(&self, _media: &Arc<LibvlcMedia>) {
            self.parsed_count.fetch_add(1, Ordering::Relaxed);
        }
        fn on_cork_changed(&self, corked: bool) {
            self.corks.lock().unwrap().push(corked);
        }
    }

    #[test]
    fn state_mapping_and_playback_lifecycle() {
        assert_eq!(libvlc_state_from_player(VlcPlayerState::Stopped), LibvlcState::Stopped);
        assert_eq!(libvlc_state_from_player(VlcPlayerState::Started), LibvlcState::Opening);
        assert_eq!(libvlc_state_from_player(VlcPlayerState::Playing), LibvlcState::Playing);
        assert_eq!(libvlc_state_from_player(VlcPlayerState::Paused), LibvlcState::Paused);
        assert_eq!(libvlc_state_from_player(VlcPlayerState::Stopping), LibvlcState::Stopping);

        let inst = LibvlcInstance::new();
        let events = Arc::new(TestEvents::default());
        let media = LibvlcMedia::new("file:///sample.mkv");
        let mp = LibvlcMediaPlayer::new_from_media(inst.clone(), media.clone(), Some(events.clone()))
            .unwrap();

        assert_eq!(mp.get_state(), LibvlcState::Stopped);
        mp.play().unwrap();
        assert!(mp.is_playing());
        assert_eq!(mp.get_state(), LibvlcState::Playing);

        mp.pause();
        assert!(!mp.is_playing());
        assert_eq!(mp.get_state(), LibvlcState::Paused);

        mp.stop_async().unwrap();
        assert_eq!(mp.get_state(), LibvlcState::Stopped);
        assert_eq!(
            *events.states.lock().unwrap(),
            vec![
                LibvlcState::Opening,
                LibvlcState::Playing,
                LibvlcState::Paused,
                LibvlcState::Stopping,
                LibvlcState::Stopped,
            ]
        );

        // First meta change triggers parsed once; second does not.
        mp.notify_media_meta_changed(&media);
        mp.notify_media_meta_changed(&media);
        assert_eq!(events.parsed_count.load(Ordering::Relaxed), 1);

        // Cork count > 1 is suppressed; snapshot propagates via instance.
        mp.notify_cork_changed(1);
        mp.notify_cork_changed(2);
        mp.notify_cork_changed(0);
        assert_eq!(*events.corks.lock().unwrap(), vec![true, false]);

        inst.trigger_snapshot_taken("/tmp/shot.png");
        assert_eq!(*events.screenshots.lock().unwrap(), vec!["/tmp/shot.png"]);
    }

    #[test]
    fn vout_switching_equalizer_and_roles() {
        let inst = LibvlcInstance::new();
        inst.set_default_var("vout", VlcValue::String("default_vout".into()));
        inst.set_default_var("dec-dev", VlcValue::String("default_dec".into()));
        let mp = LibvlcMediaPlayer::new(inst, None).unwrap();

        // Video callbacks set vmem and detach cleanly when switching to OpenGL output callbacks.
        mp.video_set_callbacks(Some(0x10), Some(0x20), Some(0x30), Some(0x40));
        assert_eq!(mp.get_var("vout"), Some(VlcValue::String("vmem".into())));
        assert_eq!(mp.get_var_address("vmem-lock"), Some(0x10));

        assert!(mp.video_set_output_callbacks(
            LibvlcVideoEngine::OpenGl,
            Some(0x100),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(0x200),
        ));
        assert_eq!(mp.get_var_address("vmem-lock"), None);
        assert_eq!(mp.get_var("vout"), Some(VlcValue::String("gl".into())));
        assert_eq!(mp.get_var("gl"), Some(VlcValue::String("vgl".into())));
        assert_eq!(
            mp.get_var("vout-cb-type"),
            Some(VlcValue::Int(LibvlcVideoEngine::OpenGl as i64))
        );

        // Disabling output callbacks restores defaults.
        assert!(mp.video_set_output_callbacks(
            LibvlcVideoEngine::Disable,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ));
        assert_eq!(
            mp.get_var("vout"),
            Some(VlcValue::String("default_vout".into()))
        );
        assert_eq!(
            mp.get_var("dec-dev"),
            Some(VlcValue::String("default_dec".into()))
        );

        // Equalizer formatting and clamping.
        let mut eq = LibvlcEqualizer::new_from_preset(0).unwrap();
        eq.set_preamp(25.0).unwrap();
        assert_eq!(eq.get_preamp(), 20.0);
        eq.set_amp_at_index(-30.0, 2).unwrap();
        assert_eq!(eq.get_amp_at_index(2), -20.0);
        mp.set_equalizer(Some(&eq)).unwrap();
        assert_eq!(
            mp.get_var("audio-filter"),
            Some(VlcValue::String("equalizer".into()))
        );
        let bands = match mp.get_var("equalizer-bands") {
            Some(VlcValue::String(s)) => s,
            other => panic!("unexpected equalizer-bands: {other:?}"),
        };
        assert!(bands.len() <= EQZ_BANDS_MAX * EQZ_BAND_VALUE_SIZE);
        assert!(bands.contains("-20.0000000"));

        // Roles lookup.
        mp.set_role(LibvlcMediaPlayerRole::Game as usize).unwrap();
        assert_eq!(mp.get_role(), LibvlcMediaPlayerRole::Game as i32);
        assert!(mp.set_role(ROLES.len()).is_err());

        // Video title position alignment table.
        mp.set_video_title_display(LibvlcPosition::BottomRight, 1500);
        assert_eq!(mp.get_var("video-title-show"), Some(VlcValue::Bool(true)));
        assert_eq!(
            mp.get_var("video-title-position"),
            Some(VlcValue::Int((SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT) as i64))
        );
        assert_eq!(
            mp.get_var("video-title-timeout"),
            Some(VlcValue::Int(1500))
        );
    }

    #[test]
    fn tracks_programs_titles_chapters_and_abloop() {
        let inst = LibvlcInstance::new();
        let mp = LibvlcMediaPlayer::new(inst, None).unwrap();

        mp.notify_length_changed(vlc_tick_from_sec(120));
        assert_eq!(mp.get_length(), 120_000_000);

        mp.set_abloop_time(5_000_000, 15_000_000).unwrap();
        let (status, a_us, _, b_us, _) = mp.get_abloop();
        assert_eq!(status, LibvlcAbloop::B);
        assert_eq!(a_us, 5_000_000 + VLC_TICK_0);
        assert_eq!(b_us, 15_000_000 + VLC_TICK_0);
        mp.reset_abloop().unwrap();
        assert_eq!(mp.get_abloop().0, LibvlcAbloop::None);

        mp.set_titles(vec![VlcPlayerTitle {
            name: "Main Movie".into(),
            length: vlc_tick_from_sec(100),
            flags: 0,
            chapters: vec![
                VlcPlayerChapter {
                    name: "Intro".into(),
                    time: 0,
                },
                VlcPlayerChapter {
                    name: "Act I".into(),
                    time: vlc_tick_from_sec(30),
                },
            ],
        }]);

        let chapters = mp.get_full_chapter_descriptions(-1).unwrap();
        assert_eq!(chapters.len(), 2);
        assert_eq!(chapters[0].i_duration, 30_000_000);
        assert_eq!(chapters[1].i_duration, 70_000_000);

        mp.set_tracks(vec![
            VlcPlayerTrack {
                es_id: "audio/0".into(),
                id_stable: true,
                cat: EsCategory::Audio,
                name: "English".into(),
                selected: true,
                codec: VlcFourcc::from_bytes(*b"mp4a"),
                original_fourcc: VlcFourcc::from_bytes(*b"mp4a"),
                bitrate: 192_000,
                language: Some("eng".into()),
                description: None,
            },
            VlcPlayerTrack {
                es_id: "audio/1".into(),
                id_stable: true,
                cat: EsCategory::Audio,
                name: "French".into(),
                selected: false,
                codec: VlcFourcc::from_bytes(*b"mp4a"),
                original_fourcc: VlcFourcc::from_bytes(*b"mp4a"),
                bitrate: 192_000,
                language: Some("fre".into()),
                description: None,
            },
        ]);

        let track = mp.get_track_from_id("audio/1").unwrap();
        mp.select_track(&track);
        assert_eq!(
            mp.get_selected_track(LibvlcTrackType::Audio)
                .unwrap()
                .psz_id,
            "audio/1"
        );
        mp.unselect_track_type(LibvlcTrackType::Audio);
        assert!(mp.get_selected_track(LibvlcTrackType::Audio).is_none());

        mp.set_programs(vec![VlcPlayerProgram {
            group_id: 101,
            name: "HD Feed".into(),
            selected: false,
            scrambled: true,
        }]);
        mp.select_program_id(101);
        assert!(mp.program_scrambled());
        assert_eq!(mp.get_programlist().unwrap().count(), 1);
    }

    #[test]
    fn watch_time_interpolation_and_reentrant_lock() {
        let point = LibvlcMediaPlayerTimePoint {
            position: 0.25,
            rate: 2.0,
            ts_us: 10_000_000,
            length_us: 40_000_000,
            system_date_us: 1_000_000,
        };

        // At system_now = 1_500_000 (0.5s later) with rate = 2.0, media advances 1.0s.
        let (ts_us, pos) = libvlc_media_player_time_point_interpolate(&point, 1_500_000).unwrap();
        assert_eq!(ts_us, 11_000_000);
        assert!((pos - 0.275).abs() < 1e-9);

        let next_date =
            libvlc_media_player_time_point_get_next_date(&point, 1_500_000, ts_us, 1_000_000)
                .unwrap();
        assert_eq!(next_date, 2_000_000);

        // Reentrant locking & bounded wait/signal check.
        let inst = LibvlcInstance::new();
        let mp = LibvlcMediaPlayer::new(inst, None).unwrap();
        mp.lock();
        mp.lock();
        mp.signal();
        let _ = mp.wait_timeout(Duration::from_micros(200));
        mp.unlock();
        mp.unlock();
        assert!(mp.release());
    }
}
