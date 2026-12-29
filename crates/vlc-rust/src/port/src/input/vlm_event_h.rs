//! Pure-Rust port of `videolan/vlc` `src/input/vlm_event.h`.
//!
//! Original provenance:
//! - File: `src/input/vlm_event.h` (`vlm_event.h: VLM event functions`)
//! - Copyright (C) 2009 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides the VLM (VideoLAN Manager) event types, instance state enum, event
//! payload representation, sink/dispatcher abstraction for `"intf-event"`, and
//! the six VLM event emission functions declared in `src/input/vlm_event.h`.

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Name of the VLM object variable carrying emitted [`VlmEvent`] notifications.
pub const VLM_INTF_EVENT_VAR: &str = "intf-event";

/// Numeric event type constant for media added (`VLM_EVENT_MEDIA_ADDED`).
pub const VLM_EVENT_MEDIA_ADDED: i32 = 0x100;
/// Numeric event type constant for media removed (`VLM_EVENT_MEDIA_REMOVED`).
pub const VLM_EVENT_MEDIA_REMOVED: i32 = 0x101;
/// Numeric event type constant for media changed (`VLM_EVENT_MEDIA_CHANGED`).
pub const VLM_EVENT_MEDIA_CHANGED: i32 = 0x102;

/// Numeric event type constant for media instance started (`VLM_EVENT_MEDIA_INSTANCE_STARTED`).
pub const VLM_EVENT_MEDIA_INSTANCE_STARTED: i32 = 0x200;
/// Numeric event type constant for media instance stopped (`VLM_EVENT_MEDIA_INSTANCE_STOPPED`).
pub const VLM_EVENT_MEDIA_INSTANCE_STOPPED: i32 = 0x201;
/// Numeric event type constant for media instance state (`VLM_EVENT_MEDIA_INSTANCE_STATE`).
pub const VLM_EVENT_MEDIA_INSTANCE_STATE: i32 = 0x202;

/// Numeric state constant for `VLM_INIT_S`.
pub const VLM_INIT_S: i32 = 0;
/// Numeric state constant for `VLM_OPENING_S`.
pub const VLM_OPENING_S: i32 = 1;
/// Numeric state constant for `VLM_PLAYING_S`.
pub const VLM_PLAYING_S: i32 = 2;
/// Numeric state constant for `VLM_PAUSE_S`.
pub const VLM_PAUSE_S: i32 = 3;
/// Numeric state constant for `VLM_END_S`.
pub const VLM_END_S: i32 = 4;
/// Numeric state constant for `VLM_ERROR_S`.
pub const VLM_ERROR_S: i32 = 5;

/// VLM event identifier (`enum vlm_event_type_e`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlmEventType {
    MediaAdded = VLM_EVENT_MEDIA_ADDED,
    MediaRemoved = VLM_EVENT_MEDIA_REMOVED,
    MediaChanged = VLM_EVENT_MEDIA_CHANGED,
    MediaInstanceStarted = VLM_EVENT_MEDIA_INSTANCE_STARTED,
    MediaInstanceStopped = VLM_EVENT_MEDIA_INSTANCE_STOPPED,
    MediaInstanceState = VLM_EVENT_MEDIA_INSTANCE_STATE,
}

impl VlmEventType {
    /// Returns the upstream C numeric constant for this event type.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for VlmEventType {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            VLM_EVENT_MEDIA_ADDED => Ok(Self::MediaAdded),
            VLM_EVENT_MEDIA_REMOVED => Ok(Self::MediaRemoved),
            VLM_EVENT_MEDIA_CHANGED => Ok(Self::MediaChanged),
            VLM_EVENT_MEDIA_INSTANCE_STARTED => Ok(Self::MediaInstanceStarted),
            VLM_EVENT_MEDIA_INSTANCE_STOPPED => Ok(Self::MediaInstanceStopped),
            VLM_EVENT_MEDIA_INSTANCE_STATE => Ok(Self::MediaInstanceState),
            other => Err(VlcError::InvalidArg(format!(
                "unknown VLM event type: 0x{other:x}"
            ))),
        }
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

/// VLM media instance playback state (`enum vlm_state_e`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlmState {
    #[default]
    Init = VLM_INIT_S,
    Opening = VLM_OPENING_S,
    Playing = VLM_PLAYING_S,
    Pause = VLM_PAUSE_S,
    End = VLM_END_S,
    Error = VLM_ERROR_S,
}

impl VlmState {
    /// Returns the upstream C numeric constant for this VLM state.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for VlmState {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            VLM_INIT_S => Ok(Self::Init),
            VLM_OPENING_S => Ok(Self::Opening),
            VLM_PLAYING_S => Ok(Self::Playing),
            VLM_PAUSE_S => Ok(Self::Pause),
            VLM_END_S => Ok(Self::End),
            VLM_ERROR_S => Ok(Self::Error),
            other => Err(VlcError::InvalidArg(format!(
                "unknown VLM state: {other}"
            ))),
        }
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

/// Event payload delivered on the VLM `"intf-event"` channel (`vlm_event_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlmEvent {
    /// Event kind (`i_type`).
    pub event_type: VlmEventType,
    /// Media numeric identifier (`id`).
    pub id: i64,
    /// Media descriptive name (`psz_name`).
    pub name: String,
    /// Media instance descriptive name (`psz_instance_name`), if applicable.
    pub instance_name: Option<String>,
    /// Input instance state (`input_state`).
    pub input_state: VlmState,
}

impl VlmEvent {
    /// Constructs a generic VLM media or instance lifecycle event
    /// (`input_state = VlmState::Init`, `instance_name = None`).
    pub fn media(event_type: VlmEventType, id: i64, name: impl Into<String>) -> Self {
        Self {
            event_type,
            id,
            name: name.into(),
            instance_name: None,
            input_state: VlmState::Init,
        }
    }

    /// Constructs a `VLM_EVENT_MEDIA_INSTANCE_STATE` event.
    pub fn media_instance_state(
        id: i64,
        name: impl Into<String>,
        instance_name: Option<&str>,
        input_state: VlmState,
    ) -> Self {
        Self {
            event_type: VlmEventType::MediaInstanceState,
            id,
            name: name.into(),
            instance_name: instance_name.map(str::to_owned),
            input_state,
        }
    }
}

/// Receiver abstraction for VLM `"intf-event"` notifications (`vlm_t` event sink).
pub trait VlmEventSink {
    /// Delivers a single [`VlmEvent`] to this VLM instance or listener.
    fn send_vlm_event(&mut self, event: VlmEvent);
}

impl<F> VlmEventSink for F
where
    F: FnMut(VlmEvent),
{
    fn send_vlm_event(&mut self, event: VlmEvent) {
        self(event);
    }
}

impl VlmEventSink for Vec<VlmEvent> {
    fn send_vlm_event(&mut self, event: VlmEvent) {
        self.push(event);
    }
}

type ListenerEntry = (u64, Box<dyn FnMut(&VlmEvent) + Send>);

/// In-memory VLM `"intf-event"` bus mirroring `var_SetAddress(p_vlm, "intf-event", &event)`.
#[derive(Default)]
pub struct VlmEventDispatcher {
    next_id: u64,
    listeners: Vec<ListenerEntry>,
    last_event: Option<VlmEvent>,
}

impl fmt::Debug for VlmEventDispatcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlmEventDispatcher")
            .field("listener_count", &self.listeners.len())
            .field("last_event", &self.last_event)
            .finish()
    }
}

impl VlmEventDispatcher {
    /// Creates a new empty [`VlmEventDispatcher`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a listener callback for `"intf-event"` notifications and returns its token.
    pub fn add_listener<F>(&mut self, callback: F) -> u64
    where
        F: FnMut(&VlmEvent) + Send + 'static,
    {
        let token = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.listeners.push((token, Box::new(callback)));
        token
    }

    /// Removes a previously registered listener by token.
    pub fn remove_listener(&mut self, token: u64) -> bool {
        let before = self.listeners.len();
        self.listeners.retain(|(id, _)| *id != token);
        self.listeners.len() != before
    }

    /// Removes all registered listeners.
    pub fn clear_listeners(&mut self) {
        self.listeners.clear();
    }

    /// Returns the number of currently registered listeners.
    pub fn listener_count(&self) -> usize {
        self.listeners.len()
    }

    /// Returns the most recently dispatched event, if any.
    pub fn last_event(&self) -> Option<&VlmEvent> {
        self.last_event.as_ref()
    }
}

impl VlmEventSink for VlmEventDispatcher {
    fn send_vlm_event(&mut self, event: VlmEvent) {
        for (_, listener) in &mut self.listeners {
            listener(&event);
        }
        self.last_event = Some(event);
    }
}

impl VlmEventSink for Arc<Mutex<VlmEventDispatcher>> {
    fn send_vlm_event(&mut self, event: VlmEvent) {
        if let Ok(mut guard) = self.lock() {
            guard.send_vlm_event(event);
        }
    }
}

/// Emits `VLM_EVENT_MEDIA_ADDED` (`vlm_SendEventMediaAdded`).
pub fn vlm_send_event_media_added<S: VlmEventSink + ?Sized>(vlm: &mut S, id: i64, name: &str) {
    vlm.send_vlm_event(VlmEvent::media(VlmEventType::MediaAdded, id, name));
}

/// Emits `VLM_EVENT_MEDIA_REMOVED` (`vlm_SendEventMediaRemoved`).
pub fn vlm_send_event_media_removed<S: VlmEventSink + ?Sized>(vlm: &mut S, id: i64, name: &str) {
    vlm.send_vlm_event(VlmEvent::media(VlmEventType::MediaRemoved, id, name));
}

/// Emits `VLM_EVENT_MEDIA_CHANGED` (`vlm_SendEventMediaChanged`).
pub fn vlm_send_event_media_changed<S: VlmEventSink + ?Sized>(vlm: &mut S, id: i64, name: &str) {
    vlm.send_vlm_event(VlmEvent::media(VlmEventType::MediaChanged, id, name));
}

/// Emits `VLM_EVENT_MEDIA_INSTANCE_STARTED` (`vlm_SendEventMediaInstanceStarted`).
pub fn vlm_send_event_media_instance_started<S: VlmEventSink + ?Sized>(
    vlm: &mut S,
    id: i64,
    name: &str,
) {
    vlm.send_vlm_event(VlmEvent::media(
        VlmEventType::MediaInstanceStarted,
        id,
        name,
    ));
}

/// Emits `VLM_EVENT_MEDIA_INSTANCE_STOPPED` (`vlm_SendEventMediaInstanceStopped`).
pub fn vlm_send_event_media_instance_stopped<S: VlmEventSink + ?Sized>(
    vlm: &mut S,
    id: i64,
    name: &str,
) {
    vlm.send_vlm_event(VlmEvent::media(
        VlmEventType::MediaInstanceStopped,
        id,
        name,
    ));
}

/// Emits `VLM_EVENT_MEDIA_INSTANCE_STATE` (`vlm_SendEventMediaInstanceState`).
pub fn vlm_send_event_media_instance_state<S: VlmEventSink + ?Sized>(
    vlm: &mut S,
    id: i64,
    name: &str,
    instance_name: Option<&str>,
    state: VlmState,
) {
    vlm.send_vlm_event(VlmEvent::media_instance_state(
        id,
        name,
        instance_name,
        state,
    ));
}

/// Upstream C-name alias for [`vlm_send_event_media_added`].
#[allow(non_snake_case)]
pub fn vlm_SendEventMediaAdded<S: VlmEventSink + ?Sized>(vlm: &mut S, id: i64, psz_name: &str) {
    vlm_send_event_media_added(vlm, id, psz_name);
}

/// Upstream C-name alias for [`vlm_send_event_media_removed`].
#[allow(non_snake_case)]
pub fn vlm_SendEventMediaRemoved<S: VlmEventSink + ?Sized>(vlm: &mut S, id: i64, psz_name: &str) {
    vlm_send_event_media_removed(vlm, id, psz_name);
}

/// Upstream C-name alias for [`vlm_send_event_media_changed`].
#[allow(non_snake_case)]
pub fn vlm_SendEventMediaChanged<S: VlmEventSink + ?Sized>(vlm: &mut S, id: i64, psz_name: &str) {
    vlm_send_event_media_changed(vlm, id, psz_name);
}

/// Upstream C-name alias for [`vlm_send_event_media_instance_started`].
#[allow(non_snake_case)]
pub fn vlm_SendEventMediaInstanceStarted<S: VlmEventSink + ?Sized>(
    vlm: &mut S,
    id: i64,
    psz_name: &str,
) {
    vlm_send_event_media_instance_started(vlm, id, psz_name);
}

/// Upstream C-name alias for [`vlm_send_event_media_instance_stopped`].
#[allow(non_snake_case)]
pub fn vlm_SendEventMediaInstanceStopped<S: VlmEventSink + ?Sized>(
    vlm: &mut S,
    id: i64,
    psz_name: &str,
) {
    vlm_send_event_media_instance_stopped(vlm, id, psz_name);
}

/// Upstream C-name alias for [`vlm_send_event_media_instance_state`].
#[allow(non_snake_case)]
pub fn vlm_SendEventMediaInstanceState<S: VlmEventSink + ?Sized>(
    vlm: &mut S,
    id: i64,
    psz_name: &str,
    psz_instance_name: Option<&str>,
    state: VlmState,
) {
    vlm_send_event_media_instance_state(vlm, id, psz_name, psz_instance_name, state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vlm_event_type_and_state_conversions() {
        assert_eq!(VlmEventType::MediaAdded.as_i32(), 0x100);
        assert_eq!(VlmEventType::MediaRemoved.as_i32(), 0x101);
        assert_eq!(VlmEventType::MediaChanged.as_i32(), 0x102);
        assert_eq!(VlmEventType::MediaInstanceStarted.as_i32(), 0x200);
        assert_eq!(VlmEventType::MediaInstanceStopped.as_i32(), 0x201);
        assert_eq!(VlmEventType::MediaInstanceState.as_i32(), 0x202);

        assert_eq!(VlmEventType::try_from(0x100), Ok(VlmEventType::MediaAdded));
        assert_eq!(
            VlmEventType::try_from(0x202),
            Ok(VlmEventType::MediaInstanceState)
        );
        assert!(matches!(
            VlmEventType::try_from(0x999),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(
            VlmEventType::MediaChanged.to_string(),
            "VLM_EVENT_MEDIA_CHANGED"
        );

        assert_eq!(VlmState::default(), VlmState::Init);
        assert_eq!(VlmState::try_from(0), Ok(VlmState::Init));
        assert_eq!(VlmState::try_from(2), Ok(VlmState::Playing));
        assert_eq!(VlmState::try_from(5), Ok(VlmState::Error));
        assert!(matches!(
            VlmState::try_from(99),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(VlmState::Pause.to_string(), "VLM_PAUSE_S");
    }

    #[test]
    fn test_media_lifecycle_events() {
        let mut events = Vec::new();
        vlm_send_event_media_added(&mut events, 42, "channel-1");
        vlm_send_event_media_changed(&mut events, 42, "channel-1");
        vlm_send_event_media_removed(&mut events, 42, "channel-1");

        assert_eq!(events.len(), 3);
        assert_eq!(
            events[0],
            VlmEvent {
                event_type: VlmEventType::MediaAdded,
                id: 42,
                name: "channel-1".to_string(),
                instance_name: None,
                input_state: VlmState::Init,
            }
        );
        assert_eq!(events[1].event_type, VlmEventType::MediaChanged);
        assert_eq!(events[2].event_type, VlmEventType::MediaRemoved);
        assert_eq!(events[2].input_state, VlmState::Init);
        assert_eq!(events[2].instance_name, None);
    }

    #[test]
    fn test_media_instance_events_and_state() {
        let mut bus = VlmEventDispatcher::new();
        assert_eq!(bus.last_event(), None);

        vlm_send_event_media_instance_started(&mut bus, 7, "vod-item");
        assert_eq!(
            bus.last_event().map(|e| e.event_type),
            Some(VlmEventType::MediaInstanceStarted)
        );

        vlm_send_event_media_instance_state(
            &mut bus,
            7,
            "vod-item",
            Some("default"),
            VlmState::Playing,
        );
        assert_eq!(
            bus.last_event(),
            Some(&VlmEvent {
                event_type: VlmEventType::MediaInstanceState,
                id: 7,
                name: "vod-item".to_string(),
                instance_name: Some("default".to_string()),
                input_state: VlmState::Playing,
            })
        );

        vlm_send_event_media_instance_state(&mut bus, 7, "vod-item", None, VlmState::Error);
        assert_eq!(
            bus.last_event(),
            Some(&VlmEvent {
                event_type: VlmEventType::MediaInstanceState,
                id: 7,
                name: "vod-item".to_string(),
                instance_name: None,
                input_state: VlmState::Error,
            })
        );

        vlm_send_event_media_instance_stopped(&mut bus, 7, "vod-item");
        assert_eq!(
            bus.last_event().map(|e| e.event_type),
            Some(VlmEventType::MediaInstanceStopped)
        );
    }

    #[test]
    fn test_dispatcher_listeners_and_c_wrappers() {
        let log_a = Arc::new(Mutex::new(Vec::new()));
        let log_b = Arc::new(Mutex::new(Vec::new()));

        let mut bus = VlmEventDispatcher::new();
        let log_a_clone = Arc::clone(&log_a);
        let token_a = bus.add_listener(move |ev| {
            if let Ok(mut guard) = log_a_clone.lock() {
                guard.push(ev.clone());
            }
        });
        let log_b_clone = Arc::clone(&log_b);
        let token_b = bus.add_listener(move |ev| {
            if let Ok(mut guard) = log_b_clone.lock() {
                guard.push(ev.clone());
            }
        });
        assert_eq!(bus.listener_count(), 2);

        vlm_SendEventMediaAdded(&mut bus, 1, "m1");
        vlm_SendEventMediaChanged(&mut bus, 1, "m1");
        assert!(bus.remove_listener(token_a));
        assert!(!bus.remove_listener(token_a));
        assert_eq!(bus.listener_count(), 1);

        vlm_SendEventMediaInstanceStarted(&mut bus, 1, "m1");
        vlm_SendEventMediaInstanceState(&mut bus, 1, "m1", Some("inst"), VlmState::Pause);
        vlm_SendEventMediaInstanceStopped(&mut bus, 1, "m1");
        vlm_SendEventMediaRemoved(&mut bus, 1, "m1");

        assert_eq!(log_a.lock().map(|g| g.len()).unwrap_or(0), 2);
        assert_eq!(log_b.lock().map(|g| g.len()).unwrap_or(0), 6);

        bus.clear_listeners();
        assert_eq!(bus.listener_count(), 0);
        assert!(!bus.remove_listener(token_b));
    }
}
