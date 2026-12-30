//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/fsm.cpp`
//! (and its paired declaration in `modules/gui/skins2/utils/fsm.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (per upstream `modules/gui/skins2/utils/fsm.cpp`)
//!
//! Implements the skins2 Finite State Machine (`FSM`), supporting state
//! registration, validated state-and-event transitions with optional command
//! callbacks, and hierarchical colon-delimited event fallback matching (e.g.,
//! `"key:up:F"` -> `"key:up"` -> `"key"`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::prelude::*;

/// Command interface corresponding to upstream `CmdGeneric`.
pub trait FsmCommand {
    /// Execute the command associated with a triggered FSM transition.
    fn execute(&mut self);

    /// Return the command type identifier (defaults to `""`, matching `CmdGeneric::getType`).
    fn get_type(&self) -> &str {
        ""
    }
}

/// Closure-backed [`FsmCommand`] adapter for ergonomic transition callbacks.
pub struct FsmCallback<F: FnMut()> {
    cmd_type: String,
    func: F,
}

impl<F: FnMut()> FsmCallback<F> {
    /// Create a new callback command with an empty type name.
    pub fn new(func: F) -> Self {
        Self {
            cmd_type: String::new(),
            func,
        }
    }

    /// Create a new callback command with an explicit type identifier.
    pub fn with_type(cmd_type: impl Into<String>, func: F) -> Self {
        Self {
            cmd_type: cmd_type.into(),
            func,
        }
    }
}

impl<F: FnMut()> FsmCommand for FsmCallback<F> {
    fn execute(&mut self) {
        (self.func)();
    }

    fn get_type(&self) -> &str {
        &self.cmd_type
    }
}

struct TransitionTarget {
    next_state: String,
    command: Option<Box<dyn FsmCommand>>,
}

/// Finite State Machine (`FSM`) for skins2 event/state routing.
#[derive(Default)]
pub struct Fsm {
    current_state: String,
    states: BTreeSet<String>,
    transitions: BTreeMap<String, BTreeMap<String, TransitionTarget>>,
}

impl fmt::Debug for Fsm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fsm")
            .field("current_state", &self.current_state)
            .field("states", &self.states)
            .field("transition_count", &self.transition_count())
            .finish()
    }
}

impl Fsm {
    /// Create an empty finite state machine with an unset (`""`) current state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a state to the machine (`FSM::addState`).
    pub fn add_state(&mut self, state: impl Into<String>) {
        self.states.insert(state.into());
    }

    /// Check whether a state has been registered in the machine.
    pub fn has_state(&self, state: &str) -> bool {
        self.states.contains(state)
    }

    /// Return the registered states in deterministic sorted order.
    pub fn states(&self) -> &BTreeSet<String> {
        &self.states
    }

    /// Return the total number of registered transitions.
    pub fn transition_count(&self) -> usize {
        self.transitions.values().map(BTreeMap::len).sum()
    }

    /// Add a transition `(state1, event) -> (state2, pCmd)` (`FSM::addTransition`).
    ///
    /// Rejects transitions referencing unregistered states or duplicating an
    /// existing `(state1, event)` key without modifying existing transitions.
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
            return Err(VlcError::InvalidArg(
                "FSM: ignoring transition between invalid states".to_string(),
            ));
        }

        let state_map = self.transitions.entry(state1).or_default();
        if state_map.contains_key(&event) {
            return Err(VlcError::Generic(
                "FSM: transition already exists".to_string(),
            ));
        }

        state_map.insert(
            event,
            TransitionTarget {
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

    /// Set the current state directly without running transitions (`FSM::setState`).
    pub fn set_state(&mut self, state: impl Into<String>) -> VlcResult<()> {
        let state = state.into();
        if !self.states.contains(&state) {
            return Err(VlcError::InvalidArg(
                "FSM: trying to set an invalid state".to_string(),
            ));
        }
        self.current_state = state;
        Ok(())
    }

    /// Find a transition from the current state for `event`, falling back along
    /// `':'`-delimited prefixes (e.g. `"key:up:F"` -> `"key:up"` -> `"key"`),
    /// update the current state, and execute any associated command
    /// (`FSM::handleTransition`).
    ///
    /// Returns `true` if a matching transition was found and applied.
    pub fn handle_transition(&mut self, event: &str) -> bool {
        let matched_event: Option<&str> = {
            let Some(state_transitions) = self.transitions.get(&self.current_state) else {
                return false;
            };

            let mut tmp_event = event;
            loop {
                if state_transitions.contains_key(tmp_event) {
                    break Some(tmp_event);
                }
                match tmp_event.rfind(':') {
                    Some(pos) => tmp_event = &tmp_event[..pos],
                    None => break None,
                }
            }
        };

        let Some(matched_key) = matched_event else {
            return false;
        };

        if let Some(transition) = self
            .transitions
            .get_mut(&self.current_state)
            .and_then(|m| m.get_mut(matched_key))
        {
            self.current_state = transition.next_state.clone();
            if let Some(cmd) = transition.command.as_mut() {
                cmd.execute();
            }
            return true;
        }

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn state_registration_and_set_state() {
        let mut fsm = Fsm::new();
        assert_eq!(fsm.get_state(), "");
        assert!(!fsm.has_state("idle"));

        let err = fsm.set_state("idle").unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(fsm.get_state(), "");

        fsm.add_state("idle");
        fsm.add_state("playing");
        assert!(fsm.has_state("idle"));
        assert_eq!(fsm.states().len(), 2);

        fsm.set_state("idle").unwrap();
        assert_eq!(fsm.get_state(), "idle");
    }

    #[test]
    fn add_transition_validation_and_duplicate_rejection() {
        let mut fsm = Fsm::new();
        fsm.add_state("idle");

        // Missing target state must fail.
        let missing_target = fsm.add_transition("idle", "play", "playing", None);
        assert!(matches!(missing_target, Err(VlcError::InvalidArg(_))));
        assert_eq!(fsm.transition_count(), 0);

        fsm.add_state("playing");
        fsm.add_state("paused");
        fsm.add_transition("idle", "play", "playing", None).unwrap();
        assert_eq!(fsm.transition_count(), 1);

        // Duplicate (state1, event) must fail and preserve original transition.
        let dup = fsm.add_transition("idle", "play", "paused", None);
        assert!(matches!(dup, Err(VlcError::Generic(_))));
        assert_eq!(fsm.transition_count(), 1);

        fsm.set_state("idle").unwrap();
        assert!(fsm.handle_transition("play"));
        assert_eq!(fsm.get_state(), "playing");
    }

    #[test]
    fn handle_transition_exact_and_hierarchical_fallback() {
        let mut fsm = Fsm::new();
        fsm.add_state("ready");
        fsm.add_state("generic_key");
        fsm.add_state("exact_up");
        fsm.set_state("ready").unwrap();

        let hits = Rc::new(Cell::new(0usize));
        let hits_clone = Rc::clone(&hits);
        let cmd = FsmCallback::with_type("CmdKey", move || {
            hits_clone.set(hits_clone.get() + 1);
        });
        assert_eq!(cmd.get_type(), "CmdKey");

        fsm.add_transition("ready", "key", "generic_key", Some(Box::new(cmd)))
            .unwrap();
        fsm.add_transition("ready", "key:up:Enter", "exact_up", None)
            .unwrap();

        // "key:up:F" is not registered directly, nor is "key:up"; falls back to "key".
        assert!(fsm.handle_transition("key:up:F"));
        assert_eq!(fsm.get_state(), "generic_key");
        assert_eq!(hits.get(), 1);

        // Exact match takes precedence over fallback.
        fsm.set_state("ready").unwrap();
        assert!(fsm.handle_transition("key:up:Enter"));
        assert_eq!(fsm.get_state(), "exact_up");
        assert_eq!(hits.get(), 1);

        // Unmatched event leaves state unchanged.
        assert!(!fsm.handle_transition("mouse:left:down"));
        assert_eq!(fsm.get_state(), "exact_up");
    }

    #[test]
    fn leading_colon_fallback_to_empty_event() {
        let mut fsm = Fsm::new();
        fsm.add_state("start");
        fsm.add_state("fallback");
        fsm.set_state("start").unwrap();

        // Matches C++ rfind(":", size) == 0 -> substr(0, 0) == "" before terminating.
        assert!(!fsm.handle_transition(":unregistered"));
        assert_eq!(fsm.get_state(), "start");

        fsm.add_transition("start", "", "fallback", None).unwrap();
        assert!(fsm.handle_transition(":anything"));
        assert_eq!(fsm.get_state(), "fallback");
    }
}
