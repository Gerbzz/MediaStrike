//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/fsm.hpp` (and its
//! companion state-machine contract in `modules/gui/skins2/utils/fsm.cpp`).
//!
//! Original C++ provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::prelude::*;

/// Callback command executed when an [`Fsm`] transition fires (`CmdGeneric`).
pub trait FsmCommand {
    /// Execute the transition action.
    fn execute(&mut self);
}

impl<F: FnMut()> FsmCommand for F {
    fn execute(&mut self) {
        self();
    }
}

/// Key identifying a transition: `(initial_state, trigger_event)` (`FSM::Key_t`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FsmKey {
    pub state: String,
    pub event: String,
}

impl FsmKey {
    /// Create a new transition key from an initial state and event string.
    pub fn new(state: impl Into<String>, event: impl Into<String>) -> Self {
        Self {
            state: state.into(),
            event: event.into(),
        }
    }
}

/// Target state and optional callback associated with a transition (`FSM::Data_t`).
pub struct FsmTransitionData {
    pub next_state: String,
    pub command: Option<Box<dyn FsmCommand>>,
}

impl fmt::Debug for FsmTransitionData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FsmTransitionData")
            .field("next_state", &self.next_state)
            .field("has_command", &self.command.is_some())
            .finish()
    }
}

/// Finite State Machine (`FSM`) used by VLC's skins2 module to drive UI control
/// state transitions on hierarchical colon-delimited events.
#[derive(Default)]
pub struct Fsm {
    current_state: String,
    states: BTreeSet<String>,
    transitions: BTreeMap<FsmKey, FsmTransitionData>,
}

impl fmt::Debug for Fsm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fsm")
            .field("current_state", &self.current_state)
            .field("states", &self.states)
            .field("transitions", &self.transitions)
            .finish()
    }
}

impl Fsm {
    /// Create a new empty finite state machine.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a state to the machine (`FSM::addState`).
    ///
    /// Returns `true` if the state was newly inserted, or `false` if it was already present.
    pub fn add_state(&mut self, state: impl Into<String>) -> bool {
        self.states.insert(state.into())
    }

    /// Add a transition from `state1` to `state2` triggered by `event`, with an
    /// optional callback (`FSM::addTransition`).
    ///
    /// Both `state1` and `state2` must already be registered via [`Fsm::add_state`],
    /// and `(state1, event)` must not already have a transition.
    pub fn add_transition(
        &mut self,
        state1: impl Into<String>,
        event: impl Into<String>,
        state2: impl Into<String>,
        cmd: Option<Box<dyn FsmCommand>>,
    ) -> VlcResult<()> {
        let state1 = state1.into();
        let event = event.into();
        let state2 = state2.into();

        if !self.states.contains(&state1) || !self.states.contains(&state2) {
            return Err(VlcError::InvalidArg(format!(
                "FSM: ignoring transition between invalid states ({state1} -> {state2})"
            )));
        }

        let key = FsmKey::new(state1, event);
        if self.transitions.contains_key(&key) {
            return Err(VlcError::Generic(format!(
                "FSM: transition already exists for ({}, {})",
                key.state, key.event
            )));
        }

        self.transitions.insert(
            key,
            FsmTransitionData {
                next_state: state2,
                command: cmd,
            },
        );
        Ok(())
    }

    /// Retrieve the current state (`FSM::getState`).
    pub fn get_state(&self) -> &str {
        &self.current_state
    }

    /// Set the current state without triggering transitions (`FSM::setState`).
    ///
    /// Returns `Err(VlcError::NotFound)` and leaves the current state unchanged if
    /// `state` has not been registered via [`Fsm::add_state`].
    pub fn set_state(&mut self, state: impl Into<String>) -> VlcResult<()> {
        let state = state.into();
        if !self.states.contains(&state) {
            return Err(VlcError::NotFound(format!(
                "FSM: trying to set an invalid state: {state}"
            )));
        }
        self.current_state = state;
        Ok(())
    }

    /// Find a transition from the current state for `event` (falling back to
    /// progressively shorter `:`-delimited prefixes such as `"key:up:F"` ->
    /// `"key:up"` -> `"key"`), update the state, and execute any associated
    /// callback (`FSM::handleTransition`).
    ///
    /// Returns `true` if a matching transition was found and applied.
    pub fn handle_transition(&mut self, event: &str) -> bool {
        let mut tmp_event = event;
        let mut key = FsmKey::new(self.current_state.clone(), tmp_event);

        while !self.transitions.contains_key(&key) {
            let Some(pos) = tmp_event.rfind(':') else {
                return false;
            };
            tmp_event = &tmp_event[..pos];
            key.event.truncate(pos);
        }

        if let Some(data) = self.transitions.get_mut(&key) {
            self.current_state = data.next_state.clone();
            if let Some(cmd) = data.command.as_deref_mut() {
                cmd.execute();
            }
            true
        } else {
            false
        }
    }

    /// Return whether `state` is registered in this machine.
    pub fn has_state(&self, state: &str) -> bool {
        self.states.contains(state)
    }

    /// Return the set of registered state names.
    pub fn states(&self) -> &BTreeSet<String> {
        &self.states
    }

    /// Return the number of registered transitions.
    pub fn transition_count(&self) -> usize {
        self.transitions.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn state_registration_and_set_state_validation() {
        let mut fsm = Fsm::new();
        assert_eq!(fsm.get_state(), "");
        assert!(fsm.add_state("idle"));
        assert!(!fsm.add_state("idle"));
        assert!(fsm.add_state("pressed"));
        assert!(fsm.has_state("idle"));

        assert!(fsm.set_state("idle").is_ok());
        assert_eq!(fsm.get_state(), "idle");

        let err = fsm.set_state("unknown").unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
        assert_eq!(fsm.get_state(), "idle");
    }

    #[test]
    fn transition_validation_and_duplicate_rejection() {
        let mut fsm = Fsm::new();
        fsm.add_state("up");
        fsm.add_state("down");

        let invalid = fsm.add_transition("up", "mouse:left:down", "missing", None);
        assert!(matches!(invalid, Err(VlcError::InvalidArg(_))));
        assert_eq!(fsm.transition_count(), 0);

        fsm.add_transition("up", "mouse:left:down", "down", None)
            .expect("valid transition");
        let dup = fsm.add_transition("up", "mouse:left:down", "up", None);
        assert!(matches!(dup, Err(VlcError::Generic(_))));
        assert_eq!(fsm.transition_count(), 1);
    }

    #[test]
    fn hierarchical_event_fallback_and_callback_execution() {
        let mut fsm = Fsm::new();
        fsm.add_state("idle");
        fsm.add_state("generic_key");
        fsm.add_state("specific_up");
        fsm.set_state("idle").unwrap();

        let calls = Rc::new(Cell::new(0u32));
        let calls_generic = Rc::clone(&calls);
        let calls_specific = Rc::clone(&calls);

        fsm.add_transition(
            "idle",
            "key",
            "generic_key",
            Some(Box::new(move || {
                calls_generic.set(calls_generic.get() + 1);
            })),
        )
        .unwrap();
        fsm.add_transition(
            "idle",
            "key:up",
            "specific_up",
            Some(Box::new(move || {
                calls_specific.set(calls_specific.get() + 10);
            })),
        )
        .unwrap();

        // "key:up:F" is not registered directly, so it strips ":F" and matches "key:up".
        assert!(fsm.handle_transition("key:up:F"));
        assert_eq!(fsm.get_state(), "specific_up");
        assert_eq!(calls.get(), 10);

        // From "specific_up", no transitions exist.
        assert!(!fsm.handle_transition("key:up:F"));
        assert_eq!(fsm.get_state(), "specific_up");

        // Reset to "idle" and test fallback to root "key".
        fsm.set_state("idle").unwrap();
        assert!(fsm.handle_transition("key:down:Enter"));
        assert_eq!(fsm.get_state(), "generic_key");
        assert_eq!(calls.get(), 11);
    }

    #[test]
    fn unmatched_event_leaves_state_unchanged() {
        let mut fsm = Fsm::new();
        fsm.add_state("normal");
        fsm.add_state("hover");
        fsm.set_state("normal").unwrap();
        fsm.add_transition("normal", "enter", "hover", None).unwrap();

        assert!(!fsm.handle_transition("leave:now"));
        assert_eq!(fsm.get_state(), "normal");
        assert!(!fsm.handle_transition(":leading_colon"));
        assert_eq!(fsm.get_state(), "normal");
    }
}
