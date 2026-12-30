//! Pure-Rust port of `videolan/vlc` `modules/control/lirc.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/control/lirc.c` (~216 LOC)
//! - Copyright (C) 2003-2005 the VideoLAN team
//! - Author: Sigmund Augdal Helberg <dnumgis@videolan.org>
//! - License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`)
//!
//! Implements VLC's infrared remote control (LIRC) interface module in pure
//! safe Rust:
//! - Module descriptor constants (`"Infrared"`, `"interface"`, `"lirc-file"`)
//! - LIRC `lircrc` configuration parser and `lirc_code2char` matching state
//!   machine (`prog`, `remote`, `button`, `config` cycling, `repeat`/`delay`,
//!   `mode`, and `flags`)
//! - `lircd` wire-protocol code line parser (`lirc_nextcode`)
//! - Action ID resolution (`vlc_actions_get_id`) for `"key-*"` hotkeys
//! - `Open`, `Close`, `Run`, and `Process` lifecycle dispatching `"key-action"`
//!   variables to the VLC instance.

use std::collections::VecDeque;
use std::fs;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

/// Upstream VLC module license identifier (`VLC_LICENSE_GPL_2_PLUS`).
pub const VLC_MODULE_LICENSE: &str = "GPL-2.0-or-later";

/// Internal module name.
pub const MODULE_NAME: &str = "lirc";
/// Short display name (`set_shortname(N_("Infrared"))`).
pub const MODULE_SHORTNAME: &str = "Infrared";
/// Module subcategory (`SUBCAT_INTERFACE_CONTROL`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INTERFACE_CONTROL";
/// Module description (`set_description(N_("Infrared remote control interface"))`).
pub const MODULE_DESCRIPTION: &str = "Infrared remote control interface";
/// Module capability (`set_capability("interface", 0)`).
pub const MODULE_CAPABILITY: &str = "interface";
/// Module capability priority score.
pub const MODULE_SCORE: i32 = 0;

/// Config option name (`add_string("lirc-file", NULL, ...)`).
pub const LIRC_OPTION_FILE: &str = "lirc-file";
/// Option short help text (`LIRC_TEXT`).
pub const LIRC_TEXT: &str = "Change the lirc configuration file";
/// Option long help text (`LIRC_LONGTEXT`).
pub const LIRC_LONGTEXT: &str =
    "Tell lirc to read this configuration file. By default it searches in the users home directory.";

/// Program identifier passed to `lirc_init("vlc", 1)`.
pub const LIRC_PROG_NAME: &str = "vlc";
/// Worker thread name passed to `vlc_thread_set_name("vlc-lirc")`.
pub const LIRC_THREAD_NAME: &str = "vlc-lirc";
/// Instance integer variable updated on hotkey match (`var_SetInteger(..., "key-action", ...)`).
pub const LIRC_KEY_ACTION_VAR: &str = "key-action";
/// Required prefix for LIRC hotkey action strings (`!strncmp("key-", c, 4)`).
pub const LIRC_KEY_PREFIX: &str = "key-";

/// Diagnostic message logged when a LIRC config string lacks `"key-"` prefix.
pub const INVALID_KEYCOMBO_MSG: &str = "this doesn't appear to be a valid keycombo lirc sent us. Please look at the doc/lirc/example.lirc file in VLC";

/// Static module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LircModuleDescriptor {
    pub name: &'static str,
    pub shortname: &'static str,
    pub subcategory: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub license: &'static str,
    pub option_lirc_file: &'static str,
    pub option_lirc_file_text: &'static str,
    pub option_lirc_file_longtext: &'static str,
}

/// Canonical descriptor for the `lirc` module.
pub const MODULE_DESCRIPTOR: LircModuleDescriptor = LircModuleDescriptor {
    name: MODULE_NAME,
    shortname: MODULE_SHORTNAME,
    subcategory: MODULE_SUBCATEGORY,
    description: MODULE_DESCRIPTION,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
    license: VLC_MODULE_LICENSE,
    option_lirc_file: LIRC_OPTION_FILE,
    option_lirc_file_text: LIRC_TEXT,
    option_lirc_file_longtext: LIRC_LONGTEXT,
};

/// Action identifiers mirroring `enum vlc_action_id` in `include/vlc_actions.h`.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcActionId {
    #[default]
    None = 0,
    Quit = 1,
    IntfToggleFsc = 2,
    IntfHide = 3,
    IntfBoss = 4,
    IntfPopupMenu = 5,
    PlayClear = 6,
    Prev = 7,
    Next = 8,
    Loop = 9,
    Random = 10,
    SetBookmark1 = 11,
    SetBookmark2 = 12,
    SetBookmark3 = 13,
    SetBookmark4 = 14,
    SetBookmark5 = 15,
    SetBookmark6 = 16,
    SetBookmark7 = 17,
    SetBookmark8 = 18,
    SetBookmark9 = 19,
    SetBookmark10 = 20,
    PlayBookmark1 = 21,
    PlayBookmark2 = 22,
    PlayBookmark3 = 23,
    PlayBookmark4 = 24,
    PlayBookmark5 = 25,
    PlayBookmark6 = 26,
    PlayBookmark7 = 27,
    PlayBookmark8 = 28,
    PlayBookmark9 = 29,
    PlayBookmark10 = 30,
    PlayPause = 31,
    Play = 32,
    Pause = 33,
    Stop = 34,
    FrameNext = 35,
    FramePrevious = 36,
    JumpBackwardExtrashort = 37,
    JumpForwardExtrashort = 38,
    JumpBackwardShort = 39,
    JumpForwardShort = 40,
    JumpBackwardMedium = 41,
    JumpForwardMedium = 42,
    JumpBackwardLong = 43,
    JumpForwardLong = 44,
    Position = 45,
    ProgramSidPrev = 46,
    ProgramSidNext = 47,
    TitlePrev = 48,
    TitleNext = 49,
    ChapterPrev = 50,
    ChapterNext = 51,
    DiscMenu = 52,
    AudioTrack = 53,
    SubtitleReverseTrack = 54,
    SubtitleTrack = 55,
    AudiodelayDown = 56,
    AudiodelayUp = 57,
    SubdelayDown = 58,
    SubdelayUp = 59,
    SubtitleToggle = 60,
    SubtitleControlSecondary = 61,
    SubsyncMarkaudio = 62,
    SubsyncMarksub = 63,
    SubsyncApply = 64,
    SubsyncReset = 65,
    SubposDown = 66,
    SubposUp = 67,
    SubtitleTextScaleNormal = 68,
    SubtitleTextScaleDown = 69,
    SubtitleTextScaleUp = 70,
    RateNormal = 71,
    RateSlower = 72,
    RateFaster = 73,
    RateSlowerFine = 74,
    RateFasterFine = 75,
    NavActivate = 76,
    NavUp = 77,
    NavDown = 78,
    NavLeft = 79,
    NavRight = 80,
    Record = 81,
    ViewpointFovIn = 82,
    ViewpointFovOut = 83,
    ViewpointRollClock = 84,
    ViewpointRollAnticlock = 85,
    VolDown = 86,
    VolUp = 87,
    VolMute = 88,
    AudiodeviceCycle = 89,
    ToggleFullscreen = 90,
    LeaveFullscreen = 91,
    Snapshot = 92,
    Wallpaper = 93,
    AspectRatio = 94,
    Crop = 95,
    CropTop = 96,
    UncropTop = 97,
    CropLeft = 98,
    UncropLeft = 99,
    CropBottom = 100,
    UncropBottom = 101,
    CropRight = 102,
    UncropRight = 103,
    Deinterlace = 104,
    DeinterlaceMode = 105,
    ToggleAutoscale = 106,
    ScaleUp = 107,
    ScaleDown = 108,
    Zoom = 109,
    Unzoom = 110,
    ZoomQuarter = 111,
    ZoomHalf = 112,
    ZoomOriginal = 113,
    ZoomDouble = 114,
    ComboVolFovDown = 115,
    ComboVolFovUp = 116,
    ProjectionToggle = 117,
}

/// Sorted ASCII mapping table matching `s_names2actions` in `src/misc/actions.c`.
const NAMES_TO_ACTIONS: &[(&str, VlcActionId)] = &[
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

/// Resolves a `"key-*"` action name to its [`VlcActionId`], mirroring
/// `vlc_actions_get_id(const char *name)`.
pub fn vlc_actions_get_id(name: &str) -> VlcActionId {
    let Some(suffix) = name.strip_prefix(LIRC_KEY_PREFIX) else {
        return VlcActionId::None;
    };
    match NAMES_TO_ACTIONS.binary_search_by(|(key, _)| (*key).cmp(suffix)) {
        Ok(idx) => NAMES_TO_ACTIONS[idx].1,
        Err(_) => VlcActionId::None,
    }
}

/// Parsed `lircd` event line returned by `lirc_nextcode`.
///
/// Format: `<hex_scancode> <hex_repeat_count> <button_name> <remote_name>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LircCode {
    pub raw: String,
    pub scancode: u64,
    pub repeat: u32,
    pub button: String,
    pub remote: String,
}

impl LircCode {
    /// Parses a single `lircd` wire line.
    pub fn parse(line: &str) -> VlcResult<Self> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty lirc code line".to_owned()));
        }
        let mut parts = trimmed.split_whitespace();
        let scancode_str = parts
            .next()
            .ok_or_else(|| VlcError::InvalidArg("missing scancode".to_owned()))?;
        let repeat_str = parts
            .next()
            .ok_or_else(|| VlcError::InvalidArg("missing repeat count".to_owned()))?;
        let button = parts
            .next()
            .ok_or_else(|| VlcError::InvalidArg("missing button name".to_owned()))?
            .to_owned();
        let remote = parts
            .next()
            .ok_or_else(|| VlcError::InvalidArg("missing remote name".to_owned()))?
            .to_owned();

        let scancode = u64::from_str_radix(scancode_str.trim_start_matches("0x"), 16)
            .map_err(|e| VlcError::InvalidArg(format!("invalid lirc scancode '{scancode_str}': {e}")))?;
        let repeat = u32::from_str_radix(repeat_str.trim_start_matches("0x"), 16)
            .map_err(|e| VlcError::InvalidArg(format!("invalid lirc repeat '{repeat_str}': {e}")))?;

        Ok(Self {
            raw: trimmed.to_owned(),
            scancode,
            repeat,
            button,
            remote,
        })
    }
}

/// Flags supported inside a `.lircrc` `flags = ...` directive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LircFlags {
    pub once: bool,
    pub quit: bool,
    pub mode: bool,
    pub startup_mode: bool,
    pub toggle_reset: bool,
    pub ecno: bool,
}

impl LircFlags {
    fn parse_into(&mut self, value: &str) -> VlcResult<()> {
        for token in value.split(['|', ',', ' ', '\t']) {
            let t = token.trim();
            if t.is_empty() {
                continue;
            }
            match t.to_ascii_lowercase().as_str() {
                "once" => self.once = true,
                "quit" => self.quit = true,
                "mode" => self.mode = true,
                "startup_mode" => self.startup_mode = true,
                "toggle_reset" => self.toggle_reset = true,
                "ecno" => self.ecno = true,
                other => {
                    return Err(VlcError::InvalidArg(format!(
                        "unknown lircrc flag '{other}'"
                    )));
                }
            }
        }
        Ok(())
    }
}

/// Single `begin ... end` mapping entry in a `lircrc` configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LircConfigEntry {
    pub prog: Option<String>,
    pub remote: Option<String>,
    pub buttons: Vec<String>,
    pub configs: Vec<String>,
    pub repeat: u32,
    pub delay: u32,
    pub active_in_mode: Option<String>,
    pub target_mode: Option<String>,
    pub flags: LircFlags,
    config_index: usize,
    button_index: usize,
    once_fired: bool,
}

impl LircConfigEntry {
    fn new(active_in_mode: Option<String>) -> Self {
        Self {
            prog: None,
            remote: None,
            buttons: Vec::new(),
            configs: Vec::new(),
            repeat: 0,
            delay: 0,
            active_in_mode,
            target_mode: None,
            flags: LircFlags::default(),
            config_index: 0,
            button_index: 0,
            once_fired: false,
        }
    }

    fn matches_prog(&self, prog_name: &str) -> bool {
        match self.prog.as_deref() {
            None | Some("*") => true,
            Some(p) => p == prog_name,
        }
    }

    fn matches_remote(&self, remote: &str) -> bool {
        match self.remote.as_deref() {
            None | Some("*") => true,
            Some(r) => r == remote,
        }
    }

    fn matches_mode(&self, current_mode: Option<&str>) -> bool {
        match (&self.active_in_mode, current_mode) {
            (None, _) => true,
            (Some(req), Some(cur)) => req == cur,
            (Some(_), None) => false,
        }
    }

    fn matches_repeat(&self, code_repeat: u32) -> bool {
        if code_repeat == 0 {
            return true;
        }
        if self.repeat == 0 {
            return false;
        }
        if code_repeat <= self.delay {
            return false;
        }
        (code_repeat - self.delay - 1) % self.repeat == 0
    }

    fn next_config(&mut self) -> Option<String> {
        if self.configs.is_empty() {
            return None;
        }
        let idx = self.config_index % self.configs.len();
        let value = self.configs[idx].clone();
        if !self.flags.toggle_reset {
            self.config_index = (idx + 1) % self.configs.len();
        }
        Some(value)
    }
}

/// Pure-Rust representation of `struct lirc_config` (`lirc_readconfig` / `lirc_code2char`).
#[derive(Debug, Clone, Default)]
pub struct LircConfig {
    prog_name: String,
    entries: Vec<LircConfigEntry>,
    current_mode: Option<String>,
    cursor_index: usize,
    active_raw_code: Option<String>,
    stopped_by_quit: bool,
}

impl LircConfig {
    /// Creates an empty configuration for `prog_name` (typically `"vlc"`).
    pub fn new(prog_name: impl Into<String>) -> Self {
        Self {
            prog_name: prog_name.into(),
            entries: Vec::new(),
            current_mode: None,
            cursor_index: 0,
            active_raw_code: None,
            stopped_by_quit: false,
        }
    }

    /// Parses `lircrc` configuration text (mirroring `lirc_readconfig`).
    pub fn parse(prog_name: impl Into<String>, input: &str) -> VlcResult<Self> {
        let mut config = Self::new(prog_name);
        let mut current_block_mode: Option<String> = None;
        let mut current_entry: Option<LircConfigEntry> = None;

        for (line_idx, raw_line) in input.lines().enumerate() {
            let line = strip_lirc_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }

            let mut tokens = line.splitn(2, char::is_whitespace);
            let keyword = tokens.next().unwrap_or("");
            let rest = tokens.next().unwrap_or("").trim();

            if keyword.eq_ignore_ascii_case("begin") {
                if current_entry.is_some() {
                    return Err(VlcError::InvalidArg(format!(
                        "line {}: nested 'begin' without 'end'",
                        line_idx + 1
                    )));
                }
                if !rest.is_empty() && current_block_mode.is_none() {
                    // `begin <mode>` opens a mode block containing `begin ... end` entries,
                    // or starts an entry if followed by directives directly.
                    current_block_mode = Some(unquote_lirc_value(rest));
                } else {
                    current_entry = Some(LircConfigEntry::new(current_block_mode.clone()));
                }
                continue;
            }

            if keyword.eq_ignore_ascii_case("end") {
                if let Some(entry) = current_entry.take() {
                    if entry.flags.startup_mode {
                        if let Some(mode) = entry.target_mode.clone() {
                            config.current_mode = Some(mode);
                        }
                    }
                    config.entries.push(entry);
                } else if current_block_mode.is_some() {
                    current_block_mode = None;
                } else {
                    return Err(VlcError::InvalidArg(format!(
                        "line {}: unexpected 'end'",
                        line_idx + 1
                    )));
                }
                continue;
            }

            if current_entry.is_none() && current_block_mode.is_some() && line.contains('=') {
                // Single-level `begin` inside nothing? Wait: if someone wrote `begin <mode>`
                // directly around directives without a second `begin`, promote it to an entry.
                let mode = current_block_mode.take();
                current_entry = Some(LircConfigEntry::new(mode));
            }

            let Some(entry) = current_entry.as_mut() else {
                return Err(VlcError::InvalidArg(format!(
                    "line {}: directive '{line}' outside 'begin ... end'",
                    line_idx + 1
                )));
            };

            let Some((lhs, rhs)) = line.split_once('=') else {
                return Err(VlcError::InvalidArg(format!(
                    "line {}: expected 'key = value', got '{line}'",
                    line_idx + 1
                )));
            };
            let key = lhs.trim().to_ascii_lowercase();
            let val = unquote_lirc_value(rhs.trim());

            match key.as_str() {
                "prog" => entry.prog = Some(val),
                "remote" => entry.remote = Some(val),
                "button" => {
                    for b in val.split_whitespace() {
                        entry.buttons.push(b.to_owned());
                    }
                }
                "config" => entry.configs.push(val),
                "repeat" => {
                    entry.repeat = val.parse::<u32>().map_err(|e| {
                        VlcError::InvalidArg(format!(
                            "line {}: invalid repeat '{val}': {e}",
                            line_idx + 1
                        ))
                    })?;
                }
                "delay" => {
                    entry.delay = val.parse::<u32>().map_err(|e| {
                        VlcError::InvalidArg(format!(
                            "line {}: invalid delay '{val}': {e}",
                            line_idx + 1
                        ))
                    })?;
                }
                "mode" => entry.target_mode = Some(val),
                "flags" => entry.flags.parse_into(&val)?,
                _ => {
                    return Err(VlcError::InvalidArg(format!(
                        "line {}: unsupported lircrc directive '{key}'",
                        line_idx + 1
                    )));
                }
            }
        }

        if current_entry.is_some() || current_block_mode.is_some() {
            return Err(VlcError::InvalidArg(
                "unterminated 'begin' block in lircrc".to_owned(),
            ));
        }

        Ok(config)
    }

    /// Reads and parses a `lircrc` configuration file from disk, or falls back to
    /// default user paths (`~/.lircrc`, `~/.config/lircrc`) when `path` is `None`.
    pub fn read_from_path(
        prog_name: impl Into<String>,
        path: Option<&Path>,
    ) -> VlcResult<Self> {
        let resolved = match path {
            Some(p) => p.to_path_buf(),
            None => default_lircrc_path().ok_or_else(|| {
                VlcError::Generic("failure while reading lirc config".to_owned())
            })?,
        };
        let contents = fs::read_to_string(&resolved).map_err(|e| {
            VlcError::Generic(format!(
                "failure while reading lirc config '{}': {e}",
                resolved.display()
            ))
        })?;
        Self::parse(prog_name, &contents)
    }

    /// Returns the number of parsed `begin ... end` entries.
    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Returns the active LIRC mode, if any.
    pub fn current_mode(&self) -> Option<&str> {
        self.current_mode.as_deref()
    }

    /// Resets the inner `lirc_code2char` iteration cursor (e.g. if the caller
    /// `break`s early out of `while (lirc_code2char(...) == 0 && c != NULL)`).
    pub fn reset_code_cursor(&mut self) {
        self.cursor_index = 0;
        self.active_raw_code = None;
        self.stopped_by_quit = false;
    }

    /// Translates a `lircd` wire line into the next matching `config` string,
    /// mirroring `lirc_code2char(config, code, &c)`.
    ///
    /// Call repeatedly with the same `code` until it returns `Ok(None)`.
    pub fn code_to_char(&mut self, code: &str) -> VlcResult<Option<String>> {
        if self.active_raw_code.as_deref() != Some(code) {
            self.active_raw_code = Some(code.to_owned());
            self.cursor_index = 0;
            self.stopped_by_quit = false;
        }

        if self.stopped_by_quit {
            self.reset_code_cursor();
            return Ok(None);
        }

        let parsed = LircCode::parse(code)?;
        let prog_name = self.prog_name.clone();

        while self.cursor_index < self.entries.len() {
            let idx = self.cursor_index;
            self.cursor_index += 1;

            let entry = &mut self.entries[idx];
            if !entry.matches_prog(&prog_name)
                || !entry.matches_remote(&parsed.remote)
                || !entry.matches_mode(self.current_mode.as_deref())
            {
                continue;
            }

            if entry.buttons.is_empty() {
                continue;
            }

            let expected_button = &entry.buttons[entry.button_index];
            if expected_button == "*" || expected_button == &parsed.button {
                entry.button_index += 1;
                if entry.button_index < entry.buttons.len() {
                    // Multi-button sequence partially matched; wait for next button press.
                    continue;
                }
                entry.button_index = 0;
            } else {
                entry.button_index = 0;
                continue;
            }

            if !entry.matches_repeat(parsed.repeat) {
                continue;
            }

            if entry.flags.once && entry.once_fired {
                continue;
            }

            let output = entry.next_config();
            if entry.flags.once {
                entry.once_fired = true;
            }
            if let Some(next_mode) = entry.target_mode.clone() {
                if entry.flags.mode || entry.active_in_mode.is_some() {
                    self.current_mode = Some(next_mode);
                }
            }
            if entry.flags.quit {
                self.stopped_by_quit = true;
            }

            if output.is_some() {
                return Ok(output);
            }
        }

        self.reset_code_cursor();
        Ok(None)
    }
}

fn default_lircrc_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)?;
    let dot_lircrc = home.join(".lircrc");
    if dot_lircrc.exists() {
        return Some(dot_lircrc);
    }
    let xdg_lircrc = home.join(".config").join("lircrc");
    if xdg_lircrc.exists() {
        return Some(xdg_lircrc);
    }
    Some(dot_lircrc)
}

fn strip_lirc_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' => in_quotes = !in_quotes,
            '#' if !in_quotes => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn unquote_lirc_value(raw: &str) -> String {
    let trimmed = raw.trim();
    let inner = if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };

    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Result of polling the LIRC input source (`poll(&ufd, 1, -1)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PollStatus {
    /// Data is available to read (`POLLIN`).
    Ready,
    /// Interrupted (`EINTR`); caller should retry.
    Interrupted,
    /// No data currently available in non-blocking mode.
    WouldBlock,
    /// Source was closed / cancelled.
    Closed,
    /// Fatal transport error.
    Error(String),
}

/// Abstraction over a LIRC client socket/stream (`lirc_init`, `O_NONBLOCK`,
/// `poll`, `lirc_nextcode`, `lirc_deinit`).
pub trait LircBackend: Send {
    /// Initializes the LIRC connection (`lirc_init("vlc", 1)`).
    fn init(&mut self, prog_name: &str) -> VlcResult<()>;

    /// Configures non-blocking I/O (`fcntl(fd, F_SETFL, ... | O_NONBLOCK)`).
    fn set_nonblocking(&mut self, nonblocking: bool) -> VlcResult<()>;

    /// Waits up to `timeout` for incoming LIRC data (`poll(&ufd, 1, ...)`).
    fn poll(&mut self, timeout: Duration) -> PollStatus;

    /// Returns an optional thread-safe callback to wake a blocked `poll()`
    /// without locking the backend mutex.
    fn waker(&self) -> Option<Arc<dyn Fn() + Send + Sync>> {
        None
    }

    /// Reads the next raw LIRC code line (`lirc_nextcode`), returning `Ok(None)`
    /// when no further complete line is buffered or on EOF.
    fn next_code(&mut self) -> VlcResult<Option<String>>;

    /// Closes the LIRC connection (`lirc_deinit`).
    fn deinit(&mut self);
}

#[derive(Debug, Default)]
struct MemoryQueueState {
    lines: VecDeque<String>,
    closed: bool,
    woken: bool,
    simulate_eintr_once: bool,
}

/// Thread-safe in-memory [`LircBackend`] for deterministic testing and piped feeds.
#[derive(Debug, Clone)]
pub struct MemoryLircBackend {
    state: Arc<(Mutex<MemoryQueueState>, Condvar)>,
    initialized: bool,
    nonblocking: bool,
    fail_init: bool,
}

impl Default for MemoryLircBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryLircBackend {
    /// Creates a new initialized-ready in-memory LIRC backend.
    pub fn new() -> Self {
        Self {
            state: Arc::new((Mutex::new(MemoryQueueState::default()), Condvar::new())),
            initialized: false,
            nonblocking: false,
            fail_init: false,
        }
    }

    /// Configures `init()` to fail, simulating `lirc_init() == -1`.
    pub fn with_init_failure(mut self) -> Self {
        self.fail_init = true;
        self
    }

    /// Returns whether non-blocking mode was enabled via `set_nonblocking`.
    pub fn is_nonblocking(&self) -> bool {
        self.nonblocking
    }

    /// Enqueues a raw `lircd` code line and wakes any waiting `poll()`.
    pub fn push_line(&self, line: impl Into<String>) {
        let (lock, cv) = &*self.state;
        if let Ok(mut guard) = lock.lock() {
            guard.lines.push_back(line.into());
            cv.notify_all();
        }
    }

    /// Simulates a single `EINTR` return on the next `poll()`.
    pub fn inject_eintr(&self) {
        let (lock, cv) = &*self.state;
        if let Ok(mut guard) = lock.lock() {
            guard.simulate_eintr_once = true;
            cv.notify_all();
        }
    }

    /// Marks the backend closed and wakes any waiting `poll()`.
    pub fn close_stream(&self) {
        let (lock, cv) = &*self.state;
        if let Ok(mut guard) = lock.lock() {
            guard.closed = true;
            cv.notify_all();
        }
    }
}

impl LircBackend for MemoryLircBackend {
    fn init(&mut self, _prog_name: &str) -> VlcResult<()> {
        if self.fail_init {
            return Err(VlcError::Generic("lirc initialisation failed".to_owned()));
        }
        self.initialized = true;
        Ok(())
    }

    fn set_nonblocking(&mut self, nonblocking: bool) -> VlcResult<()> {
        if !self.initialized {
            return Err(VlcError::InvalidArg("lirc backend not initialized".to_owned()));
        }
        self.nonblocking = nonblocking;
        Ok(())
    }

    fn poll(&mut self, timeout: Duration) -> PollStatus {
        let (lock, cv) = &*self.state;
        let Ok(mut guard) = lock.lock() else {
            return PollStatus::Error("lirc queue mutex poisoned".to_owned());
        };

        if guard.simulate_eintr_once {
            guard.simulate_eintr_once = false;
            return PollStatus::Interrupted;
        }
        if !guard.lines.is_empty() {
            return PollStatus::Ready;
        }
        if guard.closed {
            return PollStatus::Closed;
        }
        if guard.woken {
            guard.woken = false;
            return PollStatus::WouldBlock;
        }
        if timeout.is_zero() {
            return PollStatus::WouldBlock;
        }

        let (mut guard, _) = match cv.wait_timeout(guard, timeout) {
            Ok(res) => res,
            Err(e) => return PollStatus::Error(format!("condvar error: {e}")),
        };
        if guard.simulate_eintr_once {
            guard.simulate_eintr_once = false;
            return PollStatus::Interrupted;
        }
        if !guard.lines.is_empty() {
            PollStatus::Ready
        } else if guard.closed {
            PollStatus::Closed
        } else if guard.woken {
            guard.woken = false;
            PollStatus::WouldBlock
        } else {
            PollStatus::WouldBlock
        }
    }

    fn waker(&self) -> Option<Arc<dyn Fn() + Send + Sync>> {
        let state = Arc::clone(&self.state);
        Some(Arc::new(move || {
            let (lock, cv) = &*state;
            if let Ok(mut guard) = lock.lock() {
                guard.woken = true;
                cv.notify_all();
            }
        }))
    }

    fn next_code(&mut self) -> VlcResult<Option<String>> {
        if !self.initialized {
            return Err(VlcError::InvalidArg("lirc backend not initialized".to_owned()));
        }
        let (lock, _) = &*self.state;
        let mut guard = lock
            .lock()
            .map_err(|_| VlcError::Generic("lirc queue mutex poisoned".to_owned()))?;
        Ok(guard.lines.pop_front())
    }

    fn deinit(&mut self) {
        self.initialized = false;
    }
}

/// [`LircBackend`] backed by any [`BufRead`] stream of `lircd` lines.
pub struct ReaderLircBackend<R: BufRead + Send> {
    reader: R,
    initialized: bool,
    nonblocking: bool,
    eof: bool,
}

impl<R: BufRead + Send> ReaderLircBackend<R> {
    /// Wraps a buffered reader as a LIRC line source.
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            initialized: false,
            nonblocking: false,
            eof: false,
        }
    }

    /// Returns whether non-blocking mode was enabled via `set_nonblocking`.
    pub fn is_nonblocking(&self) -> bool {
        self.nonblocking
    }
}

impl<R: BufRead + Send> LircBackend for ReaderLircBackend<R> {
    fn init(&mut self, _prog_name: &str) -> VlcResult<()> {
        self.initialized = true;
        Ok(())
    }

    fn set_nonblocking(&mut self, nonblocking: bool) -> VlcResult<()> {
        self.nonblocking = nonblocking;
        Ok(())
    }

    fn poll(&mut self, _timeout: Duration) -> PollStatus {
        if self.eof {
            PollStatus::Closed
        } else {
            PollStatus::Ready
        }
    }

    fn next_code(&mut self) -> VlcResult<Option<String>> {
        if !self.initialized || self.eof {
            return Ok(None);
        }
        let mut line = String::new();
        loop {
            line.clear();
            let n = self
                .reader
                .read_line(&mut line)
                .map_err(|e| VlcError::Io(e.to_string()))?;
            if n == 0 {
                self.eof = true;
                return Ok(None);
            }
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                return Ok(Some(trimmed.to_owned()));
            }
        }
    }

    fn deinit(&mut self) {
        self.initialized = false;
        self.eof = true;
    }
}

/// Target interface object receiving `var_SetInteger(..., "key-action", i_key)`
/// and `msg_Err(...)` calls from [`LircInterface`].
pub trait LircActionSink: Send {
    /// Mirrors `var_SetInteger(vlc_object_instance(p_intf), "key-action", i_key)`.
    fn set_var(&mut self, name: &str, value: VlcValue);

    /// Mirrors `msg_Err(p_intf, ...)`.
    fn log_error(&mut self, message: &str);
}

/// Recording [`LircActionSink`] that captures dispatched variables and errors.
#[derive(Debug, Clone, Default)]
pub struct RecordingActionSink {
    pub dispatched_vars: Vec<(String, VlcValue)>,
    pub errors: Vec<String>,
}

impl RecordingActionSink {
    /// Creates an empty recording sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all dispatched `"key-action"` values as [`VlcActionId`] integers.
    pub fn action_ids(&self) -> Vec<i64> {
        self.dispatched_vars
            .iter()
            .filter_map(|(k, v)| match (k.as_str(), v) {
                (LIRC_KEY_ACTION_VAR, VlcValue::Int(id)) => Some(*id),
                _ => None,
            })
            .collect()
    }
}

impl LircActionSink for RecordingActionSink {
    fn set_var(&mut self, name: &str, value: VlcValue) {
        self.dispatched_vars.push((name.to_owned(), value));
    }

    fn log_error(&mut self, message: &str) {
        self.errors.push(message.to_owned());
    }
}

/// Shared thread-safe [`LircActionSink`] wrapper for threaded `Run()` execution.
#[derive(Clone)]
pub struct SharedActionSink {
    inner: Arc<(Mutex<RecordingActionSink>, Condvar)>,
}

impl Default for SharedActionSink {
    fn default() -> Self {
        Self::new()
    }
}

impl SharedActionSink {
    /// Creates a new shared recording sink.
    pub fn new() -> Self {
        Self {
            inner: Arc::new((Mutex::new(RecordingActionSink::new()), Condvar::new())),
        }
    }

    /// Waits deterministically up to `timeout` until at least `count` actions
    /// have been dispatched, returning `true` if reached.
    pub fn wait_for_actions(&self, count: usize, timeout: Duration) -> bool {
        let (lock, cv) = &*self.inner;
        let Ok(guard) = lock.lock() else {
            return false;
        };
        let res = cv.wait_timeout_while(guard, timeout, |sink| {
            sink.dispatched_vars.len() < count
        });
        match res {
            Ok((guard, _)) => guard.dispatched_vars.len() >= count,
            Err(_) => false,
        }
    }

    /// Returns a snapshot of the recorded actions and errors.
    pub fn snapshot(&self) -> RecordingActionSink {
        let (lock, _) = &*self.inner;
        lock.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl LircActionSink for SharedActionSink {
    fn set_var(&mut self, name: &str, value: VlcValue) {
        let (lock, cv) = &*self.inner;
        if let Ok(mut guard) = lock.lock() {
            guard.set_var(name, value);
            cv.notify_all();
        }
    }

    fn log_error(&mut self, message: &str) {
        let (lock, cv) = &*self.inner;
        if let Ok(mut guard) = lock.lock() {
            guard.log_error(message);
            cv.notify_all();
        }
    }
}

/// Configuration options for opening [`LircInterface`].
#[derive(Debug, Clone)]
pub struct LircOpenOptions {
    /// Mirrors `"lirc-file"` option; overridden by `inline_config` if set.
    pub lirc_file: Option<PathBuf>,
    /// Optional in-memory `lircrc` contents (useful when no filesystem file is used).
    pub inline_config: Option<String>,
    /// Program name passed to `lirc_init` (defaults to `"vlc"`).
    pub prog_name: String,
    /// Poll slice duration used by the worker loop so cancellation is responsive.
    pub poll_interval: Duration,
}

impl Default for LircOpenOptions {
    fn default() -> Self {
        Self {
            lirc_file: None,
            inline_config: None,
            prog_name: LIRC_PROG_NAME.to_owned(),
            poll_interval: Duration::from_millis(20),
        }
    }
}

/// Internal runtime state mirroring `struct intf_sys_t` in `modules/control/lirc.c`.
struct LircSys<B: LircBackend, S: LircActionSink> {
    config: LircConfig,
    backend: B,
    sink: S,
}

/// Pure-Rust LIRC control interface (`Open` / `Close` / `Run` / `Process`).
pub struct LircInterface<B: LircBackend, S: LircActionSink> {
    sys: Option<Arc<Mutex<LircSys<B, S>>>>,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
    cancelled: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    deinitialized: bool,
}

impl<B: LircBackend, S: LircActionSink> LircInterface<B, S> {
    /// Opens the LIRC interface synchronously (without spawning the `"vlc-lirc"`
    /// background thread), allowing deterministic step-by-step `process()` calls.
    pub fn open_sync(
        mut backend: B,
        mut sink: S,
        options: LircOpenOptions,
    ) -> VlcResult<Self> {
        if let Err(err) = backend.init(&options.prog_name) {
            sink.log_error("lirc initialisation failed");
            return Err(err);
        }

        if let Err(err) = backend.set_nonblocking(true) {
            backend.deinit();
            return Err(err);
        }

        let config_res = match options.inline_config.as_deref() {
            Some(text) => LircConfig::parse(&options.prog_name, text),
            None => LircConfig::read_from_path(&options.prog_name, options.lirc_file.as_deref()),
        };

        let config = match config_res {
            Ok(cfg) => cfg,
            Err(err) => {
                sink.log_error("failure while reading lirc config");
                backend.deinit();
                return Err(err);
            }
        };

        let waker = backend.waker();
        let sys = Arc::new(Mutex::new(LircSys {
            config,
            backend,
            sink,
        }));

        Ok(Self {
            sys: Some(sys),
            waker,
            cancelled: Arc::new(AtomicBool::new(false)),
            thread: None,
            deinitialized: false,
        })
    }

    /// Mirrors `Process(intf_thread_t *p_intf)`: drains all pending LIRC codes
    /// and dispatches `"key-action"` variables or error diagnostics.
    ///
    /// Returns the number of `"key-action"` events dispatched in this pass.
    pub fn process(&mut self) -> VlcResult<usize> {
        let sys_arc = self
            .sys
            .as_ref()
            .ok_or_else(|| VlcError::Generic("lirc interface is closed".to_owned()))?;
        let mut guard = sys_arc
            .lock()
            .map_err(|_| VlcError::Generic("lirc state mutex poisoned".to_owned()))?;
        process_locked(&mut guard)
    }

    /// Provides read access to the sink when running synchronously.
    pub fn with_sink<R>(&self, f: impl FnOnce(&S) -> R) -> VlcResult<R> {
        let sys_arc = self
            .sys
            .as_ref()
            .ok_or_else(|| VlcError::Generic("lirc interface is closed".to_owned()))?;
        let guard = sys_arc
            .lock()
            .map_err(|_| VlcError::Generic("lirc state mutex poisoned".to_owned()))?;
        Ok(f(&guard.sink))
    }

    /// Mirrors `Close(vlc_object_t *p_this)`: cancels and joins the worker
    /// thread, frees config, and calls `lirc_deinit`.
    pub fn close(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if self.deinitialized {
            return;
        }
        self.cancelled.store(true, Ordering::SeqCst);

        if let Some(waker) = &self.waker {
            waker();
        }

        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }

        if let Some(sys_arc) = self.sys.take() {
            if let Ok(mut guard) = sys_arc.lock() {
                guard.backend.deinit();
            }
        }
        self.deinitialized = true;
    }
}

impl<B: LircBackend + 'static, S: LircActionSink + 'static> LircInterface<B, S> {
    /// Mirrors `Open(vlc_object_t *p_this)`: initializes LIRC, loads config,
    /// and spawns the `"vlc-lirc"` worker thread running `Run()`.
    pub fn open(backend: B, sink: S, options: LircOpenOptions) -> VlcResult<Self> {
        let poll_interval = options.poll_interval;
        let mut intf = Self::open_sync(backend, sink, options)?;

        let sys_ref = Arc::clone(
            intf.sys
                .as_ref()
                .ok_or_else(|| VlcError::Generic("missing intf_sys_t".to_owned()))?,
        );
        let cancel_ref = Arc::clone(&intf.cancelled);

        let handle = thread::Builder::new()
            .name(LIRC_THREAD_NAME.to_owned())
            .spawn(move || {
                run_worker_loop(&sys_ref, &cancel_ref, poll_interval);
            })
            .map_err(|e| {
                intf.shutdown();
                VlcError::Generic(format!("failed to spawn {LIRC_THREAD_NAME} thread: {e}"))
            })?;

        intf.thread = Some(handle);
        Ok(intf)
    }
}

impl<B: LircBackend, S: LircActionSink> Drop for LircInterface<B, S> {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Worker loop mirroring `Run(void *data)` in `modules/control/lirc.c`.
fn run_worker_loop<B: LircBackend, S: LircActionSink>(
    sys: &Arc<Mutex<LircSys<B, S>>>,
    cancelled: &AtomicBool,
    poll_interval: Duration,
) {
    while !cancelled.load(Ordering::SeqCst) {
        let status = {
            let Ok(mut guard) = sys.lock() else {
                break;
            };
            guard.backend.poll(poll_interval)
        };

        if cancelled.load(Ordering::SeqCst) {
            break;
        }

        match status {
            PollStatus::Interrupted | PollStatus::WouldBlock => continue,
            PollStatus::Closed | PollStatus::Error(_) => break,
            PollStatus::Ready => {
                let Ok(mut guard) = sys.lock() else {
                    break;
                };
                if process_locked(&mut guard).is_err() {
                    break;
                }
            }
        }
    }
}

/// Inner implementation of `Process(intf_thread_t *p_intf)` (lines 184–216).
fn process_locked<B: LircBackend, S: LircActionSink>(
    sys: &mut LircSys<B, S>,
) -> VlcResult<usize> {
    let mut dispatched = 0usize;

    loop {
        let Some(code) = sys.backend.next_code()? else {
            return Ok(dispatched);
        };

        sys.config.reset_code_cursor();
        while let Some(cmd) = sys.config.code_to_char(&code)? {
            if cmd.starts_with(LIRC_KEY_PREFIX) {
                let action_id = vlc_actions_get_id(&cmd);
                if action_id != VlcActionId::None {
                    sys.sink
                        .set_var(LIRC_KEY_ACTION_VAR, VlcValue::Int(action_id as i64));
                    dispatched += 1;
                } else {
                    sys.sink.log_error(&format!("Unknown hotkey '{cmd}'"));
                }
            } else {
                sys.sink.log_error(INVALID_KEYCOMBO_MSG);
                sys.config.reset_code_cursor();
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_and_constants_match_upstream() {
        assert_eq!(MODULE_DESCRIPTOR.name, "lirc");
        assert_eq!(MODULE_DESCRIPTOR.shortname, "Infrared");
        assert_eq!(MODULE_DESCRIPTOR.capability, "interface");
        assert_eq!(MODULE_DESCRIPTOR.score, 0);
        assert_eq!(MODULE_DESCRIPTOR.option_lirc_file, "lirc-file");
        assert_eq!(LIRC_THREAD_NAME, "vlc-lirc");
        assert_eq!(LIRC_KEY_ACTION_VAR, "key-action");
        assert_eq!(LIRC_KEY_PREFIX, "key-");
    }

    #[test]
    fn actions_get_id_lookup_matches_vlc_table() {
        assert!(NAMES_TO_ACTIONS.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(vlc_actions_get_id("key-play-pause"), VlcActionId::PlayPause);
        assert_eq!(vlc_actions_get_id("key-quit"), VlcActionId::Quit);
        assert_eq!(vlc_actions_get_id("key-vol-up"), VlcActionId::VolUp);
        assert_eq!(
            vlc_actions_get_id("key-jump+short"),
            VlcActionId::JumpForwardShort
        );
        // Missing "key-" prefix or unknown name returns ACTIONID_NONE (0).
        assert_eq!(vlc_actions_get_id("play-pause"), VlcActionId::None);
        assert_eq!(vlc_actions_get_id("key-not-a-real-action"), VlcActionId::None);
        assert_eq!(VlcActionId::None as i32, 0);
    }

    #[test]
    fn lircrc_parsing_and_code_to_char_state_machine() {
        let cfg_text = r#"
            # Sample VLC lircrc configuration
            begin
                prog = other_app
                button = KEY_POWER
                config = poweroff
            end
            begin
                prog = vlc
                button = KEY_PLAY
                config = key-play-pause
                config = key-pause
                repeat = 2
                delay = 1
            end
            begin
                prog = vlc
                button = KEY_VOLUMEUP
                config = key-vol-up
                repeat = 0
            end
        "#;

        let mut cfg = LircConfig::parse("vlc", cfg_text).expect("valid lircrc");
        assert_eq!(cfg.entry_count(), 3);

        // Unrelated program entry does not match.
        assert_eq!(
            cfg.code_to_char("0000000000000001 00 KEY_POWER mceusb")
                .unwrap(),
            None
        );

        // First press cycles config[0], second press cycles config[1].
        assert_eq!(
            cfg.code_to_char("0000000000000002 00 KEY_PLAY mceusb")
                .unwrap(),
            Some("key-play-pause".to_owned())
        );
        assert_eq!(cfg.code_to_char("0000000000000002 00 KEY_PLAY mceusb").unwrap(), None);

        assert_eq!(
            cfg.code_to_char("0000000000000002 00 KEY_PLAY mceusb")
                .unwrap(),
            Some("key-pause".to_owned())
        );
        assert_eq!(cfg.code_to_char("0000000000000002 00 KEY_PLAY mceusb").unwrap(), None);

        // delay = 1 skips repeat 01, repeat = 2 triggers on 02, skips 03, triggers on 04.
        assert_eq!(
            cfg.code_to_char("0000000000000002 01 KEY_PLAY mceusb")
                .unwrap(),
            None
        );
        assert_eq!(
            cfg.code_to_char("0000000000000002 02 KEY_PLAY mceusb")
                .unwrap(),
            Some("key-play-pause".to_owned())
        );
        assert_eq!(cfg.code_to_char("0000000000000002 02 KEY_PLAY mceusb").unwrap(), None);

        // repeat = 0 ignores held repeats (> 0).
        assert_eq!(
            cfg.code_to_char("0000000000000003 01 KEY_VOLUMEUP mceusb")
                .unwrap(),
            None
        );
    }

    #[test]
    fn process_dispatches_hotkeys_and_logs_invalid_or_unknown_combos() {
        let cfg_text = r#"
            begin
                prog = vlc
                button = KEY_PLAY
                config = key-play-pause
            end
            begin
                prog = vlc
                button = KEY_BAD_PREFIX
                config = play-pause
            end
            begin
                prog = vlc
                button = KEY_BAD_PREFIX
                config = key-vol-up
            end
            begin
                prog = vlc
                button = KEY_UNKNOWN
                config = key-does-not-exist
            end
        "#;

        let backend = MemoryLircBackend::new();
        backend.push_line("0000000000000001 00 KEY_PLAY mceusb");
        backend.push_line("0000000000000002 00 KEY_BAD_PREFIX mceusb");
        backend.push_line("0000000000000003 00 KEY_UNKNOWN mceusb");
        backend.push_line("0000000000000001 00 KEY_PLAY mceusb");

        let mut intf = LircInterface::open_sync(
            backend,
            RecordingActionSink::new(),
            LircOpenOptions {
                inline_config: Some(cfg_text.to_owned()),
                ..Default::default()
            },
        )
        .expect("open_sync");

        let dispatched = intf.process().expect("process");
        assert_eq!(dispatched, 2);

        intf.with_sink(|sink| {
            assert_eq!(
                sink.action_ids(),
                vec![VlcActionId::PlayPause as i64, VlcActionId::PlayPause as i64]
            );
            // KEY_BAD_PREFIX breaks out of inner loop after logging INVALID_KEYCOMBO_MSG,
            // so its second entry (key-vol-up) is skipped; KEY_UNKNOWN logs Unknown hotkey.
            assert_eq!(
                sink.errors,
                vec![
                    INVALID_KEYCOMBO_MSG.to_owned(),
                    "Unknown hotkey 'key-does-not-exist'".to_owned(),
                ]
            );
        })
        .expect("with_sink");

        intf.close();
    }

    #[test]
    fn open_init_failure_and_threaded_close_lifecycle() {
        let failing = MemoryLircBackend::new().with_init_failure();
        let err = LircInterface::open_sync(
            failing,
            RecordingActionSink::new(),
            LircOpenOptions {
                inline_config: Some(String::new()),
                ..Default::default()
            },
        )
        .err()
        .expect("expected init failure");
        assert!(matches!(err, VlcError::Generic(_)));

        let cfg_text = r#"
            begin
                prog = vlc
                button = KEY_STOP
                config = key-stop
            end
        "#;
        let backend = MemoryLircBackend::new();
        backend.inject_eintr();
        backend.push_line("0000000000000004 00 KEY_STOP mceusb");
        backend.close_stream();

        let sink = SharedActionSink::new();
        let sink_reader = sink.clone();
        let intf = LircInterface::open(
            backend,
            sink,
            LircOpenOptions {
                inline_config: Some(cfg_text.to_owned()),
                poll_interval: Duration::from_millis(1),
                ..Default::default()
            },
        )
        .expect("open threaded");

        // Wait deterministically for worker to process the queued event, then close.
        assert!(sink_reader.wait_for_actions(1, Duration::from_millis(500)));
        intf.close();

        let snapshot = sink_reader.snapshot();
        assert_eq!(snapshot.action_ids(), vec![VlcActionId::Stop as i64]);
        assert!(snapshot.errors.is_empty());
    }
}
