//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_snapshot.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/skins2/commands/cmd_snapshot.cpp`
//! - Companion header: `modules/gui/skins2/commands/cmd_snapshot.hpp`
//! - Copyright (C) 2006-2009 the VideoLAN team (Olivier Teulière <ipkiss@via.ecp.fr>)
//! - License: GPL-2.0-or-later (compatible with VLC upstream licensing;
//!   see upstream LGPL-2.1-or-later / GPL-2.0-or-later notices).
//!
//! Implements the three skins2 player action commands:
//! - [`CmdSnapshot`] (`"snapshot"`): captures a video output snapshot via `vlc_player_vout_Snapshot`.
//! - [`CmdToggleRecord`] (`"togglerecord"`): toggles stream recording via `vlc_player_ToggleRecording`.
//! - [`CmdNextFrame`] (`"nextframe"`): advances playback by one video frame via `vlc_player_NextVideoFrame`.

use std::fmt;

use crate::prelude::*;

/// Upstream command type identifier for [`CmdSnapshot`].
pub const CMD_SNAPSHOT_TYPE: &str = "snapshot";

/// Upstream command type identifier for [`CmdToggleRecord`].
pub const CMD_TOGGLE_RECORD_TYPE: &str = "togglerecord";

/// Upstream command type identifier for [`CmdNextFrame`].
pub const CMD_NEXT_FRAME_TYPE: &str = "nextframe";

/// Player operations invoked by `cmd_snapshot.cpp` (`vlc_player_t`).
pub trait SkinPlayer {
    /// Mirrors `vlc_player_vout_Snapshot(player)`.
    fn vout_snapshot(&mut self) -> VlcResult<()>;

    /// Mirrors `vlc_player_ToggleRecording(player)`.
    fn toggle_recording(&mut self) -> VlcResult<()>;

    /// Mirrors `vlc_player_NextVideoFrame(player)`.
    fn next_video_frame(&mut self) -> VlcResult<()>;
}

/// Playlist/player lookup context mirroring `vlc_playlist_GetPlayer(getPL())`.
pub trait SkinPlaylistContext {
    /// Returns the active player bound to the skins2 playlist, if available.
    fn playlist_get_player(&mut self) -> Option<&mut dyn SkinPlayer>;
}

/// Base command contract mirroring `CmdGeneric` from `cmd_generic.hpp`.
pub trait Skins2Command: fmt::Debug {
    /// Executes the command against the skins2 playlist/player context.
    fn execute(&mut self, ctx: &mut dyn SkinPlaylistContext) -> VlcResult<()>;

    /// Returns the upstream command type string (e.g. `"snapshot"`).
    fn get_type(&self) -> &'static str;

    /// Queue-reduction check mirroring `CmdGeneric::checkRemove`.
    fn check_remove(&self, _other: &dyn Skins2Command) -> bool {
        true
    }
}

/// Enumerated variant of the snapshot/record/next-frame commands in `cmd_snapshot.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SnapshotCommandKind {
    Snapshot,
    ToggleRecord,
    NextFrame,
}

impl SnapshotCommandKind {
    /// Parses an upstream skins2 command type string into a [`SnapshotCommandKind`].
    pub fn from_type_name(name: &str) -> Option<Self> {
        match name {
            CMD_SNAPSHOT_TYPE => Some(Self::Snapshot),
            CMD_TOGGLE_RECORD_TYPE => Some(Self::ToggleRecord),
            CMD_NEXT_FRAME_TYPE => Some(Self::NextFrame),
            _ => None,
        }
    }

    /// Returns the upstream skins2 command type string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Snapshot => CMD_SNAPSHOT_TYPE,
            Self::ToggleRecord => CMD_TOGGLE_RECORD_TYPE,
            Self::NextFrame => CMD_NEXT_FRAME_TYPE,
        }
    }

    /// Dispatches the command on the player returned by `ctx.playlist_get_player()`.
    pub fn dispatch(self, ctx: &mut dyn SkinPlaylistContext) -> VlcResult<()> {
        let player = ctx.playlist_get_player().ok_or(VlcError::NoObj)?;
        match self {
            Self::Snapshot => player.vout_snapshot(),
            Self::ToggleRecord => player.toggle_recording(),
            Self::NextFrame => player.next_video_frame(),
        }
    }
}

/// Command to take a video snapshot (`DEFINE_COMMAND(Snapshot, "snapshot")`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct CmdSnapshot;

impl CmdSnapshot {
    /// Creates a new [`CmdSnapshot`].
    pub const fn new() -> Self {
        Self
    }

    /// Executes `vlc_player_vout_Snapshot(vlc_playlist_GetPlayer(getPL()))`.
    pub fn execute_on(&self, ctx: &mut dyn SkinPlaylistContext) -> VlcResult<()> {
        SnapshotCommandKind::Snapshot.dispatch(ctx)
    }
}

impl Skins2Command for CmdSnapshot {
    fn execute(&mut self, ctx: &mut dyn SkinPlaylistContext) -> VlcResult<()> {
        self.execute_on(ctx)
    }

    fn get_type(&self) -> &'static str {
        CMD_SNAPSHOT_TYPE
    }
}

/// Command to toggle recording (`DEFINE_COMMAND(ToggleRecord, "togglerecord")`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct CmdToggleRecord;

impl CmdToggleRecord {
    /// Creates a new [`CmdToggleRecord`].
    pub const fn new() -> Self {
        Self
    }

    /// Executes `vlc_player_ToggleRecording(vlc_playlist_GetPlayer(getPL()))`.
    pub fn execute_on(&self, ctx: &mut dyn SkinPlaylistContext) -> VlcResult<()> {
        SnapshotCommandKind::ToggleRecord.dispatch(ctx)
    }
}

impl Skins2Command for CmdToggleRecord {
    fn execute(&mut self, ctx: &mut dyn SkinPlaylistContext) -> VlcResult<()> {
        self.execute_on(ctx)
    }

    fn get_type(&self) -> &'static str {
        CMD_TOGGLE_RECORD_TYPE
    }
}

/// Command to advance to the next video frame (`DEFINE_COMMAND(NextFrame, "nextframe")`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct CmdNextFrame;

impl CmdNextFrame {
    /// Creates a new [`CmdNextFrame`].
    pub const fn new() -> Self {
        Self
    }

    /// Executes `vlc_player_NextVideoFrame(vlc_playlist_GetPlayer(getPL()))`.
    pub fn execute_on(&self, ctx: &mut dyn SkinPlaylistContext) -> VlcResult<()> {
        SnapshotCommandKind::NextFrame.dispatch(ctx)
    }
}

impl Skins2Command for CmdNextFrame {
    fn execute(&mut self, ctx: &mut dyn SkinPlaylistContext) -> VlcResult<()> {
        self.execute_on(ctx)
    }

    fn get_type(&self) -> &'static str {
        CMD_NEXT_FRAME_TYPE
    }
}

/// Recorded player action produced during execution of skins2 snapshot/player commands.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerActionEvent {
    VoutSnapshot { sequence: u64 },
    RecordingToggled { recording: bool },
    NextVideoFrame { frame_steps: u64 },
}

/// Concrete pure-Rust player state implementing [`SkinPlayer`] and [`SkinPlaylistContext`].
///
/// Tracks snapshot requests, recording state, frame-step count, and player attachment
/// so skins2 commands can be executed and verified deterministically without FFI.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Skins2PlayerState {
    pub player_attached: bool,
    pub has_vout: bool,
    pub recording: bool,
    pub snapshot_count: u64,
    pub frame_step_count: u64,
    pub last_action_tick: VlcTick,
    pub events: Vec<PlayerActionEvent>,
}

impl Default for Skins2PlayerState {
    fn default() -> Self {
        Self {
            player_attached: true,
            has_vout: true,
            recording: false,
            snapshot_count: 0,
            frame_step_count: 0,
            last_action_tick: VLC_TICK_INVALID,
            events: Vec::new(),
        }
    }
}

impl Skins2PlayerState {
    /// Creates a new attached player state with active video output.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a detached playlist context where `vlc_playlist_GetPlayer` yields `None`.
    pub fn detached() -> Self {
        Self {
            player_attached: false,
            ..Self::default()
        }
    }
}

impl SkinPlayer for Skins2PlayerState {
    fn vout_snapshot(&mut self) -> VlcResult<()> {
        if !self.has_vout {
            return Err(VlcError::NoObj);
        }
        self.snapshot_count = self.snapshot_count.saturating_add(1);
        self.events.push(PlayerActionEvent::VoutSnapshot {
            sequence: self.snapshot_count,
        });
        Ok(())
    }

    fn toggle_recording(&mut self) -> VlcResult<()> {
        self.recording = !self.recording;
        self.events.push(PlayerActionEvent::RecordingToggled {
            recording: self.recording,
        });
        Ok(())
    }

    fn next_video_frame(&mut self) -> VlcResult<()> {
        if !self.has_vout {
            return Err(VlcError::NoObj);
        }
        self.frame_step_count = self.frame_step_count.saturating_add(1);
        self.events.push(PlayerActionEvent::NextVideoFrame {
            frame_steps: self.frame_step_count,
        });
        Ok(())
    }
}

impl SkinPlaylistContext for Skins2PlayerState {
    fn playlist_get_player(&mut self) -> Option<&mut dyn SkinPlayer> {
        if self.player_attached {
            Some(self)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_types_and_lookup_match_upstream() {
        let snap = CmdSnapshot::new();
        let rec = CmdToggleRecord::new();
        let next = CmdNextFrame::new();

        assert_eq!(snap.get_type(), "snapshot");
        assert_eq!(rec.get_type(), "togglerecord");
        assert_eq!(next.get_type(), "nextframe");

        assert_eq!(
            SnapshotCommandKind::from_type_name("snapshot"),
            Some(SnapshotCommandKind::Snapshot)
        );
        assert_eq!(
            SnapshotCommandKind::from_type_name("togglerecord"),
            Some(SnapshotCommandKind::ToggleRecord)
        );
        assert_eq!(
            SnapshotCommandKind::from_type_name("nextframe"),
            Some(SnapshotCommandKind::NextFrame)
        );
        assert_eq!(SnapshotCommandKind::from_type_name("unknown"), None);
    }

    #[test]
    fn execute_commands_updates_player_state_and_events() {
        let mut state = Skins2PlayerState::new();
        let mut snap = CmdSnapshot::new();
        let mut rec = CmdToggleRecord::new();
        let mut next = CmdNextFrame::new();

        snap.execute(&mut state).expect("snapshot succeeds");
        rec.execute(&mut state).expect("toggle recording on");
        next.execute(&mut state).expect("next frame succeeds");
        rec.execute(&mut state).expect("toggle recording off");

        assert_eq!(state.snapshot_count, 1);
        assert_eq!(state.frame_step_count, 1);
        assert!(!state.recording);
        assert_eq!(
            state.events,
            vec![
                PlayerActionEvent::VoutSnapshot { sequence: 1 },
                PlayerActionEvent::RecordingToggled { recording: true },
                PlayerActionEvent::NextVideoFrame { frame_steps: 1 },
                PlayerActionEvent::RecordingToggled { recording: false },
            ]
        );
    }

    #[test]
    fn detached_player_and_missing_vout_return_no_obj() {
        let mut detached = Skins2PlayerState::detached();
        assert_eq!(CmdSnapshot::new().execute(&mut detached), Err(VlcError::NoObj));
        assert_eq!(
            CmdToggleRecord::new().execute(&mut detached),
            Err(VlcError::NoObj)
        );
        assert_eq!(CmdNextFrame::new().execute(&mut detached), Err(VlcError::NoObj));

        let mut no_vout = Skins2PlayerState {
            has_vout: false,
            ..Skins2PlayerState::new()
        };
        assert_eq!(CmdSnapshot::new().execute(&mut no_vout), Err(VlcError::NoObj));
        assert_eq!(CmdNextFrame::new().execute(&mut no_vout), Err(VlcError::NoObj));
        assert_eq!(CmdToggleRecord::new().execute(&mut no_vout), Ok(()));
        assert!(no_vout.recording);
    }

    #[test]
    fn check_remove_defaults_to_true_like_cmd_generic() {
        let snap = CmdSnapshot::new();
        let rec = CmdToggleRecord::new();
        assert!(snap.check_remove(&rec));
        assert!(rec.check_remove(&snap));
    }
}
