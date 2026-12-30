//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_quit.cpp`
//! (with command definitions from `modules/gui/skins2/commands/cmd_quit.hpp` and
//! `modules/gui/skins2/commands/cmd_generic.hpp`).
//!
//! Copyright (C) 2003 the VideoLAN team
//! Upstream Authors: Cyril Deguet, Olivier Teulière
//! License: GPL-2.0-or-later (upstream skins2 module) / LGPL-2.1-or-later (crate).

use crate::prelude::*;

/// Upstream command type string for `CmdQuit` (`DEFINE_COMMAND( Quit, "quit" )`).
pub const CMD_QUIT_TYPE: &str = "quit";

/// Upstream command type string for `CmdExitLoop` (`DEFINE_COMMAND( ExitLoop, "exitloop" )`).
pub const CMD_EXIT_LOOP_TYPE: &str = "exitloop";

/// Default localized OSD text emitted by `CmdQuit::execute()`.
pub const CMD_QUIT_OSD_MESSAGE: &str = "Quit";

/// Abstract main OS event loop (`OSLoop` in `modules/gui/skins2/src/os_loop.hpp`).
pub trait SkinsOsLoop {
    /// Enter the main event loop (`OSLoop::run`).
    fn run(&mut self);

    /// Exit the main event loop (`OSLoop::exit`).
    fn exit(&mut self);
}

/// Abstract OS factory providing access to the singleton `OSLoop`
/// (`OSFactory` in `modules/gui/skins2/src/os_factory.hpp`).
pub trait SkinsOsFactory {
    /// Return a mutable reference to the singleton `OSLoop` instance (`OSFactory::getOSLoop`).
    fn get_os_loop_mut(&mut self) -> Option<&mut dyn SkinsOsLoop>;
}

/// Interface context bridging skins2 quit/exit commands to the VLC player,
/// `libvlc_Quit`, and `OSFactory::instance(getIntf())`.
pub trait SkinsQuitContext {
    /// Returns whether the playlist currently exposes a `vlc_player_t`.
    fn has_player(&self) -> bool;

    /// Displays an OSD message on the active player (`vlc_player_osd_Message`).
    fn player_osd_message(&mut self, message: &str);

    /// Signals `libvlc` to terminate (`libvlc_Quit(vlc_object_instance(getIntf()))`).
    fn libvlc_quit(&mut self);

    /// Returns the `OSFactory` instance associated with the interface thread.
    fn os_factory_mut(&mut self) -> Option<&mut dyn SkinsOsFactory>;
}

/// Base command contract mirroring `CmdGeneric` in `cmd_generic.hpp`.
pub trait SkinsCommand {
    /// Execute the command against the given skins2 runtime context.
    fn execute(&mut self, ctx: &mut dyn SkinsQuitContext) -> VlcResult<()>;

    /// Return the command type identifier (`CmdGeneric::getType`).
    fn get_type(&self) -> &str;

    /// Queue-reduction check (`CmdGeneric::checkRemove`), defaulting to `true`.
    fn check_remove(&self, _other: &dyn SkinsCommand) -> bool {
        true
    }
}

/// "Quit" command (`CmdQuit` in `cmd_quit.hpp` / `cmd_quit.cpp`).
///
/// Posts the `"Quit"` OSD message on the playlist's player and requests `libvlc_Quit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmdQuit {
    osd_message: String,
}

impl Default for CmdQuit {
    fn default() -> Self {
        Self::new()
    }
}

impl CmdQuit {
    /// Create a `CmdQuit` with the default `"Quit"` OSD message.
    pub fn new() -> Self {
        Self {
            osd_message: CMD_QUIT_OSD_MESSAGE.to_owned(),
        }
    }

    /// Create a `CmdQuit` with a translated/localized `"Quit"` OSD string.
    pub fn with_localized_message(message: impl Into<String>) -> Self {
        Self {
            osd_message: message.into(),
        }
    }

    /// Return the OSD message string that will be displayed on execution.
    pub fn osd_message(&self) -> &str {
        &self.osd_message
    }

    /// Return the command type string (`"quit"`).
    pub const fn command_type() -> &'static str {
        CMD_QUIT_TYPE
    }
}

impl SkinsCommand for CmdQuit {
    fn execute(&mut self, ctx: &mut dyn SkinsQuitContext) -> VlcResult<()> {
        if ctx.has_player() {
            ctx.player_osd_message(&self.osd_message);
        }

        // Kill libvlc
        ctx.libvlc_quit();
        Ok(())
    }

    fn get_type(&self) -> &str {
        CMD_QUIT_TYPE
    }
}

/// "ExitLoop" command (`CmdExitLoop` in `cmd_quit.hpp` / `cmd_quit.cpp`).
///
/// Obtains `OSFactory::instance(getIntf())` and exits its `OSLoop`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CmdExitLoop;

impl CmdExitLoop {
    /// Create a new `CmdExitLoop` command.
    pub const fn new() -> Self {
        Self
    }

    /// Return the command type string (`"exitloop"`).
    pub const fn command_type() -> &'static str {
        CMD_EXIT_LOOP_TYPE
    }
}

impl SkinsCommand for CmdExitLoop {
    fn execute(&mut self, ctx: &mut dyn SkinsQuitContext) -> VlcResult<()> {
        // Get the instance of OSFactory
        let os_factory = ctx.os_factory_mut().ok_or(VlcError::NoObj)?;

        // Exit the main OS loop
        let os_loop = os_factory.get_os_loop_mut().ok_or(VlcError::NoObj)?;
        os_loop.exit();
        Ok(())
    }

    fn get_type(&self) -> &str {
        CMD_EXIT_LOOP_TYPE
    }
}

/// Concrete in-memory `OSLoop` state tracking loop entry and exit transitions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OsLoopState {
    pub running: bool,
    pub exit_requested: bool,
}

impl OsLoopState {
    pub const fn new() -> Self {
        Self {
            running: false,
            exit_requested: false,
        }
    }
}

impl SkinsOsLoop for OsLoopState {
    fn run(&mut self) {
        self.running = true;
        self.exit_requested = false;
    }

    fn exit(&mut self) {
        self.running = false;
        self.exit_requested = true;
    }
}

/// Concrete `OSFactory` holder managing an optional `OsLoopState`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DefaultOsFactory {
    pub os_loop: Option<OsLoopState>,
}

impl DefaultOsFactory {
    pub const fn new(os_loop: Option<OsLoopState>) -> Self {
        Self { os_loop }
    }
}

impl SkinsOsFactory for DefaultOsFactory {
    fn get_os_loop_mut(&mut self) -> Option<&mut dyn SkinsOsLoop> {
        self.os_loop.as_mut().map(|loop_ref| loop_ref as &mut dyn SkinsOsLoop)
    }
}

/// Self-contained runtime state implementing `SkinsQuitContext` for skins2 command execution.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkinsRuntimeContext {
    pub has_player: bool,
    pub osd_messages: Vec<String>,
    pub quit_requested: bool,
    pub os_factory: Option<DefaultOsFactory>,
}

impl SkinsRuntimeContext {
    pub fn new(has_player: bool, os_factory: Option<DefaultOsFactory>) -> Self {
        Self {
            has_player,
            osd_messages: Vec::new(),
            quit_requested: false,
            os_factory,
        }
    }
}

impl SkinsQuitContext for SkinsRuntimeContext {
    fn has_player(&self) -> bool {
        self.has_player
    }

    fn player_osd_message(&mut self, message: &str) {
        self.osd_messages.push(message.to_owned());
    }

    fn libvlc_quit(&mut self) {
        self.quit_requested = true;
    }

    fn os_factory_mut(&mut self) -> Option<&mut dyn SkinsOsFactory> {
        self.os_factory
            .as_mut()
            .map(|factory| factory as &mut dyn SkinsOsFactory)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_types_and_check_remove_match_upstream() {
        let quit = CmdQuit::new();
        let exit_loop = CmdExitLoop::new();

        assert_eq!(quit.get_type(), "quit");
        assert_eq!(CmdQuit::command_type(), "quit");
        assert_eq!(exit_loop.get_type(), "exitloop");
        assert_eq!(CmdExitLoop::command_type(), "exitloop");
        assert!(quit.check_remove(&exit_loop));
        assert!(exit_loop.check_remove(&quit));
    }

    #[test]
    fn cmd_quit_emits_osd_message_and_quits_libvlc() {
        let mut ctx = SkinsRuntimeContext::new(true, None);
        let mut cmd = CmdQuit::new();

        cmd.execute(&mut ctx).expect("CmdQuit should succeed");

        assert_eq!(ctx.osd_messages, vec!["Quit".to_owned()]);
        assert!(ctx.quit_requested);
    }

    #[test]
    fn cmd_quit_without_player_still_quits_libvlc() {
        let mut ctx = SkinsRuntimeContext::new(false, None);
        let mut cmd = CmdQuit::with_localized_message("Quitter");

        cmd.execute(&mut ctx).expect("CmdQuit should succeed without player");

        assert!(ctx.osd_messages.is_empty());
        assert!(ctx.quit_requested);
    }

    #[test]
    fn cmd_exit_loop_exits_running_loop_and_errors_when_missing() {
        let mut loop_state = OsLoopState::new();
        loop_state.run();
        assert!(loop_state.running);
        assert!(!loop_state.exit_requested);

        let mut ctx = SkinsRuntimeContext::new(true, Some(DefaultOsFactory::new(Some(loop_state))));
        let mut cmd = CmdExitLoop::new();
        cmd.execute(&mut ctx).expect("CmdExitLoop should exit active loop");

        let factory = ctx.os_factory.as_ref().expect("factory present");
        let os_loop = factory.os_loop.as_ref().expect("loop present");
        assert!(!os_loop.running);
        assert!(os_loop.exit_requested);

        let mut no_factory_ctx = SkinsRuntimeContext::new(true, None);
        assert_eq!(cmd.execute(&mut no_factory_ctx), Err(VlcError::NoObj));

        let mut no_loop_ctx = SkinsRuntimeContext::new(true, Some(DefaultOsFactory::new(None)));
        assert_eq!(cmd.execute(&mut no_loop_ctx), Err(VlcError::NoObj));
    }
}
