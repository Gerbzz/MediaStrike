//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_quit.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/commands/cmd_quit.hpp` (paired with `cmd_generic.hpp` / `cmd_quit.cpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (as distributed by VideoLAN)
//!
//! Defines the skins2 `"quit"` (`CmdQuit`) and `"exitloop"` (`CmdExitLoop`) commands,
//! along with the `SkinCommand` interface mirroring `CmdGeneric` and a thread-safe
//! `QuitControl` state handle for requesting libvlc shutdown and exiting the OS event loop.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream command type string for `CmdQuit` (`DEFINE_COMMAND( Quit, "quit" )`).
pub const CMD_QUIT_TYPE: &str = "quit";

/// Upstream command type string for `CmdExitLoop` (`DEFINE_COMMAND( ExitLoop, "exitloop" )`).
pub const CMD_EXIT_LOOP_TYPE: &str = "exitloop";

/// Default OSD message displayed when `CmdQuit` executes (`_( "Quit" )`).
pub const CMD_QUIT_OSD_MESSAGE: &str = "Quit";

/// Enumeration of the quit-related skins2 commands declared in `cmd_quit.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QuitCommandKind {
    /// Terminate the libvlc instance (`"quit"`).
    Quit,
    /// Exit the skins2 main OS event loop (`"exitloop"`).
    ExitLoop,
}

impl QuitCommandKind {
    /// Returns the upstream skins2 command type string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Quit => CMD_QUIT_TYPE,
            Self::ExitLoop => CMD_EXIT_LOOP_TYPE,
        }
    }

    /// Parses a skins2 command type string into a `QuitCommandKind`.
    pub fn from_type(kind: &str) -> VlcResult<Self> {
        match kind {
            CMD_QUIT_TYPE => Ok(Self::Quit),
            CMD_EXIT_LOOP_TYPE => Ok(Self::ExitLoop),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown skins2 quit command type: {kind}"
            ))),
        }
    }
}

impl fmt::Display for QuitCommandKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Base command interface mirroring `CmdGeneric` from `cmd_generic.hpp`.
pub trait SkinCommand: fmt::Debug + Send + Sync {
    /// Executes the command's action.
    fn execute(&mut self) -> VlcResult<()>;

    /// Returns the command type identifier string (e.g., `"quit"` or `"exitloop"`).
    fn get_type(&self) -> &'static str;

    /// During command queue reductions, indicates whether this command may be removed
    /// when coalescing with `other`. Defaults to `true` as in `CmdGeneric::checkRemove`.
    fn check_remove(&self, _other: &dyn SkinCommand) -> bool {
        true
    }
}

/// Shared execution state representing the target `intf_thread_t` / `OSLoop` endpoints
/// for `CmdQuit` and `CmdExitLoop`.
#[derive(Debug, Default)]
pub struct QuitControl {
    quit_requested: AtomicBool,
    exit_loop_requested: AtomicBool,
    osd_message: Mutex<Option<String>>,
}

impl QuitControl {
    /// Creates a new `QuitControl` with no pending quit or loop-exit requests.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a libvlc quit request and stores the OSD feedback message.
    pub fn request_quit(&self, osd_label: &str) -> VlcResult<()> {
        let mut guard = self
            .osd_message
            .lock()
            .map_err(|_| VlcError::Generic("QuitControl mutex poisoned".to_string()))?;
        *guard = Some(osd_label.to_string());
        self.quit_requested.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// Records a skins2 OS event loop exit request.
    pub fn request_exit_loop(&self) {
        self.exit_loop_requested.store(true, Ordering::SeqCst);
    }

    /// Returns `true` if `CmdQuit` has requested libvlc shutdown.
    pub fn is_quit_requested(&self) -> bool {
        self.quit_requested.load(Ordering::SeqCst)
    }

    /// Returns `true` if `CmdExitLoop` has requested OS loop termination.
    pub fn is_exit_loop_requested(&self) -> bool {
        self.exit_loop_requested.load(Ordering::SeqCst)
    }

    /// Returns the last OSD message recorded by `CmdQuit`, if any.
    pub fn last_osd_message(&self) -> VlcResult<Option<String>> {
        let guard = self
            .osd_message
            .lock()
            .map_err(|_| VlcError::Generic("QuitControl mutex poisoned".to_string()))?;
        Ok(guard.clone())
    }

    /// Clears all recorded quit, loop-exit, and OSD state.
    pub fn reset(&self) -> VlcResult<()> {
        let mut guard = self
            .osd_message
            .lock()
            .map_err(|_| VlcError::Generic("QuitControl mutex poisoned".to_string()))?;
        *guard = None;
        self.quit_requested.store(false, Ordering::SeqCst);
        self.exit_loop_requested.store(false, Ordering::SeqCst);
        Ok(())
    }
}

/// `"Quit"` skins2 command (`DEFINE_COMMAND( Quit, "quit" )`).
#[derive(Debug, Clone)]
pub struct CmdQuit {
    intf_id: u64,
    control: Arc<QuitControl>,
}

impl Default for CmdQuit {
    fn default() -> Self {
        Self::new(0)
    }
}

impl CmdQuit {
    /// Creates a new `CmdQuit` bound to `intf_id` with a fresh `QuitControl`.
    pub fn new(intf_id: u64) -> Self {
        Self {
            intf_id,
            control: Arc::new(QuitControl::new()),
        }
    }

    /// Creates a new `CmdQuit` sharing an existing `QuitControl` handle.
    pub fn with_control(intf_id: u64, control: Arc<QuitControl>) -> Self {
        Self { intf_id, control }
    }

    /// Returns the associated skins2 interface identifier (`pIntf`).
    pub const fn intf_id(&self) -> u64 {
        self.intf_id
    }

    /// Returns a reference to the underlying `QuitControl`.
    pub fn control(&self) -> &Arc<QuitControl> {
        &self.control
    }

    /// Executes the `"quit"` command: emits the `"Quit"` OSD notice and requests libvlc shutdown.
    pub fn execute(&mut self) -> VlcResult<()> {
        self.control.request_quit(CMD_QUIT_OSD_MESSAGE)
    }

    /// Returns `"quit"`.
    pub const fn get_type(&self) -> &'static str {
        CMD_QUIT_TYPE
    }
}

impl SkinCommand for CmdQuit {
    fn execute(&mut self) -> VlcResult<()> {
        CmdQuit::execute(self)
    }

    fn get_type(&self) -> &'static str {
        CmdQuit::get_type(self)
    }
}

/// `"ExitLoop"` skins2 command (`DEFINE_COMMAND( ExitLoop, "exitloop" )`).
#[derive(Debug, Clone)]
pub struct CmdExitLoop {
    intf_id: u64,
    control: Arc<QuitControl>,
}

impl Default for CmdExitLoop {
    fn default() -> Self {
        Self::new(0)
    }
}

impl CmdExitLoop {
    /// Creates a new `CmdExitLoop` bound to `intf_id` with a fresh `QuitControl`.
    pub fn new(intf_id: u64) -> Self {
        Self {
            intf_id,
            control: Arc::new(QuitControl::new()),
        }
    }

    /// Creates a new `CmdExitLoop` sharing an existing `QuitControl` handle.
    pub fn with_control(intf_id: u64, control: Arc<QuitControl>) -> Self {
        Self { intf_id, control }
    }

    /// Returns the associated skins2 interface identifier (`pIntf`).
    pub const fn intf_id(&self) -> u64 {
        self.intf_id
    }

    /// Returns a reference to the underlying `QuitControl`.
    pub fn control(&self) -> &Arc<QuitControl> {
        &self.control
    }

    /// Executes the `"exitloop"` command: requests exiting the main skins2 OS loop.
    pub fn execute(&mut self) -> VlcResult<()> {
        self.control.request_exit_loop();
        Ok(())
    }

    /// Returns `"exitloop"`.
    pub const fn get_type(&self) -> &'static str {
        CMD_EXIT_LOOP_TYPE
    }
}

impl SkinCommand for CmdExitLoop {
    fn execute(&mut self) -> VlcResult<()> {
        CmdExitLoop::execute(self)
    }

    fn get_type(&self) -> &'static str {
        CmdExitLoop::get_type(self)
    }
}

/// Instantiates a boxed `SkinCommand` for a given command type string (`"quit"` or `"exitloop"`).
pub fn create_quit_command(
    kind: &str,
    intf_id: u64,
    control: Arc<QuitControl>,
) -> VlcResult<Box<dyn SkinCommand>> {
    match QuitCommandKind::from_type(kind)? {
        QuitCommandKind::Quit => Ok(Box::new(CmdQuit::with_control(intf_id, control))),
        QuitCommandKind::ExitLoop => Ok(Box::new(CmdExitLoop::with_control(intf_id, control))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_types_match_upstream_macros() {
        let quit = CmdQuit::new(1);
        let exit_loop = CmdExitLoop::new(2);

        assert_eq!(quit.get_type(), "quit");
        assert_eq!(exit_loop.get_type(), "exitloop");
        assert_eq!(quit.intf_id(), 1);
        assert_eq!(exit_loop.intf_id(), 2);
        assert!(quit.check_remove(&exit_loop));
        assert!(exit_loop.check_remove(&quit));
    }

    #[test]
    fn execute_quit_and_exit_loop_updates_shared_control() {
        let control = Arc::new(QuitControl::new());
        assert!(!control.is_quit_requested());
        assert!(!control.is_exit_loop_requested());
        assert_eq!(control.last_osd_message().unwrap(), None);

        let mut quit = CmdQuit::with_control(42, Arc::clone(&control));
        quit.execute().unwrap();
        assert!(control.is_quit_requested());
        assert!(!control.is_exit_loop_requested());
        assert_eq!(control.last_osd_message().unwrap().as_deref(), Some("Quit"));

        let mut exit_loop = CmdExitLoop::with_control(42, Arc::clone(&control));
        exit_loop.execute().unwrap();
        assert!(control.is_exit_loop_requested());

        control.reset().unwrap();
        assert!(!control.is_quit_requested());
        assert!(!control.is_exit_loop_requested());
        assert_eq!(control.last_osd_message().unwrap(), None);
    }

    #[test]
    fn quit_command_kind_parsing_and_factory() {
        assert_eq!(QuitCommandKind::from_type("quit").unwrap(), QuitCommandKind::Quit);
        assert_eq!(
            QuitCommandKind::from_type("exitloop").unwrap(),
            QuitCommandKind::ExitLoop
        );
        assert!(matches!(
            QuitCommandKind::from_type("unknown"),
            Err(VlcError::InvalidArg(_))
        ));

        let control = Arc::new(QuitControl::new());
        let mut cmd = create_quit_command("exitloop", 7, Arc::clone(&control)).unwrap();
        assert_eq!(cmd.get_type(), "exitloop");
        cmd.execute().unwrap();
        assert!(control.is_exit_loop_requested());
    }
}
