//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_muxer.hpp`
//! (and `CmdMuxer::execute` from `modules/gui/skins2/commands/cmd_muxer.cpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/commands/cmd_muxer.hpp` (~46 LOC)
//! - Copyright (C) 2005 the VideoLAN team (Olivier Teulière)
//! - License: GPL-2.0-or-later (upstream `videolan/vlc` LGPL-2.1-or-later / GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Command type string returned by [`CmdMuxer::get_type`].
pub const CMD_MUXER_TYPE: &str = "muxer";

/// Base interface for skins2 commands (`CmdGeneric` in `cmd_generic.hpp`).
pub trait CmdGeneric {
    /// Execute the command's action.
    fn execute(&mut self);

    /// Return the type identifier of the command (`""` by default).
    fn get_type(&self) -> &str {
        ""
    }

    /// During queue reductions, check if this command should be removed when
    /// compared against `other` (`true` by default).
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Ordered list of commands executed sequentially (`cmdList_t`).
pub type CmdList = Vec<Box<dyn CmdGeneric>>;

/// Composite command that contains other commands and executes them
/// sequentially in order (`CmdMuxer` in `cmd_muxer.hpp`).
#[derive(Default)]
pub struct CmdMuxer {
    /// Optional skins2 interface context identifier (`intf_thread_t *pIntf`).
    intf_id: Option<usize>,
    /// List of commands we will execute sequentially (`m_list`).
    list: CmdList,
}

impl CmdMuxer {
    /// Construct a `CmdMuxer` from an interface context ID and a list of commands.
    pub fn new(intf_id: Option<usize>, list: CmdList) -> Self {
        Self { intf_id, list }
    }

    /// Construct an empty `CmdMuxer` with an optional interface context ID.
    pub fn empty(intf_id: Option<usize>) -> Self {
        Self {
            intf_id,
            list: Vec::new(),
        }
    }

    /// Construct a `CmdMuxer` from any iterator of boxed [`CmdGeneric`] commands.
    pub fn from_iter<I>(intf_id: Option<usize>, iter: I) -> Self
    where
        I: IntoIterator<Item = Box<dyn CmdGeneric>>,
    {
        Self {
            intf_id,
            list: iter.into_iter().collect(),
        }
    }

    /// Return the associated skins2 interface context identifier, if any.
    pub fn intf_id(&self) -> Option<usize> {
        self.intf_id
    }

    /// Append a command to the end of the sequential execution list.
    pub fn push(&mut self, cmd: Box<dyn CmdGeneric>) {
        self.list.push(cmd);
    }

    /// Number of child commands contained in this muxer.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Return `true` if this muxer contains no commands.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Immutable slice view of the contained commands.
    pub fn commands(&self) -> &[Box<dyn CmdGeneric>] {
        &self.list
    }

    /// Mutable slice view of the contained commands.
    pub fn commands_mut(&mut self) -> &mut [Box<dyn CmdGeneric>] {
        &mut self.list
    }

    /// Consume the muxer and return its inner command list.
    pub fn into_commands(self) -> CmdList {
        self.list
    }

    /// Execute all contained commands sequentially in list order.
    pub fn execute(&mut self) {
        for cmd in &mut self.list {
            cmd.execute();
        }
    }

    /// Return the command type string (`"muxer"`).
    pub fn get_type(&self) -> &'static str {
        CMD_MUXER_TYPE
    }
}

impl CmdGeneric for CmdMuxer {
    fn execute(&mut self) {
        CmdMuxer::execute(self);
    }

    fn get_type(&self) -> &str {
        CMD_MUXER_TYPE
    }
}

impl fmt::Debug for CmdMuxer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let child_types: Vec<&str> = self.list.iter().map(|c| c.get_type()).collect();
        f.debug_struct("CmdMuxer")
            .field("intf_id", &self.intf_id)
            .field("type", &CMD_MUXER_TYPE)
            .field("commands", &child_types)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct RecordingCmd {
        name: &'static str,
        log: Rc<RefCell<Vec<&'static str>>>,
        removable: bool,
    }

    impl RecordingCmd {
        fn boxed(name: &'static str, log: Rc<RefCell<Vec<&'static str>>>) -> Box<dyn CmdGeneric> {
            Box::new(Self {
                name,
                log,
                removable: true,
            })
        }
    }

    impl CmdGeneric for RecordingCmd {
        fn execute(&mut self) {
            self.log.borrow_mut().push(self.name);
        }

        fn get_type(&self) -> &str {
            self.name
        }

        fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
            self.removable
        }
    }

    #[test]
    fn muxer_type_and_defaults() {
        let muxer = CmdMuxer::default();
        assert_eq!(muxer.get_type(), "muxer");
        assert_eq!(CmdGeneric::get_type(&muxer), CMD_MUXER_TYPE);
        assert_eq!(muxer.intf_id(), None);
        assert!(muxer.is_empty());
        assert_eq!(muxer.len(), 0);

        let other = CmdMuxer::empty(Some(42));
        assert_eq!(other.intf_id(), Some(42));
        assert!(muxer.check_remove(&other));
    }

    #[test]
    fn muxer_executes_commands_sequentially() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let cmds: CmdList = vec![
            RecordingCmd::boxed("first", Rc::clone(&log)),
            RecordingCmd::boxed("second", Rc::clone(&log)),
            RecordingCmd::boxed("third", Rc::clone(&log)),
        ];

        let mut muxer = CmdMuxer::new(Some(7), cmds);
        assert_eq!(muxer.len(), 3);
        assert!(!muxer.is_empty());

        CmdGeneric::execute(&mut muxer);
        assert_eq!(&*log.borrow(), &["first", "second", "third"]);

        // Re-executing runs the sequence again in the same order.
        muxer.execute();
        assert_eq!(
            &*log.borrow(),
            &["first", "second", "third", "first", "second", "third"]
        );
    }

    #[test]
    fn muxer_nested_composite_execution() {
        let log = Rc::new(RefCell::new(Vec::new()));

        let inner = CmdMuxer::from_iter(
            Some(1),
            [
                RecordingCmd::boxed("inner_a", Rc::clone(&log)),
                RecordingCmd::boxed("inner_b", Rc::clone(&log)),
            ],
        );

        let mut outer = CmdMuxer::empty(Some(1));
        outer.push(RecordingCmd::boxed("outer_start", Rc::clone(&log)));
        outer.push(Box::new(inner));
        outer.push(RecordingCmd::boxed("outer_end", Rc::clone(&log)));

        let types: Vec<&str> = outer.commands().iter().map(|c| c.get_type()).collect();
        assert_eq!(types, vec!["outer_start", "muxer", "outer_end"]);

        outer.execute();
        assert_eq!(
            &*log.borrow(),
            &["outer_start", "inner_a", "inner_b", "outer_end"]
        );
    }

    #[test]
    fn muxer_empty_noop_and_into_commands() {
        let mut empty = CmdMuxer::empty(None);
        empty.execute();
        assert!(empty.is_empty());

        let log = Rc::new(RefCell::new(Vec::new()));
        empty.push(RecordingCmd::boxed("only", Rc::clone(&log)));
        assert_eq!(empty.commands_mut().len(), 1);

        let mut extracted = empty.into_commands();
        assert_eq!(extracted.len(), 1);
        extracted[0].execute();
        assert_eq!(&*log.borrow(), &["only"]);
    }
}
