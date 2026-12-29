//! Pure-Rust port of `videolan/vlc` `src/misc/actions.c` (and `include/vlc_actions.h`).
//!
//! Copyright (C) 2003-2016 VLC authors and VideoLAN
//! Upstream authors: Sigmund Augdal Helberg <dnumgis@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later),
//! matching upstream `videolan/vlc` `src/misc/actions.c`.
//!
//! Defines VLC key code constants, key-to-string / string-to-key parsing,
//! action identifiers, and hotkey-to-action map management.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Bitmask covering all VLC key modifier flags (`KEY_MODIFIER`).
pub const KEY_MODIFIER: u32 = 0xFF00_0000;
/// Alt key modifier flag (`KEY_MODIFIER_ALT`).
pub const KEY_MODIFIER_ALT: u32 = 0x0100_0000;
/// Shift key modifier flag (`KEY_MODIFIER_SHIFT`).
pub const KEY_MODIFIER_SHIFT: u32 = 0x0200_0000;
/// Control key modifier flag (`KEY_MODIFIER_CTRL`).
pub const KEY_MODIFIER_CTRL: u32 = 0x0400_0000;
/// Meta key modifier flag (`KEY_MODIFIER_META`).
pub const KEY_MODIFIER_META: u32 = 0x0800_0000;
/// Command key modifier flag (`KEY_MODIFIER_COMMAND`).
pub const KEY_MODIFIER_COMMAND: u32 = 0x1000_0000;

/// Unset / invalid key code (`KEY_UNSET`).
pub const KEY_UNSET: u32 = 0x0000_0000;
/// Backspace key code (`KEY_BACKSPACE`).
pub const KEY_BACKSPACE: u32 = 0x08;
/// Tab key code (`KEY_TAB`).
pub const KEY_TAB: u32 = 0x09;
/// Enter / Return key code (`KEY_ENTER`).
pub const KEY_ENTER: u32 = 0x0D;
/// Escape key code (`KEY_ESC`).
pub const KEY_ESC: u32 = 0x1B;

/// Left arrow key code (`KEY_LEFT`).
pub const KEY_LEFT: u32 = 0x0020_0000;
/// Right arrow key code (`KEY_RIGHT`).
pub const KEY_RIGHT: u32 = 0x0021_0000;
/// Up arrow key code (`KEY_UP`).
pub const KEY_UP: u32 = 0x0022_0000;
/// Down arrow key code (`KEY_DOWN`).
pub const KEY_DOWN: u32 = 0x0023_0000;

/// Computes function key code `KEY_F(n)` for `n >= 1`.
pub const fn key_f(n: u32) -> u32 {
    0x0023_0000 + (n << 16)
}

pub const KEY_F1: u32 = key_f(1);
pub const KEY_F2: u32 = key_f(2);
pub const KEY_F3: u32 = key_f(3);
pub const KEY_F4: u32 = key_f(4);
pub const KEY_F5: u32 = key_f(5);
pub const KEY_F6: u32 = key_f(6);
pub const KEY_F7: u32 = key_f(7);
pub const KEY_F8: u32 = key_f(8);
pub const KEY_F9: u32 = key_f(9);
pub const KEY_F10: u32 = key_f(10);
pub const KEY_F11: u32 = key_f(11);
pub const KEY_F12: u32 = key_f(12);

pub const KEY_HOME: u32 = 0x0047_0000;
pub const KEY_END: u32 = 0x0048_0000;
pub const KEY_INSERT: u32 = 0x0049_0000;
pub const KEY_DELETE: u32 = 0x004A_0000;
pub const KEY_MENU: u32 = 0x004B_0000;
pub const KEY_PAGEUP: u32 = 0x004C_0000;
pub const KEY_PAGEDOWN: u32 = 0x004D_0000;
pub const KEY_PRINT: u32 = 0x004E_0000;
pub const KEY_PAUSE: u32 = 0x004F_0000;
pub const KEY_BROWSER_BACK: u32 = 0x0050_0000;
pub const KEY_BROWSER_FORWARD: u32 = 0x0051_0000;
pub const KEY_BROWSER_REFRESH: u32 = 0x0052_0000;
pub const KEY_BROWSER_STOP: u32 = 0x0053_0000;
pub const KEY_BROWSER_SEARCH: u32 = 0x0054_0000;
pub const KEY_BROWSER_FAVORITES: u32 = 0x0055_0000;
pub const KEY_BROWSER_HOME: u32 = 0x0056_0000;
pub const KEY_VOLUME_MUTE: u32 = 0x0057_0000;
pub const KEY_VOLUME_DOWN: u32 = 0x0058_0000;
pub const KEY_VOLUME_UP: u32 = 0x0059_0000;
pub const KEY_MEDIA_NEXT_TRACK: u32 = 0x005A_0000;
pub const KEY_MEDIA_PREV_TRACK: u32 = 0x005B_0000;
pub const KEY_MEDIA_STOP: u32 = 0x005C_0000;
pub const KEY_MEDIA_PLAY_PAUSE: u32 = 0x005D_0000;
pub const KEY_MEDIA_RECORD: u32 = 0x005E_0000;
pub const KEY_MEDIA_REWIND: u32 = 0x005F_0000;
pub const KEY_MEDIA_FORWARD: u32 = 0x0060_0000;
pub const KEY_MEDIA_REPEAT: u32 = 0x0061_0000;
pub const KEY_MEDIA_SHUFFLE: u32 = 0x0062_0000;
pub const KEY_MEDIA_SUBTITLE: u32 = 0x0063_0000;
pub const KEY_MEDIA_AUDIO: u32 = 0x0064_0000;
pub const KEY_MEDIA_ANGLE: u32 = 0x0065_0000;
pub const KEY_MEDIA_TIME: u32 = 0x0066_0000;
pub const KEY_MEDIA_FRAME_PREV: u32 = 0x0067_0000;
pub const KEY_MEDIA_FRAME_NEXT: u32 = 0x0068_0000;
pub const KEY_MEDIA_SELECT: u32 = 0x0069_0000;
pub const KEY_MEDIA_VIEW: u32 = 0x006A_0000;
pub const KEY_MEDIA_MENU: u32 = 0x006B_0000;
pub const KEY_ZOOM_IN: u32 = 0x006C_0000;
pub const KEY_ZOOM_OUT: u32 = 0x006D_0000;
pub const KEY_BRIGHTNESS_UP: u32 = 0x006E_0000;
pub const KEY_BRIGHTNESS_DOWN: u32 = 0x006F_0000;

pub const KEY_MOUSEWHEELUP: u32 = 0x00F0_0000;
pub const KEY_MOUSEWHEELDOWN: u32 = 0x00F1_0000;
pub const KEY_MOUSEWHEELLEFT: u32 = 0x00F2_0000;
pub const KEY_MOUSEWHEELRIGHT: u32 = 0x00F3_0000;

/// Computes a mouse wheel key code from a mouse button index (`KEY_MOUSEWHEEL_FROM_BUTTON`).
pub const fn key_mousewheel_from_button(button: u32, mouse_button_wheel_up: u32) -> u32 {
    KEY_MOUSEWHEELUP | (button.wrapping_sub(mouse_button_wheel_up) << 16)
}

/// Maximum length (including C NUL terminator in upstream) of an action name (`MAXACTION`).
pub const MAX_ACTION: usize = 27;

/// Named key descriptor entry (`struct key_descriptor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct KeyDescriptor {
    pub name: &'static str,
    pub code: u32,
}

/// Alphabetically sorted key descriptors matching upstream `s_keys[]`.
pub const S_KEYS: &[KeyDescriptor] = &[
    KeyDescriptor { name: "Backspace", code: KEY_BACKSPACE },
    KeyDescriptor { name: "Brightness Down", code: KEY_BRIGHTNESS_DOWN },
    KeyDescriptor { name: "Brightness Up", code: KEY_BRIGHTNESS_UP },
    KeyDescriptor { name: "Browser Back", code: KEY_BROWSER_BACK },
    KeyDescriptor { name: "Browser Favorites", code: KEY_BROWSER_FAVORITES },
    KeyDescriptor { name: "Browser Forward", code: KEY_BROWSER_FORWARD },
    KeyDescriptor { name: "Browser Home", code: KEY_BROWSER_HOME },
    KeyDescriptor { name: "Browser Refresh", code: KEY_BROWSER_REFRESH },
    KeyDescriptor { name: "Browser Search", code: KEY_BROWSER_SEARCH },
    KeyDescriptor { name: "Browser Stop", code: KEY_BROWSER_STOP },
    KeyDescriptor { name: "Delete", code: KEY_DELETE },
    KeyDescriptor { name: "Down", code: KEY_DOWN },
    KeyDescriptor { name: "End", code: KEY_END },
    KeyDescriptor { name: "Enter", code: KEY_ENTER },
    KeyDescriptor { name: "Esc", code: KEY_ESC },
    KeyDescriptor { name: "F1", code: KEY_F1 },
    KeyDescriptor { name: "F10", code: KEY_F10 },
    KeyDescriptor { name: "F11", code: KEY_F11 },
    KeyDescriptor { name: "F12", code: KEY_F12 },
    KeyDescriptor { name: "F13", code: key_f(13) },
    KeyDescriptor { name: "F14", code: key_f(14) },
    KeyDescriptor { name: "F15", code: key_f(15) },
    KeyDescriptor { name: "F16", code: key_f(16) },
    KeyDescriptor { name: "F17", code: key_f(17) },
    KeyDescriptor { name: "F18", code: key_f(18) },
    KeyDescriptor { name: "F19", code: key_f(19) },
    KeyDescriptor { name: "F2", code: KEY_F2 },
    KeyDescriptor { name: "F20", code: key_f(20) },
    KeyDescriptor { name: "F21", code: key_f(21) },
    KeyDescriptor { name: "F22", code: key_f(22) },
    KeyDescriptor { name: "F23", code: key_f(23) },
    KeyDescriptor { name: "F24", code: key_f(24) },
    KeyDescriptor { name: "F25", code: key_f(25) },
    KeyDescriptor { name: "F26", code: key_f(26) },
    KeyDescriptor { name: "F27", code: key_f(27) },
    KeyDescriptor { name: "F28", code: key_f(28) },
    KeyDescriptor { name: "F29", code: key_f(29) },
    KeyDescriptor { name: "F3", code: KEY_F3 },
    KeyDescriptor { name: "F30", code: key_f(30) },
    KeyDescriptor { name: "F31", code: key_f(31) },
    KeyDescriptor { name: "F32", code: key_f(32) },
    KeyDescriptor { name: "F33", code: key_f(33) },
    KeyDescriptor { name: "F34", code: key_f(34) },
    KeyDescriptor { name: "F35", code: key_f(35) },
    KeyDescriptor { name: "F4", code: KEY_F4 },
    KeyDescriptor { name: "F5", code: KEY_F5 },
    KeyDescriptor { name: "F6", code: KEY_F6 },
    KeyDescriptor { name: "F7", code: KEY_F7 },
    KeyDescriptor { name: "F8", code: KEY_F8 },
    KeyDescriptor { name: "F9", code: KEY_F9 },
    KeyDescriptor { name: "Home", code: KEY_HOME },
    KeyDescriptor { name: "Insert", code: KEY_INSERT },
    KeyDescriptor { name: "Left", code: KEY_LEFT },
    KeyDescriptor { name: "Media Angle", code: KEY_MEDIA_ANGLE },
    KeyDescriptor { name: "Media Audio Track", code: KEY_MEDIA_AUDIO },
    KeyDescriptor { name: "Media Forward", code: KEY_MEDIA_FORWARD },
    KeyDescriptor { name: "Media Menu", code: KEY_MEDIA_MENU },
    KeyDescriptor { name: "Media Next Frame", code: KEY_MEDIA_FRAME_NEXT },
    KeyDescriptor { name: "Media Next Track", code: KEY_MEDIA_NEXT_TRACK },
    KeyDescriptor { name: "Media Play Pause", code: KEY_MEDIA_PLAY_PAUSE },
    KeyDescriptor { name: "Media Prev Frame", code: KEY_MEDIA_FRAME_PREV },
    KeyDescriptor { name: "Media Prev Track", code: KEY_MEDIA_PREV_TRACK },
    KeyDescriptor { name: "Media Record", code: KEY_MEDIA_RECORD },
    KeyDescriptor { name: "Media Repeat", code: KEY_MEDIA_REPEAT },
    KeyDescriptor { name: "Media Rewind", code: KEY_MEDIA_REWIND },
    KeyDescriptor { name: "Media Select", code: KEY_MEDIA_SELECT },
    KeyDescriptor { name: "Media Shuffle", code: KEY_MEDIA_SHUFFLE },
    KeyDescriptor { name: "Media Stop", code: KEY_MEDIA_STOP },
    KeyDescriptor { name: "Media Subtitle", code: KEY_MEDIA_SUBTITLE },
    KeyDescriptor { name: "Media Time", code: KEY_MEDIA_TIME },
    KeyDescriptor { name: "Media View", code: KEY_MEDIA_VIEW },
    KeyDescriptor { name: "Menu", code: KEY_MENU },
    KeyDescriptor { name: "Mouse Wheel Down", code: KEY_MOUSEWHEELDOWN },
    KeyDescriptor { name: "Mouse Wheel Left", code: KEY_MOUSEWHEELLEFT },
    KeyDescriptor { name: "Mouse Wheel Right", code: KEY_MOUSEWHEELRIGHT },
    KeyDescriptor { name: "Mouse Wheel Up", code: KEY_MOUSEWHEELUP },
    KeyDescriptor { name: "Page Down", code: KEY_PAGEDOWN },
    KeyDescriptor { name: "Page Up", code: KEY_PAGEUP },
    KeyDescriptor { name: "Pause", code: KEY_PAUSE },
    KeyDescriptor { name: "Print", code: KEY_PRINT },
    KeyDescriptor { name: "Right", code: KEY_RIGHT },
    KeyDescriptor { name: "Space", code: b' ' as u32 },
    KeyDescriptor { name: "Tab", code: KEY_TAB },
    KeyDescriptor { name: "Unset", code: KEY_UNSET },
    KeyDescriptor { name: "Up", code: KEY_UP },
    KeyDescriptor { name: "Volume Down", code: KEY_VOLUME_DOWN },
    KeyDescriptor { name: "Volume Mute", code: KEY_VOLUME_MUTE },
    KeyDescriptor { name: "Volume Up", code: KEY_VOLUME_UP },
    KeyDescriptor { name: "Zoom In", code: KEY_ZOOM_IN },
    KeyDescriptor { name: "Zoom Out", code: KEY_ZOOM_OUT },
];

/// Parses a human-readable American English representation of a VLC key code (`vlc_str2keycode`).
///
/// Returns `KEY_UNSET` on failure or when `"Unset"` is passed.
pub fn vlc_str2keycode(mut name: &str) -> u32 {
    let mut mods: u32 = 0;

    loop {
        let Some(len) = name.find(['-', '+']) else {
            break;
        };
        if len == 0 {
            break;
        }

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

    let mut code = match S_KEYS.binary_search_by(|d| d.name.cmp(name)) {
        Ok(idx) => S_KEYS[idx].code,
        Err(_) => match name.chars().next() {
            Some(ch) => ch as u32,
            None => return KEY_UNSET,
        },
    };

    if code != KEY_UNSET {
        code |= mods;
    }
    code
}

/// Formats a VLC key code (including modifiers) as a human-readable string (`vlc_keycode2str`).
///
/// When `locale` is `false`, produces the canonical C string suitable for `vlcrc`.
/// Returns `None` if the non-modifier key code is neither a known named key nor a valid Unicode scalar.
pub fn vlc_keycode2str(code: u32, locale: bool) -> Option<String> {
    vlc_keycode2str_with(code, |_locale_flag, s| s, locale)
}

/// Formats a VLC key code using a caller-supplied translation callback.
pub fn vlc_keycode2str_with<'a, F>(code: u32, tr: F, locale: bool) -> Option<String>
where
    F: Fn(bool, &'a str) -> &'a str,
{
    let key = code & !KEY_MODIFIER;
    let mut utf8_buf = [0u8; 4];
    let key_name: String = if let Some(desc) = S_KEYS.iter().find(|d| d.code == key) {
        tr(locale, desc.name).to_owned()
    } else {
        let ch = char::from_u32(key)?;
        ch.encode_utf8(&mut utf8_buf).to_owned()
    };

    let mut out = String::new();
    if (code & KEY_MODIFIER_CTRL) != 0 {
        out.push_str(tr(locale, "Ctrl+"));
    }
    if (code & KEY_MODIFIER_ALT) != 0 {
        out.push_str(tr(locale, "Alt+"));
    }
    if (code & KEY_MODIFIER_SHIFT) != 0 {
        out.push_str(tr(locale, "Shift+"));
    }
    if (code & KEY_MODIFIER_META) != 0 {
        out.push_str(tr(locale, "Meta+"));
    }
    if (code & KEY_MODIFIER_COMMAND) != 0 {
        out.push_str(tr(locale, "Command+"));
    }
    out.push_str(&key_name);
    Some(out)
}

/// Action identifier enum matching upstream `vlc_action_id_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(i64)]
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

/// Entry mapping an action config suffix to its `VlcActionId` (`struct name2action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct NameToAction {
    pub name: &'static str,
    pub id: VlcActionId,
}

/// Action-name table sorted strictly in ASCII order (`s_names2actions[]`).
pub const S_NAMES2ACTIONS: &[NameToAction] = &[
    NameToAction { name: "aspect-ratio", id: VlcActionId::AspectRatio },
    NameToAction { name: "audio-track", id: VlcActionId::AudioTrack },
    NameToAction { name: "audiodelay-down", id: VlcActionId::AudiodelayDown },
    NameToAction { name: "audiodelay-up", id: VlcActionId::AudiodelayUp },
    NameToAction { name: "audiodevice-cycle", id: VlcActionId::AudiodeviceCycle },
    NameToAction { name: "chapter-next", id: VlcActionId::ChapterNext },
    NameToAction { name: "chapter-prev", id: VlcActionId::ChapterPrev },
    NameToAction { name: "clear-playlist", id: VlcActionId::PlayClear },
    NameToAction { name: "crop", id: VlcActionId::Crop },
    NameToAction { name: "crop-bottom", id: VlcActionId::CropBottom },
    NameToAction { name: "crop-left", id: VlcActionId::CropLeft },
    NameToAction { name: "crop-right", id: VlcActionId::CropRight },
    NameToAction { name: "crop-top", id: VlcActionId::CropTop },
    NameToAction { name: "decr-scalefactor", id: VlcActionId::ScaleDown },
    NameToAction { name: "deinterlace", id: VlcActionId::Deinterlace },
    NameToAction { name: "deinterlace-mode", id: VlcActionId::DeinterlaceMode },
    NameToAction { name: "disc-menu", id: VlcActionId::DiscMenu },
    NameToAction { name: "faster", id: VlcActionId::RateFaster },
    NameToAction { name: "frame-next", id: VlcActionId::FrameNext },
    NameToAction { name: "frame-previous", id: VlcActionId::FramePrevious },
    NameToAction { name: "incr-scalefactor", id: VlcActionId::ScaleUp },
    NameToAction { name: "intf-boss", id: VlcActionId::IntfBoss },
    NameToAction { name: "intf-popup-menu", id: VlcActionId::IntfPopupMenu },
    NameToAction { name: "intf-show", id: VlcActionId::IntfToggleFsc },
    NameToAction { name: "jump+extrashort", id: VlcActionId::JumpForwardExtrashort },
    NameToAction { name: "jump+long", id: VlcActionId::JumpForwardLong },
    NameToAction { name: "jump+medium", id: VlcActionId::JumpForwardMedium },
    NameToAction { name: "jump+short", id: VlcActionId::JumpForwardShort },
    NameToAction { name: "jump-extrashort", id: VlcActionId::JumpBackwardExtrashort },
    NameToAction { name: "jump-long", id: VlcActionId::JumpBackwardLong },
    NameToAction { name: "jump-medium", id: VlcActionId::JumpBackwardMedium },
    NameToAction { name: "jump-short", id: VlcActionId::JumpBackwardShort },
    NameToAction { name: "leave-fullscreen", id: VlcActionId::LeaveFullscreen },
    NameToAction { name: "loop", id: VlcActionId::Loop },
    NameToAction { name: "nav-activate", id: VlcActionId::NavActivate },
    NameToAction { name: "nav-down", id: VlcActionId::NavDown },
    NameToAction { name: "nav-left", id: VlcActionId::NavLeft },
    NameToAction { name: "nav-right", id: VlcActionId::NavRight },
    NameToAction { name: "nav-up", id: VlcActionId::NavUp },
    NameToAction { name: "next", id: VlcActionId::Next },
    NameToAction { name: "pause", id: VlcActionId::Pause },
    NameToAction { name: "play", id: VlcActionId::Play },
    NameToAction { name: "play-bookmark1", id: VlcActionId::PlayBookmark1 },
    NameToAction { name: "play-bookmark10", id: VlcActionId::PlayBookmark10 },
    NameToAction { name: "play-bookmark2", id: VlcActionId::PlayBookmark2 },
    NameToAction { name: "play-bookmark3", id: VlcActionId::PlayBookmark3 },
    NameToAction { name: "play-bookmark4", id: VlcActionId::PlayBookmark4 },
    NameToAction { name: "play-bookmark5", id: VlcActionId::PlayBookmark5 },
    NameToAction { name: "play-bookmark6", id: VlcActionId::PlayBookmark6 },
    NameToAction { name: "play-bookmark7", id: VlcActionId::PlayBookmark7 },
    NameToAction { name: "play-bookmark8", id: VlcActionId::PlayBookmark8 },
    NameToAction { name: "play-bookmark9", id: VlcActionId::PlayBookmark9 },
    NameToAction { name: "play-pause", id: VlcActionId::PlayPause },
    NameToAction { name: "position", id: VlcActionId::Position },
    NameToAction { name: "prev", id: VlcActionId::Prev },
    NameToAction { name: "program-sid-next", id: VlcActionId::ProgramSidNext },
    NameToAction { name: "program-sid-prev", id: VlcActionId::ProgramSidPrev },
    NameToAction { name: "projection-toggle", id: VlcActionId::ProjectionToggle },
    NameToAction { name: "quit", id: VlcActionId::Quit },
    NameToAction { name: "random", id: VlcActionId::Random },
    NameToAction { name: "rate-faster-fine", id: VlcActionId::RateFasterFine },
    NameToAction { name: "rate-normal", id: VlcActionId::RateNormal },
    NameToAction { name: "rate-slower-fine", id: VlcActionId::RateSlowerFine },
    NameToAction { name: "record", id: VlcActionId::Record },
    NameToAction { name: "set-bookmark1", id: VlcActionId::SetBookmark1 },
    NameToAction { name: "set-bookmark10", id: VlcActionId::SetBookmark10 },
    NameToAction { name: "set-bookmark2", id: VlcActionId::SetBookmark2 },
    NameToAction { name: "set-bookmark3", id: VlcActionId::SetBookmark3 },
    NameToAction { name: "set-bookmark4", id: VlcActionId::SetBookmark4 },
    NameToAction { name: "set-bookmark5", id: VlcActionId::SetBookmark5 },
    NameToAction { name: "set-bookmark6", id: VlcActionId::SetBookmark6 },
    NameToAction { name: "set-bookmark7", id: VlcActionId::SetBookmark7 },
    NameToAction { name: "set-bookmark8", id: VlcActionId::SetBookmark8 },
    NameToAction { name: "set-bookmark9", id: VlcActionId::SetBookmark9 },
    NameToAction { name: "slower", id: VlcActionId::RateSlower },
    NameToAction { name: "snapshot", id: VlcActionId::Snapshot },
    NameToAction { name: "stop", id: VlcActionId::Stop },
    NameToAction { name: "subdelay-down", id: VlcActionId::SubdelayDown },
    NameToAction { name: "subdelay-up", id: VlcActionId::SubdelayUp },
    NameToAction { name: "subpos-down", id: VlcActionId::SubposDown },
    NameToAction { name: "subpos-up", id: VlcActionId::SubposUp },
    NameToAction { name: "subsync-apply", id: VlcActionId::SubsyncApply },
    NameToAction { name: "subsync-markaudio", id: VlcActionId::SubsyncMarkaudio },
    NameToAction { name: "subsync-marksub", id: VlcActionId::SubsyncMarksub },
    NameToAction { name: "subsync-reset", id: VlcActionId::SubsyncReset },
    NameToAction { name: "subtitle-control-secondary", id: VlcActionId::SubtitleControlSecondary },
    NameToAction { name: "subtitle-revtrack", id: VlcActionId::SubtitleReverseTrack },
    NameToAction { name: "subtitle-text-scale-down", id: VlcActionId::SubtitleTextScaleDown },
    NameToAction { name: "subtitle-text-scale-normal", id: VlcActionId::SubtitleTextScaleNormal },
    NameToAction { name: "subtitle-text-scale-up", id: VlcActionId::SubtitleTextScaleUp },
    NameToAction { name: "subtitle-toggle", id: VlcActionId::SubtitleToggle },
    NameToAction { name: "subtitle-track", id: VlcActionId::SubtitleTrack },
    NameToAction { name: "title-next", id: VlcActionId::TitleNext },
    NameToAction { name: "title-prev", id: VlcActionId::TitlePrev },
    NameToAction { name: "toggle-autoscale", id: VlcActionId::ToggleAutoscale },
    NameToAction { name: "toggle-fullscreen", id: VlcActionId::ToggleFullscreen },
    NameToAction { name: "uncrop-bottom", id: VlcActionId::UncropBottom },
    NameToAction { name: "uncrop-left", id: VlcActionId::UncropLeft },
    NameToAction { name: "uncrop-right", id: VlcActionId::UncropRight },
    NameToAction { name: "uncrop-top", id: VlcActionId::UncropTop },
    NameToAction { name: "unzoom", id: VlcActionId::Unzoom },
    NameToAction { name: "viewpoint-fov-in", id: VlcActionId::ViewpointFovIn },
    NameToAction { name: "viewpoint-fov-out", id: VlcActionId::ViewpointFovOut },
    NameToAction { name: "viewpoint-roll-anticlock", id: VlcActionId::ViewpointRollAnticlock },
    NameToAction { name: "viewpoint-roll-clock", id: VlcActionId::ViewpointRollClock },
    NameToAction { name: "vol-down", id: VlcActionId::VolDown },
    NameToAction { name: "vol-mute", id: VlcActionId::VolMute },
    NameToAction { name: "vol-up", id: VlcActionId::VolUp },
    NameToAction { name: "wallpaper", id: VlcActionId::Wallpaper },
    NameToAction { name: "zoom", id: VlcActionId::Zoom },
    NameToAction { name: "zoom-double", id: VlcActionId::ZoomDouble },
    NameToAction { name: "zoom-half", id: VlcActionId::ZoomHalf },
    NameToAction { name: "zoom-original", id: VlcActionId::ZoomOriginal },
    NameToAction { name: "zoom-quarter", id: VlcActionId::ZoomQuarter },
];

/// Gets the action ID from a configuration variable name (`"key-<action>"`),
/// returning `VlcActionId::None` on invalid prefix or unknown action (`vlc_actions_get_id`).
pub fn vlc_actions_get_id(name: &str) -> VlcActionId {
    let Some(suffix) = name.strip_prefix("key-") else {
        return VlcActionId::None;
    };
    match S_NAMES2ACTIONS.binary_search_by(|act| act.name.cmp(suffix)) {
        Ok(idx) => S_NAMES2ACTIONS[idx].id,
        Err(_) => VlcActionId::None,
    }
}

/// Error returned when inserting into a `VlcKeyMap`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MappingError {
    /// Key code is already bound (`EEXIST`).
    AlreadyExists,
}

impl fmt::Display for MappingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyExists => write!(f, "key code already bound to an action"),
        }
    }
}

impl std::error::Error for MappingError {}

/// Ordered key-to-action map mirroring upstream binary tree (`tsearch`/`tfind` of `struct mapping`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcKeyMap {
    entries: BTreeMap<u32, VlcActionId>,
}

impl VlcKeyMap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a key-to-action mapping without overwriting an existing binding (`add_mapping`).
    pub fn add_mapping(&mut self, keycode: u32, action: VlcActionId) -> Result<(), MappingError> {
        use std::collections::btree_map::Entry;
        match self.entries.entry(keycode) {
            Entry::Vacant(v) => {
                v.insert(action);
                Ok(())
            }
            Entry::Occupied(_) => Err(MappingError::AlreadyExists),
        }
    }

    /// Looks up the action bound to `keycode` (`tfind` / `vlc_key_to_action`).
    pub fn find(&self, keycode: u32) -> Option<VlcActionId> {
        self.entries.get(&keycode).copied()
    }

    /// Adds mouse wheel bindings for the given wheel mode (`add_wheel_mapping`).
    pub fn add_wheel_mapping(&mut self, kmore: u32, kless: u32, mode: i64) {
        let (amore, aless) = match mode {
            0 => (VlcActionId::ComboVolFovUp, VlcActionId::ComboVolFovDown),
            2 => (VlcActionId::JumpForwardExtrashort, VlcActionId::JumpBackwardExtrashort),
            3 => (VlcActionId::JumpBackwardExtrashort, VlcActionId::JumpForwardExtrashort),
            _ => (VlcActionId::None, VlcActionId::None),
        };
        if amore != VlcActionId::None {
            let _ = self.add_mapping(kmore, amore);
        }
        if aless != VlcActionId::None {
            let _ = self.add_mapping(kless, aless);
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Configuration & variable interface mirroring `vlc_object_t` calls used by `actions.c`.
pub trait ActionConfigProvider {
    fn inherit_string(&self, name: &str) -> Option<String>;
    fn inherit_integer(&self, name: &str) -> i64;
    fn create_integer(&mut self, _name: &str) {}
    fn set_integer(&mut self, _name: &str, _val: i64) -> VlcResult<()> {
        Ok(())
    }
    fn warn(&mut self, _message: &str) {}
}

/// Simple in-memory VLC variable/configuration store implementing `ActionConfigProvider`.
#[derive(Debug, Clone, Default)]
pub struct ActionVarStore {
    pub vars: HashMap<String, VlcValue>,
    pub warnings: Vec<String>,
}

impl ActionVarStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_config_str(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.vars.insert(name.into(), VlcValue::String(value.into()));
    }

    pub fn set_config_int(&mut self, name: impl Into<String>, value: i64) {
        self.vars.insert(name.into(), VlcValue::Int(value));
    }

    pub fn get_integer(&self, name: &str) -> Option<i64> {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => Some(*v),
            _ => None,
        }
    }
}

impl ActionConfigProvider for ActionVarStore {
    fn inherit_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    fn inherit_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }

    fn create_integer(&mut self, name: &str) {
        self.vars.entry(name.to_string()).or_insert(VlcValue::Int(0));
    }

    fn set_integer(&mut self, name: &str, val: i64) -> VlcResult<()> {
        self.vars.insert(name.to_string(), VlcValue::Int(val));
        Ok(())
    }

    fn warn(&mut self, message: &str) {
        self.warnings.push(message.to_string());
    }
}

fn init_action(
    cfg: &mut dyn ActionConfigProvider,
    map: &mut VlcKeyMap,
    confname: &str,
    action: VlcActionId,
) {
    let Some(keys) = cfg.inherit_string(confname) else {
        return;
    };

    for key in keys.split('\t').filter(|s| !s.is_empty()) {
        let code = vlc_str2keycode(key);
        if code == KEY_UNSET {
            cfg.warn(&format!("Key \"{key}\" unrecognized"));
            continue;
        }
        if map.add_mapping(code, action).is_err() {
            cfg.warn(&format!("Key \"{key}\" bound to multiple actions"));
        }
    }
}

/// Runtime hotkey/action mapping state (`struct vlc_actions_t`).
#[derive(Debug, Clone)]
pub struct VlcActions {
    pub map: VlcKeyMap,
    pub global_map: VlcKeyMap,
    pub key_names: Vec<&'static str>,
}

impl VlcActions {
    /// Initializes key maps from configuration (`libvlc_InternalActionsInit`).
    pub fn init(cfg: &mut dyn ActionConfigProvider) -> VlcResult<Self> {
        cfg.create_integer("key-pressed");
        cfg.create_integer("global-key-pressed");
        cfg.create_integer("key-action");

        let mut map = VlcKeyMap::new();
        let mut global_map = VlcKeyMap::new();
        let mut key_names = Vec::with_capacity(S_NAMES2ACTIONS.len());

        for (i, entry) in S_NAMES2ACTIONS.iter().enumerate() {
            debug_assert!(
                i == 0 || S_NAMES2ACTIONS[i - 1].name < entry.name,
                "key-{} and key-{} are not ordered properly",
                S_NAMES2ACTIONS[i - 1].name,
                entry.name
            );
            key_names.push(entry.name);

            let truncated: String = entry.name.chars().take(MAX_ACTION).collect();
            let global_conf = format!("global-key-{truncated}");
            let local_conf = &global_conf[7..];
            init_action(cfg, &mut map, local_conf, entry.id);
            init_action(cfg, &mut global_map, &global_conf, entry.id);
        }

        let x_mode = cfg.inherit_integer("hotkeys-x-wheel-mode");
        let y_mode = cfg.inherit_integer("hotkeys-y-wheel-mode");
        map.add_wheel_mapping(KEY_MOUSEWHEELRIGHT, KEY_MOUSEWHEELLEFT, x_mode);
        map.add_wheel_mapping(KEY_MOUSEWHEELUP, KEY_MOUSEWHEELDOWN, y_mode);

        Ok(Self {
            map,
            global_map,
            key_names,
        })
    }

    /// Processes a local `"key-pressed"` event, updating `"key-action"` when bound (`vlc_key_to_action`).
    pub fn on_key_pressed(
        &self,
        cfg: &mut dyn ActionConfigProvider,
        keycode: u32,
    ) -> VlcResult<Option<VlcActionId>> {
        if let Some(action) = self.map.find(keycode) {
            cfg.set_integer("key-action", action as i64)?;
            Ok(Some(action))
        } else {
            Ok(None)
        }
    }

    /// Processes a `"global-key-pressed"` event, updating `"key-action"` when bound (`vlc_key_to_action`).
    pub fn on_global_key_pressed(
        &self,
        cfg: &mut dyn ActionConfigProvider,
        keycode: u32,
    ) -> VlcResult<Option<VlcActionId>> {
        if let Some(action) = self.global_map.find(keycode) {
            cfg.set_integer("key-action", action as i64)?;
            Ok(Some(action))
        } else {
            Ok(None)
        }
    }

    /// Returns the list of all canonical action key names (`vlc_actions_get_key_names`).
    pub fn key_names(&self) -> &[&'static str] {
        &self.key_names
    }
}

/// Looks up configured keycodes for an action key name (`vlc_actions_get_keycodes`).
pub fn vlc_actions_get_keycodes(
    cfg: &dyn ActionConfigProvider,
    key_name: &str,
    global: bool,
) -> Vec<u32> {
    debug_assert!(key_name.len() <= MAX_ACTION);
    let varname = if global {
        format!("global-key-{key_name}")
    } else {
        format!("key-{key_name}")
    };
    let Some(keys) = cfg.inherit_string(&varname) else {
        return Vec::new();
    };
    keys.split('\t')
        .filter(|s| !s.is_empty())
        .map(vlc_str2keycode)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keycode_roundtrip_and_modifiers() {
        let code = vlc_str2keycode("Ctrl+Alt+Shift+Space");
        assert_eq!(
            code,
            KEY_MODIFIER_CTRL | KEY_MODIFIER_ALT | KEY_MODIFIER_SHIFT | (b' ' as u32)
        );
        assert_eq!(
            vlc_keycode2str(code, false).as_deref(),
            Some("Ctrl+Alt+Shift+Space")
        );

        let plus = vlc_str2keycode("Ctrl++");
        assert_eq!(plus, KEY_MODIFIER_CTRL | (b'+' as u32));
        assert_eq!(vlc_keycode2str(plus, false).as_deref(), Some("Ctrl++"));

        let f13 = vlc_str2keycode("Meta+Command+F13");
        assert_eq!(
            f13,
            KEY_MODIFIER_META | KEY_MODIFIER_COMMAND | key_f(13)
        );
        assert_eq!(
            vlc_keycode2str(f13, false).as_deref(),
            Some("Meta+Command+F13")
        );

        assert_eq!(vlc_str2keycode("Unset"), KEY_UNSET);
        assert_eq!(vlc_str2keycode("Ctrl+Unset"), KEY_UNSET);
        assert_eq!(vlc_str2keycode(""), KEY_UNSET);
    }

    #[test]
    fn tables_are_sorted_and_lookup_works() {
        for pair in S_KEYS.windows(2) {
            assert!(
                pair[0].name < pair[1].name,
                "S_KEYS out of ASCII order: {:?} >= {:?}",
                pair[0].name,
                pair[1].name
            );
        }
        for pair in S_NAMES2ACTIONS.windows(2) {
            assert!(
                pair[0].name < pair[1].name,
                "S_NAMES2ACTIONS out of ASCII order: {:?} >= {:?}",
                pair[0].name,
                pair[1].name
            );
            assert!(pair[0].name.len() < MAX_ACTION);
        }
        assert!(S_NAMES2ACTIONS.last().unwrap().name.len() < MAX_ACTION);

        assert_eq!(vlc_actions_get_id("key-play-pause"), VlcActionId::PlayPause);
        assert_eq!(vlc_actions_get_id("key-jump+short"), VlcActionId::JumpForwardShort);
        assert_eq!(vlc_actions_get_id("play-pause"), VlcActionId::None);
        assert_eq!(vlc_actions_get_id("key-nonexistent"), VlcActionId::None);
    }

    #[test]
    fn init_dispatch_and_wheel_mappings() {
        let mut store = ActionVarStore::new();
        store.set_config_str("key-play-pause", "Space\tMedia Play Pause");
        store.set_config_str("key-stop", "Space\tUnset");
        store.set_config_str("global-key-quit", "Ctrl+q");
        store.set_config_int("hotkeys-y-wheel-mode", 0);
        store.set_config_int("hotkeys-x-wheel-mode", 2);

        let actions = VlcActions::init(&mut store).expect("init should succeed");
        assert_eq!(actions.key_names().len(), S_NAMES2ACTIONS.len());
        assert_eq!(store.warnings.len(), 2);

        // Space stays bound to PlayPause (first wins, EEXIST on Stop).
        let act = actions.on_key_pressed(&mut store, b' ' as u32).unwrap();
        assert_eq!(act, Some(VlcActionId::PlayPause));
        assert_eq!(
            store.get_integer("key-action"),
            Some(VlcActionId::PlayPause as i64)
        );

        // Wheel mappings
        assert_eq!(
            actions.map.find(KEY_MOUSEWHEELUP),
            Some(VlcActionId::ComboVolFovUp)
        );
        assert_eq!(
            actions.map.find(KEY_MOUSEWHEELLEFT),
            Some(VlcActionId::JumpBackwardExtrashort)
        );

        // Global binding and keycode list helper
        let g = actions
            .on_global_key_pressed(&mut store, KEY_MODIFIER_CTRL | (b'q' as u32))
            .unwrap();
        assert_eq!(g, Some(VlcActionId::Quit));
        assert_eq!(
            vlc_actions_get_keycodes(&store, "play-pause", false),
            vec![b' ' as u32, KEY_MEDIA_PLAY_PAUSE]
        );
        assert_eq!(
            vlc_actions_get_keycodes(&store, "quit", true),
            vec![KEY_MODIFIER_CTRL | (b'q' as u32)]
        );
    }

    #[test]
    fn unicode_keycode_formatting() {
        let code = KEY_MODIFIER_ALT | ('é' as u32);
        assert_eq!(vlc_str2keycode("Alt+é"), code);
        assert_eq!(vlc_keycode2str(code, false).as_deref(), Some("Alt+é"));
        // Surrogate code point is rejected
        assert_eq!(vlc_keycode2str(0xD800, false), None);
    }
}
