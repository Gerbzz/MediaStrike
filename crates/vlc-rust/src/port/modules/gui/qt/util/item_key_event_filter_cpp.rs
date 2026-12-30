//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/item_key_event_filter.cpp`
//! (and its companion declaration `modules/gui/qt/util/item_key_event_filter.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Licensed under the GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).
//!
//! `ItemKeyEventFilter` (exposed to QML as `KeyEventFilter`) installs itself as an event filter
//! on a target `QObject` and forwards `KeyPress` and `KeyRelease` events to its own QML `Keys`
//! handler before the target sees them. If the QML handler accepts the event, the filter returns
//! `true` to block propagation to the target; otherwise the fallback `key_press_event` /
//! `key_release_event` resets `qml_accepted` to `false` and marks the local `KeyEvent` accepted
//! so it does not propagate further up the filter item's own parent chain.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// QML element name declared via `QML_NAMED_ELEMENT(KeyEventFilter)`.
pub const QML_ELEMENT_NAME: &str = "KeyEventFilter";

static NEXT_FILTER_ID: AtomicU64 = AtomicU64::new(1);

/// Event type discriminant mirroring the `QEvent::Type` subset handled by `ItemKeyEventFilter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EventType {
    KeyPress,
    KeyRelease,
    Other(u32),
}

/// Pure-Rust representation of a `QKeyEvent`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KeyEvent {
    pub key: u32,
    pub modifiers: u32,
    pub text: String,
    pub auto_repeat: bool,
    accepted: bool,
}

impl KeyEvent {
    /// Creates a new key event with the given virtual key code.
    pub fn new(key: u32) -> Self {
        Self {
            key,
            modifiers: 0,
            text: String::new(),
            auto_repeat: false,
            accepted: false,
        }
    }

    /// Creates a key event with key code, modifier mask, text payload, and auto-repeat flag.
    pub fn with_details(
        key: u32,
        modifiers: u32,
        text: impl Into<String>,
        auto_repeat: bool,
    ) -> Self {
        Self {
            key,
            modifiers,
            text: text.into(),
            auto_repeat,
            accepted: false,
        }
    }

    /// Returns whether the event has been marked accepted (`QEvent::isAccepted`).
    pub fn is_accepted(&self) -> bool {
        self.accepted
    }

    /// Sets the accepted state (`QEvent::setAccepted`).
    pub fn set_accepted(&mut self, accepted: bool) {
        self.accepted = accepted;
    }
}

/// Pure-Rust representation of a `QEvent` dispatched through `event_filter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Event {
    KeyPress(KeyEvent),
    KeyRelease(KeyEvent),
    Other(u32),
}

impl Event {
    /// Returns the `QEvent::Type` equivalent of this event.
    pub fn event_type(&self) -> EventType {
        match self {
            Self::KeyPress(_) => EventType::KeyPress,
            Self::KeyRelease(_) => EventType::KeyRelease,
            Self::Other(code) => EventType::Other(*code),
        }
    }

    /// Returns a mutable reference to the inner `KeyEvent` when this is a key event.
    pub fn as_key_event_mut(&mut self) -> Option<&mut KeyEvent> {
        match self {
            Self::KeyPress(ev) | Self::KeyRelease(ev) => Some(ev),
            Self::Other(_) => None,
        }
    }

    /// Returns an immutable reference to the inner `KeyEvent` when this is a key event.
    pub fn as_key_event(&self) -> Option<&KeyEvent> {
        match self {
            Self::KeyPress(ev) | Self::KeyRelease(ev) => Some(ev),
            Self::Other(_) => None,
        }
    }
}

/// Minimal `QObject` target model tracking installed event filter IDs.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct EventTarget {
    name: String,
    installed_filters: Vec<u64>,
}

impl EventTarget {
    /// Creates a named event target object.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            installed_filters: Vec::new(),
        }
    }

    /// Returns the object name of this target.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Mirrors `QObject::installEventFilter`: registers `filter_id` (moving it to the back if present).
    pub fn install_event_filter(&mut self, filter_id: u64) {
        self.installed_filters.retain(|&id| id != filter_id);
        self.installed_filters.push(filter_id);
    }

    /// Mirrors `QObject::removeEventFilter`: detaches `filter_id` if installed.
    pub fn remove_event_filter(&mut self, filter_id: u64) -> bool {
        let before = self.installed_filters.len();
        self.installed_filters.retain(|&id| id != filter_id);
        self.installed_filters.len() != before
    }

    /// Returns `true` if `filter_id` is currently installed on this target.
    pub fn has_event_filter(&self, filter_id: u64) -> bool {
        self.installed_filters.contains(&filter_id)
    }

    /// Returns the number of currently installed event filters.
    pub fn filter_count(&self) -> usize {
        self.installed_filters.len()
    }
}

/// Callback signature representing QML `Keys.onPressed` / `Keys.onReleased` handlers.
pub type KeyHandler = Box<dyn FnMut(&mut KeyEvent)>;

/// Alias matching `QML_NAMED_ELEMENT(KeyEventFilter)`.
pub type KeyEventFilter = ItemKeyEventFilter;

/// Pure-Rust port of `ItemKeyEventFilter` (`QQuickItem` event filter for QML key interception).
pub struct ItemKeyEventFilter {
    id: u64,
    parent: Option<String>,
    m_target: Option<Rc<RefCell<EventTarget>>>,
    m_enabled: bool,
    m_qml_accepted: bool,
    on_pressed: Option<KeyHandler>,
    on_released: Option<KeyHandler>,
}

impl fmt::Debug for ItemKeyEventFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ItemKeyEventFilter")
            .field("id", &self.id)
            .field("parent", &self.parent)
            .field("has_target", &self.m_target.is_some())
            .field("enabled", &self.m_enabled)
            .field("qml_accepted", &self.m_qml_accepted)
            .field("has_on_pressed", &self.on_pressed.is_some())
            .field("has_on_released", &self.on_released.is_some())
            .finish()
    }
}

impl Default for ItemKeyEventFilter {
    fn default() -> Self {
        Self::new(None)
    }
}

impl ItemKeyEventFilter {
    /// Constructs a new `ItemKeyEventFilter` with an optional parent item identifier.
    ///
    /// Mirrors `ItemKeyEventFilter::ItemKeyEventFilter(QQuickItem *parent)`.
    pub fn new(parent: Option<String>) -> Self {
        Self {
            id: NEXT_FILTER_ID.fetch_add(1, Ordering::Relaxed),
            parent,
            m_target: None,
            m_enabled: true,
            m_qml_accepted: false,
            on_pressed: None,
            on_released: None,
        }
    }

    /// Returns the unique instance ID used when registering on an `EventTarget`.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the optional parent item identifier.
    pub fn parent(&self) -> Option<&str> {
        self.parent.as_deref()
    }

    /// Returns whether filtering is currently enabled (`m_enabled`).
    pub fn is_enabled(&self) -> bool {
        self.m_enabled
    }

    /// Enables or disables key event filtering (`Q_PROPERTY(bool enabled ...)`).
    pub fn set_enabled(&mut self, enabled: bool) {
        self.m_enabled = enabled;
    }

    /// Returns the last `m_qmlAccepted` flag value.
    pub fn qml_accepted(&self) -> bool {
        self.m_qml_accepted
    }

    /// Returns a cloned handle to the current target object, if set.
    pub fn target(&self) -> Option<Rc<RefCell<EventTarget>>> {
        self.m_target.clone()
    }

    /// Installs this filter on `target` and stores it as `m_target`.
    ///
    /// Mirrors `ItemKeyEventFilter::setTarget(QObject *target)`. If a different target was
    /// previously attached, this filter is removed from the previous target first.
    pub fn set_target(&mut self, target: Rc<RefCell<EventTarget>>) {
        if let Some(prev) = self.m_target.take() {
            if !Rc::ptr_eq(&prev, &target) {
                prev.borrow_mut().remove_event_filter(self.id);
            }
        }
        target.borrow_mut().install_event_filter(self.id);
        self.m_target = Some(target);
    }

    /// Fallible variant of `set_target` mirroring `assert(target)` without panicking on `None`.
    pub fn try_set_target(&mut self, target: Option<Rc<RefCell<EventTarget>>>) -> VlcResult<()> {
        let Some(target) = target else {
            return Err(VlcError::NoObj);
        };
        self.set_target(target);
        Ok(())
    }

    /// Detaches from the current target object, if any.
    pub fn clear_target(&mut self) {
        if let Some(prev) = self.m_target.take() {
            prev.borrow_mut().remove_event_filter(self.id);
        }
    }

    /// Registers the QML `Keys.onPressed` callback invoked during `send_event`.
    pub fn set_on_pressed<F>(&mut self, handler: F)
    where
        F: FnMut(&mut KeyEvent) + 'static,
    {
        self.on_pressed = Some(Box::new(handler));
    }

    /// Registers the QML `Keys.onReleased` callback invoked during `send_event`.
    pub fn set_on_released<F>(&mut self, handler: F)
    where
        F: FnMut(&mut KeyEvent) + 'static,
    {
        self.on_released = Some(Box::new(handler));
    }

    /// Fallback handler invoked when the QML key press handler did not accept the event.
    ///
    /// Mirrors `ItemKeyEventFilter::keyPressEvent(QKeyEvent *event)`:
    /// resets `m_qml_accepted` to `false` and marks `event` accepted to stop further propagation.
    pub fn key_press_event(&mut self, event: &mut KeyEvent) {
        self.m_qml_accepted = false;
        event.set_accepted(true);
    }

    /// Fallback handler invoked when the QML key release handler did not accept the event.
    ///
    /// Mirrors `ItemKeyEventFilter::keyReleaseEvent(QKeyEvent *event)`:
    /// resets `m_qml_accepted` to `false` and marks `event` accepted to stop further propagation.
    pub fn key_release_event(&mut self, event: &mut KeyEvent) {
        self.m_qml_accepted = false;
        event.set_accepted(true);
    }

    /// Mirrors `QCoreApplication::sendEvent(this, event)` for key press/release events.
    fn send_event(&mut self, event: &mut Event) {
        match event {
            Event::KeyPress(key_ev) => {
                key_ev.set_accepted(false);
                if let Some(handler) = self.on_pressed.as_mut() {
                    handler(key_ev);
                }
                if !key_ev.is_accepted() {
                    self.key_press_event(key_ev);
                }
            }
            Event::KeyRelease(key_ev) => {
                key_ev.set_accepted(false);
                if let Some(handler) = self.on_released.as_mut() {
                    handler(key_ev);
                }
                if !key_ev.is_accepted() {
                    self.key_release_event(key_ev);
                }
            }
            Event::Other(_) => {}
        }
    }

    /// Filters events sent to the target object.
    ///
    /// Mirrors `ItemKeyEventFilter::eventFilter(QObject *, QEvent *event)`:
    /// - Returns `false` immediately when `m_enabled` is `false`.
    /// - For `KeyPress` and `KeyRelease`, sets `m_qml_accepted = true`, forwards the event to
    ///   `self` via `send_event`, and returns the resulting `m_qml_accepted`.
    /// - Returns `false` for all other event types.
    pub fn event_filter(&mut self, _obj: Option<&EventTarget>, event: &mut Event) -> bool {
        if !self.m_enabled {
            return false;
        }

        let mut ret = false;
        match event.event_type() {
            EventType::KeyPress | EventType::KeyRelease => {
                self.m_qml_accepted = true;
                self.send_event(event);
                ret = self.m_qml_accepted;
            }
            EventType::Other(_) => {}
        }
        ret
    }
}

impl Drop for ItemKeyEventFilter {
    /// Mirrors `ItemKeyEventFilter::~ItemKeyEventFilter()`:
    /// removes this filter from `m_target` if one is attached.
    fn drop(&mut self) {
        if let Some(target) = self.m_target.take() {
            target.borrow_mut().remove_event_filter(self.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_installation_and_drop_cleanup() {
        let target = Rc::new(RefCell::new(EventTarget::new("rootWindow")));
        {
            let mut filter = KeyEventFilter::new(Some("parentItem".to_string()));
            assert!(filter.is_enabled());
            assert!(!filter.qml_accepted());
            assert_eq!(filter.parent(), Some("parentItem"));
            assert_eq!(QML_ELEMENT_NAME, "KeyEventFilter");

            filter.set_target(Rc::clone(&target));
            assert!(target.borrow().has_event_filter(filter.id()));
            assert_eq!(target.borrow().filter_count(), 1);
        }
        assert_eq!(target.borrow().filter_count(), 0);
    }

    #[test]
    fn try_set_target_rejects_none_and_replaces_previous() {
        let first = Rc::new(RefCell::new(EventTarget::new("first")));
        let second = Rc::new(RefCell::new(EventTarget::new("second")));
        let mut filter = ItemKeyEventFilter::default();

        assert_eq!(filter.try_set_target(None), Err(VlcError::NoObj));
        assert!(filter.try_set_target(Some(Rc::clone(&first))).is_ok());
        assert!(first.borrow().has_event_filter(filter.id()));

        filter.set_target(Rc::clone(&second));
        assert!(!first.borrow().has_event_filter(filter.id()));
        assert!(second.borrow().has_event_filter(filter.id()));
    }

    #[test]
    fn qml_accepted_event_blocks_target_propagation() {
        let mut filter = ItemKeyEventFilter::default();
        filter.set_on_pressed(|ev| ev.set_accepted(true));
        filter.set_on_released(|ev| ev.set_accepted(true));

        let mut press = Event::KeyPress(KeyEvent::new(0x20));
        assert!(filter.event_filter(None, &mut press));
        assert!(filter.qml_accepted());
        assert!(press.as_key_event().is_some_and(KeyEvent::is_accepted));

        let mut release = Event::KeyRelease(KeyEvent::new(0x20));
        assert!(filter.event_filter(None, &mut release));
        assert!(filter.qml_accepted());
        assert!(release.as_key_event().is_some_and(KeyEvent::is_accepted));
    }

    #[test]
    fn unhandled_key_event_falls_back_and_passes_through_filter() {
        let mut filter = ItemKeyEventFilter::default();
        filter.set_on_pressed(|ev| ev.set_accepted(false));

        let mut press = Event::KeyPress(KeyEvent::with_details(0x41, 0, "a", false));
        assert!(!filter.event_filter(None, &mut press));
        assert!(!filter.qml_accepted());
        assert!(press.as_key_event().is_some_and(KeyEvent::is_accepted));

        let mut release = Event::KeyRelease(KeyEvent::new(0x41));
        assert!(!filter.event_filter(None, &mut release));
        assert!(!filter.qml_accepted());
        assert!(release.as_key_event().is_some_and(KeyEvent::is_accepted));
    }

    #[test]
    fn disabled_filter_and_non_key_events_return_false() {
        let mut filter = ItemKeyEventFilter::default();
        filter.set_on_pressed(|ev| ev.set_accepted(true));

        let mut other = Event::Other(42);
        assert!(!filter.event_filter(None, &mut other));
        assert!(!filter.qml_accepted());

        filter.set_enabled(false);
        let mut press = Event::KeyPress(KeyEvent::new(0x0D));
        assert!(!filter.event_filter(None, &mut press));
        assert!(!press.as_key_event().is_some_and(KeyEvent::is_accepted));
    }
}
