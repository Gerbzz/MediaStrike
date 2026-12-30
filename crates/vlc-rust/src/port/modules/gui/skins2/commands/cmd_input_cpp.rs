//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_input.cpp`
//! (and command definitions from `modules/gui/skins2/commands/cmd_input.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/commands/cmd_input.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later

use crate::prelude::*;
use std::fmt;

/// Volume change step size per command invocation (`1` step in `vlc_player_aout_*Volume`,
/// matching VLC's 5% per-step default).
pub const SKINS_VOLUME_STEP_COUNT: i32 = 1;
pub const SKINS_VOLUME_STEP_DELTA: f32 = 0.05;
pub const SKINS_VOLUME_MIN: f32 = 0.0;
pub const SKINS_VOLUME_MAX: f32 = 2.0;

/// Playback rate bounds and multiplier step matching VLC player rate stepping.
pub const SKINS_RATE_MIN: f32 = 0.03125;
pub const SKINS_RATE_MAX: f32 = 32.0;
pub const SKINS_RATE_STEP_FACTOR: f32 = 2.0;

/// Command type strings defined by `DEFINE_COMMAND` in `cmd_input.hpp`.
pub const CMD_TYPE_PLAY: &str = "play";
pub const CMD_TYPE_PAUSE: &str = "pause";
pub const CMD_TYPE_STOP: &str = "stop";
pub const CMD_TYPE_SLOWER: &str = "slower";
pub const CMD_TYPE_FASTER: &str = "faster";
pub const CMD_TYPE_MUTE: &str = "mute";
pub const CMD_TYPE_VOLUME_UP: &str = "volume up";
pub const CMD_TYPE_VOLUME_DOWN: &str = "volume down";

/// Player playback state corresponding to `vlc_player_state`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputPlaybackState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Interface mirroring `CmdGeneric` from `modules/gui/skins2/commands/cmd_generic.hpp`.
pub trait SkinsCommand {
    /// Executes the command against the skins2 input/playlist context.
    fn execute(&self, ctx: &mut dyn InputCommandContext) -> VlcResult<()>;

    /// Returns the static command type identifier string (e.g. `"play"`, `"volume up"`).
    fn command_type(&self) -> &'static str;

    /// Queue-reduction predicate (`CmdGeneric::checkRemove`). Defaults to `true`.
    fn check_remove(&self) -> bool {
        true
    }
}

/// Abstraction over the VLC playlist, player, and skins2 dialog subsystem used by
/// `cmd_input.cpp`.
pub trait InputCommandContext {
    /// `vlc_playlist_Lock(getPL())`
    fn lock_playlist(&mut self) -> VlcResult<()>;

    /// `vlc_playlist_Unlock(getPL())`
    fn unlock_playlist(&mut self);

    /// `vlc_playlist_Count(getPL())`
    fn playlist_count(&self) -> usize;

    /// `vlc_player_IsStarted(vlc_playlist_GetPlayer(getPL()))`
    fn player_is_started(&self) -> bool;

    /// `vlc_playlist_Resume(getPL())`
    fn playlist_resume(&mut self) -> VlcResult<()>;

    /// `vlc_playlist_PlayAt(getPL(), index)`
    fn playlist_play_at(&mut self, index: usize) -> VlcResult<()>;

    /// `vlc_playlist_Pause(getPL())`
    fn playlist_pause(&mut self) -> VlcResult<()>;

    /// `vlc_playlist_Stop(getPL())`
    fn playlist_stop(&mut self) -> VlcResult<()>;

    /// `vlc_playlist_GoTo(getPL(), index)` (`-1` deselects current item)
    fn playlist_go_to(&mut self, index: isize) -> VlcResult<()>;

    /// `vlc_player_DecrementRate(player)`
    fn player_decrement_rate(&mut self) -> VlcResult<()>;

    /// `vlc_player_IncrementRate(player)`
    fn player_increment_rate(&mut self) -> VlcResult<()>;

    /// `vlc_player_aout_ToggleMute(player)`
    fn player_aout_toggle_mute(&mut self) -> VlcResult<()>;

    /// `vlc_player_aout_IncrementVolume(player, steps, NULL)`
    fn player_aout_increment_volume(&mut self, steps: i32) -> VlcResult<()>;

    /// `vlc_player_aout_DecrementVolume(player, steps, NULL)`
    fn player_aout_decrement_volume(&mut self, steps: i32) -> VlcResult<()>;

    /// `CmdDlgFile(getIntf()).execute()`
    fn show_file_dialog(&mut self) -> VlcResult<()>;
}

/// Runs `f` while the playlist lock is held, ensuring `unlock_playlist` always runs.
fn with_playlist_lock<T>(
    ctx: &mut dyn InputCommandContext,
    f: impl FnOnce(&mut dyn InputCommandContext) -> VlcResult<T>,
) -> VlcResult<T> {
    ctx.lock_playlist()?;
    let result = f(ctx);
    ctx.unlock_playlist();
    result
}

/// `CmdPlay` — plays/resumes the playlist or opens the file dialog if empty.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct CmdPlay;

impl SkinsCommand for CmdPlay {
    fn execute(&self, ctx: &mut dyn InputCommandContext) -> VlcResult<()> {
        ctx.lock_playlist()?;
        let is_empty = ctx.playlist_count() == 0;
        if !is_empty {
            let res = if ctx.player_is_started() {
                ctx.playlist_resume()
            } else {
                ctx.playlist_play_at(0)
            };
            ctx.unlock_playlist();
            res
        } else {
            // Mirror upstream: unlock playlist BEFORE invoking CmdDlgFile.
            ctx.unlock_playlist();
            ctx.show_file_dialog()
        }
    }

    fn command_type(&self) -> &'static str {
        CMD_TYPE_PLAY
    }
}

/// `CmdPause` — pauses playback on the playlist.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct CmdPause;

impl SkinsCommand for CmdPause {
    fn execute(&self, ctx: &mut dyn InputCommandContext) -> VlcResult<()> {
        with_playlist_lock(ctx, |c| c.playlist_pause())
    }

    fn command_type(&self) -> &'static str {
        CMD_TYPE_PAUSE
    }
}

/// `CmdStop` — stops playback and resets the current playlist item to `-1`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct CmdStop;

impl SkinsCommand for CmdStop {
    fn execute(&self, ctx: &mut dyn InputCommandContext) -> VlcResult<()> {
        with_playlist_lock(ctx, |c| {
            c.playlist_stop()?;
            c.playlist_go_to(-1)
        })
    }

    fn command_type(&self) -> &'static str {
        CMD_TYPE_STOP
    }
}

/// `CmdSlower` — decrements the player playback rate.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct CmdSlower;

impl SkinsCommand for CmdSlower {
    fn execute(&self, ctx: &mut dyn InputCommandContext) -> VlcResult<()> {
        with_playlist_lock(ctx, |c| c.player_decrement_rate())
    }

    fn command_type(&self) -> &'static str {
        CMD_TYPE_SLOWER
    }
}

/// `CmdFaster` — increments the player playback rate.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct CmdFaster;

impl SkinsCommand for CmdFaster {
    fn execute(&self, ctx: &mut dyn InputCommandContext) -> VlcResult<()> {
        with_playlist_lock(ctx, |c| c.player_increment_rate())
    }

    fn command_type(&self) -> &'static str {
        CMD_TYPE_FASTER
    }
}

/// `CmdMute` — toggles audio output mute on the active player.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct CmdMute;

impl SkinsCommand for CmdMute {
    fn execute(&self, ctx: &mut dyn InputCommandContext) -> VlcResult<()> {
        with_playlist_lock(ctx, |c| c.player_aout_toggle_mute())
    }

    fn command_type(&self) -> &'static str {
        CMD_TYPE_MUTE
    }
}

/// `CmdVolumeUp` — increments audio output volume by 1 step.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct CmdVolumeUp;

impl SkinsCommand for CmdVolumeUp {
    fn execute(&self, ctx: &mut dyn InputCommandContext) -> VlcResult<()> {
        with_playlist_lock(ctx, |c| {
            c.player_aout_increment_volume(SKINS_VOLUME_STEP_COUNT)
        })
    }

    fn command_type(&self) -> &'static str {
        CMD_TYPE_VOLUME_UP
    }
}

/// `CmdVolumeDown` — decrements audio output volume by 1 step.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct CmdVolumeDown;

impl SkinsCommand for CmdVolumeDown {
    fn execute(&self, ctx: &mut dyn InputCommandContext) -> VlcResult<()> {
        with_playlist_lock(ctx, |c| {
            c.player_aout_decrement_volume(SKINS_VOLUME_STEP_COUNT)
        })
    }

    fn command_type(&self) -> &'static str {
        CMD_TYPE_VOLUME_DOWN
    }
}

/// Typed enumeration of all input commands in `cmd_input.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputCommand {
    Play,
    Pause,
    Stop,
    Slower,
    Faster,
    Mute,
    VolumeUp,
    VolumeDown,
}

impl InputCommand {
    /// Parses a skins2 command string into an [`InputCommand`].
    pub fn from_type(cmd_type: &str) -> Option<Self> {
        match cmd_type {
            CMD_TYPE_PLAY => Some(Self::Play),
            CMD_TYPE_PAUSE => Some(Self::Pause),
            CMD_TYPE_STOP => Some(Self::Stop),
            CMD_TYPE_SLOWER => Some(Self::Slower),
            CMD_TYPE_FASTER => Some(Self::Faster),
            CMD_TYPE_MUTE => Some(Self::Mute),
            CMD_TYPE_VOLUME_UP => Some(Self::VolumeUp),
            CMD_TYPE_VOLUME_DOWN => Some(Self::VolumeDown),
            _ => None,
        }
    }

    /// Returns the skins2 command string for this variant.
    pub const fn as_type(self) -> &'static str {
        match self {
            Self::Play => CMD_TYPE_PLAY,
            Self::Pause => CMD_TYPE_PAUSE,
            Self::Stop => CMD_TYPE_STOP,
            Self::Slower => CMD_TYPE_SLOWER,
            Self::Faster => CMD_TYPE_FASTER,
            Self::Mute => CMD_TYPE_MUTE,
            Self::VolumeUp => CMD_TYPE_VOLUME_UP,
            Self::VolumeDown => CMD_TYPE_VOLUME_DOWN,
        }
    }
}

impl fmt::Display for InputCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_type())
    }
}

impl SkinsCommand for InputCommand {
    fn execute(&self, ctx: &mut dyn InputCommandContext) -> VlcResult<()> {
        match self {
            Self::Play => CmdPlay.execute(ctx),
            Self::Pause => CmdPause.execute(ctx),
            Self::Stop => CmdStop.execute(ctx),
            Self::Slower => CmdSlower.execute(ctx),
            Self::Faster => CmdFaster.execute(ctx),
            Self::Mute => CmdMute.execute(ctx),
            Self::VolumeUp => CmdVolumeUp.execute(ctx),
            Self::VolumeDown => CmdVolumeDown.execute(ctx),
        }
    }

    fn command_type(&self) -> &'static str {
        self.as_type()
    }
}

/// Self-contained pure-Rust state machine implementing [`InputCommandContext`]
/// with faithful playlist, player, rate, volume, mute, lock, and dialog tracking.
#[derive(Debug, Clone)]
pub struct SkinsInputState {
    pub items: Vec<String>,
    pub current_index: Option<usize>,
    pub playback_state: InputPlaybackState,
    pub rate: f32,
    pub volume: f32,
    pub muted: bool,
    pub playlist_locked: bool,
    pub file_dialog_opened_count: usize,
    pub file_dialog_saw_locked_playlist: bool,
}

impl Default for SkinsInputState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            current_index: None,
            playback_state: InputPlaybackState::Stopped,
            rate: 1.0,
            volume: 1.0,
            muted: false,
            playlist_locked: false,
            file_dialog_opened_count: 0,
            file_dialog_saw_locked_playlist: false,
        }
    }
}

impl SkinsInputState {
    pub fn with_items(items: Vec<String>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }

    fn ensure_locked(&self) -> VlcResult<()> {
        if self.playlist_locked {
            Ok(())
        } else {
            Err(VlcError::Generic(
                "playlist operation requires playlist lock".to_string(),
            ))
        }
    }
}

impl InputCommandContext for SkinsInputState {
    fn lock_playlist(&mut self) -> VlcResult<()> {
        if self.playlist_locked {
            return Err(VlcError::Generic("playlist already locked".to_string()));
        }
        self.playlist_locked = true;
        Ok(())
    }

    fn unlock_playlist(&mut self) {
        self.playlist_locked = false;
    }

    fn playlist_count(&self) -> usize {
        self.items.len()
    }

    fn player_is_started(&self) -> bool {
        self.playback_state != InputPlaybackState::Stopped
    }

    fn playlist_resume(&mut self) -> VlcResult<()> {
        self.ensure_locked()?;
        if self.items.is_empty() {
            return Err(VlcError::NotFound("playlist is empty".to_string()));
        }
        self.playback_state = InputPlaybackState::Playing;
        Ok(())
    }

    fn playlist_play_at(&mut self, index: usize) -> VlcResult<()> {
        self.ensure_locked()?;
        if index >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist index {index} out of bounds (len={})",
                self.items.len()
            )));
        }
        self.current_index = Some(index);
        self.playback_state = InputPlaybackState::Playing;
        Ok(())
    }

    fn playlist_pause(&mut self) -> VlcResult<()> {
        self.ensure_locked()?;
        if self.playback_state == InputPlaybackState::Playing {
            self.playback_state = InputPlaybackState::Paused;
        }
        Ok(())
    }

    fn playlist_stop(&mut self) -> VlcResult<()> {
        self.ensure_locked()?;
        self.playback_state = InputPlaybackState::Stopped;
        Ok(())
    }

    fn playlist_go_to(&mut self, index: isize) -> VlcResult<()> {
        self.ensure_locked()?;
        if index < 0 {
            self.current_index = None;
            return Ok(());
        }
        let idx = index as usize;
        if idx >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist index {idx} out of bounds (len={})",
                self.items.len()
            )));
        }
        self.current_index = Some(idx);
        Ok(())
    }

    fn player_decrement_rate(&mut self) -> VlcResult<()> {
        self.ensure_locked()?;
        self.rate = (self.rate / SKINS_RATE_STEP_FACTOR).max(SKINS_RATE_MIN);
        Ok(())
    }

    fn player_increment_rate(&mut self) -> VlcResult<()> {
        self.ensure_locked()?;
        self.rate = (self.rate * SKINS_RATE_STEP_FACTOR).min(SKINS_RATE_MAX);
        Ok(())
    }

    fn player_aout_toggle_mute(&mut self) -> VlcResult<()> {
        self.ensure_locked()?;
        self.muted = !self.muted;
        Ok(())
    }

    fn player_aout_increment_volume(&mut self, steps: i32) -> VlcResult<()> {
        self.ensure_locked()?;
        let delta = steps.max(0) as f32 * SKINS_VOLUME_STEP_DELTA;
        self.volume = (self.volume + delta).clamp(SKINS_VOLUME_MIN, SKINS_VOLUME_MAX);
        Ok(())
    }

    fn player_aout_decrement_volume(&mut self, steps: i32) -> VlcResult<()> {
        self.ensure_locked()?;
        let delta = steps.max(0) as f32 * SKINS_VOLUME_STEP_DELTA;
        self.volume = (self.volume - delta).clamp(SKINS_VOLUME_MIN, SKINS_VOLUME_MAX);
        Ok(())
    }

    fn show_file_dialog(&mut self) -> VlcResult<()> {
        if self.playlist_locked {
            self.file_dialog_saw_locked_playlist = true;
        }
        self.file_dialog_opened_count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_on_empty_playlist_unlocks_before_opening_file_dialog() {
        let mut state = SkinsInputState::default();
        CmdPlay.execute(&mut state).expect("CmdPlay should succeed");

        assert_eq!(state.file_dialog_opened_count, 1);
        assert!(!state.file_dialog_saw_locked_playlist);
        assert!(!state.playlist_locked);
        assert_eq!(state.playback_state, InputPlaybackState::Stopped);
        assert_eq!(CmdPlay.command_type(), "play");
    }

    #[test]
    fn play_pause_resume_and_stop_lifecycle() {
        let mut state = SkinsInputState::with_items(vec!["track1.mp3".to_string()]);

        // Not started -> PlayAt(0)
        CmdPlay.execute(&mut state).expect("initial play");
        assert_eq!(state.current_index, Some(0));
        assert_eq!(state.playback_state, InputPlaybackState::Playing);
        assert!(!state.playlist_locked);

        // Pause -> Paused
        CmdPause.execute(&mut state).expect("pause");
        assert_eq!(state.playback_state, InputPlaybackState::Paused);
        assert!(!state.playlist_locked);

        // Started & Paused -> Resume
        CmdPlay.execute(&mut state).expect("resume");
        assert_eq!(state.playback_state, InputPlaybackState::Playing);

        // Stop -> Stopped and GoTo(-1) clears current_index
        CmdStop.execute(&mut state).expect("stop");
        assert_eq!(state.playback_state, InputPlaybackState::Stopped);
        assert_eq!(state.current_index, None);
        assert!(!state.playlist_locked);
    }

    #[test]
    fn rate_volume_and_mute_commands_update_state_and_clamp() {
        let mut state = SkinsInputState::default();

        CmdFaster.execute(&mut state).expect("faster");
        assert!((state.rate - 2.0).abs() < f32::EPSILON);
        CmdSlower.execute(&mut state).expect("slower");
        assert!((state.rate - 1.0).abs() < f32::EPSILON);

        CmdMute.execute(&mut state).expect("mute on");
        assert!(state.muted);
        CmdMute.execute(&mut state).expect("mute off");
        assert!(!state.muted);

        CmdVolumeUp.execute(&mut state).expect("volume up");
        assert!((state.volume - 1.05).abs() < 1e-5);
        CmdVolumeDown.execute(&mut state).expect("volume down");
        assert!((state.volume - 1.0).abs() < 1e-5);

        for _ in 0..30 {
            CmdVolumeDown.execute(&mut state).expect("clamp min");
        }
        assert!((state.volume - SKINS_VOLUME_MIN).abs() < 1e-5);
        assert!(!state.playlist_locked);
    }

    #[test]
    fn command_type_roundtrip_covers_all_eight_commands() {
        let pairs = [
            ("play", InputCommand::Play),
            ("pause", InputCommand::Pause),
            ("stop", InputCommand::Stop),
            ("slower", InputCommand::Slower),
            ("faster", InputCommand::Faster),
            ("mute", InputCommand::Mute),
            ("volume up", InputCommand::VolumeUp),
            ("volume down", InputCommand::VolumeDown),
        ];
        for (name, expected) in pairs {
            let parsed = InputCommand::from_type(name).expect("valid command type");
            assert_eq!(parsed, expected);
            assert_eq!(parsed.command_type(), name);
            assert!(parsed.check_remove());
        }
        assert_eq!(InputCommand::from_type("unknown"), None);
    }
}
