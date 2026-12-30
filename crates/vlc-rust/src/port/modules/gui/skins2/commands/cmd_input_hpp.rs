//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_input.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/commands/cmd_input.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (GNU General Public License v2.0 or later)

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream header guard mirror (`#ifndef CMD_INPUT_HPP`).
pub const CMD_INPUT_HPP: bool = true;

/// Command type string for `CmdPlay`.
pub const CMD_PLAY_TYPE: &str = "play";
/// Command type string for `CmdPause`.
pub const CMD_PAUSE_TYPE: &str = "pause";
/// Command type string for `CmdStop`.
pub const CMD_STOP_TYPE: &str = "stop";
/// Command type string for `CmdSlower`.
pub const CMD_SLOWER_TYPE: &str = "slower";
/// Command type string for `CmdFaster`.
pub const CMD_FASTER_TYPE: &str = "faster";
/// Command type string for `CmdMute`.
pub const CMD_MUTE_TYPE: &str = "mute";
/// Command type string for `CmdVolumeUp`.
pub const CMD_VOLUME_UP_TYPE: &str = "volume up";
/// Command type string for `CmdVolumeDown`.
pub const CMD_VOLUME_DOWN_TYPE: &str = "volume down";

/// Discrete VLC playback rate steps used by `CmdSlower` and `CmdFaster`.
const RATE_STEPS: &[f32] = &[
    0.03125, 0.0625, 0.125, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0,
];

/// Standard 5% volume step (`vlc_player_aout_IncrementVolume(player, 1, NULL)`).
const VOLUME_STEP: f32 = 0.05;
const VOLUME_MIN: f32 = 0.0;
const VOLUME_MAX: f32 = 2.0;

/// Base interface for skins2 commands (`CmdGeneric` in `cmd_generic.hpp`).
pub trait CmdGeneric {
    /// Executes the command's action (`virtual void execute() = 0`).
    fn execute(&mut self);

    /// Returns the command type identifier (`virtual std::string getType() const`).
    fn get_type(&self) -> &str {
        ""
    }

    /// Checks whether this command may be removed during queue reduction
    /// (`virtual bool checkRemove(CmdGeneric *) const`).
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Enumerated skins2 input command kinds declared in `cmd_input.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputCommandKind {
    Play,
    Pause,
    Stop,
    Slower,
    Faster,
    Mute,
    VolumeUp,
    VolumeDown,
}

impl InputCommandKind {
    /// Returns the upstream `DEFINE_COMMAND` type string for this command.
    pub const fn as_type_str(self) -> &'static str {
        match self {
            Self::Play => CMD_PLAY_TYPE,
            Self::Pause => CMD_PAUSE_TYPE,
            Self::Stop => CMD_STOP_TYPE,
            Self::Slower => CMD_SLOWER_TYPE,
            Self::Faster => CMD_FASTER_TYPE,
            Self::Mute => CMD_MUTE_TYPE,
            Self::VolumeUp => CMD_VOLUME_UP_TYPE,
            Self::VolumeDown => CMD_VOLUME_DOWN_TYPE,
        }
    }

    /// Parses an upstream command type string into an [`InputCommandKind`].
    pub fn from_type_str(kind: &str) -> Option<Self> {
        match kind {
            CMD_PLAY_TYPE => Some(Self::Play),
            CMD_PAUSE_TYPE => Some(Self::Pause),
            CMD_STOP_TYPE => Some(Self::Stop),
            CMD_SLOWER_TYPE => Some(Self::Slower),
            CMD_FASTER_TYPE => Some(Self::Faster),
            CMD_MUTE_TYPE => Some(Self::Mute),
            CMD_VOLUME_UP_TYPE => Some(Self::VolumeUp),
            CMD_VOLUME_DOWN_TYPE => Some(Self::VolumeDown),
            _ => None,
        }
    }
}

/// Playback transport state of the skins2 input controller.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Lightweight pure-Rust representation of `intf_thread_t` playlist/player state
/// driven by `cmd_input.hpp` commands.
#[derive(Debug, Clone, PartialEq)]
pub struct IntfThread {
    pub playlist_count: usize,
    pub current_index: Option<usize>,
    pub playback_state: PlaybackState,
    pub rate: f32,
    pub muted: bool,
    pub volume: f32,
    pub file_dialog_requested: bool,
}

impl Default for IntfThread {
    fn default() -> Self {
        Self {
            playlist_count: 0,
            current_index: None,
            playback_state: PlaybackState::Stopped,
            rate: 1.0,
            muted: false,
            volume: 1.0,
            file_dialog_requested: false,
        }
    }
}

impl IntfThread {
    /// Creates a new `IntfThread` with default playback state (`1.0x` rate, `1.0` volume).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an `IntfThread` pre-populated with `playlist_count` items.
    pub fn with_playlist_count(playlist_count: usize) -> Self {
        Self {
            playlist_count,
            ..Self::default()
        }
    }

    /// Applies an [`InputCommandKind`] transition to this interface state.
    pub fn apply_command(&mut self, kind: InputCommandKind) {
        match kind {
            InputCommandKind::Play => self.play(),
            InputCommandKind::Pause => self.pause(),
            InputCommandKind::Stop => self.stop(),
            InputCommandKind::Slower => self.slower(),
            InputCommandKind::Faster => self.faster(),
            InputCommandKind::Mute => self.toggle_mute(),
            InputCommandKind::VolumeUp => self.adjust_volume(1),
            InputCommandKind::VolumeDown => self.adjust_volume(-1),
        }
    }

    fn play(&mut self) {
        if self.playlist_count == 0 {
            self.file_dialog_requested = true;
            return;
        }
        self.file_dialog_requested = false;
        if self.playback_state == PlaybackState::Stopped {
            self.current_index = Some(0);
        }
        self.playback_state = PlaybackState::Playing;
    }

    fn pause(&mut self) {
        if self.playback_state == PlaybackState::Playing {
            self.playback_state = PlaybackState::Paused;
        }
    }

    fn stop(&mut self) {
        self.playback_state = PlaybackState::Stopped;
        self.current_index = None;
    }

    fn slower(&mut self) {
        if let Some(&prev) = RATE_STEPS.iter().rev().find(|&&r| r < self.rate) {
            self.rate = prev;
        }
    }

    fn faster(&mut self) {
        if let Some(&next) = RATE_STEPS.iter().find(|&&r| r > self.rate) {
            self.rate = next;
        }
    }

    fn toggle_mute(&mut self) {
        self.muted = !self.muted;
    }

    fn adjust_volume(&mut self, delta_steps: i32) {
        let next = self.volume + (delta_steps as f32) * VOLUME_STEP;
        self.volume = (next.clamp(VOLUME_MIN, VOLUME_MAX) * 100.0).round() / 100.0;
    }
}

/// Shared handle to an `IntfThread` (`intf_thread_t *`).
pub type IntfThreadHandle = Arc<Mutex<IntfThread>>;

fn execute_on_intf(intf: Option<&IntfThreadHandle>, kind: InputCommandKind) -> VlcResult<()> {
    let handle = intf.ok_or(VlcError::NoObj)?;
    let mut guard = handle
        .lock()
        .map_err(|_| VlcError::Generic("intf_thread_t mutex poisoned".to_owned()))?;
    guard.apply_command(kind);
    Ok(())
}

/// Rust counterpart to upstream `DEFINE_COMMAND( name, type )` from `cmd_generic.hpp`.
macro_rules! define_input_command {
    ($struct_name:ident, $kind:expr, $type_const:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone)]
        pub struct $struct_name {
            intf: Option<IntfThreadHandle>,
            last_error: Option<VlcError>,
        }

        impl $struct_name {
            /// Constructs a new command bound to `intf` (`Cmd*(intf_thread_t *pIntf)`).
            pub fn new(intf: Option<IntfThreadHandle>) -> Self {
                Self {
                    intf,
                    last_error: None,
                }
            }

            /// Returns the static upstream command type identifier.
            pub const fn command_type() -> &'static str {
                $type_const
            }

            /// Returns the attached interface handle, if any.
            pub fn intf(&self) -> Option<&IntfThreadHandle> {
                self.intf.as_ref()
            }

            /// Returns the error from the most recent `CmdGeneric::execute` call, if any.
            pub fn last_error(&self) -> Option<&VlcError> {
                self.last_error.as_ref()
            }

            /// Executes the command against the attached interface handle.
            pub fn try_execute(&mut self) -> VlcResult<()> {
                execute_on_intf(self.intf.as_ref(), $kind)
            }
        }

        impl CmdGeneric for $struct_name {
            fn execute(&mut self) {
                match self.try_execute() {
                    Ok(()) => self.last_error = None,
                    Err(err) => self.last_error = Some(err),
                }
            }

            fn get_type(&self) -> &str {
                $type_const
            }
        }
    };
}

define_input_command!(
    CmdPlay,
    InputCommandKind::Play,
    CMD_PLAY_TYPE,
    "Command to start or resume playback (`DEFINE_COMMAND( Play, \"play\" )`)."
);
define_input_command!(
    CmdPause,
    InputCommandKind::Pause,
    CMD_PAUSE_TYPE,
    "Command to pause playback (`DEFINE_COMMAND( Pause, \"pause\" )`)."
);
define_input_command!(
    CmdStop,
    InputCommandKind::Stop,
    CMD_STOP_TYPE,
    "Command to stop playback (`DEFINE_COMMAND( Stop, \"stop\" )`)."
);
define_input_command!(
    CmdSlower,
    InputCommandKind::Slower,
    CMD_SLOWER_TYPE,
    "Command to decrease playback speed (`DEFINE_COMMAND( Slower, \"slower\" )`)."
);
define_input_command!(
    CmdFaster,
    InputCommandKind::Faster,
    CMD_FASTER_TYPE,
    "Command to increase playback speed (`DEFINE_COMMAND( Faster, \"faster\" )`)."
);
define_input_command!(
    CmdMute,
    InputCommandKind::Mute,
    CMD_MUTE_TYPE,
    "Command to toggle audio mute (`DEFINE_COMMAND( Mute, \"mute\" )`)."
);
define_input_command!(
    CmdVolumeUp,
    InputCommandKind::VolumeUp,
    CMD_VOLUME_UP_TYPE,
    "Command to increment audio volume (`DEFINE_COMMAND( VolumeUp, \"volume up\" )`)."
);
define_input_command!(
    CmdVolumeDown,
    InputCommandKind::VolumeDown,
    CMD_VOLUME_DOWN_TYPE,
    "Command to decrement audio volume (`DEFINE_COMMAND( VolumeDown, \"volume down\" )`)."
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_types_match_upstream_definitions() {
        assert!(CMD_INPUT_HPP);
        assert_eq!(CmdPlay::command_type(), "play");
        assert_eq!(CmdPause::command_type(), "pause");
        assert_eq!(CmdStop::command_type(), "stop");
        assert_eq!(CmdSlower::command_type(), "slower");
        assert_eq!(CmdFaster::command_type(), "faster");
        assert_eq!(CmdMute::command_type(), "mute");
        assert_eq!(CmdVolumeUp::command_type(), "volume up");
        assert_eq!(CmdVolumeDown::command_type(), "volume down");

        let play = CmdPlay::new(None);
        assert_eq!(play.get_type(), "play");
        assert!(play.check_remove(&CmdStop::new(None)));
        assert_eq!(InputCommandKind::from_type_str("volume up"), Some(InputCommandKind::VolumeUp));
        assert_eq!(InputCommandKind::from_type_str("unknown"), None);
    }

    #[test]
    fn transport_commands_update_playlist_and_playback_state() {
        let empty_intf = Arc::new(Mutex::new(IntfThread::new()));
        let mut play_empty = CmdPlay::new(Some(Arc::clone(&empty_intf)));
        assert_eq!(play_empty.try_execute(), Ok(()));
        assert!(empty_intf.lock().unwrap().file_dialog_requested);
        assert_eq!(empty_intf.lock().unwrap().playback_state, PlaybackState::Stopped);

        let intf = Arc::new(Mutex::new(IntfThread::with_playlist_count(3)));
        let mut play = CmdPlay::new(Some(Arc::clone(&intf)));
        let mut pause = CmdPause::new(Some(Arc::clone(&intf)));
        let mut stop = CmdStop::new(Some(Arc::clone(&intf)));

        CmdGeneric::execute(&mut play);
        {
            let guard = intf.lock().unwrap();
            assert_eq!(guard.playback_state, PlaybackState::Playing);
            assert_eq!(guard.current_index, Some(0));
            assert!(!guard.file_dialog_requested);
        }

        CmdGeneric::execute(&mut pause);
        assert_eq!(intf.lock().unwrap().playback_state, PlaybackState::Paused);

        CmdGeneric::execute(&mut play);
        assert_eq!(intf.lock().unwrap().playback_state, PlaybackState::Playing);

        CmdGeneric::execute(&mut stop);
        {
            let guard = intf.lock().unwrap();
            assert_eq!(guard.playback_state, PlaybackState::Stopped);
            assert_eq!(guard.current_index, None);
        }
    }

    #[test]
    fn rate_and_audio_commands_clamp_and_toggle_correctly() {
        let intf = Arc::new(Mutex::new(IntfThread::new()));
        let mut slower = CmdSlower::new(Some(Arc::clone(&intf)));
        let mut faster = CmdFaster::new(Some(Arc::clone(&intf)));
        let mut mute = CmdMute::new(Some(Arc::clone(&intf)));
        let mut vol_up = CmdVolumeUp::new(Some(Arc::clone(&intf)));
        let mut vol_down = CmdVolumeDown::new(Some(Arc::clone(&intf)));

        CmdGeneric::execute(&mut slower);
        assert_eq!(intf.lock().unwrap().rate, 0.75);
        CmdGeneric::execute(&mut faster);
        assert_eq!(intf.lock().unwrap().rate, 1.0);
        CmdGeneric::execute(&mut faster);
        assert_eq!(intf.lock().unwrap().rate, 1.5);

        CmdGeneric::execute(&mut mute);
        assert!(intf.lock().unwrap().muted);
        CmdGeneric::execute(&mut mute);
        assert!(!intf.lock().unwrap().muted);

        CmdGeneric::execute(&mut vol_up);
        assert!((intf.lock().unwrap().volume - 1.05).abs() < 1e-6);
        CmdGeneric::execute(&mut vol_down);
        assert!((intf.lock().unwrap().volume - 1.0).abs() < 1e-6);
    }

    #[test]
    fn detached_command_reports_no_obj_error() {
        let mut cmd = CmdVolumeUp::new(None);
        assert_eq!(cmd.try_execute(), Err(VlcError::NoObj));
        CmdGeneric::execute(&mut cmd);
        assert_eq!(cmd.last_error(), Some(&VlcError::NoObj));
    }
}
