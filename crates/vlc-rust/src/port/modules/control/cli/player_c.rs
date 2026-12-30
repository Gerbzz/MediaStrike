//! Pure-Rust port of `videolan/vlc` `modules/control/cli/player.c` (and command
//! definitions from `modules/control/cli/cli.h`).
//!
//! Upstream provenance:
//! - File: `modules/control/cli/player.c` (~1113 LOC)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (VideoLAN team)
//! - Original authors: Peter Surda, Jean-Paul Saman
//!
//! Provides the CLI / remote-control stdin-stdout player interface: player and
//! audio-output event listeners (`status change: ...`) and 37 interactive
//! command handlers covering playback control, seeking, titles/chapters,
//! tracks, recording, video configuration, audio volume/device/channel, and
//! stream statistics.

use crate::prelude::*;

/// Prefix emitted for asynchronous and status-query state change lines.
pub const STATUS_CHANGE: &str = "status change: ";

/// Default VLC integer volume scale (`AOUT_VOLUME_DEFAULT`, must be a power of two).
pub const AOUT_VOLUME_DEFAULT: u32 = 256;

/// Maximum VLC integer volume (`AOUT_VOLUME_MAX`).
pub const AOUT_VOLUME_MAX: u32 = 512;

/// Default `extrashort-jump-size` in seconds when rate change/rewind is unavailable.
pub const DEFAULT_EXTRASHORT_JUMP_SIZE: i64 = 3;

const _: () = assert!((AOUT_VOLUME_DEFAULT & (AOUT_VOLUME_DEFAULT - 1)) == 0);

/// Player lifecycle state (`enum vlc_player_state` in `include/vlc_player.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum PlayerState {
    #[default]
    Stopped = 0,
    Started = 1,
    Playing = 2,
    Paused = 3,
    Stopping = 4,
}

/// Stream and decoder statistics (`input_stats_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputStats {
    pub read_bytes: u64,
    pub input_bitrate: f32,
    pub demux_read_bytes: u64,
    pub demux_bitrate: f32,
    pub demux_corrupted: i64,
    pub demux_discontinuity: i64,
    pub decoded_video: i64,
    pub displayed_pictures: i64,
    pub late_pictures: i64,
    pub lost_pictures: i64,
    pub decoded_audio: i64,
    pub played_abuffers: i64,
    pub lost_abuffers: i64,
}

/// Snapshot of the current input item (`input_item_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputItemInfo {
    pub uri: String,
    pub stats: InputStats,
}

/// Title descriptor (`struct vlc_player_title`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PlayerTitle {
    pub name: String,
    pub chapter_count: usize,
}

/// Elementary stream track descriptor (`struct vlc_player_track`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PlayerTrack {
    pub id: u64,
    pub category: EsCategory,
    pub name: String,
    pub selected: bool,
}

/// Choice entry returned by `VLC_VAR_GETCHOICES`.
#[derive(Debug, Clone, PartialEq)]
pub struct VarChoice {
    pub value: VlcValue,
    pub text: String,
}

/// Audio output device descriptor returned by `aout_DevicesList`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
}

/// All player CLI commands registered by `RegisterPlayer` (`cmds[]`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerCommand {
    Pause,
    TitleNext,
    TitlePrev,
    ChapterNext,
    ChapterPrev,
    FastForward,
    Rewind,
    Faster,
    Slower,
    Normal,
    Rate,
    Frame,
    GetTime,
    GetLength,
    GetTitle,
    Snapshot,
    IsPlaying,
    Status,
    Stats,
    Seek,
    Title,
    Chapter,
    AudioTrack,
    VideoTrack,
    SpuTrack,
    Record,
    Fullscreen,
    VideoRatio,
    VideoCrop,
    VideoZoom,
    Volume,
    VolumeUp,
    VolumeDown,
    AudioDevice,
    AudioChannel,
}

/// Entry in the static CLI handler table (`struct cli_handler`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CliCommandDef {
    pub name: &'static str,
    pub command: PlayerCommand,
}

/// Complete command table matching `cmds[]` in `modules/control/cli/player.c`.
pub const PLAYER_COMMANDS: &[CliCommandDef] = &[
    CliCommandDef { name: "pause", command: PlayerCommand::Pause },
    CliCommandDef { name: "title_n", command: PlayerCommand::TitleNext },
    CliCommandDef { name: "title_p", command: PlayerCommand::TitlePrev },
    CliCommandDef { name: "chapter_n", command: PlayerCommand::ChapterNext },
    CliCommandDef { name: "chapter_p", command: PlayerCommand::ChapterPrev },
    CliCommandDef { name: "fastforward", command: PlayerCommand::FastForward },
    CliCommandDef { name: "rewind", command: PlayerCommand::Rewind },
    CliCommandDef { name: "faster", command: PlayerCommand::Faster },
    CliCommandDef { name: "slower", command: PlayerCommand::Slower },
    CliCommandDef { name: "normal", command: PlayerCommand::Normal },
    CliCommandDef { name: "rate", command: PlayerCommand::Rate },
    CliCommandDef { name: "frame", command: PlayerCommand::Frame },
    CliCommandDef { name: "get_time", command: PlayerCommand::GetTime },
    CliCommandDef { name: "get_length", command: PlayerCommand::GetLength },
    CliCommandDef { name: "get_title", command: PlayerCommand::GetTitle },
    CliCommandDef { name: "snapshot", command: PlayerCommand::Snapshot },
    CliCommandDef { name: "is_playing", command: PlayerCommand::IsPlaying },
    CliCommandDef { name: "status", command: PlayerCommand::Status },
    CliCommandDef { name: "stats", command: PlayerCommand::Stats },
    CliCommandDef { name: "seek", command: PlayerCommand::Seek },
    CliCommandDef { name: "title", command: PlayerCommand::Title },
    CliCommandDef { name: "chapter", command: PlayerCommand::Chapter },
    CliCommandDef { name: "atrack", command: PlayerCommand::AudioTrack },
    CliCommandDef { name: "vtrack", command: PlayerCommand::VideoTrack },
    CliCommandDef { name: "strack", command: PlayerCommand::SpuTrack },
    CliCommandDef { name: "record", command: PlayerCommand::Record },
    CliCommandDef { name: "f", command: PlayerCommand::Fullscreen },
    CliCommandDef { name: "fs", command: PlayerCommand::Fullscreen },
    CliCommandDef { name: "fullscreen", command: PlayerCommand::Fullscreen },
    CliCommandDef { name: "vratio", command: PlayerCommand::VideoRatio },
    CliCommandDef { name: "vcrop", command: PlayerCommand::VideoCrop },
    CliCommandDef { name: "vzoom", command: PlayerCommand::VideoZoom },
    CliCommandDef { name: "volume", command: PlayerCommand::Volume },
    CliCommandDef { name: "volup", command: PlayerCommand::VolumeUp },
    CliCommandDef { name: "voldown", command: PlayerCommand::VolumeDown },
    CliCommandDef { name: "adev", command: PlayerCommand::AudioDevice },
    CliCommandDef { name: "achan", command: PlayerCommand::AudioChannel },
];

/// Look up a command in `PLAYER_COMMANDS` by exact name.
pub fn lookup_player_command(name: &str) -> Option<PlayerCommand> {
    PLAYER_COMMANDS
        .iter()
        .find(|entry| entry.name == name)
        .map(|entry| entry.command)
}

/// Output sink representing `cli_printf` (client-scoped) and `msg_print` (interface-scoped).
pub trait CliOutput {
    /// Emit a line to the active CLI client (`cli_printf(cl, ...)`).
    fn cli_printf(&mut self, line: String);

    /// Emit an interface status message (`msg_print(intf, ...)`).
    fn msg_print(&mut self, line: String);

    /// Inherit integer configuration variable (e.g. `"extrashort-jump-size"`).
    fn inherit_integer(&self, name: &str) -> i64 {
        match name {
            "extrashort-jump-size" => DEFAULT_EXTRASHORT_JUMP_SIZE,
            _ => 0,
        }
    }

    /// Inherit boolean configuration variable (e.g. `"rc-show-pos"`).
    fn inherit_bool(&self, _name: &str) -> bool {
        false
    }
}

/// In-memory [`CliOutput`] implementation useful for embedded hosts and testing.
#[derive(Debug, Clone, Default)]
pub struct BufferedCliOutput {
    pub client_lines: Vec<String>,
    pub interface_lines: Vec<String>,
    pub extrashort_jump_size: i64,
    pub rc_show_pos: bool,
}

impl BufferedCliOutput {
    pub fn new() -> Self {
        Self {
            client_lines: Vec::new(),
            interface_lines: Vec::new(),
            extrashort_jump_size: DEFAULT_EXTRASHORT_JUMP_SIZE,
            rc_show_pos: false,
        }
    }
}

impl CliOutput for BufferedCliOutput {
    fn cli_printf(&mut self, line: String) {
        self.client_lines.push(line);
    }

    fn msg_print(&mut self, line: String) {
        self.interface_lines.push(line);
    }

    fn inherit_integer(&self, name: &str) -> i64 {
        if name == "extrashort-jump-size" {
            self.extrashort_jump_size
        } else {
            0
        }
    }

    fn inherit_bool(&self, name: &str) -> bool {
        if name == "rc-show-pos" {
            self.rc_show_pos
        } else {
            false
        }
    }
}

/// Abstraction over `vlc_player_t`, `vout_thread_t`, and `audio_output_t`
/// required by `modules/control/cli/player.c`.
pub trait PlayerBackend {
    fn toggle_pause(&mut self);
    fn can_change_rate(&self) -> bool;
    fn can_rewind(&self) -> bool;
    fn get_rate(&self) -> f32;
    fn change_rate(&mut self, rate: f32);
    fn increment_rate(&mut self);
    fn decrement_rate(&mut self);
    fn next_video_frame(&mut self);

    fn select_prev_chapter(&mut self);
    fn select_next_chapter(&mut self);
    fn select_chapter_idx(&mut self, idx: usize);
    fn get_selected_chapter_idx(&self) -> Option<usize>;

    fn select_prev_title(&mut self);
    fn select_next_title(&mut self);
    fn select_title_idx(&mut self, idx: usize);
    fn get_selected_title_idx(&self) -> Option<usize>;
    fn get_selected_title(&self) -> Option<PlayerTitle>;
    fn get_title_count(&self) -> usize;

    fn get_time(&self) -> VlcTick;
    fn set_time(&mut self, time: VlcTick);
    fn get_length(&self) -> VlcTick;
    fn get_position(&self) -> f64;
    fn set_position(&mut self, pos: f64);

    fn tracks(&self, category: EsCategory) -> Vec<PlayerTrack>;
    fn selected_track(&self, category: EsCategory) -> Option<PlayerTrack>;
    fn select_track_exclusive(&mut self, category: EsCategory, id: u64);
    fn unselect_track_category(&mut self, category: EsCategory);

    fn is_recording(&self) -> bool;
    fn set_recording_enabled(&mut self, enabled: bool);

    fn get_state(&self) -> PlayerState;
    fn get_current_media(&self) -> Option<InputItemInfo>;

    fn vout_snapshot(&mut self);
    fn vout_is_fullscreen(&self) -> bool;
    fn vout_set_fullscreen(&mut self, fullscreen: bool);

    fn has_vout(&self) -> bool;
    fn vout_set_float(&mut self, var: &str, value: f32) -> VlcResult<()>;
    fn vout_set_string(&mut self, var: &str, value: &str) -> VlcResult<()>;
    fn vout_get_float(&self, var: &str) -> f32;
    fn vout_get_string(&self, var: &str) -> Option<String>;
    fn vout_get_choices(&self, var: &str) -> VlcResult<Vec<VarChoice>>;
    fn vout_get_var_text(&self, var: &str) -> Option<String>;

    fn has_aout(&self) -> bool;
    fn aout_get_volume(&self) -> f32;
    fn aout_set_volume(&mut self, volume: f32);
    fn aout_increment_volume(&mut self, steps: i32);
    fn aout_devices_list(&self) -> VlcResult<Vec<AudioDeviceInfo>>;
    fn aout_device_get(&self) -> Option<String>;
    fn aout_device_set(&mut self, id: &str);
    fn aout_get_integer(&self, var: &str) -> i64;
    fn aout_set_integer(&mut self, var: &str, value: i64);
    fn aout_get_choices(&self, var: &str) -> VlcResult<Vec<VarChoice>>;

    fn osd_message(&mut self, msg: &str);
}

/// CLI player listener state (`struct player_cli`).
#[derive(Debug, Clone)]
pub struct PlayerCli {
    pub position: i64,
    pub input_buffering: bool,
    pub show_position: bool,
    pub player_listener_active: bool,
    pub aout_listener_active: bool,
}

impl Default for PlayerCli {
    fn default() -> Self {
        Self {
            position: -1,
            input_buffering: false,
            show_position: false,
            player_listener_active: false,
            aout_listener_active: false,
        }
    }
}

impl PlayerCli {
    /// Register player and audio-output listeners (`RegisterPlayer`).
    pub fn register(out: &dyn CliOutput) -> Self {
        Self {
            position: -1,
            input_buffering: false,
            show_position: out.inherit_bool("rc-show-pos"),
            player_listener_active: true,
            aout_listener_active: true,
        }
    }

    /// Deregister player and audio-output listeners (`DeregisterPlayer`).
    pub fn deregister(&mut self) {
        self.aout_listener_active = false;
        self.player_listener_active = false;
    }

    /// Callback for `on_current_media_changed` (`player_on_media_changed`).
    pub fn on_media_changed(&self, item: Option<&InputItemInfo>, out: &mut dyn CliOutput) {
        if !self.player_listener_active {
            return;
        }
        if let Some(item) = item {
            out.msg_print(format!("{STATUS_CHANGE}( new input: {} )", item.uri));
        }
    }

    /// Callback for `on_state_changed` (`player_on_state_changed`).
    pub fn on_state_changed(&self, state: PlayerState, out: &mut dyn CliOutput) {
        if !self.player_listener_active {
            return;
        }
        let cmd = match state {
            PlayerState::Stopping | PlayerState::Stopped => "stop",
            PlayerState::Playing => "play",
            PlayerState::Paused => "pause",
            PlayerState::Started => "",
        };
        out.msg_print(format!("{STATUS_CHANGE}( {cmd} state: {} )", state as i32));
    }

    /// Callback for `on_buffering_changed` (`player_on_buffering_changed`).
    pub fn on_buffering_changed(&mut self, _new_buffering: f32) {
        if self.player_listener_active {
            self.input_buffering = true;
        }
    }

    /// Callback for `on_rate_changed` (`player_on_rate_changed`).
    pub fn on_rate_changed(&self, new_rate: f32, out: &mut dyn CliOutput) {
        if self.player_listener_active {
            out.msg_print(format!("{STATUS_CHANGE}( new rate: {new_rate:.3} )"));
        }
    }

    /// Callback for `on_position_changed` (`player_on_position_changed`).
    pub fn on_position_changed(
        &mut self,
        new_time: VlcTick,
        new_pos: f64,
        out: &mut dyn CliOutput,
    ) {
        if !self.player_listener_active {
            return;
        }
        if self.input_buffering {
            out.msg_print(format!(
                "{STATUS_CHANGE}( time: {}s )",
                sec_from_vlc_tick(new_time)
            ));
            self.input_buffering = false;
        }

        let position = (new_pos * 100.0).round() as i64;
        if self.show_position && position != self.position {
            self.position = position;
            out.msg_print(format!("pos: {}%", self.position));
        }
    }

    /// Callback for `player_aout_on_volume_changed`.
    pub fn aout_on_volume_changed(&self, volume: f32, out: &mut dyn CliOutput) {
        if self.aout_listener_active {
            out.msg_print(format!("{STATUS_CHANGE}( audio volume: {volume:.6} )"));
        }
    }
}

/// Extract a leading floating-point token and the unparsed remainder, similar to C `strtod`/`strtof`.
fn split_float_prefix(input: &str) -> (&str, &str) {
    let trimmed = input.trim_start();
    let bytes = trimmed.as_bytes();
    let mut i = 0;

    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }

    // Handle case-insensitive inf / infinity / nan prefixes just like strtof/strtod.
    let rest_after_sign = &trimmed[i..];
    for kw in ["infinity", "inf", "nan"] {
        if rest_after_sign.len() >= kw.len()
            && rest_after_sign.is_char_boundary(kw.len())
            && rest_after_sign[..kw.len()].eq_ignore_ascii_case(kw)
        {
            let end = i + kw.len();
            return (&trimmed[..end], &trimmed[end..]);
        }
    }

    let mut has_digits = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        has_digits = true;
        i += 1;
    }

    if i < bytes.len() && bytes[i] == b'.' {
        let mut j = i + 1;
        let mut frac_digits = false;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            frac_digits = true;
            j += 1;
        }
        if has_digits || frac_digits {
            has_digits = true;
            i = j;
        }
    }

    if !has_digits {
        return ("", input);
    }

    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
            j += 1;
        }
        let exp_start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_start {
            i = j;
        }
    }

    (&trimmed[..i], &trimmed[i..])
}

/// Port of `ParseFloat`: parses a finite `f32`, rejecting empty/garbage input
/// (`*end != '\0' && *out == 0.f`) and non-finite values (`!isfinite(*out)`).
pub fn parse_float(s: &str) -> VlcResult<f32> {
    let (token, rest) = split_float_prefix(s);
    if token.is_empty() {
        return Err(VlcError::InvalidArg(format!("invalid float: {s:?}")));
    }
    let val: f32 = token
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid float: {s:?}")))?;
    if !rest.is_empty() && val == 0.0 {
        return Err(VlcError::InvalidArg(format!("invalid float: {s:?}")));
    }
    if !val.is_finite() {
        return Err(VlcError::InvalidArg(format!("non-finite float: {s:?}")));
    }
    Ok(val)
}

/// Parse a `double` with trailing slice like C `strtod(s, &end)`.
fn parse_strtod(s: &str) -> (f64, &str) {
    let (token, rest) = split_float_prefix(s);
    if token.is_empty() {
        return (0.0, s);
    }
    match token.parse::<f64>() {
        Ok(v) => (v, rest),
        Err(_) => (0.0, s),
    }
}

/// Parse a decimal integer in the manner of C `atoi`.
pub fn parse_c_atoi(s: &str) -> i32 {
    let trimmed = s.trim_start();
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let digit_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == digit_start {
        return 0;
    }
    trimmed[..i].parse::<i64>().unwrap_or(0) as i32
}

/// Parse volume argument following `Volume()` in `modules/control/cli/player.c`:
/// integer values in `(1, AOUT_VOLUME_MAX]` are scaled by `1 / AOUT_VOLUME_DEFAULT`;
/// otherwise parsed as float ratio clamped to `[0.0, 2.0]`.
pub fn parse_volume_arg(arg: &str) -> VlcResult<f32> {
    let trimmed = arg.trim_start();
    let is_unsigned_decimal = !trimmed.is_empty() && trimmed.bytes().all(|b| b.is_ascii_digit());
    if is_unsigned_decimal {
        if let Ok(ul) = trimmed.parse::<u32>() {
            if ul > 1 && ul <= AOUT_VOLUME_MAX {
                let shift = AOUT_VOLUME_DEFAULT.trailing_zeros() as i32;
                return Ok((ul as f32) * 2.0_f32.powi(-shift));
            }
        }
    }

    let volume = parse_float(arg)?;
    if !(0.0..=2.0).contains(&volume) {
        return Err(VlcError::InvalidArg(format!(
            "volume {volume} out of [0.0, 2.0] range"
        )));
    }
    Ok(volume)
}

/// Convert floating-point seconds to `VlcTick` (`vlc_tick_from_sec(double)`).
#[inline]
pub fn vlc_tick_from_sec_f64(sec: f64) -> VlcTick {
    (sec * CLOCK_FREQ as f64) as VlcTick
}

/// Execute a command by name (`args[0]`) against `player` and `out`.
pub fn execute_cli_command(
    args: &[&str],
    player: &mut dyn PlayerBackend,
    out: &mut dyn CliOutput,
) -> VlcResult<()> {
    let cmd_name = args
        .first()
        .copied()
        .ok_or_else(|| VlcError::InvalidArg("empty command".to_string()))?;
    let cmd = lookup_player_command(cmd_name)
        .ok_or_else(|| VlcError::NotFound(format!("unknown player command: {cmd_name}")))?;

    match cmd {
        PlayerCommand::Pause => {
            player.toggle_pause();
            Ok(())
        }
        PlayerCommand::TitleNext => {
            player.select_next_title();
            Ok(())
        }
        PlayerCommand::TitlePrev => {
            player.select_prev_title();
            Ok(())
        }
        PlayerCommand::ChapterNext => {
            player.select_next_chapter();
            Ok(())
        }
        PlayerCommand::ChapterPrev => {
            player.select_prev_chapter();
            Ok(())
        }
        PlayerCommand::FastForward => {
            player_fast_forward(player, out);
            Ok(())
        }
        PlayerCommand::Rewind => {
            player_rewind(player, out);
            Ok(())
        }
        PlayerCommand::Faster => {
            player.increment_rate();
            Ok(())
        }
        PlayerCommand::Slower => {
            player.decrement_rate();
            Ok(())
        }
        PlayerCommand::Normal => {
            player.change_rate(1.0);
            Ok(())
        }
        PlayerCommand::Rate => player_rate(args, player, out),
        PlayerCommand::Frame => {
            player.next_video_frame();
            Ok(())
        }
        PlayerCommand::GetTime => player_get_time(player, out),
        PlayerCommand::GetLength => player_get_length(player, out),
        PlayerCommand::GetTitle => player_get_title(player, out),
        PlayerCommand::Snapshot => {
            player.vout_snapshot();
            Ok(())
        }
        PlayerCommand::IsPlaying => {
            let state = player.get_state();
            let active = matches!(state, PlayerState::Playing | PlayerState::Paused);
            out.cli_printf(if active { "1" } else { "0" }.to_string());
            Ok(())
        }
        PlayerCommand::Status => {
            player_status(player, out);
            Ok(())
        }
        PlayerCommand::Stats => player_statistics(player, out),
        PlayerCommand::Seek => player_seek(args, player, out),
        PlayerCommand::Title => player_set_title(args, player, out),
        PlayerCommand::Chapter => player_set_chapter(args, player, out),
        PlayerCommand::AudioTrack | PlayerCommand::VideoTrack | PlayerCommand::SpuTrack => {
            player_set_track(args, player, out)
        }
        PlayerCommand::Record => {
            player_record(args, player);
            Ok(())
        }
        PlayerCommand::Fullscreen => {
            player_fullscreen(args, player);
            Ok(())
        }
        PlayerCommand::VideoRatio | PlayerCommand::VideoCrop | PlayerCommand::VideoZoom => {
            player_video_config(args, player, out)
        }
        PlayerCommand::Volume => player_volume(args, player, out),
        PlayerCommand::VolumeUp | PlayerCommand::VolumeDown => {
            player_volume_move(args, player);
            Ok(())
        }
        PlayerCommand::AudioDevice => player_audio_device(args, player, out),
        PlayerCommand::AudioChannel => player_audio_channel(args, player, out),
    }
}

/// Port of `PlayerFastForward`.
pub fn player_fast_forward(player: &mut dyn PlayerBackend, out: &dyn CliOutput) {
    if player.can_change_rate() {
        let rate = player.get_rate();
        let next = if rate > 0.0 { rate * 2.0 } else { -rate };
        player.change_rate(next);
    } else {
        let secs = out.inherit_integer("extrashort-jump-size");
        let t = player.get_time() + vlc_tick_from_sec(secs);
        player.set_time(t);
    }
}

/// Port of `PlayerRewind`.
pub fn player_rewind(player: &mut dyn PlayerBackend, out: &dyn CliOutput) {
    if player.can_rewind() {
        let rate = player.get_rate();
        let next = if rate < 0.0 { rate * 2.0 } else { -rate };
        player.change_rate(next);
    } else {
        let secs = out.inherit_integer("extrashort-jump-size");
        let t = player.get_time() - vlc_tick_from_sec(secs);
        player.set_time(t);
    }
}

/// Port of `PlayerRate` / `PlayerDoFloat`.
pub fn player_rate(
    args: &[&str],
    player: &mut dyn PlayerBackend,
    out: &mut dyn CliOutput,
) -> VlcResult<()> {
    match args.len() {
        1 => {
            out.cli_printf(format!("{:.6}", player.get_rate()));
            Ok(())
        }
        2 => {
            let v = parse_float(args[1])?;
            player.change_rate(v);
            Ok(())
        }
        _ => Err(VlcError::Generic("unexpected argument count for rate".to_string())),
    }
}

/// Port of `PlayerSeek`.
pub fn player_seek(
    args: &[&str],
    player: &mut dyn PlayerBackend,
    out: &mut dyn CliOutput,
) -> VlcResult<()> {
    if args.len() != 2 {
        out.cli_printf(format!("{} expects one parameter", args[0]));
        return Err(VlcError::Generic("seek expects one parameter".to_string()));
    }

    let (mut value, end) = parse_strtod(args[1]);
    let relative = args[1].starts_with('-') || args[1].starts_with('+');
    let pct = end.starts_with('%');

    if relative {
        if pct {
            value += player.get_position() * 100.0;
        } else {
            value += player.get_time() as f64 / CLOCK_FREQ as f64;
        }
    }

    if pct {
        player.set_position(value / 100.0);
    } else {
        player.set_time(vlc_tick_from_sec_f64(value));
    }
    Ok(())
}

/// Port of `PlayerSetChapter`.
pub fn player_set_chapter(
    args: &[&str],
    player: &mut dyn PlayerBackend,
    out: &mut dyn CliOutput,
) -> VlcResult<()> {
    if args.len() > 1 {
        let idx = parse_c_atoi(args[1]);
        player.select_chapter_idx(idx as usize);
        return Ok(());
    }

    let title = player.get_selected_title();
    let chapter = title
        .as_ref()
        .and_then(|_| player.get_selected_chapter_idx());
    if let (Some(title), Some(chapter)) = (title, chapter) {
        out.cli_printf(format!(
            "Currently playing chapter {chapter}/{}.",
            title.chapter_count
        ));
        Ok(())
    } else {
        out.cli_printf("No chapter selected.".to_string());
        Err(VlcError::NotFound("no chapter selected".to_string()))
    }
}

/// Port of `PlayerSetTitle`.
pub fn player_set_title(
    args: &[&str],
    player: &mut dyn PlayerBackend,
    out: &mut dyn CliOutput,
) -> VlcResult<()> {
    if args.len() > 1 {
        let idx = parse_c_atoi(args[1]);
        if idx >= 0 {
            player.select_title_idx(idx as usize);
        }
        return Ok(());
    }

    let title = player.get_selected_title_idx();
    let title_count = player.get_title_count();
    if let Some(title) = title.filter(|_| title_count != 0) {
        out.cli_printf(format!("Currently playing title {title}/{title_count}."));
        Ok(())
    } else {
        out.cli_printf("No title selected.".to_string());
        Err(VlcError::NotFound("no title selected".to_string()))
    }
}

/// Port of `PlayerSetTrack` (`atrack`, `vtrack`, `strack`).
pub fn player_set_track(
    args: &[&str],
    player: &mut dyn PlayerBackend,
    out: &mut dyn CliOutput,
) -> VlcResult<()> {
    let cmd = args[0];
    let cat = match cmd.as_bytes().first().copied() {
        Some(b'a') => EsCategory::Audio,
        Some(b'v') => EsCategory::Video,
        _ => EsCategory::Spu,
    };

    if args.len() > 1 {
        let idx = parse_c_atoi(args[1]);
        if idx < 0 {
            if idx == -1 {
                player.unselect_track_category(cat);
                return Ok(());
            }
            return Err(VlcError::Generic("invalid negative track index".to_string()));
        }

        let tracks = player.tracks(cat);
        let track = tracks
            .get(idx as usize)
            .ok_or_else(|| VlcError::Generic("track index out of bounds".to_string()))?;
        player.select_track_exclusive(cat, track.id);
        Ok(())
    } else {
        let cur_track = player.selected_track(cat);
        let name = cur_track
            .as_ref()
            .map(|t| t.name.as_str())
            .unwrap_or(cmd);
        let tracks = player.tracks(cat);

        out.cli_printf(format!("+----[ {name} ]"));
        for (i, track) in tracks.iter().enumerate() {
            let marker = if cur_track.as_ref().is_some_and(|c| c.id == track.id) {
                " *"
            } else {
                ""
            };
            out.cli_printf(format!("| {i} - {}{marker}", track.name));
        }
        out.cli_printf(format!("+----[ end of {name} ]"));
        Ok(())
    }
}

/// Port of `PlayerRecord`.
pub fn player_record(args: &[&str], player: &mut dyn PlayerBackend) {
    let cur_value = player.is_recording();
    let mut new_value = !cur_value;

    if args.len() > 1 {
        if args[1] == "on" {
            new_value = true;
        }
        if args[1] == "off" {
            new_value = false;
        }
    }

    if cur_value != new_value {
        player.set_recording_enabled(new_value);
    }
}

/// Port of `PlayerGetTime`.
pub fn player_get_time(
    player: &dyn PlayerBackend,
    out: &mut dyn CliOutput,
) -> VlcResult<()> {
    let t = player.get_time();
    if t == VLC_TICK_INVALID {
        return Err(VlcError::NotFound("time unavailable".to_string()));
    }
    out.cli_printf(format!("{}", sec_from_vlc_tick(t) as u64));
    Ok(())
}

/// Port of `PlayerGetLength`.
pub fn player_get_length(
    player: &dyn PlayerBackend,
    out: &mut dyn CliOutput,
) -> VlcResult<()> {
    let l = player.get_length();
    if l == VLC_TICK_INVALID {
        return Err(VlcError::NotFound("length unavailable".to_string()));
    }
    out.cli_printf(format!("{}", sec_from_vlc_tick(l) as u64));
    Ok(())
}

/// Port of `PlayerGetTitle`.
pub fn player_get_title(
    player: &dyn PlayerBackend,
    out: &mut dyn CliOutput,
) -> VlcResult<()> {
    let title = player.get_selected_title();
    out.cli_printf(
        title
            .as_ref()
            .map(|t| t.name.as_str())
            .unwrap_or("")
            .to_string(),
    );
    if title.is_some() {
        Ok(())
    } else {
        Err(VlcError::NotFound("no title selected".to_string()))
    }
}

/// Port of `PlayerFullscreen`.
pub fn player_fullscreen(args: &[&str], player: &mut dyn PlayerBackend) {
    let mut fs = !player.vout_is_fullscreen();
    if args.len() > 1 {
        if args[1]
            .get(..2)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("on"))
        {
            fs = true;
        }
        if args[1]
            .get(..3)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("off"))
        {
            fs = false;
        }
    }
    player.vout_set_fullscreen(fs);
}

/// Port of `Volume`.
pub fn player_volume(
    args: &[&str],
    player: &mut dyn PlayerBackend,
    out: &mut dyn CliOutput,
) -> VlcResult<()> {
    if args.len() == 2 {
        let volume = parse_volume_arg(args[1])?;
        player.aout_set_volume(volume);
    } else {
        out.cli_printf(format!(
            "{STATUS_CHANGE}( audio volume: {:.6} )",
            player.aout_get_volume()
        ));
    }
    Ok(())
}

/// Port of `VolumeMove` (`volup`, `voldown`).
pub fn player_volume_move(args: &[&str], player: &mut dyn PlayerBackend) {
    let mut nb_steps = if args.len() > 1 {
        parse_c_atoi(args[1])
    } else {
        1
    };
    if args[0] == "voldown" {
        nb_steps = -nb_steps;
    }
    player.aout_increment_volume(nb_steps);
}

/// Port of `VideoConfig` (`vcrop`, `vratio`, `vzoom`).
pub fn player_video_config(
    args: &[&str],
    player: &mut dyn PlayerBackend,
    out: &mut dyn CliOutput,
) -> VlcResult<()> {
    if !player.has_vout() {
        return Err(VlcError::NoObj);
    }

    let cmd = args[0];
    let var = match cmd {
        "vcrop" => "crop",
        "vratio" => "aspect-ratio",
        "vzoom" => "zoom",
        _ => {
            return Err(VlcError::InvalidArg(format!(
                "unknown video config command: {cmd}"
            )));
        }
    };

    if args.len() > 1 {
        let arg = args[1];
        if var == "zoom" {
            let f = parse_float(arg)?;
            player.vout_set_float(var, f)?;
        } else {
            player.vout_set_string(var, arg)?;
        }
        return Ok(());
    }

    let mut f_value = 0.0_f32;
    let mut s_value = String::new();
    if var == "zoom" {
        f_value = player.vout_get_float("zoom");
    } else {
        s_value = player
            .vout_get_string(var)
            .ok_or_else(|| VlcError::NotFound(format!("missing vout var {var}")))?;
    }

    let choices = player.vout_get_choices(var)?;
    let name = player
        .vout_get_var_text(var)
        .unwrap_or_else(|| var.to_string());

    out.cli_printf(format!("+----[ {name} ]"));
    if var == "zoom" {
        for choice in choices {
            if let VlcValue::Float(v) = choice.value {
                let marker = if f_value == v { "*" } else { "" };
                out.cli_printf(format!("| {v:.6} - {}{marker}", choice.text));
            }
        }
    } else {
        for choice in choices {
            if let VlcValue::String(s) = choice.value {
                let marker = if s_value == s { "*" } else { "" };
                out.cli_printf(format!("| {s} - {}{marker}", choice.text));
            }
        }
    }
    out.cli_printf(format!("+----[ end of {name} ]"));
    Ok(())
}

/// Port of `AudioDevice` (`adev`).
pub fn player_audio_device(
    args: &[&str],
    player: &mut dyn PlayerBackend,
    out: &mut dyn CliOutput,
) -> VlcResult<()> {
    if !player.has_aout() {
        return Err(VlcError::NotFound("no audio output".to_string()));
    }

    let cmd = args[0];
    let devices = player.aout_devices_list()?;

    if args.len() > 1 {
        let arg = args[1];
        player.aout_device_set(arg);
        for dev in &devices {
            if dev.id == arg {
                player.osd_message(&format!("Audio device: {}", dev.name));
            }
        }
    } else {
        let cur = player.aout_device_get().unwrap_or_default();
        out.cli_printf(format!("+----[ {cmd} ]"));
        for dev in &devices {
            let marker = if cur == dev.id { " *" } else { "" };
            out.cli_printf(format!("| {} - {}{marker}", dev.id, dev.name));
        }
        out.cli_printf(format!("+----[ end of {cmd} ]"));
    }
    Ok(())
}

/// Port of `AudioChannel` (`achan`).
pub fn player_audio_channel(
    args: &[&str],
    player: &mut dyn PlayerBackend,
    out: &mut dyn CliOutput,
) -> VlcResult<()> {
    if !player.has_aout() {
        return Err(VlcError::NotFound("no audio output".to_string()));
    }

    let cmd = args[0];
    let arg = if args.len() > 1 { args[1] } else { "" };

    if arg.is_empty() {
        let choices = player.aout_get_choices("stereo-mode")?;
        let current = player.aout_get_integer("stereo-mode");

        out.cli_printf(format!("+----[ {cmd} ]"));
        for choice in choices {
            if let VlcValue::Int(val) = choice.value {
                let marker = if current == val { "*" } else { "" };
                out.cli_printf(format!("| {val} - {}{marker}", choice.text));
            }
        }
        out.cli_printf(format!("+----[ end of {cmd} ]"));
    } else {
        player.aout_set_integer("stereo-mode", parse_c_atoi(arg) as i64);
    }
    Ok(())
}

/// Port of `Statistics` (`stats`).
pub fn player_statistics(
    player: &dyn PlayerBackend,
    out: &mut dyn CliOutput,
) -> VlcResult<()> {
    let item = player
        .get_current_media()
        .ok_or_else(|| VlcError::NotFound("no current media".to_string()))?;
    let s = &item.stats;

    out.cli_printf("+----[ begin of statistical info ]".to_string());
    out.cli_printf("+-[Incoming]".to_string());
    out.cli_printf(format!(
        "| input bytes read : {:8.0} KiB",
        s.read_bytes as f32 / 1024.0
    ));
    out.cli_printf(format!(
        "| input bitrate    :   {:6.0} kb/s",
        s.input_bitrate * 8000.0
    ));
    out.cli_printf(format!(
        "| demux bytes read : {:8.0} KiB",
        s.demux_read_bytes as f32 / 1024.0
    ));
    out.cli_printf(format!(
        "| demux bitrate    :   {:6.0} kb/s",
        s.demux_bitrate * 8000.0
    ));
    out.cli_printf(format!(
        "| demux corrupted  :    {:5}",
        s.demux_corrupted
    ));
    out.cli_printf(format!(
        "| discontinuities  :    {:5}",
        s.demux_discontinuity
    ));
    out.cli_printf("|".to_string());

    out.cli_printf("+-[Video Decoding]".to_string());
    out.cli_printf(format!(
        "| video decoded    :    {:5}",
        s.decoded_video
    ));
    out.cli_printf(format!(
        "| frames displayed :    {:5}",
        s.displayed_pictures
    ));
    out.cli_printf(format!(
        "| frames late      :    {:5}",
        s.late_pictures
    ));
    out.cli_printf(format!(
        "| frames lost      :    {:5}",
        s.lost_pictures
    ));
    out.cli_printf("|".to_string());

    out.cli_printf("+-[Audio Decoding]".to_string());
    out.cli_printf(format!(
        "| audio decoded    :    {:5}",
        s.decoded_audio
    ));
    out.cli_printf(format!(
        "| buffers played   :    {:5}",
        s.played_abuffers
    ));
    out.cli_printf(format!(
        "| buffers lost     :    {:5}",
        s.lost_abuffers
    ));
    out.cli_printf("|".to_string());
    out.cli_printf("+----[ end of statistical info ]".to_string());
    Ok(())
}

/// Port of `PlayerStatus` (`status`).
pub fn player_status(player: &dyn PlayerBackend, out: &mut dyn CliOutput) {
    if let Some(item) = player.get_current_media() {
        out.cli_printf(format!("{STATUS_CHANGE}( new input: {} )", item.uri));
    }

    let volume = player.aout_get_volume();
    if volume >= 0.0 {
        out.cli_printf(format!(
            "{STATUS_CHANGE}( audio volume: {} )",
            (volume * 100.0).round() as i64
        ));
    }

    let state = player.get_state();
    let (stnum, stname): (i32, &str) = match state {
        PlayerState::Stopping | PlayerState::Stopped => (5, "stop"),
        PlayerState::Playing => (3, "play"),
        PlayerState::Paused => (4, "pause"),
        PlayerState::Started => (-1, "unknown"),
    };

    out.cli_printf(format!(
        "{STATUS_CHANGE}( {stname} state: {} )",
        stnum as u32
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockPlayer {
        state: PlayerState,
        can_rate: bool,
        can_rew: bool,
        rate: f32,
        time: VlcTick,
        length: VlcTick,
        position: f64,
        recording: bool,
        fullscreen: bool,
        volume: f32,
        volume_steps: i32,
        titles: Vec<PlayerTitle>,
        selected_title: Option<usize>,
        selected_chapter: Option<usize>,
        tracks: Vec<PlayerTrack>,
        media: Option<InputItemInfo>,
        zoom: f32,
        crop: String,
        ratio: String,
        aout_dev: String,
        stereo_mode: i64,
        osd_messages: Vec<String>,
        snapshots: u32,
        next_frames: u32,
    }

    impl Default for MockPlayer {
        fn default() -> Self {
            Self {
                state: PlayerState::Playing,
                can_rate: true,
                can_rew: true,
                rate: 1.0,
                time: vlc_tick_from_sec(30),
                length: vlc_tick_from_sec(120),
                position: 0.25,
                recording: false,
                fullscreen: false,
                volume: 1.0,
                volume_steps: 0,
                titles: vec![PlayerTitle {
                    name: "Main Movie".to_string(),
                    chapter_count: 4,
                }],
                selected_title: Some(0),
                selected_chapter: Some(1),
                tracks: vec![
                    PlayerTrack {
                        id: 1,
                        category: EsCategory::Audio,
                        name: "English".to_string(),
                        selected: true,
                    },
                    PlayerTrack {
                        id: 2,
                        category: EsCategory::Audio,
                        name: "French".to_string(),
                        selected: false,
                    },
                    PlayerTrack {
                        id: 3,
                        category: EsCategory::Video,
                        name: "H264".to_string(),
                        selected: true,
                    },
                ],
                media: Some(InputItemInfo {
                    uri: "file:///media/clip.mkv".to_string(),
                    stats: InputStats {
                        read_bytes: 2048,
                        input_bitrate: 0.125,
                        demux_read_bytes: 1024,
                        demux_bitrate: 0.1,
                        decoded_video: 100,
                        displayed_pictures: 99,
                        decoded_audio: 200,
                        played_abuffers: 198,
                        ..Default::default()
                    },
                }),
                zoom: 1.0,
                crop: "16:9".to_string(),
                ratio: "default".to_string(),
                aout_dev: "hw0".to_string(),
                stereo_mode: 1,
                osd_messages: Vec::new(),
                snapshots: 0,
                next_frames: 0,
            }
        }
    }

    impl PlayerBackend for MockPlayer {
        fn toggle_pause(&mut self) {
            self.state = if self.state == PlayerState::Paused {
                PlayerState::Playing
            } else {
                PlayerState::Paused
            };
        }
        fn can_change_rate(&self) -> bool {
            self.can_rate
        }
        fn can_rewind(&self) -> bool {
            self.can_rew
        }
        fn get_rate(&self) -> f32 {
            self.rate
        }
        fn change_rate(&mut self, rate: f32) {
            self.rate = rate;
        }
        fn increment_rate(&mut self) {
            self.rate *= 2.0;
        }
        fn decrement_rate(&mut self) {
            self.rate *= 0.5;
        }
        fn next_video_frame(&mut self) {
            self.next_frames += 1;
        }
        fn select_prev_chapter(&mut self) {
            if let Some(c) = self.selected_chapter.as_mut() {
                *c = c.saturating_sub(1);
            }
        }
        fn select_next_chapter(&mut self) {
            if let Some(c) = self.selected_chapter.as_mut() {
                *c += 1;
            }
        }
        fn select_chapter_idx(&mut self, idx: usize) {
            self.selected_chapter = Some(idx);
        }
        fn get_selected_chapter_idx(&self) -> Option<usize> {
            self.selected_chapter
        }
        fn select_prev_title(&mut self) {
            if let Some(t) = self.selected_title.as_mut() {
                *t = t.saturating_sub(1);
            }
        }
        fn select_next_title(&mut self) {
            if let Some(t) = self.selected_title.as_mut() {
                *t += 1;
            }
        }
        fn select_title_idx(&mut self, idx: usize) {
            self.selected_title = Some(idx);
        }
        fn get_selected_title_idx(&self) -> Option<usize> {
            self.selected_title
        }
        fn get_selected_title(&self) -> Option<PlayerTitle> {
            self.selected_title.and_then(|i| self.titles.get(i).cloned())
        }
        fn get_title_count(&self) -> usize {
            self.titles.len()
        }
        fn get_time(&self) -> VlcTick {
            self.time
        }
        fn set_time(&mut self, time: VlcTick) {
            self.time = time;
        }
        fn get_length(&self) -> VlcTick {
            self.length
        }
        fn get_position(&self) -> f64 {
            self.position
        }
        fn set_position(&mut self, pos: f64) {
            self.position = pos;
        }
        fn tracks(&self, category: EsCategory) -> Vec<PlayerTrack> {
            self.tracks
                .iter()
                .filter(|t| t.category == category)
                .cloned()
                .collect()
        }
        fn selected_track(&self, category: EsCategory) -> Option<PlayerTrack> {
            self.tracks
                .iter()
                .find(|t| t.category == category && t.selected)
                .cloned()
        }
        fn select_track_exclusive(&mut self, category: EsCategory, id: u64) {
            for t in &mut self.tracks {
                if t.category == category {
                    t.selected = t.id == id;
                }
            }
        }
        fn unselect_track_category(&mut self, category: EsCategory) {
            for t in &mut self.tracks {
                if t.category == category {
                    t.selected = false;
                }
            }
        }
        fn is_recording(&self) -> bool {
            self.recording
        }
        fn set_recording_enabled(&mut self, enabled: bool) {
            self.recording = enabled;
        }
        fn get_state(&self) -> PlayerState {
            self.state
        }
        fn get_current_media(&self) -> Option<InputItemInfo> {
            self.media.clone()
        }
        fn vout_snapshot(&mut self) {
            self.snapshots += 1;
        }
        fn vout_is_fullscreen(&self) -> bool {
            self.fullscreen
        }
        fn vout_set_fullscreen(&mut self, fullscreen: bool) {
            self.fullscreen = fullscreen;
        }
        fn has_vout(&self) -> bool {
            true
        }
        fn vout_set_float(&mut self, var: &str, value: f32) -> VlcResult<()> {
            if var == "zoom" {
                self.zoom = value;
                Ok(())
            } else {
                Err(VlcError::NoVar)
            }
        }
        fn vout_set_string(&mut self, var: &str, value: &str) -> VlcResult<()> {
            match var {
                "crop" => {
                    self.crop = value.to_string();
                    Ok(())
                }
                "aspect-ratio" => {
                    self.ratio = value.to_string();
                    Ok(())
                }
                _ => Err(VlcError::NoVar),
            }
        }
        fn vout_get_float(&self, _var: &str) -> f32 {
            self.zoom
        }
        fn vout_get_string(&self, var: &str) -> Option<String> {
            match var {
                "crop" => Some(self.crop.clone()),
                "aspect-ratio" => Some(self.ratio.clone()),
                _ => None,
            }
        }
        fn vout_get_choices(&self, var: &str) -> VlcResult<Vec<VarChoice>> {
            match var {
                "zoom" => Ok(vec![
                    VarChoice { value: VlcValue::Float(1.0), text: "1:1 Original".to_string() },
                    VarChoice { value: VlcValue::Float(2.0), text: "2:1 Double".to_string() },
                ]),
                "crop" => Ok(vec![VarChoice {
                    value: VlcValue::String("16:9".to_string()),
                    text: "16:9".to_string(),
                }]),
                _ => Ok(Vec::new()),
            }
        }
        fn vout_get_var_text(&self, var: &str) -> Option<String> {
            Some(var.to_string())
        }
        fn has_aout(&self) -> bool {
            true
        }
        fn aout_get_volume(&self) -> f32 {
            self.volume
        }
        fn aout_set_volume(&mut self, volume: f32) {
            self.volume = volume;
        }
        fn aout_increment_volume(&mut self, steps: i32) {
            self.volume_steps += steps;
        }
        fn aout_devices_list(&self) -> VlcResult<Vec<AudioDeviceInfo>> {
            Ok(vec![
                AudioDeviceInfo { id: "hw0".to_string(), name: "Speakers".to_string() },
                AudioDeviceInfo { id: "hdmi".to_string(), name: "HDMI".to_string() },
            ])
        }
        fn aout_device_get(&self) -> Option<String> {
            Some(self.aout_dev.clone())
        }
        fn aout_device_set(&mut self, id: &str) {
            self.aout_dev = id.to_string();
        }
        fn aout_get_integer(&self, _var: &str) -> i64 {
            self.stereo_mode
        }
        fn aout_set_integer(&mut self, _var: &str, value: i64) {
            self.stereo_mode = value;
        }
        fn aout_get_choices(&self, _var: &str) -> VlcResult<Vec<VarChoice>> {
            Ok(vec![
                VarChoice { value: VlcValue::Int(1), text: "Stereo".to_string() },
                VarChoice { value: VlcValue::Int(7), text: "Mono".to_string() },
            ])
        }
        fn osd_message(&mut self, msg: &str) {
            self.osd_messages.push(msg.to_string());
        }
    }

    #[test]
    fn test_parse_float_and_volume_scale() {
        assert_eq!(parse_float("1.5").unwrap(), 1.5);
        assert_eq!(parse_float("-0.25").unwrap(), -0.25);
        assert_eq!(parse_float("0").unwrap(), 0.0);
        assert!(parse_float("0abc").is_err());
        assert!(parse_float("abc").is_err());
        assert!(parse_float("nan").is_err());
        assert!(parse_float("inf").is_err());

        assert_eq!(parse_volume_arg("256").unwrap(), 1.0);
        assert_eq!(parse_volume_arg("512").unwrap(), 2.0);
        assert_eq!(parse_volume_arg("128").unwrap(), 0.5);
        assert_eq!(parse_volume_arg("1").unwrap(), 1.0);
        assert_eq!(parse_volume_arg("0.75").unwrap(), 0.75);
        assert!(parse_volume_arg("2.5").is_err());
        assert!(parse_volume_arg("-0.1").is_err());
    }

    #[test]
    fn test_player_callbacks_state_buffering_position() {
        let mut out = BufferedCliOutput {
            rc_show_pos: true,
            ..BufferedCliOutput::new()
        };
        let mut cli = PlayerCli::register(&out);
        assert!(cli.show_position);
        assert_eq!(cli.position, -1);

        let item = InputItemInfo {
            uri: "file:///movie.mp4".to_string(),
            ..Default::default()
        };
        cli.on_media_changed(Some(&item), &mut out);
        cli.on_state_changed(PlayerState::Playing, &mut out);
        cli.on_buffering_changed(0.5);
        cli.on_rate_changed(1.5, &mut out);
        cli.on_position_changed(vlc_tick_from_sec(12), 0.254, &mut out);
        cli.on_position_changed(vlc_tick_from_sec(13), 0.251, &mut out);
        cli.aout_on_volume_changed(0.8, &mut out);

        assert_eq!(
            out.interface_lines,
            vec![
                "status change: ( new input: file:///movie.mp4 )",
                "status change: ( play state: 2 )",
                "status change: ( new rate: 1.500 )",
                "status change: ( time: 12s )",
                "pos: 25%",
                "status change: ( audio volume: 0.800000 )",
            ]
        );

        cli.deregister();
        assert!(!cli.player_listener_active);
        assert!(!cli.aout_listener_active);
    }

    #[test]
    fn test_seek_and_rate_commands() {
        let mut player = MockPlayer::default();
        let mut out = BufferedCliOutput::new();

        execute_cli_command(&["fastforward"], &mut player, &mut out).unwrap();
        assert_eq!(player.rate, 2.0);
        execute_cli_command(&["rewind"], &mut player, &mut out).unwrap();
        assert_eq!(player.rate, -2.0);
        execute_cli_command(&["rewind"], &mut player, &mut out).unwrap();
        assert_eq!(player.rate, -4.0);
        execute_cli_command(&["normal"], &mut player, &mut out).unwrap();
        assert_eq!(player.rate, 1.0);

        player.can_rate = false;
        player.can_rew = false;
        execute_cli_command(&["fastforward"], &mut player, &mut out).unwrap();
        assert_eq!(player.time, vlc_tick_from_sec(33));
        execute_cli_command(&["rewind"], &mut player, &mut out).unwrap();
        assert_eq!(player.time, vlc_tick_from_sec(30));

        execute_cli_command(&["seek", "+10"], &mut player, &mut out).unwrap();
        assert_eq!(player.time, vlc_tick_from_sec(40));
        execute_cli_command(&["seek", "+10%"], &mut player, &mut out).unwrap();
        assert!((player.position - 0.35).abs() < 1e-9);
        assert!(execute_cli_command(&["seek"], &mut player, &mut out).is_err());
    }

    #[test]
    fn test_tracks_chapters_stats_and_status() {
        assert_eq!(PLAYER_COMMANDS.len(), 37);

        let mut player = MockPlayer::default();
        let mut out = BufferedCliOutput::new();

        execute_cli_command(&["atrack"], &mut player, &mut out).unwrap();
        assert!(out.client_lines.iter().any(|l| l == "| 0 - English *"));
        execute_cli_command(&["atrack", "1"], &mut player, &mut out).unwrap();
        assert_eq!(player.selected_track(EsCategory::Audio).unwrap().id, 2);
        execute_cli_command(&["atrack", "-1"], &mut player, &mut out).unwrap();
        assert!(player.selected_track(EsCategory::Audio).is_none());

        out.client_lines.clear();
        execute_cli_command(&["status"], &mut player, &mut out).unwrap();
        assert_eq!(
            out.client_lines,
            vec![
                "status change: ( new input: file:///media/clip.mkv )",
                "status change: ( audio volume: 100 )",
                "status change: ( play state: 3 )",
            ]
        );

        out.client_lines.clear();
        execute_cli_command(&["stats"], &mut player, &mut out).unwrap();
        assert_eq!(
            out.client_lines.first().map(String::as_str),
            Some("+----[ begin of statistical info ]")
        );
        assert_eq!(
            out.client_lines.last().map(String::as_str),
            Some("+----[ end of statistical info ]")
        );

        execute_cli_command(&["adev", "hdmi"], &mut player, &mut out).unwrap();
        assert_eq!(player.aout_dev, "hdmi");
        assert_eq!(player.osd_messages, vec!["Audio device: HDMI"]);

        execute_cli_command(&["snapshot"], &mut player, &mut out).unwrap();
        execute_cli_command(&["frame"], &mut player, &mut out).unwrap();
        execute_cli_command(&["volup", "2"], &mut player, &mut out).unwrap();
        execute_cli_command(&["voldown"], &mut player, &mut out).unwrap();
        assert_eq!(player.snapshots, 1);
        assert_eq!(player.next_frames, 1);
        assert_eq!(player.volume_steps, 1);

        out.client_lines.clear();
        execute_cli_command(&["is_playing"], &mut player, &mut out).unwrap();
        execute_cli_command(&["get_time"], &mut player, &mut out).unwrap();
        execute_cli_command(&["get_length"], &mut player, &mut out).unwrap();
        execute_cli_command(&["get_title"], &mut player, &mut out).unwrap();
        assert_eq!(out.client_lines, vec!["1", "30", "120", "Main Movie"]);
    }
}
