//! Pure-Rust port of `videolan/vlc` `include/vlc_actions.h` (keycodes, modifiers,
//! action IDs, keycode/string conversions, and action key-mapping registry).
//!
//! Upstream source: `include/vlc_actions.h`
//! Copyright (C) 2003-2016 VLC authors and VideoLAN
//! Authors: Sigmund Augdal Helberg <dnumgis@videolan.org>
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::BTreeMap;

/// VLC keycode representation (`uint_fast32_t`).
pub type VlcKeycode = u32;

/// Bitmask covering all key modifiers.
pub const KEY_MODIFIER: VlcKeycode = 0xFF00_0000;
pub const KEY_MODIFIER_ALT: VlcKeycode = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: VlcKeycode = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: VlcKeycode = 0x0400_0000;
pub const KEY_MODIFIER_META: VlcKeycode = 0x0800_0000;
pub const KEY_MODIFIER_COMMAND: VlcKeycode = 0x1000_0000;

pub const KEY_UNSET: VlcKeycode = 0x0000_0000;
pub const KEY_BACKSPACE: VlcKeycode = 0x08;
pub const KEY_TAB: VlcKeycode = 0x09;
pub const KEY_ENTER: VlcKeycode = 0x0D;
pub const KEY_ESC: VlcKeycode = 0x1B;
/* End of Unicode range: 0x0010_FFFF */
pub const KEY_LEFT: VlcKeycode = 0x0020_0000;
pub const KEY_RIGHT: VlcKeycode = 0x0021_0000;
pub const KEY_UP: VlcKeycode = 0x0022_0000;
pub const KEY_DOWN: VlcKeycode = 0x0023_0000;

/// Function key code helper (`KEY_F(n)`).
pub const fn key_f(n: u32) -> VlcKeycode {
    0x0023_0000 + (n << 16)
}

pub const KEY_F1: VlcKeycode = key_f(1);
pub const KEY_F2: VlcKeycode = key_f(2);
pub const KEY_F3: VlcKeycode = key_f(3);
pub const KEY_F4: VlcKeycode = key_f(4);
pub const KEY_F5: VlcKeycode = key_f(5);
pub const KEY_F6: VlcKeycode = key_f(6);
pub const KEY_F7: VlcKeycode = key_f(7);
pub const KEY_F8: VlcKeycode = key_f(8);
pub const KEY_F9: VlcKeycode = key_f(9);
pub const KEY_F10: VlcKeycode = key_f(10);
pub const KEY_F11: VlcKeycode = key_f(11);
pub const KEY_F12: VlcKeycode = key_f(12);
/* KEY_F35 = 0x0046_0000 */
pub const KEY_HOME: VlcKeycode = 0x0047_0000;
pub const KEY_END: VlcKeycode = 0x0048_0000;
pub const KEY_INSERT: VlcKeycode = 0x0049_0000;
pub const KEY_DELETE: VlcKeycode = 0x004A_0000;
pub const KEY_MENU: VlcKeycode = 0x004B_0000;
pub const KEY_PAGEUP: VlcKeycode = 0x004C_0000;
pub const KEY_PAGEDOWN: VlcKeycode = 0x004D_0000;
pub const KEY_PRINT: VlcKeycode = 0x004E_0000;
pub const KEY_PAUSE: VlcKeycode = 0x004F_0000;
pub const KEY_BROWSER_BACK: VlcKeycode = 0x0050_0000;
pub const KEY_BROWSER_FORWARD: VlcKeycode = 0x0051_0000;
pub const KEY_BROWSER_REFRESH: VlcKeycode = 0x0052_0000;
pub const KEY_BROWSER_STOP: VlcKeycode = 0x0053_0000;
pub const KEY_BROWSER_SEARCH: VlcKeycode = 0x0054_0000;
pub const KEY_BROWSER_FAVORITES: VlcKeycode = 0x0055_0000;
pub const KEY_BROWSER_HOME: VlcKeycode = 0x0056_0000;
pub const KEY_VOLUME_MUTE: VlcKeycode = 0x0057_0000;
pub const KEY_VOLUME_DOWN: VlcKeycode = 0x0058_0000;
pub const KEY_VOLUME_UP: VlcKeycode = 0x0059_0000;
pub const KEY_MEDIA_NEXT_TRACK: VlcKeycode = 0x005A_0000;
pub const KEY_MEDIA_PREV_TRACK: VlcKeycode = 0x005B_0000;
pub const KEY_MEDIA_STOP: VlcKeycode = 0x005C_0000;
pub const KEY_MEDIA_PLAY_PAUSE: VlcKeycode = 0x005D_0000;
pub const KEY_MEDIA_RECORD: VlcKeycode = 0x005E_0000;
pub const KEY_MEDIA_REWIND: VlcKeycode = 0x005F_0000;
pub const KEY_MEDIA_FORWARD: VlcKeycode = 0x0060_0000;
pub const KEY_MEDIA_REPEAT: VlcKeycode = 0x0061_0000;
pub const KEY_MEDIA_SHUFFLE: VlcKeycode = 0x0062_0000;
pub const KEY_MEDIA_SUBTITLE: VlcKeycode = 0x0063_0000;
pub const KEY_MEDIA_AUDIO: VlcKeycode = 0x0064_0000;
pub const KEY_MEDIA_ANGLE: VlcKeycode = 0x0065_0000;
pub const KEY_MEDIA_TIME: VlcKeycode = 0x0066_0000;
pub const KEY_MEDIA_FRAME_PREV: VlcKeycode = 0x0067_0000;
pub const KEY_MEDIA_FRAME_NEXT: VlcKeycode = 0x0068_0000;
pub const KEY_MEDIA_SELECT: VlcKeycode = 0x0069_0000;
pub const KEY_MEDIA_VIEW: VlcKeycode = 0x006A_0000;
pub const KEY_MEDIA_MENU: VlcKeycode = 0x006B_0000;
pub const KEY_ZOOM_IN: VlcKeycode = 0x006C_0000;
pub const KEY_ZOOM_OUT: VlcKeycode = 0x006D_0000;
pub const KEY_BRIGHTNESS_UP: VlcKeycode = 0x006E_0000;
pub const KEY_BRIGHTNESS_DOWN: VlcKeycode = 0x006F_0000;

pub const KEY_MOUSEWHEELUP: VlcKeycode = 0x00F0_0000;
pub const KEY_MOUSEWHEELDOWN: VlcKeycode = 0x00F1_0000;
pub const KEY_MOUSEWHEELLEFT: VlcKeycode = 0x00F2_0000;
pub const KEY_MOUSEWHEELRIGHT: VlcKeycode = 0x00F3_0000;

/// Wheel-up mouse button index matching `MOUSE_BUTTON_WHEEL_UP` in `include/vlc_mouse.h`.
pub const MOUSE_BUTTON_WHEEL_UP: u32 = 3;

/// Compute a mouse-wheel keycode from a `vlc_mouse_button` index
/// (`KEY_MOUSEWHEEL_FROM_BUTTON(button)`).
pub const fn key_mousewheel_from_button(button: u32) -> VlcKeycode {
    KEY_MOUSEWHEELUP | (button.wrapping_sub(MOUSE_BUTTON_WHEEL_UP) << 16)
}

/// VLC action identifiers (`enum vlc_action_id` / `vlc_action_id_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VlcActionId {
    #[default]
    None = 0,
    Quit,
    /* intf actions */
    IntfToggleFsc,
    IntfHide,
    IntfBoss,
    IntfPopupMenu,
    /* playlist interaction */
    PlayClear,
    Prev,
    Next,
    /* playback */
    Loop,
    Random,
    /* playlist bookmarks */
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
    /* player state */
    PlayPause,
    Play,
    Pause,
    Stop,
    FrameNext,
    FramePrevious,
    /* input seeking */
    JumpBackwardExtrashort,
    JumpForwardExtrashort,
    JumpBackwardShort,
    JumpForwardShort,
    JumpBackwardMedium,
    JumpForwardMedium,
    JumpBackwardLong,
    JumpForwardLong,
    Position,
    /* program SID, chapter and title navigation */
    ProgramSidPrev,
    ProgramSidNext,
    TitlePrev,
    TitleNext,
    ChapterPrev,
    ChapterNext,
    DiscMenu,
    /* audio / subtitle track */
    AudioTrack,
    SubtitleReverseTrack,
    SubtitleTrack,
    /* audio / subtitle delay */
    AudiodelayDown,
    AudiodelayUp,
    SubdelayDown,
    SubdelayUp,
    /* subtitle toggle */
    SubtitleToggle,
    /* dual subtitle control */
    SubtitleControlSecondary,
    /* subtitle sync */
    SubsyncMarkaudio,
    SubsyncMarksub,
    SubsyncApply,
    SubsyncReset,
    /* subtitle display */
    SubposDown,
    SubposUp,
    SubtitleTextScaleNormal,
    SubtitleTextScaleDown,
    SubtitleTextScaleUp,
    /* input rate */
    RateNormal,
    RateSlower,
    RateFaster,
    RateSlowerFine,
    RateFasterFine,
    /* input navigation */
    NavActivate,
    NavUp,
    NavDown,
    NavLeft,
    NavRight,
    /* input recording */
    Record,
    /* viewpoint */
    ViewpointFovIn,
    ViewpointFovOut,
    ViewpointRollClock,
    ViewpointRollAnticlock,
    /* aout actions */
    VolDown,
    VolUp,
    VolMute,
    AudiodeviceCycle,
    /* all vouts actions */
    ToggleFullscreen,
    LeaveFullscreen,
    Snapshot,
    Wallpaper,
    /* vout aspect ratio */
    AspectRatio,
    /* vout cropping */
    Crop,
    CropTop,
    UncropTop,
    CropLeft,
    UncropLeft,
    CropBottom,
    UncropBottom,
    CropRight,
    UncropRight,
    /* vout deinterlacing */
    Deinterlace,
    DeinterlaceMode,
    /* vout scaling / zooming */
    ToggleAutoscale,
    ScaleUp,
    ScaleDown,
    Zoom,
    Unzoom,
    ZoomQuarter,
    ZoomHalf,
    ZoomOriginal,
    ZoomDouble,
    /* Combo Actions */
    ComboVolFovDown,
    ComboVolFovUp,
    ProjectionToggle,
}

pub const ACTIONID_NONE: VlcActionId = VlcActionId::None;
pub const ACTIONID_QUIT: VlcActionId = VlcActionId::Quit;
pub const ACTIONID_INTF_TOGGLE_FSC: VlcActionId = VlcActionId::IntfToggleFsc;
pub const ACTIONID_INTF_HIDE: VlcActionId = VlcActionId::IntfHide;
pub const ACTIONID_INTF_BOSS: VlcActionId = VlcActionId::IntfBoss;
pub const ACTIONID_INTF_POPUP_MENU: VlcActionId = VlcActionId::IntfPopupMenu;
pub const ACTIONID_PLAY_CLEAR: VlcActionId = VlcActionId::PlayClear;
pub const ACTIONID_PREV: VlcActionId = VlcActionId::Prev;
pub const ACTIONID_NEXT: VlcActionId = VlcActionId::Next;
pub const ACTIONID_LOOP: VlcActionId = VlcActionId::Loop;
pub const ACTIONID_RANDOM: VlcActionId = VlcActionId::Random;
pub const ACTIONID_SET_BOOKMARK1: VlcActionId = VlcActionId::SetBookmark1;
pub const ACTIONID_SET_BOOKMARK2: VlcActionId = VlcActionId::SetBookmark2;
pub const ACTIONID_SET_BOOKMARK3: VlcActionId = VlcActionId::SetBookmark3;
pub const ACTIONID_SET_BOOKMARK4: VlcActionId = VlcActionId::SetBookmark4;
pub const ACTIONID_SET_BOOKMARK5: VlcActionId = VlcActionId::SetBookmark5;
pub const ACTIONID_SET_BOOKMARK6: VlcActionId = VlcActionId::SetBookmark6;
pub const ACTIONID_SET_BOOKMARK7: VlcActionId = VlcActionId::SetBookmark7;
pub const ACTIONID_SET_BOOKMARK8: VlcActionId = VlcActionId::SetBookmark8;
pub const ACTIONID_SET_BOOKMARK9: VlcActionId = VlcActionId::SetBookmark9;
pub const ACTIONID_SET_BOOKMARK10: VlcActionId = VlcActionId::SetBookmark10;
pub const ACTIONID_PLAY_BOOKMARK1: VlcActionId = VlcActionId::PlayBookmark1;
pub const ACTIONID_PLAY_BOOKMARK2: VlcActionId = VlcActionId::PlayBookmark2;
pub const ACTIONID_PLAY_BOOKMARK3: VlcActionId = VlcActionId::PlayBookmark3;
pub const ACTIONID_PLAY_BOOKMARK4: VlcActionId = VlcActionId::PlayBookmark4;
pub const ACTIONID_PLAY_BOOKMARK5: VlcActionId = VlcActionId::PlayBookmark5;
pub const ACTIONID_PLAY_BOOKMARK6: VlcActionId = VlcActionId::PlayBookmark6;
pub const ACTIONID_PLAY_BOOKMARK7: VlcActionId = VlcActionId::PlayBookmark7;
pub const ACTIONID_PLAY_BOOKMARK8: VlcActionId = VlcActionId::PlayBookmark8;
pub const ACTIONID_PLAY_BOOKMARK9: VlcActionId = VlcActionId::PlayBookmark9;
pub const ACTIONID_PLAY_BOOKMARK10: VlcActionId = VlcActionId::PlayBookmark10;
pub const ACTIONID_PLAY_PAUSE: VlcActionId = VlcActionId::PlayPause;
pub const ACTIONID_PLAY: VlcActionId = VlcActionId::Play;
pub const ACTIONID_PAUSE: VlcActionId = VlcActionId::Pause;
pub const ACTIONID_STOP: VlcActionId = VlcActionId::Stop;
pub const ACTIONID_FRAME_NEXT: VlcActionId = VlcActionId::FrameNext;
pub const ACTIONID_FRAME_PREVIOUS: VlcActionId = VlcActionId::FramePrevious;
pub const ACTIONID_JUMP_BACKWARD_EXTRASHORT: VlcActionId = VlcActionId::JumpBackwardExtrashort;
pub const ACTIONID_JUMP_FORWARD_EXTRASHORT: VlcActionId = VlcActionId::JumpForwardExtrashort;
pub const ACTIONID_JUMP_BACKWARD_SHORT: VlcActionId = VlcActionId::JumpBackwardShort;
pub const ACTIONID_JUMP_FORWARD_SHORT: VlcActionId = VlcActionId::JumpForwardShort;
pub const ACTIONID_JUMP_BACKWARD_MEDIUM: VlcActionId = VlcActionId::JumpBackwardMedium;
pub const ACTIONID_JUMP_FORWARD_MEDIUM: VlcActionId = VlcActionId::JumpForwardMedium;
pub const ACTIONID_JUMP_BACKWARD_LONG: VlcActionId = VlcActionId::JumpBackwardLong;
pub const ACTIONID_JUMP_FORWARD_LONG: VlcActionId = VlcActionId::JumpForwardLong;
pub const ACTIONID_POSITION: VlcActionId = VlcActionId::Position;
pub const ACTIONID_PROGRAM_SID_PREV: VlcActionId = VlcActionId::ProgramSidPrev;
pub const ACTIONID_PROGRAM_SID_NEXT: VlcActionId = VlcActionId::ProgramSidNext;
pub const ACTIONID_TITLE_PREV: VlcActionId = VlcActionId::TitlePrev;
pub const ACTIONID_TITLE_NEXT: VlcActionId = VlcActionId::TitleNext;
pub const ACTIONID_CHAPTER_PREV: VlcActionId = VlcActionId::ChapterPrev;
pub const ACTIONID_CHAPTER_NEXT: VlcActionId = VlcActionId::ChapterNext;
pub const ACTIONID_DISC_MENU: VlcActionId = VlcActionId::DiscMenu;
pub const ACTIONID_AUDIO_TRACK: VlcActionId = VlcActionId::AudioTrack;
pub const ACTIONID_SUBTITLE_REVERSE_TRACK: VlcActionId = VlcActionId::SubtitleReverseTrack;
pub const ACTIONID_SUBTITLE_TRACK: VlcActionId = VlcActionId::SubtitleTrack;
pub const ACTIONID_AUDIODELAY_DOWN: VlcActionId = VlcActionId::AudiodelayDown;
pub const ACTIONID_AUDIODELAY_UP: VlcActionId = VlcActionId::AudiodelayUp;
pub const ACTIONID_SUBDELAY_DOWN: VlcActionId = VlcActionId::SubdelayDown;
pub const ACTIONID_SUBDELAY_UP: VlcActionId = VlcActionId::SubdelayUp;
pub const ACTIONID_SUBTITLE_TOGGLE: VlcActionId = VlcActionId::SubtitleToggle;
pub const ACTIONID_SUBTITLE_CONTROL_SECONDARY: VlcActionId = VlcActionId::SubtitleControlSecondary;
pub const ACTIONID_SUBSYNC_MARKAUDIO: VlcActionId = VlcActionId::SubsyncMarkaudio;
pub const ACTIONID_SUBSYNC_MARKSUB: VlcActionId = VlcActionId::SubsyncMarksub;
pub const ACTIONID_SUBSYNC_APPLY: VlcActionId = VlcActionId::SubsyncApply;
pub const ACTIONID_SUBSYNC_RESET: VlcActionId = VlcActionId::SubsyncReset;
pub const ACTIONID_SUBPOS_DOWN: VlcActionId = VlcActionId::SubposDown;
pub const ACTIONID_SUBPOS_UP: VlcActionId = VlcActionId::SubposUp;
pub const ACTIONID_SUBTITLE_TEXT_SCALE_NORMAL: VlcActionId = VlcActionId::SubtitleTextScaleNormal;
pub const ACTIONID_SUBTITLE_TEXT_SCALE_DOWN: VlcActionId = VlcActionId::SubtitleTextScaleDown;
pub const ACTIONID_SUBTITLE_TEXT_SCALE_UP: VlcActionId = VlcActionId::SubtitleTextScaleUp;
pub const ACTIONID_RATE_NORMAL: VlcActionId = VlcActionId::RateNormal;
pub const ACTIONID_RATE_SLOWER: VlcActionId = VlcActionId::RateSlower;
pub const ACTIONID_RATE_FASTER: VlcActionId = VlcActionId::RateFaster;
pub const ACTIONID_RATE_SLOWER_FINE: VlcActionId = VlcActionId::RateSlowerFine;
pub const ACTIONID_RATE_FASTER_FINE: VlcActionId = VlcActionId::RateFasterFine;
pub const ACTIONID_NAV_ACTIVATE: VlcActionId = VlcActionId::NavActivate;
pub const ACTIONID_NAV_UP: VlcActionId = VlcActionId::NavUp;
pub const ACTIONID_NAV_DOWN: VlcActionId = VlcActionId::NavDown;
pub const ACTIONID_NAV_LEFT: VlcActionId = VlcActionId::NavLeft;
pub const ACTIONID_NAV_RIGHT: VlcActionId = VlcActionId::NavRight;
pub const ACTIONID_RECORD: VlcActionId = VlcActionId::Record;
pub const ACTIONID_VIEWPOINT_FOV_IN: VlcActionId = VlcActionId::ViewpointFovIn;
pub const ACTIONID_VIEWPOINT_FOV_OUT: VlcActionId = VlcActionId::ViewpointFovOut;
pub const ACTIONID_VIEWPOINT_ROLL_CLOCK: VlcActionId = VlcActionId::ViewpointRollClock;
pub const ACTIONID_VIEWPOINT_ROLL_ANTICLOCK: VlcActionId = VlcActionId::ViewpointRollAnticlock;
pub const ACTIONID_VOL_DOWN: VlcActionId = VlcActionId::VolDown;
pub const ACTIONID_VOL_UP: VlcActionId = VlcActionId::VolUp;
pub const ACTIONID_VOL_MUTE: VlcActionId = VlcActionId::VolMute;
pub const ACTIONID_AUDIODEVICE_CYCLE: VlcActionId = VlcActionId::AudiodeviceCycle;
pub const ACTIONID_TOGGLE_FULLSCREEN: VlcActionId = VlcActionId::ToggleFullscreen;
pub const ACTIONID_LEAVE_FULLSCREEN: VlcActionId = VlcActionId::LeaveFullscreen;
pub const ACTIONID_SNAPSHOT: VlcActionId = VlcActionId::Snapshot;
pub const ACTIONID_WALLPAPER: VlcActionId = VlcActionId::Wallpaper;
pub const ACTIONID_ASPECT_RATIO: VlcActionId = VlcActionId::AspectRatio;
pub const ACTIONID_CROP: VlcActionId = VlcActionId::Crop;
pub const ACTIONID_CROP_TOP: VlcActionId = VlcActionId::CropTop;
pub const ACTIONID_UNCROP_TOP: VlcActionId = VlcActionId::UncropTop;
pub const ACTIONID_CROP_LEFT: VlcActionId = VlcActionId::CropLeft;
pub const ACTIONID_UNCROP_LEFT: VlcActionId = VlcActionId::UncropLeft;
pub const ACTIONID_CROP_BOTTOM: VlcActionId = VlcActionId::CropBottom;
pub const ACTIONID_UNCROP_BOTTOM: VlcActionId = VlcActionId::UncropBottom;
pub const ACTIONID_CROP_RIGHT: VlcActionId = VlcActionId::CropRight;
pub const ACTIONID_UNCROP_RIGHT: VlcActionId = VlcActionId::UncropRight;
pub const ACTIONID_DEINTERLACE: VlcActionId = VlcActionId::Deinterlace;
pub const ACTIONID_DEINTERLACE_MODE: VlcActionId = VlcActionId::DeinterlaceMode;
pub const ACTIONID_TOGGLE_AUTOSCALE: VlcActionId = VlcActionId::ToggleAutoscale;
pub const ACTIONID_SCALE_UP: VlcActionId = VlcActionId::ScaleUp;
pub const ACTIONID_SCALE_DOWN: VlcActionId = VlcActionId::ScaleDown;
pub const ACTIONID_ZOOM: VlcActionId = VlcActionId::Zoom;
pub const ACTIONID_UNZOOM: VlcActionId = VlcActionId::Unzoom;
pub const ACTIONID_ZOOM_QUARTER: VlcActionId = VlcActionId::ZoomQuarter;
pub const ACTIONID_ZOOM_HALF: VlcActionId = VlcActionId::ZoomHalf;
pub const ACTIONID_ZOOM_ORIGINAL: VlcActionId = VlcActionId::ZoomOriginal;
pub const ACTIONID_ZOOM_DOUBLE: VlcActionId = VlcActionId::ZoomDouble;
pub const ACTIONID_COMBO_VOL_FOV_DOWN: VlcActionId = VlcActionId::ComboVolFovDown;
pub const ACTIONID_COMBO_VOL_FOV_UP: VlcActionId = VlcActionId::ComboVolFovUp;
pub const ACTIONID_PROJECTION_TOGGLE: VlcActionId = VlcActionId::ProjectionToggle;

/// Sorted (ASCII order) table of VLC named keys and their keycodes.
const KEY_DESCRIPTORS: &[(&str, VlcKeycode)] = &[
    ("Backspace", KEY_BACKSPACE),
    ("Brightness Down", KEY_BRIGHTNESS_DOWN),
    ("Brightness Up", KEY_BRIGHTNESS_UP),
    ("Browser Back", KEY_BROWSER_BACK),
    ("Browser Favorites", KEY_BROWSER_FAVORITES),
    ("Browser Forward", KEY_BROWSER_FORWARD),
    ("Browser Home", KEY_BROWSER_HOME),
    ("Browser Refresh", KEY_BROWSER_REFRESH),
    ("Browser Search", KEY_BROWSER_SEARCH),
    ("Browser Stop", KEY_BROWSER_STOP),
    ("Delete", KEY_DELETE),
    ("Down", KEY_DOWN),
    ("End", KEY_END),
    ("Enter", KEY_ENTER),
    ("Esc", KEY_ESC),
    ("F1", KEY_F1),
    ("F10", KEY_F10),
    ("F11", KEY_F11),
    ("F12", KEY_F12),
    ("F13", key_f(13)),
    ("F14", key_f(14)),
    ("F15", key_f(15)),
    ("F16", key_f(16)),
    ("F17", key_f(17)),
    ("F18", key_f(18)),
    ("F19", key_f(19)),
    ("F2", KEY_F2),
    ("F20", key_f(20)),
    ("F21", key_f(21)),
    ("F22", key_f(22)),
    ("F23", key_f(23)),
    ("F24", key_f(24)),
    ("F25", key_f(25)),
    ("F26", key_f(26)),
    ("F27", key_f(27)),
    ("F28", key_f(28)),
    ("F29", key_f(29)),
    ("F3", KEY_F3),
    ("F30", key_f(30)),
    ("F31", key_f(31)),
    ("F32", key_f(32)),
    ("F33", key_f(33)),
    ("F34", key_f(34)),
    ("F35", key_f(35)),
    ("F4", KEY_F4),
    ("F5", KEY_F5),
    ("F6", KEY_F6),
    ("F7", KEY_F7),
    ("F8", KEY_F8),
    ("F9", KEY_F9),
    ("Home", KEY_HOME),
    ("Insert", KEY_INSERT),
    ("Left", KEY_LEFT),
    ("Media Angle", KEY_MEDIA_ANGLE),
    ("Media Audio Track", KEY_MEDIA_AUDIO),
    ("Media Forward", KEY_MEDIA_FORWARD),
    ("Media Menu", KEY_MEDIA_MENU),
    ("Media Next Frame", KEY_MEDIA_FRAME_NEXT),
    ("Media Next Track", KEY_MEDIA_NEXT_TRACK),
    ("Media Play Pause", KEY_MEDIA_PLAY_PAUSE),
    ("Media Prev Frame", KEY_MEDIA_FRAME_PREV),
    ("Media Prev Track", KEY_MEDIA_PREV_TRACK),
    ("Media Record", KEY_MEDIA_RECORD),
    ("Media Repeat", KEY_MEDIA_REPEAT),
    ("Media Rewind", KEY_MEDIA_REWIND),
    ("Media Select", KEY_MEDIA_SELECT),
    ("Media Shuffle", KEY_MEDIA_SHUFFLE),
    ("Media Stop", KEY_MEDIA_STOP),
    ("Media Subtitle", KEY_MEDIA_SUBTITLE),
    ("Media Time", KEY_MEDIA_TIME),
    ("Media View", KEY_MEDIA_VIEW),
    ("Menu", KEY_MENU),
    ("Mouse Wheel Down", KEY_MOUSEWHEELDOWN),
    ("Mouse Wheel Left", KEY_MOUSEWHEELLEFT),
    ("Mouse Wheel Right", KEY_MOUSEWHEELRIGHT),
    ("Mouse Wheel Up", KEY_MOUSEWHEELUP),
    ("Page Down", KEY_PAGEDOWN),
    ("Page Up", KEY_PAGEUP),
    ("Pause", KEY_PAUSE),
    ("Print", KEY_PRINT),
    ("Right", KEY_RIGHT),
    ("Space", ' ' as VlcKeycode),
    ("Tab", KEY_TAB),
    ("Unset", KEY_UNSET),
    ("Up", KEY_UP),
    ("Volume Down", KEY_VOLUME_DOWN),
    ("Volume Mute", KEY_VOLUME_MUTE),
    ("Volume Up", KEY_VOLUME_UP),
    ("Zoom In", KEY_ZOOM_IN),
    ("Zoom Out", KEY_ZOOM_OUT),
];

/// Sorted (ASCII order) table mapping VLC action key names to `VlcActionId`.
const ACTION_NAMES: &[(&str, VlcActionId)] = &[
    ("aspect-ratio", VlcActionId::AspectRatio),
    ("audio-track", VlcActionId::AudioTrack),
    ("audiodelay-down", VlcActionId::AudiodelayDown),
    ("audiodelay-up", VlcActionId::AudiodelayUp),
    ("audiodevice-cycle", VlcActionId::AudiodeviceCycle),
    ("chapter-next", VlcActionId::ChapterNext),
    ("chapter-prev", VlcActionId::ChapterPrev),
    ("clear-playlist", VlcActionId::PlayClear),
    ("crop", VlcActionId::Crop),
    ("crop-bottom", VlcActionId::CropBottom),
    ("crop-left", VlcActionId::CropLeft),
    ("crop-right", VlcActionId::CropRight),
    ("crop-top", VlcActionId::CropTop),
    ("decr-scalefactor", VlcActionId::ScaleDown),
    ("deinterlace", VlcActionId::Deinterlace),
    ("deinterlace-mode", VlcActionId::DeinterlaceMode),
    ("disc-menu", VlcActionId::DiscMenu),
    ("faster", VlcActionId::RateFaster),
    ("frame-next", VlcActionId::FrameNext),
    ("frame-previous", VlcActionId::FramePrevious),
    ("incr-scalefactor", VlcActionId::ScaleUp),
    ("intf-boss", VlcActionId::IntfBoss),
    ("intf-popup-menu", VlcActionId::IntfPopupMenu),
    ("intf-show", VlcActionId::IntfToggleFsc),
    ("jump+extrashort", VlcActionId::JumpForwardExtrashort),
    ("jump+long", VlcActionId::JumpForwardLong),
    ("jump+medium", VlcActionId::JumpForwardMedium),
    ("jump+short", VlcActionId::JumpForwardShort),
    ("jump-extrashort", VlcActionId::JumpBackwardExtrashort),
    ("jump-long", VlcActionId::JumpBackwardLong),
    ("jump-medium", VlcActionId::JumpBackwardMedium),
    ("jump-short", VlcActionId::JumpBackwardShort),
    ("leave-fullscreen", VlcActionId::LeaveFullscreen),
    ("loop", VlcActionId::Loop),
    ("nav-activate", VlcActionId::NavActivate),
    ("nav-down", VlcActionId::NavDown),
    ("nav-left", VlcActionId::NavLeft),
    ("nav-right", VlcActionId::NavRight),
    ("nav-up", VlcActionId::NavUp),
    ("next", VlcActionId::Next),
    ("pause", VlcActionId::Pause),
    ("play", VlcActionId::Play),
    ("play-bookmark1", VlcActionId::PlayBookmark1),
    ("play-bookmark10", VlcActionId::PlayBookmark10),
    ("play-bookmark2", VlcActionId::PlayBookmark2),
    ("play-bookmark3", VlcActionId::PlayBookmark3),
    ("play-bookmark4", VlcActionId::PlayBookmark4),
    ("play-bookmark5", VlcActionId::PlayBookmark5),
    ("play-bookmark6", VlcActionId::PlayBookmark6),
    ("play-bookmark7", VlcActionId::PlayBookmark7),
    ("play-bookmark8", VlcActionId::PlayBookmark8),
    ("play-bookmark9", VlcActionId::PlayBookmark9),
    ("play-pause", VlcActionId::PlayPause),
    ("position", VlcActionId::Position),
    ("prev", VlcActionId::Prev),
    ("program-sid-next", VlcActionId::ProgramSidNext),
    ("program-sid-prev", VlcActionId::ProgramSidPrev),
    ("projection-toggle", VlcActionId::ProjectionToggle),
    ("quit", VlcActionId::Quit),
    ("random", VlcActionId::Random),
    ("rate-faster-fine", VlcActionId::RateFasterFine),
    ("rate-normal", VlcActionId::RateNormal),
    ("rate-slower-fine", VlcActionId::RateSlowerFine),
    ("record", VlcActionId::Record),
    ("set-bookmark1", VlcActionId::SetBookmark1),
    ("set-bookmark10", VlcActionId::SetBookmark10),
    ("set-bookmark2", VlcActionId::SetBookmark2),
    ("set-bookmark3", VlcActionId::SetBookmark3),
    ("set-bookmark4", VlcActionId::SetBookmark4),
    ("set-bookmark5", VlcActionId::SetBookmark5),
    ("set-bookmark6", VlcActionId::SetBookmark6),
    ("set-bookmark7", VlcActionId::SetBookmark7),
    ("set-bookmark8", VlcActionId::SetBookmark8),
    ("set-bookmark9", VlcActionId::SetBookmark9),
    ("slower", VlcActionId::RateSlower),
    ("snapshot", VlcActionId::Snapshot),
    ("stop", VlcActionId::Stop),
    ("subdelay-down", VlcActionId::SubdelayDown),
    ("subdelay-up", VlcActionId::SubdelayUp),
    ("subpos-down", VlcActionId::SubposDown),
    ("subpos-up", VlcActionId::SubposUp),
    ("subsync-apply", VlcActionId::SubsyncApply),
    ("subsync-markaudio", VlcActionId::SubsyncMarkaudio),
    ("subsync-marksub", VlcActionId::SubsyncMarksub),
    ("subsync-reset", VlcActionId::SubsyncReset),
    ("subtitle-control-secondary", VlcActionId::SubtitleControlSecondary),
    ("subtitle-revtrack", VlcActionId::SubtitleReverseTrack),
    ("subtitle-text-scale-down", VlcActionId::SubtitleTextScaleDown),
    ("subtitle-text-scale-normal", VlcActionId::SubtitleTextScaleNormal),
    ("subtitle-text-scale-up", VlcActionId::SubtitleTextScaleUp),
    ("subtitle-toggle", VlcActionId::SubtitleToggle),
    ("subtitle-track", VlcActionId::SubtitleTrack),
    ("title-next", VlcActionId::TitleNext),
    ("title-prev", VlcActionId::TitlePrev),
    ("toggle-autoscale", VlcActionId::ToggleAutoscale),
    ("toggle-fullscreen", VlcActionId::ToggleFullscreen),
    ("uncrop-bottom", VlcActionId::UncropBottom),
    ("uncrop-left", VlcActionId::UncropLeft),
    ("uncrop-right", VlcActionId::UncropRight),
    ("uncrop-top", VlcActionId::UncropTop),
    ("unzoom", VlcActionId::Unzoom),
    ("viewpoint-fov-in", VlcActionId::ViewpointFovIn),
    ("viewpoint-fov-out", VlcActionId::ViewpointFovOut),
    ("viewpoint-roll-anticlock", VlcActionId::ViewpointRollAnticlock),
    ("viewpoint-roll-clock", VlcActionId::ViewpointRollClock),
    ("vol-down", VlcActionId::VolDown),
    ("vol-mute", VlcActionId::VolMute),
    ("vol-up", VlcActionId::VolUp),
    ("wallpaper", VlcActionId::Wallpaper),
    ("zoom", VlcActionId::Zoom),
    ("zoom-double", VlcActionId::ZoomDouble),
    ("zoom-half", VlcActionId::ZoomHalf),
    ("zoom-original", VlcActionId::ZoomOriginal),
    ("zoom-quarter", VlcActionId::ZoomQuarter),
];

/// Format a human-readable and unique representation of a VLC keycode
/// (including modifiers), mirroring `vlc_keycode2str`.
///
/// When `locale` is `false`, returns the canonical POSIX/C string suitable for
/// configuration files. In this standalone core port, `locale == true` also
/// emits canonical English labels because no external gettext catalog is linked.
pub fn vlc_keycode2str(code: VlcKeycode, _locale: bool) -> Option<String> {
    let key = code & !KEY_MODIFIER;
    let mut base_buf = [0u8; 4];
    let key_name: &str = match KEY_DESCRIPTORS.iter().find(|&&(_, c)| c == key) {
        Some(&(name, _)) => name,
        None => char::from_u32(key)?.encode_utf8(&mut base_buf),
    };

    let mut out = String::new();
    if (code & KEY_MODIFIER_CTRL) != 0 {
        out.push_str("Ctrl+");
    }
    if (code & KEY_MODIFIER_ALT) != 0 {
        out.push_str("Alt+");
    }
    if (code & KEY_MODIFIER_SHIFT) != 0 {
        out.push_str("Shift+");
    }
    if (code & KEY_MODIFIER_META) != 0 {
        out.push_str("Meta+");
    }
    if (code & KEY_MODIFIER_COMMAND) != 0 {
        out.push_str("Command+");
    }
    out.push_str(key_name);
    Some(out)
}

/// Parse a human-readable POSIX/C string representation of a VLC keycode
/// (including modifiers such as `Ctrl+`, `Alt+`, `Shift+`, `Meta+`, `Command+`),
/// mirroring `vlc_str2keycode`.
///
/// Returns `KEY_UNSET` on invalid or empty input.
pub fn vlc_str2keycode(mut name: &str) -> VlcKeycode {
    let mut mods: VlcKeycode = 0;

    loop {
        match name.find(['-', '+']) {
            Some(len) if len > 0 => {
                let token = &name[..len];
                if token.eq_ignore_ascii_case("Ctrl") {
                    mods |= KEY_MODIFIER_CTRL;
                } else if token.eq_ignore_ascii_case("Alt") {
                    mods |= KEY_MODIFIER_ALT;
                } else if token.eq_ignore_ascii_case("Shift") {
                    mods |= KEY_MODIFIER_SHIFT;
                } else if token.eq_ignore_ascii_case("Meta") {
                    mods |= KEY_MODIFIER_META;
                } else if token.eq_ignore_ascii_case("Command") {
                    mods |= KEY_MODIFIER_COMMAND;
                }
                name = &name[len + 1..];
            }
            _ => break,
        }
    }

    let code = match KEY_DESCRIPTORS.binary_search_by_key(&name, |&(k, _)| k) {
        Ok(idx) => KEY_DESCRIPTORS[idx].1,
        Err(_) => match name.chars().next() {
            Some(ch) => ch as VlcKeycode,
            None => return KEY_UNSET,
        },
    };

    if code != KEY_UNSET {
        code | mods
    } else {
        KEY_UNSET
    }
}

/// Get the action ID from an action key name (`vlc_actions_get_id`).
///
/// Returns `VlcActionId::None` if `key_name` does not match a known action.
pub fn vlc_actions_get_id(key_name: &str) -> VlcActionId {
    match ACTION_NAMES.binary_search_by_key(&key_name, |&(name, _)| name) {
        Ok(idx) => ACTION_NAMES[idx].1,
        Err(_) => VlcActionId::None,
    }
}

/// Action keymap registry corresponding to `struct vlc_actions_t` initialized by
/// `libvlc_InternalActionsInit` and torn down by `libvlc_InternalActionsClean`.
#[derive(Debug, Clone, Default)]
pub struct VlcActions {
    map: BTreeMap<VlcKeycode, VlcActionId>,
    global_map: BTreeMap<VlcKeycode, VlcActionId>,
    initialized: bool,
}

impl VlcActions {
    /// Create and initialize an actions registry (`libvlc_InternalActionsInit`).
    pub fn new() -> Self {
        Self {
            map: BTreeMap::new(),
            global_map: BTreeMap::new(),
            initialized: true,
        }
    }

    /// Clean and clear the actions registry (`libvlc_InternalActionsClean`).
    pub fn clean(&mut self) {
        self.map.clear();
        self.global_map.clear();
        self.initialized = false;
    }

    /// Returns whether this registry is initialized.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Bind a keycode to an action in either the local or global keymap.
    pub fn bind(&mut self, keycode: VlcKeycode, action: VlcActionId, global: bool) -> VlcResult<()> {
        if keycode == KEY_UNSET || action == VlcActionId::None {
            return Err(VlcError::InvalidArg(
                "cannot bind KEY_UNSET or ACTIONID_NONE".to_string(),
            ));
        }
        let target = if global { &mut self.global_map } else { &mut self.map };
        target.insert(keycode, action);
        Ok(())
    }

    /// Unbind a keycode from the local or global keymap.
    pub fn unbind(&mut self, keycode: VlcKeycode, global: bool) -> Option<VlcActionId> {
        let target = if global { &mut self.global_map } else { &mut self.map };
        target.remove(&keycode)
    }

    /// Look up the action bound to `keycode` in the local or global keymap.
    pub fn lookup(&self, keycode: VlcKeycode, global: bool) -> Option<VlcActionId> {
        let target = if global { &self.global_map } else { &self.map };
        target.get(&keycode).copied()
    }

    /// Get all keycodes currently bound to an action key name
    /// (`vlc_actions_get_keycodes`).
    pub fn get_keycodes(&self, key_name: &str, global: bool) -> Vec<VlcKeycode> {
        let action = vlc_actions_get_id(key_name);
        if action == VlcActionId::None {
            return Vec::new();
        }
        let target = if global { &self.global_map } else { &self.map };
        target
            .iter()
            .filter_map(|(&key, &act)| if act == action { Some(key) } else { None })
            .collect()
    }

    /// Get all supported action key names (`vlc_actions_get_key_names`).
    pub fn get_key_names(&self) -> Vec<&'static str> {
        vlc_actions_get_key_names()
    }
}

/// Initialize the actions registry (`libvlc_InternalActionsInit`).
pub fn libvlc_internal_actions_init() -> VlcActions {
    VlcActions::new()
}

/// Clean the actions registry (`libvlc_InternalActionsClean`).
pub fn libvlc_internal_actions_clean(actions: &mut VlcActions) {
    actions.clean();
}

/// Get keycodes bound to `key_name` from a `VlcActions` instance
/// (`vlc_actions_get_keycodes`).
pub fn vlc_actions_get_keycodes(
    actions: &VlcActions,
    key_name: &str,
    global: bool,
) -> Vec<VlcKeycode> {
    actions.get_keycodes(key_name, global)
}

/// Get the full list of known action key names (`vlc_actions_get_key_names`).
pub fn vlc_actions_get_key_names() -> Vec<&'static str> {
    ACTION_NAMES.iter().map(|&(name, _)| name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keycode_constants_and_helpers() {
        assert_eq!(KEY_F1, 0x0024_0000);
        assert_eq!(KEY_F12, 0x002F_0000);
        assert_eq!(key_f(35), 0x0046_0000);
        assert_eq!(key_mousewheel_from_button(MOUSE_BUTTON_WHEEL_UP), KEY_MOUSEWHEELUP);
        assert_eq!(key_mousewheel_from_button(MOUSE_BUTTON_WHEEL_UP + 1), KEY_MOUSEWHEELDOWN);
        assert_eq!(key_mousewheel_from_button(MOUSE_BUTTON_WHEEL_UP + 2), KEY_MOUSEWHEELLEFT);
        assert_eq!(key_mousewheel_from_button(MOUSE_BUTTON_WHEEL_UP + 3), KEY_MOUSEWHEELRIGHT);
    }

    #[test]
    fn keycode_string_roundtrip_and_modifiers() {
        assert_eq!(vlc_str2keycode(""), KEY_UNSET);
        assert_eq!(vlc_str2keycode("Unset"), KEY_UNSET);
        assert_eq!(vlc_str2keycode("Ctrl+"), KEY_UNSET);

        let code = vlc_str2keycode("Ctrl+Alt+Shift+Space");
        assert_eq!(
            code,
            KEY_MODIFIER_CTRL | KEY_MODIFIER_ALT | KEY_MODIFIER_SHIFT | (' ' as VlcKeycode)
        );
        assert_eq!(
            vlc_keycode2str(code, false).as_deref(),
            Some("Ctrl+Alt+Shift+Space")
        );

        let f11 = vlc_str2keycode("meta-command+F11");
        assert_eq!(
            f11,
            KEY_MODIFIER_META | KEY_MODIFIER_COMMAND | KEY_F11
        );
        assert_eq!(
            vlc_keycode2str(f11, true).as_deref(),
            Some("Meta+Command+F11")
        );

        // Surrogate / out-of-range non-descriptor code points return None.
        assert_eq!(vlc_keycode2str(0x00D800, false), None);
        assert_eq!(vlc_keycode2str(0x0020_0000 | 0x00FF_0000, false), None);
    }

    #[test]
    fn action_name_lookup_and_sorted_tables() {
        // Verify sorted order so binary_search is sound across all entries.
        for pair in KEY_DESCRIPTORS.windows(2) {
            assert!(pair[0].0 < pair[1].0, "unsorted key descriptors: {:?}", pair);
        }
        for pair in ACTION_NAMES.windows(2) {
            assert!(pair[0].0 < pair[1].0, "unsorted action names: {:?}", pair);
        }

        assert_eq!(vlc_actions_get_id("play-pause"), ACTIONID_PLAY_PAUSE);
        assert_eq!(vlc_actions_get_id("jump+extrashort"), ACTIONID_JUMP_FORWARD_EXTRASHORT);
        assert_eq!(vlc_actions_get_id("jump-extrashort"), ACTIONID_JUMP_BACKWARD_EXTRASHORT);
        assert_eq!(vlc_actions_get_id("unknown-action"), ACTIONID_NONE);
    }

    #[test]
    fn actions_registry_bind_lookup_and_clean() {
        let mut actions = libvlc_internal_actions_init();
        assert!(actions.is_initialized());

        let space = vlc_str2keycode("Space");
        let ctrl_q = vlc_str2keycode("Ctrl+q");
        actions.bind(space, ACTIONID_PLAY_PAUSE, false).unwrap();
        actions.bind(ctrl_q, ACTIONID_QUIT, true).unwrap();

        assert!(actions.bind(KEY_UNSET, ACTIONID_QUIT, false).is_err());
        assert!(actions.bind(space, ACTIONID_NONE, false).is_err());

        assert_eq!(actions.lookup(space, false), Some(ACTIONID_PLAY_PAUSE));
        assert_eq!(actions.lookup(space, true), None);
        assert_eq!(
            vlc_actions_get_keycodes(&actions, "play-pause", false),
            vec![space]
        );
        assert_eq!(
            vlc_actions_get_keycodes(&actions, "quit", true),
            vec![ctrl_q]
        );
        assert!(vlc_actions_get_key_names().contains(&"play-pause"));

        libvlc_internal_actions_clean(&mut actions);
        assert!(!actions.is_initialized());
        assert_eq!(actions.lookup(space, false), None);
    }
}
