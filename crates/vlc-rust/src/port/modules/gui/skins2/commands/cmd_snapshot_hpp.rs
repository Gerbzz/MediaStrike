//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_snapshot.hpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/skins2/commands/cmd_snapshot.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later,
//!   compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing)
//!
//! Declares the skins2 player snapshot, recording toggle, and next-frame commands
//! (`CmdSnapshot`, `CmdToggleRecord`, `CmdNextFrame`) generated via `DEFINE_COMMAND`.

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream header guard mirror (`#ifndef CMD_SNAPSHOT_HPP`).
pub const CMD_SNAPSHOT_HPP: bool = true;

/// Command type string returned by `CmdSnapshot::getType()`.
pub const CMD_SNAPSHOT_TYPE: &str = "snapshot";

/// Command type string returned by `CmdToggleRecord::getType()`.
pub const CMD_TOGGLE_RECORD_TYPE: &str = "togglerecord";

/// Command type string returned by `CmdNextFrame::getType()`.
pub const CMD_NEXT_FRAME_TYPE: &str = "nextframe";

/// Lightweight pure-Rust representation of `intf_thread_t` and its associated
/// `vlc_player_t` state targeted by skins2 snapshot/recording/frame-step commands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IntfThread {
    snapshots_taken: u64,
    recording: bool,
    next_frame_requests: u64,
}

impl IntfThread {
    /// Creates a new interface thread state with default player counters.
    pub fn new() -> Self {
        Self::default()
    }

    /// Triggers a video output snapshot, mirroring `vlc_player_vout_Snapshot(player)`.
    pub fn vout_snapshot(&mut self) {
        self.snapshots_taken = self.snapshots_taken.saturating_add(1);
    }

    /// Toggles media recording state, mirroring `vlc_player_ToggleRecording(player)`.
    pub fn toggle_recording(&mut self) -> bool {
        self.recording = !self.recording;
        self.recording
    }

    /// Requests advancing to the next video frame, mirroring `vlc_player_NextVideoFrame(player)`.
    pub fn next_video_frame(&mut self) {
        self.next_frame_requests = self.next_frame_requests.saturating_add(1);
    }

    /// Returns the total number of snapshot requests issued on this interface.
    pub const fn snapshots_taken(&self) -> u64 {
        self.snapshots_taken
    }

    /// Returns whether recording is currently active.
    pub const fn is_recording(&self) -> bool {
        self.recording
    }

    /// Returns the total number of next-video-frame requests issued on this interface.
    pub const fn next_frame_requests(&self) -> u64 {
        self.next_frame_requests
    }
}

/// Shared handle to an `IntfThread` (`intf_thread_t *`).
pub type IntfThreadHandle = Arc<Mutex<IntfThread>>;

/// Base trait for skins2 commands (`CmdGeneric` in `cmd_generic.hpp`).
pub trait CmdGeneric: Send {
    /// Performs the real job of the command (`virtual void execute() = 0`).
    fn execute(&mut self);

    /// Returns the command type identifier (`virtual std::string getType() const`).
    fn get_type(&self) -> String {
        String::new()
    }

    /// Checks whether this command should be removed during queue reduction
    /// (`virtual bool checkRemove(CmdGeneric *) const`).
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Rust equivalent of `DEFINE_COMMAND(name, type)` from `cmd_generic.hpp`.
macro_rules! define_command {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident,
        type_const = $type_const:ident,
        action = |$state:ident| $action:expr
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Default)]
        $vis struct $name {
            /// Interface thread target (`intf_thread_t *pIntf`).
            intf: Option<IntfThreadHandle>,
        }

        impl $name {
            /// Constructs a new command bound to an optional interface context.
            pub fn new(intf: Option<IntfThreadHandle>) -> Self {
                Self { intf }
            }

            /// Returns the bound interface thread handle, if any.
            pub fn intf(&self) -> Option<&IntfThreadHandle> {
                self.intf.as_ref()
            }

            /// Returns the static command type identifier string.
            pub const fn command_type() -> &'static str {
                $type_const
            }

            /// Executes the command against the bound interface, returning
            /// `VlcError::NoObj` if no interface is attached.
            pub fn try_execute(&mut self) -> VlcResult<()> {
                let intf = self.intf.as_ref().ok_or(VlcError::NoObj)?;
                let mut $state = intf
                    .lock()
                    .map_err(|_| VlcError::Generic("intf_thread_t mutex poisoned".to_owned()))?;
                $action;
                Ok(())
            }
        }

        impl CmdGeneric for $name {
            fn execute(&mut self) {
                let _ = self.try_execute();
            }

            fn get_type(&self) -> String {
                $type_const.to_owned()
            }
        }
    };
}

define_command! {
    /// Command to take a video snapshot (`DEFINE_COMMAND(Snapshot, "snapshot")`).
    pub struct CmdSnapshot,
    type_const = CMD_SNAPSHOT_TYPE,
    action = |state| state.vout_snapshot()
}

define_command! {
    /// Command to toggle recording (`DEFINE_COMMAND(ToggleRecord, "togglerecord")`).
    pub struct CmdToggleRecord,
    type_const = CMD_TOGGLE_RECORD_TYPE,
    action = |state| {
        let _ = state.toggle_recording();
    }
}

define_command! {
    /// Command to step to the next video frame (`DEFINE_COMMAND(NextFrame, "nextframe")`).
    pub struct CmdNextFrame,
    type_const = CMD_NEXT_FRAME_TYPE,
    action = |state| state.next_video_frame()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_types_and_constants_match_upstream() {
        assert!(CMD_SNAPSHOT_HPP);
        assert_eq!(CmdSnapshot::command_type(), "snapshot");
        assert_eq!(CmdToggleRecord::command_type(), "togglerecord");
        assert_eq!(CmdNextFrame::command_type(), "nextframe");

        let snap = CmdSnapshot::new(None);
        let rec = CmdToggleRecord::new(None);
        let next = CmdNextFrame::new(None);

        assert_eq!(snap.get_type(), "snapshot");
        assert_eq!(rec.get_type(), "togglerecord");
        assert_eq!(next.get_type(), "nextframe");
        assert!(snap.intf().is_none());
        assert!(snap.check_remove(&rec));
        assert!(next.check_remove(&snap));
    }

    #[test]
    fn execute_updates_player_snapshot_record_and_next_frame_state() {
        let intf = Arc::new(Mutex::new(IntfThread::new()));

        let mut snap = CmdSnapshot::new(Some(Arc::clone(&intf)));
        assert!(snap.try_execute().is_ok());
        CmdGeneric::execute(&mut snap);
        assert_eq!(intf.lock().unwrap().snapshots_taken(), 2);

        let mut rec = CmdToggleRecord::new(Some(Arc::clone(&intf)));
        assert!(!intf.lock().unwrap().is_recording());
        assert!(rec.try_execute().is_ok());
        assert!(intf.lock().unwrap().is_recording());
        CmdGeneric::execute(&mut rec);
        assert!(!intf.lock().unwrap().is_recording());

        let mut next = CmdNextFrame::new(Some(Arc::clone(&intf)));
        assert!(next.try_execute().is_ok());
        CmdGeneric::execute(&mut next);
        assert_eq!(intf.lock().unwrap().next_frame_requests(), 2);
    }

    #[test]
    fn try_execute_without_intf_returns_no_obj() {
        let mut snap = CmdSnapshot::default();
        let mut rec = CmdToggleRecord::default();
        let mut next = CmdNextFrame::default();

        assert_eq!(snap.try_execute(), Err(VlcError::NoObj));
        assert_eq!(rec.try_execute(), Err(VlcError::NoObj));
        assert_eq!(next.try_execute(), Err(VlcError::NoObj));
    }
}
