//! Pure-Rust port of `videolan/vlc` `src/input/vlm_event.c` (and its event types
//! from `include/vlc_vlm.h` / `src/input/vlm_event.h`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `src/input/vlm_event.c`
//! - Copyright (C) 2009 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Variable name on the VLM object used to broadcast [`VlmEvent`] notifications
/// (`var_SetAddress( p_vlm, "intf-event", &event )`).
pub const VLM_EVENT_VAR_NAME: &str = "intf-event";

/// VLM event type discriminants (`enum vlm_event_type_e`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlmEventType {
    MediaAdded = 0x100,
    MediaRemoved = 0x101,
    MediaChanged = 0x102,
    MediaInstanceStarted = 0x200,
    MediaInstanceStopped = 0x201,
    MediaInstanceState = 0x202,
}

pub const VLM_EVENT_MEDIA_ADDED: i32 = VlmEventType::MediaAdded as i32;
pub const VLM_EVENT_MEDIA_REMOVED: i32 = VlmEventType::MediaRemoved as i32;
pub const VLM_EVENT_MEDIA_CHANGED: i32 = VlmEventType::MediaChanged as i32;
pub const VLM_EVENT_MEDIA_INSTANCE_STARTED: i32 = VlmEventType::MediaInstanceStarted as i32;
pub const VLM_EVENT_MEDIA_INSTANCE_STOPPED: i32 = VlmEventType::MediaInstanceStopped as i32;
pub const VLM_EVENT_MEDIA_INSTANCE_STATE: i32 = VlmEventType::MediaInstanceState as i32;

impl VlmEventType {
    /// Converts a raw C `vlm_event_type_e` integer value into [`VlmEventType`].
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0x100 => Some(Self::MediaAdded),
            0x101 => Some(Self::MediaRemoved),
            0x102 => Some(Self::MediaChanged),
            0x200 => Some(Self::MediaInstanceStarted),
            0x201 => Some(Self::MediaInstanceStopped),
            0x202 => Some(Self::MediaInstanceState),
            _ => None,
        }
    }
}

impl TryFrom<i32> for VlmEventType {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown VLM event type: 0x{value:x}")))
    }
}

impl fmt::Display for VlmEventType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::MediaAdded => "VLM_EVENT_MEDIA_ADDED",
            Self::MediaRemoved => "VLM_EVENT_MEDIA_REMOVED",
            Self::MediaChanged => "VLM_EVENT_MEDIA_CHANGED",
            Self::MediaInstanceStarted => "VLM_EVENT_MEDIA_INSTANCE_STARTED",
            Self::MediaInstanceStopped => "VLM_EVENT_MEDIA_INSTANCE_STOPPED",
            Self::MediaInstanceState => "VLM_EVENT_MEDIA_INSTANCE_STATE",
        };
        f.write_str(label)
    }
}

/// Input state reported by VLM media instance events (`enum vlm_state_e`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlmState {
    #[default]
    Init = 0,
    Opening = 1,
    Playing = 2,
    Pause = 3,
    End = 4,
    Error = 5,
}

pub const VLM_INIT_S: i32 = VlmState::Init as i32;
pub const VLM_OPENING_S: i32 = VlmState::Opening as i32;
pub const VLM_PLAYING_S: i32 = VlmState::Playing as i32;
pub const VLM_PAUSE_S: i32 = VlmState::Pause as i32;
pub const VLM_END_S: i32 = VlmState::End as i32;
pub const VLM_ERROR_S: i32 = VlmState::Error as i32;

impl VlmState {
    /// Converts a raw C `vlm_state_e` integer value into [`VlmState`].
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Init),
            1 => Some(Self::Opening),
            2 => Some(Self::Playing),
            3 => Some(Self::Pause),
            4 => Some(Self::End),
            5 => Some(Self::Error),
            _ => None,
        }
    }
}

impl TryFrom<i32> for VlmState {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown VLM state: {value}")))
    }
}

impl fmt::Display for VlmState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Init => "VLM_INIT_S",
            Self::Opening => "VLM_OPENING_S",
            Self::Playing => "VLM_PLAYING_S",
            Self::Pause => "VLM_PAUSE_S",
            Self::End => "VLM_END_S",
            Self::Error => "VLM_ERROR_S",
        };
        f.write_str(label)
    }
}

/// VLM event payload (`vlm_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlmEvent {
    /// Event discriminator (`i_type`).
    pub event_type: VlmEventType,
    /// Media identifier (`id`).
    pub id: i64,
    /// Media name (`psz_name`).
    pub name: Option<String>,
    /// Instance name (`psz_instance_name`), `None` for non-instance-state events.
    pub instance_name: Option<String>,
    /// Input instance state (`input_state`), `VlmState::Init` (`0`) when unused.
    pub input_state: VlmState,
}

type VlmEventCallback = Box<dyn FnMut(&VlmEvent)>;

struct CallbackEntry {
    id: u64,
    callback: VlmEventCallback,
}

/// VLM event bus / object representation (`vlm_t` `"intf-event"` dispatch surface).
pub struct Vlm {
    next_callback_id: u64,
    callbacks: Vec<CallbackEntry>,
    last_event: Option<VlmEvent>,
}

impl Default for Vlm {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Vlm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Vlm")
            .field("callback_count", &self.callbacks.len())
            .field("last_event", &self.last_event)
            .finish()
    }
}

impl Vlm {
    /// Creates a new VLM event dispatcher with no registered `"intf-event"` callbacks.
    pub fn new() -> Self {
        Self {
            next_callback_id: 1,
            callbacks: Vec::new(),
            last_event: None,
        }
    }

    /// Registers a callback listener on the `"intf-event"` variable and returns its handle.
    pub fn add_event_callback<F>(&mut self, callback: F) -> u64
    where
        F: FnMut(&VlmEvent) + 'static,
    {
        let id = self.next_callback_id;
        self.next_callback_id = self.next_callback_id.saturating_add(1);
        self.callbacks.push(CallbackEntry {
            id,
            callback: Box::new(callback),
        });
        id
    }

    /// Unregisters a previously registered `"intf-event"` callback by handle.
    pub fn remove_event_callback(&mut self, handle: u64) -> bool {
        let prev_len = self.callbacks.len();
        self.callbacks.retain(|entry| entry.id != handle);
        self.callbacks.len() != prev_len
    }

    /// Returns the most recently dispatched [`VlmEvent`], if any.
    pub fn last_event(&self) -> Option<&VlmEvent> {
        self.last_event.as_ref()
    }

    /// Safe equivalent of `var_SetAddress( p_vlm, var_name, &event )` for `"intf-event"`.
    pub fn var_set_address(&mut self, var_name: &str, event: VlmEvent) -> VlcResult<()> {
        if var_name != VLM_EVENT_VAR_NAME {
            return Err(VlcError::NoVar);
        }
        self.last_event = Some(event);
        if let Some(ref dispatched) = self.last_event {
            for entry in &mut self.callbacks {
                (entry.callback)(dispatched);
            }
        }
        Ok(())
    }
}

/// Dispatches `VLM_EVENT_MEDIA_ADDED` (`vlm_SendEventMediaAdded`).
pub fn vlm_send_event_media_added(vlm: &mut Vlm, id: i64, name: &str) {
    trigger(vlm, VlmEventType::MediaAdded, id, Some(name));
}

/// Dispatches `VLM_EVENT_MEDIA_REMOVED` (`vlm_SendEventMediaRemoved`).
pub fn vlm_send_event_media_removed(vlm: &mut Vlm, id: i64, name: &str) {
    trigger(vlm, VlmEventType::MediaRemoved, id, Some(name));
}

/// Dispatches `VLM_EVENT_MEDIA_CHANGED` (`vlm_SendEventMediaChanged`).
pub fn vlm_send_event_media_changed(vlm: &mut Vlm, id: i64, name: &str) {
    trigger(vlm, VlmEventType::MediaChanged, id, Some(name));
}

/// Dispatches `VLM_EVENT_MEDIA_INSTANCE_STARTED` (`vlm_SendEventMediaInstanceStarted`).
pub fn vlm_send_event_media_instance_started(vlm: &mut Vlm, id: i64, name: &str) {
    trigger(vlm, VlmEventType::MediaInstanceStarted, id, Some(name));
}

/// Dispatches `VLM_EVENT_MEDIA_INSTANCE_STOPPED` (`vlm_SendEventMediaInstanceStopped`).
pub fn vlm_send_event_media_instance_stopped(vlm: &mut Vlm, id: i64, name: &str) {
    trigger(vlm, VlmEventType::MediaInstanceStopped, id, Some(name));
}

/// Dispatches `VLM_EVENT_MEDIA_INSTANCE_STATE` (`vlm_SendEventMediaInstanceState`).
pub fn vlm_send_event_media_instance_state(
    vlm: &mut Vlm,
    id: i64,
    name: &str,
    instance_name: Option<&str>,
    state: VlmState,
) {
    trigger_instance_state(
        vlm,
        VlmEventType::MediaInstanceState,
        id,
        Some(name),
        instance_name,
        state,
    );
}

fn trigger(vlm: &mut Vlm, event_type: VlmEventType, id: i64, name: Option<&str>) {
    let event = VlmEvent {
        event_type,
        id,
        name: name.map(str::to_owned),
        input_state: VlmState::Init,
        instance_name: None,
    };
    let _ = vlm.var_set_address(VLM_EVENT_VAR_NAME, event);
}

fn trigger_instance_state(
    vlm: &mut Vlm,
    event_type: VlmEventType,
    id: i64,
    name: Option<&str>,
    instance_name: Option<&str>,
    input_state: VlmState,
) {
    let event = VlmEvent {
        event_type,
        id,
        name: name.map(str::to_owned),
        input_state,
        instance_name: instance_name.map(str::to_owned),
    };
    let _ = vlm.var_set_address(VLM_EVENT_VAR_NAME, event);
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[test]
    fn event_type_and_state_constants_match_upstream() {
        assert_eq!(VLM_EVENT_MEDIA_ADDED, 0x100);
        assert_eq!(VLM_EVENT_MEDIA_REMOVED, 0x101);
        assert_eq!(VLM_EVENT_MEDIA_CHANGED, 0x102);
        assert_eq!(VLM_EVENT_MEDIA_INSTANCE_STARTED, 0x200);
        assert_eq!(VLM_EVENT_MEDIA_INSTANCE_STOPPED, 0x201);
        assert_eq!(VLM_EVENT_MEDIA_INSTANCE_STATE, 0x202);

        assert_eq!(VlmEventType::try_from(0x100), Ok(VlmEventType::MediaAdded));
        assert_eq!(
            VlmEventType::try_from(0x202),
            Ok(VlmEventType::MediaInstanceState)
        );
        assert!(matches!(
            VlmEventType::try_from(0x999),
            Err(VlcError::InvalidArg(_))
        ));

        assert_eq!(VLM_INIT_S, 0);
        assert_eq!(VLM_OPENING_S, 1);
        assert_eq!(VLM_PLAYING_S, 2);
        assert_eq!(VLM_PAUSE_S, 3);
        assert_eq!(VLM_END_S, 4);
        assert_eq!(VLM_ERROR_S, 5);
        assert_eq!(VlmState::try_from(2), Ok(VlmState::Playing));
        assert!(matches!(VlmState::try_from(99), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn media_lifecycle_events_dispatch_correctly() {
        let mut vlm = Vlm::new();
        let log: Rc<RefCell<Vec<VlmEvent>>> = Rc::new(RefCell::new(Vec::new()));
        let log_clone = Rc::clone(&log);
        vlm.add_event_callback(move |ev| log_clone.borrow_mut().push(ev.clone()));

        vlm_send_event_media_added(&mut vlm, 42, "live-stream");
        vlm_send_event_media_changed(&mut vlm, 42, "live-stream");
        vlm_send_event_media_removed(&mut vlm, 42, "live-stream");

        let events = log.borrow();
        assert_eq!(events.len(), 3);
        assert_eq!(events[0].event_type, VlmEventType::MediaAdded);
        assert_eq!(events[1].event_type, VlmEventType::MediaChanged);
        assert_eq!(events[2].event_type, VlmEventType::MediaRemoved);
        for ev in events.iter() {
            assert_eq!(ev.id, 42);
            assert_eq!(ev.name.as_deref(), Some("live-stream"));
            assert_eq!(ev.instance_name, None);
            assert_eq!(ev.input_state, VlmState::Init);
        }
    }

    #[test]
    fn media_instance_events_and_state_dispatch_correctly() {
        let mut vlm = Vlm::new();
        let log: Rc<RefCell<Vec<VlmEvent>>> = Rc::new(RefCell::new(Vec::new()));
        let log_clone = Rc::clone(&log);
        vlm.add_event_callback(move |ev| log_clone.borrow_mut().push(ev.clone()));

        vlm_send_event_media_instance_started(&mut vlm, 7, "vod-item");
        vlm_send_event_media_instance_state(
            &mut vlm,
            7,
            "vod-item",
            Some("default"),
            VlmState::Playing,
        );
        vlm_send_event_media_instance_state(&mut vlm, 7, "vod-item", None, VlmState::Error);
        vlm_send_event_media_instance_stopped(&mut vlm, 7, "vod-item");

        let events = log.borrow();
        assert_eq!(events.len(), 4);

        assert_eq!(events[0].event_type, VlmEventType::MediaInstanceStarted);
        assert_eq!(events[0].instance_name, None);
        assert_eq!(events[0].input_state, VlmState::Init);

        assert_eq!(events[1].event_type, VlmEventType::MediaInstanceState);
        assert_eq!(events[1].instance_name.as_deref(), Some("default"));
        assert_eq!(events[1].input_state, VlmState::Playing);

        assert_eq!(events[2].event_type, VlmEventType::MediaInstanceState);
        assert_eq!(events[2].instance_name, None);
        assert_eq!(events[2].input_state, VlmState::Error);

        assert_eq!(events[3].event_type, VlmEventType::MediaInstanceStopped);
        assert_eq!(events[3].instance_name, None);
        assert_eq!(events[3].input_state, VlmState::Init);
    }

    #[test]
    fn callback_removal_and_unknown_var_validation() {
        let mut vlm = Vlm::new();
        let count_a = Rc::new(RefCell::new(0usize));
        let count_b = Rc::new(RefCell::new(0usize));

        let a_clone = Rc::clone(&count_a);
        let h_a = vlm.add_event_callback(move |_| *a_clone.borrow_mut() += 1);
        let b_clone = Rc::clone(&count_b);
        let _h_b = vlm.add_event_callback(move |_| *b_clone.borrow_mut() += 1);

        vlm_send_event_media_added(&mut vlm, 1, "m1");
        assert!(vlm.remove_event_callback(h_a));
        assert!(!vlm.remove_event_callback(h_a));
        vlm_send_event_media_removed(&mut vlm, 1, "m1");

        assert_eq!(*count_a.borrow(), 1);
        assert_eq!(*count_b.borrow(), 2);
        assert_eq!(
            vlm.last_event().map(|e| e.event_type),
            Some(VlmEventType::MediaRemoved)
        );

        let err = vlm.var_set_address(
            "nonexistent-var",
            VlmEvent {
                event_type: VlmEventType::MediaAdded,
                id: 1,
                name: None,
                instance_name: None,
                input_state: VlmState::Init,
            },
        );
        assert_eq!(err, Err(VlcError::NoVar));
    }
}
