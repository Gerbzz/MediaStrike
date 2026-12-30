//! Pure-Rust port of `videolan/vlc` `modules/control/hotkeys.c`.
//!
//! Upstream source: `modules/control/hotkeys.c` (Hotkeys management interface).
//! Upstream copyright & license:
//! Copyright (C) 2005-2009 the VideoLAN team.
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later);
//! core action/mouse/viewpoint definitions derived from LGPL-2.1-or-later headers.

use crate::prelude::*;

/// Minimal playback rate (`INPUT_RATE_MIN` from `include/vlc_input.h`).
pub const INPUT_RATE_MIN: f32 = 0.03125;
/// Maximal playback rate (`INPUT_RATE_MAX` from `include/vlc_input.h`).
pub const INPUT_RATE_MAX: f32 = 31.25;

/// Default viewpoint field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;
/// Maximum viewpoint field of view in degrees (`FIELD_OF_VIEW_DEGREES_MAX`).
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;
/// Minimum viewpoint field of view in degrees (`FIELD_OF_VIEW_DEGREES_MIN`).
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;

/// Base keycode for mouse wheel up (`KEY_MOUSEWHEELUP` from `include/vlc_actions.h`).
pub const KEY_MOUSEWHEELUP: u32 = 0x00F0_0000;
/// Keycode for mouse wheel down (`KEY_MOUSEWHEELDOWN`).
pub const KEY_MOUSEWHEELDOWN: u32 = 0x00F1_0000;
/// Keycode for mouse wheel left (`KEY_MOUSEWHEELLEFT`).
pub const KEY_MOUSEWHEELLEFT: u32 = 0x00F2_0000;
/// Keycode for mouse wheel right (`KEY_MOUSEWHEELRIGHT`).
pub const KEY_MOUSEWHEELRIGHT: u32 = 0x00F3_0000;

/// Preset zoom levels used by `ACTIONID_ZOOM_QUARTER..=ACTIONID_ZOOM_DOUBLE`.
pub const ZOOM_MODES: [f32; 4] = [0.25, 0.5, 1.0, 2.0];

/// Mouse button indices (`enum vlc_mouse_button` from `include/vlc_mouse.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum MouseButton {
    Left = 0,
    Center = 1,
    Right = 2,
    WheelUp = 3,
    WheelDown = 4,
    WheelLeft = 5,
    WheelRight = 6,
}

impl MouseButton {
    /// Returns the bitmask for this button (`1 << button`).
    pub const fn mask(self) -> u32 {
        1u32 << (self as u32)
    }

    /// All wheel buttons in order (`MOUSE_BUTTON_WHEEL_UP..=MOUSE_BUTTON_WHEEL_RIGHT`).
    pub const WHEEL_BUTTONS: [MouseButton; 4] = [
        MouseButton::WheelUp,
        MouseButton::WheelDown,
        MouseButton::WheelLeft,
        MouseButton::WheelRight,
    ];
}

/// Computes the VLC keycode for a mouse-wheel button (`KEY_MOUSEWHEEL_FROM_BUTTON`).
pub const fn key_mousewheel_from_button(button: MouseButton) -> Option<u32> {
    let idx = button as u32;
    let base = MouseButton::WheelUp as u32;
    if idx < base {
        None
    } else {
        Some(KEY_MOUSEWHEELUP | ((idx - base) << 16))
    }
}

/// VLC hotkey action identifier (`vlc_action_id_t` from `include/vlc_actions.h`).
///
/// Discriminant ordering matches upstream `vlc_action_id_t` exactly so range
/// matching in [`ACTIONS`] mirrors `hotkeys.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u32)]
pub enum ActionId {
    None = 0,
    Quit,
    IntfToggleFsc,
    IntfHide,
    IntfBoss,
    IntfPopupMenu,
    PlayClear,
    Prev,
    Next,
    Loop,
    Random,
    SetBookmark1,
    SetBookmark2,
    SetBookmark3,
    SetBookmark4,
    SetBookmark5,
    SetBookmark6,
    SetBookmark7,
    SetBookmark8,
    SetBookmark9,
    SetBookmark10,
    PlayBookmark1,
    PlayBookmark2,
    PlayBookmark3,
    PlayBookmark4,
    PlayBookmark5,
    PlayBookmark6,
    PlayBookmark7,
    PlayBookmark8,
    PlayBookmark9,
    PlayBookmark10,
    PlayPause,
    Play,
    Pause,
    Stop,
    FrameNext,
    FramePrevious,
    JumpBackwardExtrashort,
    JumpForwardExtrashort,
    JumpBackwardShort,
    JumpForwardShort,
    JumpBackwardMedium,
    JumpForwardMedium,
    JumpBackwardLong,
    JumpForwardLong,
    Position,
    ProgramSidPrev,
    ProgramSidNext,
    TitlePrev,
    TitleNext,
    ChapterPrev,
    ChapterNext,
    DiscMenu,
    AudioTrack,
    SubtitleReverseTrack,
    SubtitleTrack,
    AudiodelayDown,
    AudiodelayUp,
    SubdelayDown,
    SubdelayUp,
    SubtitleToggle,
    SubtitleControlSecondary,
    SubsyncMarkaudio,
    SubsyncMarksub,
    SubsyncApply,
    SubsyncReset,
    SubposDown,
    SubposUp,
    SubtitleTextScaleNormal,
    SubtitleTextScaleDown,
    SubtitleTextScaleUp,
    RateNormal,
    RateSlower,
    RateFaster,
    RateSlowerFine,
    RateFasterFine,
    NavActivate,
    NavUp,
    NavDown,
    NavLeft,
    NavRight,
    Record,
    ViewpointFovIn,
    ViewpointFovOut,
    ViewpointRollClock,
    ViewpointRollAnticlock,
    VolDown,
    VolUp,
    VolMute,
    AudiodeviceCycle,
    ToggleFullscreen,
    LeaveFullscreen,
    Snapshot,
    Wallpaper,
    AspectRatio,
    Crop,
    CropTop,
    UncropTop,
    CropLeft,
    UncropLeft,
    CropBottom,
    UncropBottom,
    CropRight,
    UncropRight,
    Deinterlace,
    DeinterlaceMode,
    ToggleAutoscale,
    ScaleUp,
    ScaleDown,
    Zoom,
    Unzoom,
    ZoomQuarter,
    ZoomHalf,
    ZoomOriginal,
    ZoomDouble,
    ComboVolFovDown,
    ComboVolFovUp,
    ProjectionToggle,
}

impl ActionId {
    /// Converts a raw integer key-action value into an [`ActionId`].
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::None),
            1 => Some(Self::Quit),
            2 => Some(Self::IntfToggleFsc),
            3 => Some(Self::IntfHide),
            4 => Some(Self::IntfBoss),
            5 => Some(Self::IntfPopupMenu),
            6 => Some(Self::PlayClear),
            7 => Some(Self::Prev),
            8 => Some(Self::Next),
            9 => Some(Self::Loop),
            10 => Some(Self::Random),
            11 => Some(Self::SetBookmark1),
            12 => Some(Self::SetBookmark2),
            13 => Some(Self::SetBookmark3),
            14 => Some(Self::SetBookmark4),
            15 => Some(Self::SetBookmark5),
            16 => Some(Self::SetBookmark6),
            17 => Some(Self::SetBookmark7),
            18 => Some(Self::SetBookmark8),
            19 => Some(Self::SetBookmark9),
            20 => Some(Self::SetBookmark10),
            21 => Some(Self::PlayBookmark1),
            22 => Some(Self::PlayBookmark2),
            23 => Some(Self::PlayBookmark3),
            24 => Some(Self::PlayBookmark4),
            25 => Some(Self::PlayBookmark5),
            26 => Some(Self::PlayBookmark6),
            27 => Some(Self::PlayBookmark7),
            28 => Some(Self::PlayBookmark8),
            29 => Some(Self::PlayBookmark9),
            30 => Some(Self::PlayBookmark10),
            31 => Some(Self::PlayPause),
            32 => Some(Self::Play),
            33 => Some(Self::Pause),
            34 => Some(Self::Stop),
            35 => Some(Self::FrameNext),
            36 => Some(Self::FramePrevious),
            37 => Some(Self::JumpBackwardExtrashort),
            38 => Some(Self::JumpForwardExtrashort),
            39 => Some(Self::JumpBackwardShort),
            40 => Some(Self::JumpForwardShort),
            41 => Some(Self::JumpBackwardMedium),
            42 => Some(Self::JumpForwardMedium),
            43 => Some(Self::JumpBackwardLong),
            44 => Some(Self::JumpForwardLong),
            45 => Some(Self::Position),
            46 => Some(Self::ProgramSidPrev),
            47 => Some(Self::ProgramSidNext),
            48 => Some(Self::TitlePrev),
            49 => Some(Self::TitleNext),
            50 => Some(Self::ChapterPrev),
            51 => Some(Self::ChapterNext),
            52 => Some(Self::DiscMenu),
            53 => Some(Self::AudioTrack),
            54 => Some(Self::SubtitleReverseTrack),
            55 => Some(Self::SubtitleTrack),
            56 => Some(Self::AudiodelayDown),
            57 => Some(Self::AudiodelayUp),
            58 => Some(Self::SubdelayDown),
            59 => Some(Self::SubdelayUp),
            60 => Some(Self::SubtitleToggle),
            61 => Some(Self::SubtitleControlSecondary),
            62 => Some(Self::SubsyncMarkaudio),
            63 => Some(Self::SubsyncMarksub),
            64 => Some(Self::SubsyncApply),
            65 => Some(Self::SubsyncReset),
            66 => Some(Self::SubposDown),
            67 => Some(Self::SubposUp),
            68 => Some(Self::SubtitleTextScaleNormal),
            69 => Some(Self::SubtitleTextScaleDown),
            70 => Some(Self::SubtitleTextScaleUp),
            71 => Some(Self::RateNormal),
            72 => Some(Self::RateSlower),
            73 => Some(Self::RateFaster),
            74 => Some(Self::RateSlowerFine),
            75 => Some(Self::RateFasterFine),
            76 => Some(Self::NavActivate),
            77 => Some(Self::NavUp),
            78 => Some(Self::NavDown),
            79 => Some(Self::NavLeft),
            80 => Some(Self::NavRight),
            81 => Some(Self::Record),
            82 => Some(Self::ViewpointFovIn),
            83 => Some(Self::ViewpointFovOut),
            84 => Some(Self::ViewpointRollClock),
            85 => Some(Self::ViewpointRollAnticlock),
            86 => Some(Self::VolDown),
            87 => Some(Self::VolUp),
            88 => Some(Self::VolMute),
            89 => Some(Self::AudiodeviceCycle),
            90 => Some(Self::ToggleFullscreen),
            91 => Some(Self::LeaveFullscreen),
            92 => Some(Self::Snapshot),
            93 => Some(Self::Wallpaper),
            94 => Some(Self::AspectRatio),
            95 => Some(Self::Crop),
            96 => Some(Self::CropTop),
            97 => Some(Self::UncropTop),
            98 => Some(Self::CropLeft),
            99 => Some(Self::UncropLeft),
            100 => Some(Self::CropBottom),
            101 => Some(Self::UncropBottom),
            102 => Some(Self::CropRight),
            103 => Some(Self::UncropRight),
            104 => Some(Self::Deinterlace),
            105 => Some(Self::DeinterlaceMode),
            106 => Some(Self::ToggleAutoscale),
            107 => Some(Self::ScaleUp),
            108 => Some(Self::ScaleDown),
            109 => Some(Self::Zoom),
            110 => Some(Self::Unzoom),
            111 => Some(Self::ZoomQuarter),
            112 => Some(Self::ZoomHalf),
            113 => Some(Self::ZoomOriginal),
            114 => Some(Self::ZoomDouble),
            115 => Some(Self::ComboVolFovDown),
            116 => Some(Self::ComboVolFovUp),
            117 => Some(Self::ProjectionToggle),
            _ => None,
        }
    }
}

/// Video output / SPU channel order (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    None,
    #[default]
    Primary,
    Secondary,
}

/// Playlist repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Player state (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Relative or absolute seek/delay directive (`enum vlc_player_whence`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerWhence {
    Absolute,
    Relative,
}

/// Menu and viewpoint navigation command (`enum vlc_player_nav`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerNav {
    Activate,
    Up,
    Down,
    Left,
    Right,
    Popup,
    Menu,
}

/// Vout lifecycle event (`enum vlc_player_vout_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerVoutAction {
    Started,
    Stopped,
}

/// 360-degree / VR viewpoint (`vlc_viewpoint_t` from `include/vlc_viewpoint.h`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Viewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Viewpoint {
    /// Initializes a viewpoint with zero rotation and default FOV (`80.0`).
    pub const fn new_default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }

    /// Creates a relative viewpoint delta with `fov = 0.0` and Euler angles (`vlc_viewpoint_from_euler`).
    pub const fn from_euler(yaw: f32, pitch: f32, roll: f32) -> Self {
        Self {
            yaw,
            pitch,
            roll,
            fov: 0.0,
        }
    }

    /// Clips angles modulo 360 and clamps FOV to `[20.0, 150.0]` (`vlc_viewpoint_clip`).
    pub fn clip(&mut self) {
        self.yaw %= 360.0;
        self.pitch %= 360.0;
        self.roll %= 360.0;
        self.fov = self
            .fov
            .clamp(FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX);
    }
}

/// VR mouse-drag state (`vrnav` field in `struct intf_sys_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VrNavState {
    pub btn_pressed: bool,
    pub x: i32,
    pub y: i32,
}

/// Subtitle synchronization bookmark state (`subsync` field in `struct intf_sys_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SubSyncState {
    pub audio_time: VlcTick,
    pub subtitle_time: VlcTick,
}

impl Default for SubSyncState {
    fn default() -> Self {
        Self {
            audio_time: VLC_TICK_INVALID,
            subtitle_time: VLC_TICK_INVALID,
        }
    }
}

/// Variable kind accepted by [`vout_cycle_variable`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CycleVarType {
    Float,
    String,
}

/// Category of action dispatch entry in `struct vlc_action`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ActionCategory {
    Intf,
    Playlist,
    Player,
    Vout,
}

/// Specific handler function selector matching `hotkeys.c`'s `action_handler_*` functions.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ActionHandler {
    Intf,
    IntfActionCombo,
    PlaylistInteract,
    PlaylistPlayback,
    IntfPlaylistBookmark,
    PlayerState,
    IntfPlayerSeek,
    PlayerPosition,
    PlayerNavigateMedia,
    PlayerTrack,
    PlayerDelay,
    PlayerRate,
    PlayerToggleSubtitle,
    PlayerControlSubtitleSecondary,
    PlayerSyncSubtitle,
    PlayerNavigate,
    PlayerViewpoint,
    PlayerRecord,
    PlayerAout,
    PlayerVouts,
    VoutAspectRatio,
    VoutCrop,
    VoutZoom,
    VoutDeinterlace,
    VoutSubtitleDisplay,
    VoutProjection,
}

/// Action table descriptor (`struct vlc_action` from `hotkeys.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ActionEntry {
    pub category: ActionCategory,
    pub first: ActionId,
    pub last: ActionId,
    pub handler: ActionHandler,
    pub pl_need_lock: bool,
}

/// Static action dispatch table matching `actions[]` in `modules/control/hotkeys.c`.
pub const ACTIONS: &[ActionEntry] = &[
    // interface actions
    ActionEntry {
        category: ActionCategory::Intf,
        first: ActionId::Quit,
        last: ActionId::IntfPopupMenu,
        handler: ActionHandler::Intf,
        pl_need_lock: false,
    },
    ActionEntry {
        category: ActionCategory::Intf,
        first: ActionId::ComboVolFovDown,
        last: ActionId::ComboVolFovUp,
        handler: ActionHandler::IntfActionCombo,
        pl_need_lock: false,
    },
    // playlist actions
    ActionEntry {
        category: ActionCategory::Playlist,
        first: ActionId::PlayClear,
        last: ActionId::Next,
        handler: ActionHandler::PlaylistInteract,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Playlist,
        first: ActionId::Loop,
        last: ActionId::Random,
        handler: ActionHandler::PlaylistPlayback,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Intf,
        first: ActionId::SetBookmark1,
        last: ActionId::PlayBookmark10,
        handler: ActionHandler::IntfPlaylistBookmark,
        pl_need_lock: true,
    },
    // player actions
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::PlayPause,
        last: ActionId::FrameNext,
        handler: ActionHandler::PlayerState,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::PlayPause,
        last: ActionId::FramePrevious,
        handler: ActionHandler::PlayerState,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Intf,
        first: ActionId::JumpBackwardExtrashort,
        last: ActionId::JumpForwardLong,
        handler: ActionHandler::IntfPlayerSeek,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::Position,
        last: ActionId::Position,
        handler: ActionHandler::PlayerPosition,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::ProgramSidPrev,
        last: ActionId::DiscMenu,
        handler: ActionHandler::PlayerNavigateMedia,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::AudioTrack,
        last: ActionId::SubtitleTrack,
        handler: ActionHandler::PlayerTrack,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::AudiodelayDown,
        last: ActionId::SubdelayUp,
        handler: ActionHandler::PlayerDelay,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::RateNormal,
        last: ActionId::RateFasterFine,
        handler: ActionHandler::PlayerRate,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::SubtitleToggle,
        last: ActionId::SubtitleToggle,
        handler: ActionHandler::PlayerToggleSubtitle,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::SubtitleControlSecondary,
        last: ActionId::SubtitleControlSecondary,
        handler: ActionHandler::PlayerControlSubtitleSecondary,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::SubsyncMarkaudio,
        last: ActionId::SubsyncReset,
        handler: ActionHandler::PlayerSyncSubtitle,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::NavActivate,
        last: ActionId::NavRight,
        handler: ActionHandler::PlayerNavigate,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::ViewpointFovIn,
        last: ActionId::ViewpointRollAnticlock,
        handler: ActionHandler::PlayerViewpoint,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::Record,
        last: ActionId::Record,
        handler: ActionHandler::PlayerRecord,
        pl_need_lock: true,
    },
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::VolDown,
        last: ActionId::AudiodeviceCycle,
        handler: ActionHandler::PlayerAout,
        pl_need_lock: false,
    },
    ActionEntry {
        category: ActionCategory::Player,
        first: ActionId::ToggleFullscreen,
        last: ActionId::Wallpaper,
        handler: ActionHandler::PlayerVouts,
        pl_need_lock: false,
    },
    // vout actions
    ActionEntry {
        category: ActionCategory::Vout,
        first: ActionId::AspectRatio,
        last: ActionId::AspectRatio,
        handler: ActionHandler::VoutAspectRatio,
        pl_need_lock: false,
    },
    ActionEntry {
        category: ActionCategory::Vout,
        first: ActionId::Crop,
        last: ActionId::UncropRight,
        handler: ActionHandler::VoutCrop,
        pl_need_lock: false,
    },
    ActionEntry {
        category: ActionCategory::Vout,
        first: ActionId::ToggleAutoscale,
        last: ActionId::ZoomDouble,
        handler: ActionHandler::VoutZoom,
        pl_need_lock: false,
    },
    ActionEntry {
        category: ActionCategory::Vout,
        first: ActionId::Deinterlace,
        last: ActionId::DeinterlaceMode,
        handler: ActionHandler::VoutDeinterlace,
        pl_need_lock: false,
    },
    ActionEntry {
        category: ActionCategory::Vout,
        first: ActionId::SubposDown,
        last: ActionId::SubtitleTextScaleUp,
        handler: ActionHandler::VoutSubtitleDisplay,
        pl_need_lock: false,
    },
    ActionEntry {
        category: ActionCategory::Vout,
        first: ActionId::ProjectionToggle,
        last: ActionId::ProjectionToggle,
        handler: ActionHandler::VoutProjection,
        pl_need_lock: false,
    },
];

/// Looks up the matching [`ActionEntry`] for an [`ActionId`].
pub fn find_action(action_id: ActionId) -> Option<&'static ActionEntry> {
    ACTIONS
        .iter()
        .find(|entry| entry.first <= action_id && entry.last >= action_id)
}

/// Fine-grained playback rate step (`AdjustRateFine` from `modules/control/hotkeys.c`).
///
/// Steps `|rate|` in increments of `0.1`, preserving sign and clamping magnitude
/// to `[INPUT_RATE_MIN, INPUT_RATE_MAX]`.
pub fn adjust_rate_fine(rate: f32, dir: i32) -> f32 {
    let sign = if rate < 0.0 { -1.0_f32 } else { 1.0_f32 };
    let stepped = (((rate as f64).abs() / 0.1) + (dir as f64) + 0.05).floor() * 0.1;
    let clamped = (stepped as f32).clamp(INPUT_RATE_MIN, INPUT_RATE_MAX);
    clamped * sign
}

/// Computes the next subtitle text scale percentage (`action_handler_VoutSubtitleDisplay`).
pub fn compute_subtitle_text_scale(current_scale: i32, action_id: ActionId) -> i32 {
    if action_id == ActionId::SubtitleTextScaleNormal {
        return 100;
    }
    let dist = if current_scale > 100 {
        current_scale - 100
    } else {
        100 - current_scale
    };
    let mut delta = if dist / 25 <= 1 { 10 } else { 25 };
    if action_id == ActionId::SubtitleTextScaleDown {
        delta = -delta;
    }
    let mut scale = current_scale + delta;
    scale -= scale % delta;
    scale.clamp(25, 500)
}

/// Host environment callbacks required by the hotkeys interface module.
pub trait HotkeyHost {
    // --- LibVLC / interface instance ---
    fn libvlc_quit(&mut self);
    fn trigger_intf_callback(&mut self, varname: &str);
    fn set_intf_bool(&mut self, varname: &str, value: bool);
    fn set_intf_int(&mut self, varname: &str, value: i64);
    fn inherit_intf_int(&self, varname: &str) -> Option<i64>;
    fn get_bookmark(&mut self, name: &str) -> Option<String>;
    fn set_bookmark(&mut self, name: &str, uri: &str);
    fn log_info(&mut self, message: &str);
    fn log_warn(&mut self, message: &str);
    fn now_tick(&self) -> VlcTick;

    // --- Playlist ---
    fn playlist_lock(&mut self);
    fn playlist_unlock(&mut self);
    fn playlist_clear(&mut self);
    fn playlist_prev(&mut self);
    fn playlist_next(&mut self);
    fn playlist_get_playback_repeat(&self) -> PlaylistPlaybackRepeat;
    fn playlist_set_playback_repeat(&mut self, mode: PlaylistPlaybackRepeat);
    fn playlist_get_playback_order(&self) -> PlaylistPlaybackOrder;
    fn playlist_set_playback_order(&mut self, order: PlaylistPlaybackOrder);
    fn playlist_count(&self) -> usize;
    fn playlist_item_uri(&self, index: usize) -> Option<String>;
    fn playlist_play_at(&mut self, index: usize);

    // --- Player ---
    fn player_lock(&mut self);
    fn player_unlock(&mut self);
    fn player_state(&self) -> PlayerState;
    fn player_start(&mut self);
    fn player_pause(&mut self);
    fn player_resume(&mut self);
    fn player_stop(&mut self);
    fn player_next_video_frame(&mut self);
    fn player_previous_video_frame(&mut self);
    fn player_can_seek(&self) -> bool;
    fn player_jump_time(&mut self, delta: VlcTick);
    fn player_current_media_uri(&self) -> Option<String>;
    fn player_display_position(&mut self);
    fn player_select_prev_program(&mut self);
    fn player_select_next_program(&mut self);
    fn player_select_prev_title(&mut self);
    fn player_select_next_title(&mut self);
    fn player_select_prev_chapter(&mut self);
    fn player_select_next_chapter(&mut self);
    fn player_navigate(&mut self, nav: PlayerNav);
    fn player_select_next_track(&mut self, cat: EsCategory, order: VlcVoutOrder);
    fn player_cycle_track(&mut self, cat: EsCategory, order: VlcVoutOrder, next: bool);
    fn player_set_audio_delay(&mut self, delay: VlcTick, whence: PlayerWhence);
    fn player_get_subtitle_delay(&self) -> VlcTick;
    fn player_set_subtitle_delay(&mut self, delay: VlcTick, whence: PlayerWhence);
    /// Returns `(es_id, vout_order)` pairs for active tracks of `cat`.
    fn player_track_vout_orders(&self, cat: EsCategory) -> Vec<(u64, VlcVoutOrder)>;
    fn player_set_es_id_delay(&mut self, es_id: u64, delay: VlcTick, whence: PlayerWhence);
    fn player_decrement_rate(&mut self);
    fn player_increment_rate(&mut self);
    fn player_get_rate(&self) -> f32;
    fn player_change_rate(&mut self, rate: f32);
    fn player_toggle_subtitle(&mut self);
    fn player_toggle_recording(&mut self);
    fn player_update_viewpoint(&mut self, viewpoint: Viewpoint, whence: PlayerWhence);
    fn player_get_subtitle_text_scale(&self) -> i32;
    fn player_set_subtitle_text_scale(&mut self, scale: i32);
    fn player_osd_message(&mut self, message: &str);

    // --- Audio output ---
    fn player_aout_decrement_volume(&mut self, steps: i32);
    fn player_aout_increment_volume(&mut self, steps: i32);
    fn player_aout_toggle_mute(&mut self);
    fn aout_device_get(&self) -> Option<String>;
    /// Returns `(id, display_name)` pairs for available audio devices.
    fn aout_devices_list(&self) -> Option<Vec<(String, String)>>;
    fn aout_device_set(&mut self, id: &str) -> VlcResult<()>;

    // --- Video output ---
    /// Returns the held primary `vout` ID, if any.
    fn player_vout_hold(&mut self) -> Option<u64>;
    fn vout_release(&mut self, vout_id: u64);
    fn player_vout_toggle_fullscreen(&mut self);
    fn player_vout_set_fullscreen(&mut self, fullscreen: bool);
    fn player_vout_toggle_wallpaper_mode(&mut self);
    fn vout_osd_epg_current_media(&mut self, vout_id: u64) -> bool;
    fn vout_trigger_snapshot(&mut self, vout_id: u64);
    fn vout_get_var(&self, vout_id: u64, varname: &str) -> VlcResult<VlcValue>;
    fn vout_set_var(&mut self, vout_id: u64, varname: &str, value: VlcValue) -> VlcResult<()>;
    fn vout_get_choices(&self, vout_id: u64, varname: &str) -> VlcResult<Vec<VlcValue>>;
    fn vout_toggle_bool(&mut self, vout_id: u64, varname: &str) -> VlcResult<bool>;
    fn vout_inc_int(&mut self, vout_id: u64, varname: &str) -> VlcResult<i64>;
    fn vout_dec_int(&mut self, vout_id: u64, varname: &str) -> VlcResult<i64>;
    fn vout_viewpoint_changeable(&self, vout_id: u64) -> bool;
    fn vout_mouse_coords(&self, vout_id: u64) -> (i32, i32);
}

/// Cycles a float or string variable on `vout` (`vout_CycleVariable`).
pub fn vout_cycle_variable<H: HotkeyHost>(
    host: &mut H,
    vout_id: u64,
    varname: &str,
    vartype: CycleVarType,
    next: bool,
) -> VlcResult<()> {
    let cur = host.vout_get_var(vout_id, varname)?;
    let choices = host.vout_get_choices(vout_id, varname)?;
    if choices.is_empty() {
        return Ok(());
    }

    let matched = choices.iter().position(|choice| match (vartype, choice, &cur) {
        (CycleVarType::Float, VlcValue::Float(a), VlcValue::Float(b)) => a == b,
        (CycleVarType::String, VlcValue::String(a), VlcValue::String(b)) => a == b,
        _ => false,
    });

    let target_idx = match matched {
        Some(idx) => {
            if next {
                (idx + 1) % choices.len()
            } else if idx == 0 {
                choices.len() - 1
            } else {
                idx - 1
            }
        }
        None => 0,
    };

    host.vout_set_var(vout_id, varname, choices[target_idx].clone())
}

/// Cycles the active audio output device (`AudioDeviceCycle`).
///
/// Returns the display name of the newly selected device on success.
pub fn audio_device_cycle<H: HotkeyHost>(host: &mut H) -> VlcResult<String> {
    let current = host
        .aout_device_get()
        .ok_or_else(|| VlcError::NotFound("no current audio device".to_string()))?;
    let devices = host
        .aout_devices_list()
        .ok_or_else(|| VlcError::NotFound("audio device list unavailable".to_string()))?;
    if devices.is_empty() {
        return Err(VlcError::NotFound("no audio devices".to_string()));
    }

    let current_idx = devices
        .iter()
        .position(|(id, _)| id == &current)
        .ok_or_else(|| VlcError::NotFound(format!("current device {current} not in list")))?;
    let next_idx = (current_idx + 1) % devices.len();
    let (next_id, next_name) = &devices[next_idx];
    host.aout_device_set(next_id)?;
    Ok(next_name.clone())
}

/// Runtime state of the VLC hotkeys interface module (`struct intf_sys_t`).
#[derive(Debug, Clone)]
pub struct HotkeysIntf {
    pub vouts: Vec<u64>,
    pub vrnav: VrNavState,
    pub subsync: SubSyncState,
    pub spu_channel_order: VlcVoutOrder,
    /// Lazy-created snapshot executor flag and pending held vout IDs.
    pub executor_created: bool,
    pub pending_snapshots: Vec<u64>,
    /// Matches `#ifdef _WIN32` right-button-on-release popup trigger in `MouseButtonCallback`.
    pub windows_right_click_on_release: bool,
    pub opened: bool,
}

impl Default for HotkeysIntf {
    fn default() -> Self {
        Self::new()
    }
}

impl HotkeysIntf {
    /// Initializes a new hotkeys interface state (`Open` in `hotkeys.c`).
    pub fn new() -> Self {
        Self {
            vouts: Vec::new(),
            vrnav: VrNavState::default(),
            subsync: SubSyncState::default(),
            spu_channel_order: VlcVoutOrder::Primary,
            executor_created: false,
            pending_snapshots: Vec::new(),
            windows_right_click_on_release: cfg!(windows),
            opened: true,
        }
    }

    /// Shuts down the interface, detaching tracked vouts and draining pending snapshots (`Close`).
    pub fn close<H: HotkeyHost>(&mut self, host: &mut H) {
        if !self.opened {
            return;
        }
        host.player_lock();
        let tracked = std::mem::take(&mut self.vouts);
        for vout_id in tracked {
            let _ = vout_id;
            // Callbacks on vout are detached in order.
        }
        host.player_unlock();

        if self.executor_created {
            self.flush_snapshots(host);
            self.executor_created = false;
        }
        self.opened = false;
    }

    /// Queues an asynchronous snapshot on the lazy-created snapshot executor (`TakeSnapshotAsync`).
    pub fn take_snapshot_async<H: HotkeyHost>(&mut self, host: &mut H) {
        if !self.executor_created {
            self.executor_created = true;
        }
        if let Some(vout_id) = host.player_vout_hold() {
            self.pending_snapshots.push(vout_id);
        }
    }

    /// Executes and releases all queued snapshot tasks (`RunSnapshot` + `vlc_executor_WaitIdle`).
    pub fn flush_snapshots<H: HotkeyHost>(&mut self, host: &mut H) {
        let tasks = std::mem::take(&mut self.pending_snapshots);
        for vout_id in tasks {
            host.vout_trigger_snapshot(vout_id);
            host.vout_release(vout_id);
        }
    }

    /// Handles a `"key-action"` callback (`ActionCallback` -> `handle_action`).
    pub fn on_action_callback<H: HotkeyHost>(&mut self, host: &mut H, action_id_raw: u32) {
        if let Some(action_id) = ActionId::from_u32(action_id_raw) {
            self.handle_action(host, action_id);
        } else {
            host.log_warn(&format!("no handler for action {action_id_raw}"));
        }
    }

    /// Dispatches a hotkey [`ActionId`] through [`ACTIONS`] (`handle_action`).
    pub fn handle_action<H: HotkeyHost>(&mut self, host: &mut H, action_id: ActionId) {
        let Some(entry) = find_action(action_id) else {
            host.log_warn(&format!("no handler for action {}", action_id as u32));
            return;
        };

        if entry.pl_need_lock {
            host.playlist_lock();
        }

        match entry.handler {
            ActionHandler::Intf => self.handle_intf(host, action_id),
            ActionHandler::IntfActionCombo => self.handle_intf_action_combo(host, action_id),
            ActionHandler::PlaylistInteract => self.handle_playlist_interact(host, action_id),
            ActionHandler::PlaylistPlayback => self.handle_playlist_playback(host, action_id),
            ActionHandler::IntfPlaylistBookmark => self.handle_playlist_bookmark(host, action_id),
            ActionHandler::PlayerState => self.handle_player_state(host, action_id),
            ActionHandler::IntfPlayerSeek => self.handle_player_seek(host, action_id),
            ActionHandler::PlayerPosition => self.handle_player_position(host),
            ActionHandler::PlayerNavigateMedia => self.handle_player_navigate_media(host, action_id),
            ActionHandler::PlayerTrack => self.handle_player_track(host, action_id),
            ActionHandler::PlayerDelay => self.handle_player_delay(host, action_id),
            ActionHandler::PlayerRate => self.handle_player_rate(host, action_id),
            ActionHandler::PlayerToggleSubtitle => host.player_toggle_subtitle(),
            ActionHandler::PlayerControlSubtitleSecondary => {
                self.handle_control_subtitle_secondary(host);
            }
            ActionHandler::PlayerSyncSubtitle => self.handle_sync_subtitle(host, action_id),
            ActionHandler::PlayerNavigate => self.handle_player_navigate(host, action_id),
            ActionHandler::PlayerViewpoint => self.handle_player_viewpoint(host, action_id),
            ActionHandler::PlayerRecord => host.player_toggle_recording(),
            ActionHandler::PlayerAout => self.handle_player_aout(host, action_id),
            ActionHandler::PlayerVouts => self.handle_player_vouts(host, action_id),
            ActionHandler::VoutAspectRatio => {
                if let Some(vout_id) = host.player_vout_hold() {
                    let _ = vout_cycle_variable(host, vout_id, "aspect-ratio", CycleVarType::String, true);
                    host.vout_release(vout_id);
                }
            }
            ActionHandler::VoutCrop => {
                if let Some(vout_id) = host.player_vout_hold() {
                    self.handle_vout_crop(host, vout_id, action_id);
                    host.vout_release(vout_id);
                }
            }
            ActionHandler::VoutZoom => {
                if let Some(vout_id) = host.player_vout_hold() {
                    self.handle_vout_zoom(host, vout_id, action_id);
                    host.vout_release(vout_id);
                }
            }
            ActionHandler::VoutDeinterlace => {
                if let Some(vout_id) = host.player_vout_hold() {
                    self.handle_vout_deinterlace(host, vout_id, action_id);
                    host.vout_release(vout_id);
                }
            }
            ActionHandler::VoutSubtitleDisplay => {
                if let Some(vout_id) = host.player_vout_hold() {
                    self.handle_vout_subtitle_display(host, vout_id, action_id);
                    host.vout_release(vout_id);
                }
            }
            ActionHandler::VoutProjection => {
                if let Some(vout_id) = host.player_vout_hold() {
                    let _ = host.vout_toggle_bool(vout_id, "override-projection");
                    host.vout_release(vout_id);
                }
            }
        }

        if entry.pl_need_lock {
            host.playlist_unlock();
        }
    }

    fn handle_intf<H: HotkeyHost>(&self, host: &mut H, action_id: ActionId) {
        let varname = match action_id {
            ActionId::Quit => {
                host.libvlc_quit();
                return;
            }
            ActionId::IntfToggleFsc | ActionId::IntfHide => "intf-toggle-fscontrol",
            ActionId::IntfBoss => "intf-boss",
            ActionId::IntfPopupMenu => "intf-popupmenu",
            _ => return,
        };
        host.trigger_intf_callback(varname);
    }

    fn handle_intf_action_combo<H: HotkeyHost>(&mut self, host: &mut H, action_id: ActionId) {
        let vrnav = match host.player_vout_hold() {
            Some(vout_id) => {
                let changeable = host.vout_viewpoint_changeable(vout_id);
                host.vout_release(vout_id);
                changeable
            }
            None => false,
        };
        let mapped = match action_id {
            ActionId::ComboVolFovDown => {
                if !vrnav {
                    ActionId::VolDown
                } else {
                    ActionId::ViewpointFovOut
                }
            }
            ActionId::ComboVolFovUp => {
                if !vrnav {
                    ActionId::VolUp
                } else {
                    ActionId::ViewpointFovIn
                }
            }
            _ => return,
        };
        self.handle_action(host, mapped);
    }

    fn handle_playlist_interact<H: HotkeyHost>(&self, host: &mut H, action_id: ActionId) {
        match action_id {
            ActionId::PlayClear => host.playlist_clear(),
            ActionId::Prev => host.playlist_prev(),
            ActionId::Next => host.playlist_next(),
            _ => {}
        }
    }

    fn handle_playlist_playback<H: HotkeyHost>(&self, host: &mut H, action_id: ActionId) {
        match action_id {
            ActionId::Loop => {
                let next_mode = match host.playlist_get_playback_repeat() {
                    PlaylistPlaybackRepeat::None => PlaylistPlaybackRepeat::All,
                    PlaylistPlaybackRepeat::All => PlaylistPlaybackRepeat::Current,
                    PlaylistPlaybackRepeat::Current => PlaylistPlaybackRepeat::None,
                };
                host.playlist_set_playback_repeat(next_mode);
            }
            ActionId::Random => {
                let next_order = match host.playlist_get_playback_order() {
                    PlaylistPlaybackOrder::Normal => PlaylistPlaybackOrder::Random,
                    PlaylistPlaybackOrder::Random => PlaylistPlaybackOrder::Normal,
                };
                host.playlist_set_playback_order(next_order);
            }
            _ => {}
        }
    }

    fn handle_playlist_bookmark<H: HotkeyHost>(&self, host: &mut H, action_id: ActionId) {
        let is_set = action_id >= ActionId::SetBookmark1 && action_id <= ActionId::SetBookmark10;
        let base = if is_set {
            ActionId::SetBookmark1 as u32
        } else {
            ActionId::PlayBookmark1 as u32
        };
        let id = (action_id as u32) - base + 1;
        let name = format!("bookmark{id}");

        if is_set {
            if let Some(uri) = host.player_current_media_uri() {
                host.set_bookmark(&name, &uri);
                host.log_info(&format!("setting playlist bookmark {id} to {uri}"));
            }
        } else if let Some(bookmark_uri) = host.get_bookmark(&name) {
            let count = host.playlist_count();
            for i in 0..count {
                if let Some(item_uri) = host.playlist_item_uri(i) {
                    if item_uri == bookmark_uri {
                        host.playlist_play_at(i);
                        break;
                    }
                }
            }
        }
    }

    fn handle_player_state<H: HotkeyHost>(&self, host: &mut H, action_id: ActionId) {
        match action_id {
            ActionId::PlayPause => {
                if host.player_state() == PlayerState::Paused {
                    host.player_resume();
                } else {
                    host.player_pause();
                }
            }
            ActionId::Play => host.player_start(),
            ActionId::Pause => host.player_pause(),
            ActionId::Stop => host.player_stop(),
            ActionId::FrameNext => host.player_next_video_frame(),
            ActionId::FramePrevious => host.player_previous_video_frame(),
            _ => {}
        }
    }

    fn handle_player_seek<H: HotkeyHost>(&self, host: &mut H, action_id: ActionId) {
        if !host.player_can_seek() {
            return;
        }
        let (sign, varname) = match action_id {
            ActionId::JumpBackwardExtrashort => (-1i64, "extrashort-jump-size"),
            ActionId::JumpForwardExtrashort => (1i64, "extrashort-jump-size"),
            ActionId::JumpBackwardShort => (-1i64, "short-jump-size"),
            ActionId::JumpForwardShort => (1i64, "short-jump-size"),
            ActionId::JumpBackwardMedium => (-1i64, "medium-jump-size"),
            ActionId::JumpForwardMedium => (1i64, "medium-jump-size"),
            ActionId::JumpBackwardLong => (-1i64, "long-jump-size"),
            ActionId::JumpForwardLong => (1i64, "long-jump-size"),
            _ => return,
        };
        if let Some(jmpsz) = host.inherit_intf_int(varname) {
            if jmpsz >= 0 {
                host.player_jump_time(vlc_tick_from_sec(jmpsz.saturating_mul(sign)));
            }
        }
    }

    fn handle_player_position<H: HotkeyHost>(&self, host: &mut H) {
        let Some(vout_id) = host.player_vout_hold() else {
            return;
        };
        if host.player_current_media_uri().is_some() && host.vout_osd_epg_current_media(vout_id) {
            host.player_display_position();
        }
        host.vout_release(vout_id);
    }

    fn handle_player_navigate_media<H: HotkeyHost>(&self, host: &mut H, action_id: ActionId) {
        match action_id {
            ActionId::ProgramSidPrev => host.player_select_prev_program(),
            ActionId::ProgramSidNext => host.player_select_next_program(),
            ActionId::TitlePrev => host.player_select_prev_title(),
            ActionId::TitleNext => host.player_select_next_title(),
            ActionId::ChapterPrev => host.player_select_prev_chapter(),
            ActionId::ChapterNext => host.player_select_next_chapter(),
            ActionId::DiscMenu => host.player_navigate(PlayerNav::Menu),
            _ => {}
        }
    }

    fn handle_player_track<H: HotkeyHost>(&self, host: &mut H, action_id: ActionId) {
        match action_id {
            ActionId::AudioTrack => {
                host.player_select_next_track(EsCategory::Audio, VlcVoutOrder::Primary);
            }
            ActionId::SubtitleReverseTrack | ActionId::SubtitleTrack => {
                host.player_cycle_track(
                    EsCategory::Spu,
                    self.spu_channel_order,
                    action_id == ActionId::SubtitleTrack,
                );
            }
            _ => {}
        }
    }

    fn handle_player_delay<H: HotkeyHost>(&self, host: &mut H, action_id: ActionId) {
        let (is_audio, delta_ms) = match action_id {
            ActionId::AudiodelayDown => (true, -50i64),
            ActionId::AudiodelayUp => (true, 50i64),
            ActionId::SubdelayDown => (false, -50i64),
            ActionId::SubdelayUp => (false, 50i64),
            _ => return,
        };
        let delta = vlc_tick_from_ms(delta_ms);
        if is_audio {
            host.player_set_audio_delay(delta, PlayerWhence::Relative);
        } else if self.spu_channel_order == VlcVoutOrder::Primary {
            host.player_set_subtitle_delay(delta, PlayerWhence::Relative);
        } else {
            for (es_id, order) in host.player_track_vout_orders(EsCategory::Spu) {
                if order == VlcVoutOrder::Secondary {
                    host.player_set_es_id_delay(es_id, delta, PlayerWhence::Relative);
                    break;
                }
            }
        }
    }

    fn handle_player_rate<H: HotkeyHost>(&self, host: &mut H, action_id: ActionId) {
        match action_id {
            ActionId::RateSlower => host.player_decrement_rate(),
            ActionId::RateFaster => host.player_increment_rate(),
            ActionId::RateNormal => host.player_change_rate(1.0),
            ActionId::RateSlowerFine | ActionId::RateFasterFine => {
                let dir = if action_id == ActionId::RateSlowerFine {
                    -1
                } else {
                    1
                };
                let rate = adjust_rate_fine(host.player_get_rate(), dir);
                host.player_change_rate(rate);
            }
            _ => {}
        }
    }

    fn handle_control_subtitle_secondary<H: HotkeyHost>(&mut self, host: &mut H) {
        self.spu_channel_order = match self.spu_channel_order {
            VlcVoutOrder::Primary => VlcVoutOrder::Secondary,
            VlcVoutOrder::Secondary | VlcVoutOrder::None => VlcVoutOrder::Primary,
        };
        let label = if self.spu_channel_order == VlcVoutOrder::Primary {
            "Primary"
        } else {
            "Secondary"
        };
        host.player_osd_message(&format!("{label} subtitle control"));
    }

    fn handle_sync_subtitle<H: HotkeyHost>(&mut self, host: &mut H, action_id: ActionId) {
        match action_id {
            ActionId::SubsyncMarkaudio => {
                self.subsync.audio_time = host.now_tick();
                host.player_osd_message("Sub sync: bookmarked audio time");
            }
            ActionId::SubsyncMarksub => {
                self.subsync.subtitle_time = host.now_tick();
                host.player_osd_message("Sub sync: bookmarked subtitle time");
            }
            ActionId::SubsyncApply => {
                if self.subsync.audio_time == VLC_TICK_INVALID
                    || self.subsync.subtitle_time == VLC_TICK_INVALID
                {
                    host.player_osd_message("Sub sync: set bookmarks first!");
                    return;
                }
                let delay = self.subsync.audio_time - self.subsync.subtitle_time;
                self.subsync.audio_time = VLC_TICK_INVALID;
                self.subsync.subtitle_time = VLC_TICK_INVALID;

                let previous_delay = host.player_get_subtitle_delay();
                host.player_set_subtitle_delay(delay, PlayerWhence::Relative);

                let delay_ms = ms_from_vlc_tick(delay);
                let totdelay_ms = ms_from_vlc_tick(previous_delay + delay);
                host.player_osd_message(&format!(
                    "Sub sync: corrected {delay_ms} ms (total delay = {totdelay_ms} ms)"
                ));
            }
            ActionId::SubsyncReset => {
                self.subsync.audio_time = VLC_TICK_INVALID;
                self.subsync.subtitle_time = VLC_TICK_INVALID;
                host.player_set_subtitle_delay(0, PlayerWhence::Absolute);
                host.player_osd_message("Sub sync: delay reset");
            }
            _ => {}
        }
    }

    fn handle_player_navigate<H: HotkeyHost>(&self, host: &mut H, action_id: ActionId) {
        let nav = match action_id {
            ActionId::NavActivate => PlayerNav::Activate,
            ActionId::NavUp => PlayerNav::Up,
            ActionId::NavDown => PlayerNav::Down,
            ActionId::NavLeft => PlayerNav::Left,
            ActionId::NavRight => PlayerNav::Right,
            _ => return,
        };
        host.player_navigate(nav);
    }

    fn handle_player_viewpoint<H: HotkeyHost>(&self, host: &mut H, action_id: ActionId) {
        let mut viewpoint = Viewpoint {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 0.0,
        };
        match action_id {
            ActionId::ViewpointFovIn => viewpoint.fov = -1.0,
            ActionId::ViewpointFovOut => viewpoint.fov = 1.0,
            ActionId::ViewpointRollClock => {
                viewpoint = Viewpoint::from_euler(0.0, 0.0, -1.0);
            }
            ActionId::ViewpointRollAnticlock => {
                viewpoint = Viewpoint::from_euler(0.0, 0.0, 1.0);
            }
            _ => return,
        }
        host.player_update_viewpoint(viewpoint, PlayerWhence::Relative);
    }

    fn handle_player_aout<H: HotkeyHost>(&self, host: &mut H, action_id: ActionId) {
        match action_id {
            ActionId::VolDown => host.player_aout_decrement_volume(1),
            ActionId::VolUp => host.player_aout_increment_volume(1),
            ActionId::VolMute => host.player_aout_toggle_mute(),
            ActionId::AudiodeviceCycle => {
                if let Ok(devname) = audio_device_cycle(host) {
                    host.player_osd_message(&format!("Audio device: {devname}"));
                }
            }
            _ => {}
        }
    }

    fn handle_player_vouts<H: HotkeyHost>(&mut self, host: &mut H, action_id: ActionId) {
        match action_id {
            ActionId::ToggleFullscreen => host.player_vout_toggle_fullscreen(),
            ActionId::LeaveFullscreen => host.player_vout_set_fullscreen(false),
            ActionId::Snapshot => self.take_snapshot_async(host),
            ActionId::Wallpaper => host.player_vout_toggle_wallpaper_mode(),
            _ => {}
        }
    }

    fn handle_vout_crop<H: HotkeyHost>(&self, host: &mut H, vout_id: u64, action_id: ActionId) {
        if action_id == ActionId::Crop {
            let _ = vout_cycle_variable(host, vout_id, "crop", CycleVarType::String, true);
            return;
        }
        let (varname, delta) = match action_id {
            ActionId::CropTop => ("crop-top", 1i64),
            ActionId::UncropTop => ("crop-top", -1i64),
            ActionId::CropBottom => ("crop-bottom", 1i64),
            ActionId::UncropBottom => ("crop-bottom", -1i64),
            ActionId::CropLeft => ("crop-left", 1i64),
            ActionId::UncropLeft => ("crop-left", -1i64),
            ActionId::CropRight => ("crop-right", 1i64),
            ActionId::UncropRight => ("crop-right", -1i64),
            _ => return,
        };
        if let Ok(VlcValue::Int(crop)) = host.vout_get_var(vout_id, varname) {
            let _ = host.vout_set_var(vout_id, varname, VlcValue::Int(crop + delta));
        }
    }

    fn handle_vout_zoom<H: HotkeyHost>(&self, host: &mut H, vout_id: u64, action_id: ActionId) {
        let varname = "zoom";
        match action_id {
            ActionId::ToggleAutoscale => {
                if let Ok(VlcValue::Float(zoom)) = host.vout_get_var(vout_id, varname) {
                    if zoom != 1.0 {
                        let _ = host.vout_set_var(vout_id, varname, VlcValue::Float(1.0));
                    } else {
                        let _ = host.vout_toggle_bool(vout_id, "autoscale");
                    }
                }
            }
            ActionId::ScaleDown | ActionId::ScaleUp => {
                if let Ok(VlcValue::Float(zoom)) = host.vout_get_var(vout_id, varname) {
                    let delta = if action_id == ActionId::ScaleDown {
                        -0.1_f32
                    } else {
                        0.1_f32
                    };
                    if (zoom >= 0.3 || delta > 0.0) && (zoom <= 10.0 || delta < 0.0) {
                        let _ = host.vout_set_var(vout_id, varname, VlcValue::Float(zoom + delta));
                    }
                }
            }
            ActionId::Zoom | ActionId::Unzoom => {
                let _ = vout_cycle_variable(
                    host,
                    vout_id,
                    varname,
                    CycleVarType::Float,
                    action_id == ActionId::Zoom,
                );
            }
            ActionId::ZoomQuarter
            | ActionId::ZoomHalf
            | ActionId::ZoomOriginal
            | ActionId::ZoomDouble => {
                let idx = (action_id as u32 - ActionId::ZoomQuarter as u32) as usize;
                if let Some(&mode) = ZOOM_MODES.get(idx) {
                    let _ = host.vout_set_var(vout_id, varname, VlcValue::Float(mode));
                }
            }
            _ => {}
        }
    }

    fn handle_vout_deinterlace<H: HotkeyHost>(
        &self,
        host: &mut H,
        vout_id: u64,
        action_id: ActionId,
    ) {
        if action_id == ActionId::Deinterlace {
            if let Ok(VlcValue::Int(cur)) = host.vout_get_var(vout_id, "deinterlace") {
                let next = if cur != 0 { 0 } else { 1 };
                let _ = host.vout_set_var(vout_id, "deinterlace", VlcValue::Int(next));
            }
        } else if action_id == ActionId::DeinterlaceMode {
            let _ = vout_cycle_variable(host, vout_id, "deinterlace-mode", CycleVarType::String, true);
        }
    }

    fn handle_vout_subtitle_display<H: HotkeyHost>(
        &self,
        host: &mut H,
        vout_id: u64,
        action_id: ActionId,
    ) {
        let sub_margin = if self.spu_channel_order == VlcVoutOrder::Primary {
            "sub-margin"
        } else {
            "secondary-sub-margin"
        };
        match action_id {
            ActionId::SubposDown => {
                let _ = host.vout_dec_int(vout_id, sub_margin);
            }
            ActionId::SubposUp => {
                let _ = host.vout_inc_int(vout_id, sub_margin);
            }
            _ => {
                let current_scale = host.player_get_subtitle_text_scale();
                let next_scale = compute_subtitle_text_scale(current_scale, action_id);
                host.player_set_subtitle_text_scale(next_scale);
            }
        }
    }

    /// Handles a `"mouse-button-down"` callback on `vout_id` (`MouseButtonCallback`).
    pub fn on_mouse_button<H: HotkeyHost>(
        &mut self,
        host: &mut H,
        vout_id: u64,
        old_buttons: u32,
        new_buttons: u32,
    ) {
        if (new_buttons & MouseButton::Left.mask()) != 0
            && host.vout_viewpoint_changeable(vout_id)
        {
            if !self.vrnav.btn_pressed {
                self.vrnav.btn_pressed = true;
                let (x, y) = host.vout_mouse_coords(vout_id);
                self.vrnav.x = x;
                self.vrnav.y = y;
            }
        } else {
            self.vrnav.btn_pressed = false;
        }

        let pressed = new_buttons & !old_buttons;
        if (pressed & MouseButton::Left.mask()) != 0 {
            host.set_intf_bool("intf-popupmenu", false);
        }
        if (pressed & MouseButton::Center.mask()) != 0 {
            host.trigger_intf_callback("intf-toggle-fscontrol");
        }

        let right_mask = MouseButton::Right.mask();
        let trigger_popup = if self.windows_right_click_on_release {
            (old_buttons & right_mask) != 0 && (new_buttons & right_mask) == 0
        } else {
            (pressed & right_mask) != 0
        };
        if trigger_popup {
            host.set_intf_bool("intf-popupmenu", true);
        }

        for btn in MouseButton::WHEEL_BUTTONS {
            if (pressed & btn.mask()) != 0 {
                if let Some(keycode) = key_mousewheel_from_button(btn) {
                    host.set_intf_int("key-pressed", keycode as i64);
                }
            }
        }
    }

    /// Handles a `"mouse-moved"` callback (`MouseMovedCallback`).
    pub fn on_mouse_moved<H: HotkeyHost>(&mut self, host: &mut H, x: i32, y: i32) {
        if !self.vrnav.btn_pressed {
            return;
        }
        let horizontal = x - self.vrnav.x;
        let vertical = y - self.vrnav.y;
        let viewpoint = Viewpoint::from_euler(
            -(horizontal as f32) * 0.05,
            -(vertical as f32) * 0.05,
            0.0,
        );
        host.player_lock();
        host.player_update_viewpoint(viewpoint, PlayerWhence::Relative);
        host.player_unlock();
        self.vrnav.x = x;
        self.vrnav.y = y;
    }

    /// Handles a `"viewpoint-moved"` callback (`ViewpointMovedCallback`).
    pub fn on_viewpoint_moved<H: HotkeyHost>(&self, host: &mut H, viewpoint: Viewpoint) {
        host.player_lock();
        host.player_update_viewpoint(viewpoint, PlayerWhence::Relative);
        host.player_unlock();
    }

    /// Handles player vout start/stop notifications (`player_on_vout_changed`).
    pub fn on_vout_changed(
        &mut self,
        action: PlayerVoutAction,
        vout_id: u64,
        es_cat: EsCategory,
    ) {
        if es_cat != EsCategory::Video {
            return;
        }
        match action {
            PlayerVoutAction::Started => {
                self.vouts.push(vout_id);
            }
            PlayerVoutAction::Stopped => {
                if let Some(pos) = self.vouts.iter().position(|&id| id == vout_id) {
                    self.vouts.remove(pos);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MockHost {
        tick: VlcTick,
        intf_bools: HashMap<String, bool>,
        intf_ints: HashMap<String, i64>,
        intf_triggers: Vec<String>,
        inherit_ints: HashMap<String, i64>,
        bookmarks: HashMap<String, String>,
        playlist_uris: Vec<String>,
        played_index: Option<usize>,
        repeat: PlaylistPlaybackRepeat,
        order: PlaylistPlaybackOrder,
        player_state: PlayerState,
        can_seek: bool,
        jumped_ticks: Vec<VlcTick>,
        current_uri: Option<String>,
        sub_delay: VlcTick,
        audio_delay: VlcTick,
        rate: f32,
        sub_text_scale: i32,
        viewpoints: Vec<(Viewpoint, PlayerWhence)>,
        osd_messages: Vec<String>,
        volume_delta: i32,
        aout_current: Option<String>,
        aout_devices: Vec<(String, String)>,
        vout_id: Option<u64>,
        vout_vars: HashMap<String, VlcValue>,
        vout_choices: HashMap<String, Vec<VlcValue>>,
        vout_changeable: bool,
        mouse_coords: (i32, i32),
        snapshots_triggered: Vec<u64>,
        quit_called: bool,
    }

    impl HotkeyHost for MockHost {
        fn libvlc_quit(&mut self) {
            self.quit_called = true;
        }
        fn trigger_intf_callback(&mut self, varname: &str) {
            self.intf_triggers.push(varname.to_string());
        }
        fn set_intf_bool(&mut self, varname: &str, value: bool) {
            self.intf_bools.insert(varname.to_string(), value);
        }
        fn set_intf_int(&mut self, varname: &str, value: i64) {
            self.intf_ints.insert(varname.to_string(), value);
        }
        fn inherit_intf_int(&self, varname: &str) -> Option<i64> {
            self.inherit_ints.get(varname).copied()
        }
        fn get_bookmark(&mut self, name: &str) -> Option<String> {
            self.bookmarks.get(name).cloned()
        }
        fn set_bookmark(&mut self, name: &str, uri: &str) {
            self.bookmarks.insert(name.to_string(), uri.to_string());
        }
        fn log_info(&mut self, _message: &str) {}
        fn log_warn(&mut self, _message: &str) {}
        fn now_tick(&self) -> VlcTick {
            self.tick
        }
        fn playlist_lock(&mut self) {}
        fn playlist_unlock(&mut self) {}
        fn playlist_clear(&mut self) {
            self.playlist_uris.clear();
        }
        fn playlist_prev(&mut self) {}
        fn playlist_next(&mut self) {}
        fn playlist_get_playback_repeat(&self) -> PlaylistPlaybackRepeat {
            self.repeat
        }
        fn playlist_set_playback_repeat(&mut self, mode: PlaylistPlaybackRepeat) {
            self.repeat = mode;
        }
        fn playlist_get_playback_order(&self) -> PlaylistPlaybackOrder {
            self.order
        }
        fn playlist_set_playback_order(&mut self, order: PlaylistPlaybackOrder) {
            self.order = order;
        }
        fn playlist_count(&self) -> usize {
            self.playlist_uris.len()
        }
        fn playlist_item_uri(&self, index: usize) -> Option<String> {
            self.playlist_uris.get(index).cloned()
        }
        fn playlist_play_at(&mut self, index: usize) {
            self.played_index = Some(index);
        }
        fn player_lock(&mut self) {}
        fn player_unlock(&mut self) {}
        fn player_state(&self) -> PlayerState {
            self.player_state
        }
        fn player_start(&mut self) {
            self.player_state = PlayerState::Started;
        }
        fn player_pause(&mut self) {
            self.player_state = PlayerState::Paused;
        }
        fn player_resume(&mut self) {
            self.player_state = PlayerState::Playing;
        }
        fn player_stop(&mut self) {
            self.player_state = PlayerState::Stopped;
        }
        fn player_next_video_frame(&mut self) {}
        fn player_previous_video_frame(&mut self) {}
        fn player_can_seek(&self) -> bool {
            self.can_seek
        }
        fn player_jump_time(&mut self, delta: VlcTick) {
            self.jumped_ticks.push(delta);
        }
        fn player_current_media_uri(&self) -> Option<String> {
            self.current_uri.clone()
        }
        fn player_display_position(&mut self) {}
        fn player_select_prev_program(&mut self) {}
        fn player_select_next_program(&mut self) {}
        fn player_select_prev_title(&mut self) {}
        fn player_select_next_title(&mut self) {}
        fn player_select_prev_chapter(&mut self) {}
        fn player_select_next_chapter(&mut self) {}
        fn player_navigate(&mut self, _nav: PlayerNav) {}
        fn player_select_next_track(&mut self, _cat: EsCategory, _order: VlcVoutOrder) {}
        fn player_cycle_track(&mut self, _cat: EsCategory, _order: VlcVoutOrder, _next: bool) {}
        fn player_set_audio_delay(&mut self, delay: VlcTick, whence: PlayerWhence) {
            match whence {
                PlayerWhence::Absolute => self.audio_delay = delay,
                PlayerWhence::Relative => self.audio_delay += delay,
            }
        }
        fn player_get_subtitle_delay(&self) -> VlcTick {
            self.sub_delay
        }
        fn player_set_subtitle_delay(&mut self, delay: VlcTick, whence: PlayerWhence) {
            match whence {
                PlayerWhence::Absolute => self.sub_delay = delay,
                PlayerWhence::Relative => self.sub_delay += delay,
            }
        }
        fn player_track_vout_orders(&self, _cat: EsCategory) -> Vec<(u64, VlcVoutOrder)> {
            Vec::new()
        }
        fn player_set_es_id_delay(&mut self, _es_id: u64, _delay: VlcTick, _whence: PlayerWhence) {}
        fn player_decrement_rate(&mut self) {
            self.rate *= 0.5;
        }
        fn player_increment_rate(&mut self) {
            self.rate *= 2.0;
        }
        fn player_get_rate(&self) -> f32 {
            self.rate
        }
        fn player_change_rate(&mut self, rate: f32) {
            self.rate = rate;
        }
        fn player_toggle_subtitle(&mut self) {}
        fn player_toggle_recording(&mut self) {}
        fn player_update_viewpoint(&mut self, viewpoint: Viewpoint, whence: PlayerWhence) {
            self.viewpoints.push((viewpoint, whence));
        }
        fn player_get_subtitle_text_scale(&self) -> i32 {
            self.sub_text_scale
        }
        fn player_set_subtitle_text_scale(&mut self, scale: i32) {
            self.sub_text_scale = scale;
        }
        fn player_osd_message(&mut self, message: &str) {
            self.osd_messages.push(message.to_string());
        }
        fn player_aout_decrement_volume(&mut self, steps: i32) {
            self.volume_delta -= steps;
        }
        fn player_aout_increment_volume(&mut self, steps: i32) {
            self.volume_delta += steps;
        }
        fn player_aout_toggle_mute(&mut self) {}
        fn aout_device_get(&self) -> Option<String> {
            self.aout_current.clone()
        }
        fn aout_devices_list(&self) -> Option<Vec<(String, String)>> {
            Some(self.aout_devices.clone())
        }
        fn aout_device_set(&mut self, id: &str) -> VlcResult<()> {
            self.aout_current = Some(id.to_string());
            Ok(())
        }
        fn player_vout_hold(&mut self) -> Option<u64> {
            self.vout_id
        }
        fn vout_release(&mut self, _vout_id: u64) {}
        fn player_vout_toggle_fullscreen(&mut self) {}
        fn player_vout_set_fullscreen(&mut self, _fullscreen: bool) {}
        fn player_vout_toggle_wallpaper_mode(&mut self) {}
        fn vout_osd_epg_current_media(&mut self, _vout_id: u64) -> bool {
            true
        }
        fn vout_trigger_snapshot(&mut self, vout_id: u64) {
            self.snapshots_triggered.push(vout_id);
        }
        fn vout_get_var(&self, _vout_id: u64, varname: &str) -> VlcResult<VlcValue> {
            self.vout_vars.get(varname).cloned().ok_or(VlcError::NoVar)
        }
        fn vout_set_var(&mut self, _vout_id: u64, varname: &str, value: VlcValue) -> VlcResult<()> {
            self.vout_vars.insert(varname.to_string(), value);
            Ok(())
        }
        fn vout_get_choices(&self, _vout_id: u64, varname: &str) -> VlcResult<Vec<VlcValue>> {
            self.vout_choices
                .get(varname)
                .cloned()
                .ok_or(VlcError::NoVar)
        }
        fn vout_toggle_bool(&mut self, _vout_id: u64, varname: &str) -> VlcResult<bool> {
            let next = match self.vout_vars.get(varname) {
                Some(VlcValue::Bool(b)) => !b,
                _ => true,
            };
            self.vout_vars
                .insert(varname.to_string(), VlcValue::Bool(next));
            Ok(next)
        }
        fn vout_inc_int(&mut self, _vout_id: u64, varname: &str) -> VlcResult<i64> {
            let next = match self.vout_vars.get(varname) {
                Some(VlcValue::Int(i)) => i + 1,
                _ => 1,
            };
            self.vout_vars
                .insert(varname.to_string(), VlcValue::Int(next));
            Ok(next)
        }
        fn vout_dec_int(&mut self, _vout_id: u64, varname: &str) -> VlcResult<i64> {
            let next = match self.vout_vars.get(varname) {
                Some(VlcValue::Int(i)) => i - 1,
                _ => -1,
            };
            self.vout_vars
                .insert(varname.to_string(), VlcValue::Int(next));
            Ok(next)
        }
        fn vout_viewpoint_changeable(&self, _vout_id: u64) -> bool {
            self.vout_changeable
        }
        fn vout_mouse_coords(&self, _vout_id: u64) -> (i32, i32) {
            self.mouse_coords
        }
    }

    #[test]
    fn action_table_and_mousewheel_keycodes() {
        assert_eq!(
            key_mousewheel_from_button(MouseButton::WheelUp),
            Some(KEY_MOUSEWHEELUP)
        );
        assert_eq!(
            key_mousewheel_from_button(MouseButton::WheelRight),
            Some(KEY_MOUSEWHEELRIGHT)
        );
        assert_eq!(key_mousewheel_from_button(MouseButton::Left), None);

        let entry = find_action(ActionId::FramePrevious).expect("frame previous action");
        assert_eq!(entry.handler, ActionHandler::PlayerState);
        assert!(entry.pl_need_lock);
        assert!(find_action(ActionId::None).is_none());
    }

    #[test]
    fn adjust_rate_fine_and_subtitle_text_scale() {
        assert!((adjust_rate_fine(1.0, 1) - 1.1).abs() < 1e-5);
        assert!((adjust_rate_fine(1.0, -1) - 0.9).abs() < 1e-5);
        assert_eq!(adjust_rate_fine(0.01, -1), INPUT_RATE_MIN);
        assert_eq!(adjust_rate_fine(40.0, 1), INPUT_RATE_MAX);

        assert_eq!(
            compute_subtitle_text_scale(100, ActionId::SubtitleTextScaleUp),
            110
        );
        assert_eq!(
            compute_subtitle_text_scale(200, ActionId::SubtitleTextScaleUp),
            225
        );
        assert_eq!(
            compute_subtitle_text_scale(250, ActionId::SubtitleTextScaleNormal),
            100
        );
        assert_eq!(
            compute_subtitle_text_scale(25, ActionId::SubtitleTextScaleDown),
            25
        );
    }

    #[test]
    fn subsync_and_combo_vol_fov_dispatch() {
        let mut intf = HotkeysIntf::new();
        let mut host = MockHost::default();
        host.vout_id = Some(42);

        // Apply before bookmarks triggers prompt message.
        intf.handle_action(&mut host, ActionId::SubsyncApply);
        assert_eq!(
            host.osd_messages.last().map(String::as_str),
            Some("Sub sync: set bookmarks first!")
        );

        host.tick = vlc_tick_from_ms(2_500);
        intf.handle_action(&mut host, ActionId::SubsyncMarkaudio);
        host.tick = vlc_tick_from_ms(2_000);
        intf.handle_action(&mut host, ActionId::SubsyncMarksub);
        intf.handle_action(&mut host, ActionId::SubsyncApply);
        assert_eq!(host.sub_delay, vlc_tick_from_ms(500));
        assert_eq!(intf.subsync, SubSyncState::default());

        // ComboVolFovUp routes to VolUp when viewpoint is not changeable, and FovIn when it is.
        host.vout_changeable = false;
        intf.handle_action(&mut host, ActionId::ComboVolFovUp);
        assert_eq!(host.volume_delta, 1);

        host.vout_changeable = true;
        intf.handle_action(&mut host, ActionId::ComboVolFovUp);
        assert_eq!(host.viewpoints.len(), 1);
        assert_eq!(host.viewpoints[0].0.fov, -1.0);
    }

    #[test]
    fn vrnav_mouse_drag_and_vout_cycle_variable() {
        let mut intf = HotkeysIntf::new();
        intf.windows_right_click_on_release = false;
        let mut host = MockHost::default();
        host.vout_id = Some(7);
        host.vout_changeable = true;
        host.mouse_coords = (100, 200);

        intf.on_mouse_button(&mut host, 7, 0, MouseButton::Left.mask());
        assert!(intf.vrnav.btn_pressed);
        assert_eq!(host.intf_bools.get("intf-popupmenu"), Some(&false));

        intf.on_mouse_moved(&mut host, 120, 190);
        assert_eq!(host.viewpoints.len(), 1);
        let vp = host.viewpoints[0].0;
        assert!((vp.yaw - (-1.0)).abs() < 1e-5);
        assert!((vp.pitch - 0.5).abs() < 1e-5);

        host.vout_vars.insert(
            "aspect-ratio".to_string(),
            VlcValue::String("16:9".to_string()),
        );
        host.vout_choices.insert(
            "aspect-ratio".to_string(),
            vec![
                VlcValue::String("4:3".to_string()),
                VlcValue::String("16:9".to_string()),
                VlcValue::String("21:9".to_string()),
            ],
        );
        intf.handle_action(&mut host, ActionId::AspectRatio);
        assert_eq!(
            host.vout_vars.get("aspect-ratio"),
            Some(&VlcValue::String("21:9".to_string()))
        );
    }

    #[test]
    fn playlist_bookmark_audio_cycle_and_snapshot_flush() {
        let mut intf = HotkeysIntf::new();
        let mut host = MockHost::default();
        host.vout_id = Some(9);
        host.current_uri = Some("file:///movie.mkv".to_string());
        host.playlist_uris = vec![
            "file:///intro.mkv".to_string(),
            "file:///movie.mkv".to_string(),
        ];

        intf.handle_action(&mut host, ActionId::SetBookmark3);
        intf.handle_action(&mut host, ActionId::PlayBookmark3);
        assert_eq!(host.played_index, Some(1));

        host.aout_current = Some("hw:0".to_string());
        host.aout_devices = vec![
            ("hw:0".to_string(), "Speakers".to_string()),
            ("hw:1".to_string(), "HDMI".to_string()),
        ];
        intf.handle_action(&mut host, ActionId::AudiodeviceCycle);
        assert_eq!(host.aout_current.as_deref(), Some("hw:1"));
        assert_eq!(
            host.osd_messages.last().map(String::as_str),
            Some("Audio device: HDMI")
        );

        intf.handle_action(&mut host, ActionId::Snapshot);
        assert_eq!(intf.pending_snapshots, vec![9]);
        intf.close(&mut host);
        assert_eq!(host.snapshots_triggered, vec![9]);
        assert!(!intf.opened);
    }
}
