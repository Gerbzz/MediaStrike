//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_dummy.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/commands/cmd_dummy.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with crate-level LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Implements the skins2 `CmdDummy` no-op command (`DEFINE_COMMAND( Dummy, "dummy" )`),
//! used as a placeholder or sentinel command in the skins2 command queue.

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;

/// Canonical command type string registered by `DEFINE_COMMAND( Dummy, "dummy" )`.
pub const CMD_DUMMY_TYPE: &str = "dummy";

/// Self-contained trait mirroring the `CmdGeneric` base interface from
/// `modules/gui/skins2/commands/cmd_generic.hpp`.
pub trait CmdGeneric: fmt::Debug {
    /// Executes the command's action.
    fn execute(&mut self);

    /// Returns the static/canonical type identifier of the command.
    fn get_type(&self) -> &str {
        ""
    }

    /// During queue reductions, checks whether this command may be removed
    /// when another command is queued. Defaults to `true` as in `CmdGeneric`.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Dummy skins2 command (`CmdDummy`), corresponding to `DEFINE_COMMAND( Dummy, "dummy" )`.
///
/// Executing this command is intentionally a no-op (`void CmdDummy::execute() {}` upstream).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CmdDummy {
    /// Opaque identifier representing the owning `intf_thread_t *` interface context (`0` if unbound).
    intf_id: usize,
}

impl CmdDummy {
    /// Creates a new `CmdDummy` bound to the given interface identifier (`pIntf`).
    pub const fn new(intf_id: usize) -> Self {
        Self { intf_id }
    }

    /// Returns the owning interface identifier (`pIntf`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Executes the dummy command (`void CmdDummy::execute() {}`).
    #[inline]
    pub fn execute(&mut self) {
        // Intentional no-op matching upstream `void CmdDummy::execute() {}`.
    }

    /// Fallible wrapper returning `Ok(())` after executing the dummy command.
    #[inline]
    pub fn try_execute(&mut self) -> VlcResult<()> {
        self.execute();
        Ok(())
    }

    /// Returns the command type string (`"dummy"`).
    #[inline]
    pub const fn get_type(&self) -> &'static str {
        CMD_DUMMY_TYPE
    }

    /// Queue-reduction removal predicate (`CmdGeneric::checkRemove`), always returning `true`.
    #[inline]
    pub fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

impl CmdGeneric for CmdDummy {
    #[inline]
    fn execute(&mut self) {
        CmdDummy::execute(self);
    }

    #[inline]
    fn get_type(&self) -> &str {
        CmdDummy::get_type(self)
    }

    #[inline]
    fn check_remove(&self, other: &dyn CmdGeneric) -> bool {
        CmdDummy::check_remove(self, other)
    }
}

impl fmt::Display for CmdDummy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CmdDummy(type={}, intf_id={})", self.get_type(), self.intf_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dummy_type_and_intf_id_match_upstream() {
        let cmd = CmdDummy::new(42);
        assert_eq!(CMD_DUMMY_TYPE, "dummy");
        assert_eq!(cmd.get_type(), "dummy");
        assert_eq!(cmd.intf_id(), 42);
        assert_eq!(CmdDummy::default().intf_id(), 0);
    }

    #[test]
    fn dummy_execute_is_idempotent_noop() {
        let mut cmd = CmdDummy::new(7);
        let snapshot = cmd;
        cmd.execute();
        assert_eq!(cmd.try_execute(), Ok(()));
        assert_eq!(cmd, snapshot);
        assert_eq!(cmd.get_type(), "dummy");
    }

    #[test]
    fn dummy_implements_cmd_generic_contract() {
        let other = CmdDummy::new(1);
        let mut boxed: Box<dyn CmdGeneric> = Box::new(CmdDummy::new(2));
        assert_eq!(boxed.get_type(), "dummy");
        assert!(boxed.check_remove(&other));
        boxed.execute();
        assert_eq!(boxed.get_type(), "dummy");
    }
}
