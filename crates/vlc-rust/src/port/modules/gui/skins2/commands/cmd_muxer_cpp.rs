//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_muxer.cpp`
//! (and its companion header `modules/gui/skins2/commands/cmd_muxer.hpp`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2005 the VideoLAN team (Author: Olivier Teulière)
//! - Upstream file licensed under GPL-2.0-or-later; crate provenance
//!   LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Implements the composite command pattern (`CmdMuxer`), which owns a list
//! of `CmdGeneric` commands and executes them sequentially in order.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Command type identifier returned by [`CmdMuxer::get_type`].
pub const CMD_MUXER_TYPE: &str = "muxer";

/// Base trait mirroring `CmdGeneric` (`modules/gui/skins2/commands/cmd_generic.hpp`).
pub trait CmdGeneric {
    /// Executes the command's action.
    fn execute(&mut self);

    /// Returns the command's type identifier string (defaults to `""`).
    fn get_type(&self) -> &str {
        ""
    }

    /// During command queue reductions, checks whether this command should be removed.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Owned sequential list of commands (`cmdList_t` in `cmd_muxer.hpp`).
pub type CmdList = Vec<Box<dyn CmdGeneric>>;

/// Composite command that holds other commands and executes them sequentially.
#[derive(Default)]
pub struct CmdMuxer {
    /// List of commands executed sequentially (`m_list`).
    list: CmdList,
}

impl CmdMuxer {
    /// Creates a new `CmdMuxer` initialized with the given list of commands.
    pub fn new(list: CmdList) -> Self {
        Self { list }
    }

    /// Creates an empty `CmdMuxer`.
    pub fn empty() -> Self {
        Self { list: Vec::new() }
    }

    /// Appends a command to the end of the sequential execution list.
    pub fn push(&mut self, cmd: Box<dyn CmdGeneric>) {
        self.list.push(cmd);
    }

    /// Appends multiple commands to the sequential execution list.
    pub fn extend<I>(&mut self, cmds: I)
    where
        I: IntoIterator<Item = Box<dyn CmdGeneric>>,
    {
        self.list.extend(cmds);
    }

    /// Returns the number of queued child commands.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Returns `true` if there are no child commands.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Removes all child commands from the muxer.
    pub fn clear(&mut self) {
        self.list.clear();
    }

    /// Returns a read-only slice of the child commands.
    pub fn commands(&self) -> &[Box<dyn CmdGeneric>] {
        &self.list
    }

    /// Executes every contained command sequentially from first to last.
    pub fn execute(&mut self) {
        for cmd in &mut self.list {
            cmd.execute();
        }
    }

    /// Returns the command type string (`"muxer"`).
    pub fn get_type(&self) -> &'static str {
        CMD_MUXER_TYPE
    }
}

impl CmdGeneric for CmdMuxer {
    fn execute(&mut self) {
        CmdMuxer::execute(self);
    }

    fn get_type(&self) -> &str {
        CmdMuxer::get_type(self)
    }
}

impl fmt::Debug for CmdMuxer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let types: Vec<&str> = self.list.iter().map(|c| c.get_type()).collect();
        f.debug_struct("CmdMuxer")
            .field("len", &self.list.len())
            .field("command_types", &types)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct RecordingCmd {
        label: &'static str,
        kind: &'static str,
        log: Rc<RefCell<Vec<&'static str>>>,
    }

    impl RecordingCmd {
        fn boxed(
            label: &'static str,
            kind: &'static str,
            log: Rc<RefCell<Vec<&'static str>>>,
        ) -> Box<dyn CmdGeneric> {
            Box::new(Self { label, kind, log })
        }
    }

    impl CmdGeneric for RecordingCmd {
        fn execute(&mut self) {
            self.log.borrow_mut().push(self.label);
        }

        fn get_type(&self) -> &str {
            self.kind
        }
    }

    #[test]
    fn muxer_type_and_empty_execution() {
        let mut muxer = CmdMuxer::empty();
        assert_eq!(muxer.get_type(), "muxer");
        assert_eq!(CmdGeneric::get_type(&muxer), CMD_MUXER_TYPE);
        assert!(muxer.is_empty());
        assert_eq!(muxer.len(), 0);

        muxer.execute();
        assert!(muxer.is_empty());
    }

    #[test]
    fn muxer_executes_commands_sequentially() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut muxer = CmdMuxer::new(vec![
            RecordingCmd::boxed("first", "alpha", Rc::clone(&log)),
            RecordingCmd::boxed("second", "beta", Rc::clone(&log)),
            RecordingCmd::boxed("third", "gamma", Rc::clone(&log)),
        ]);

        assert_eq!(muxer.len(), 3);
        assert!(!muxer.is_empty());
        muxer.execute();

        assert_eq!(*log.borrow(), vec!["first", "second", "third"]);

        // Re-executing runs the sequence again without consuming commands.
        muxer.execute();
        assert_eq!(
            *log.borrow(),
            vec!["first", "second", "third", "first", "second", "third"]
        );
    }

    #[test]
    fn nested_muxer_composite_execution() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let inner = CmdMuxer::new(vec![
            RecordingCmd::boxed("inner_1", "sub", Rc::clone(&log)),
            RecordingCmd::boxed("inner_2", "sub", Rc::clone(&log)),
        ]);

        let mut outer = CmdMuxer::new(vec![
            RecordingCmd::boxed("before", "lead", Rc::clone(&log)),
            Box::new(inner),
            RecordingCmd::boxed("after", "tail", Rc::clone(&log)),
        ]);

        assert_eq!(outer.commands()[1].get_type(), "muxer");
        assert!(outer.check_remove(outer.commands()[0].as_ref()));

        CmdGeneric::execute(&mut outer);
        assert_eq!(*log.borrow(), vec!["before", "inner_1", "inner_2", "after"]);
    }

    #[test]
    fn muxer_push_extend_and_clear() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut muxer = CmdMuxer::default();
        muxer.push(RecordingCmd::boxed("a", "t1", Rc::clone(&log)));
        muxer.extend([
            RecordingCmd::boxed("b", "t2", Rc::clone(&log)),
            RecordingCmd::boxed("c", "t3", Rc::clone(&log)),
        ]);

        assert_eq!(muxer.len(), 3);
        muxer.execute();
        assert_eq!(*log.borrow(), vec!["a", "b", "c"]);

        muxer.clear();
        assert!(muxer.is_empty());
        muxer.execute();
        assert_eq!(*log.borrow(), vec!["a", "b", "c"]);
    }
}
