//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/menus/renderers/VLCRendererDiscovery.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/menus/renderers/VLCRendererDiscovery.m`
//!   (with interface declarations from `VLCRendererDiscovery.h` and `vlc_renderer_discovery.h`)
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - Author: Marvin Scholz <epirat07 at gmail dot com>
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).
//!   Underlying `vlc_renderer_discovery.h` contracts are LGPL-2.1-or-later.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Notification name emitted when a renderer item is discovered and added.
pub const VLC_RENDERER_ADDED_NOTIFICATION: &str = "VLCRendererAddedNotification";

/// Notification name emitted when a previously discovered renderer item is removed.
pub const VLC_RENDERER_REMOVED_NOTIFICATION: &str = "VLCRendererRemovedNotification";

/// Capability flag indicating the renderer supports audio streams (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: u32 = 0x0001;

/// Capability flag indicating the renderer supports video streams (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: u32 = 0x0002;

/// Pure-Rust representation of `VLCRendererItem` / `vlc_renderer_item_t`.
#[derive(Debug, Clone, Eq)]
pub struct VlcRendererItem {
    renderer_item_id: u64,
    name: String,
    identifier: String,
    renderer_type: String,
    demux_filter: Option<String>,
    icon_uri: Option<String>,
    capability_flags: u32,
    meta: VlcMeta,
}

impl VlcRendererItem {
    /// Creates a new renderer item wrapper mirroring `vlc_renderer_item_new` / `initWithRendererItem:`.
    pub fn new(
        renderer_item_id: u64,
        name: impl Into<String>,
        identifier: impl Into<String>,
        renderer_type: impl Into<String>,
        icon_uri: Option<String>,
        capability_flags: u32,
    ) -> VlcResult<Self> {
        let name = name.into();
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer item name must not be empty".to_string(),
            ));
        }
        Ok(Self {
            renderer_item_id,
            name,
            identifier: identifier.into(),
            renderer_type: renderer_type.into(),
            demux_filter: None,
            icon_uri,
            capability_flags,
            meta: VlcMeta::new(),
        })
    }

    /// Sets the optional demux filter associated with this renderer item.
    pub fn with_demux_filter(mut self, demux_filter: Option<String>) -> Self {
        self.demux_filter = demux_filter;
        self
    }

    /// Attaches metadata fields to this renderer item.
    pub fn with_meta(mut self, meta: VlcMeta) -> Self {
        self.meta = meta;
        self
    }

    /// Unique identity matching upstream pointer comparison (`item.rendererItem == other.rendererItem`).
    pub const fn renderer_item_id(&self) -> u64 {
        self.renderer_item_id
    }

    /// Human-readable name of the renderer item.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Sout command / identifier of the renderer item.
    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// Raw type string of the renderer item (e.g., `"chromecast"`, `"stream_out_dlna"`).
    pub fn renderer_type(&self) -> &str {
        &self.renderer_type
    }

    /// User-readable renderer type matching `VLCRendererItem.userReadableType`.
    pub fn user_readable_type(&self) -> &str {
        match self.renderer_type.as_str() {
            "stream_out_dlna" => "DLNA",
            "chromecast" => "Chromecast",
            other => other,
        }
    }

    /// Optional demux filter string.
    pub fn demux_filter(&self) -> Option<&str> {
        self.demux_filter.as_deref()
    }

    /// Optional icon URI for the renderer item.
    pub fn icon_uri(&self) -> Option<&str> {
        self.icon_uri.as_deref()
    }

    /// Capability bitmask (`VLC_RENDERER_CAN_AUDIO` | `VLC_RENDERER_CAN_VIDEO`).
    pub const fn capability_flags(&self) -> u32 {
        self.capability_flags
    }

    /// Returns `true` if this renderer advertises audio capability.
    pub const fn can_audio(&self) -> bool {
        (self.capability_flags & VLC_RENDERER_CAN_AUDIO) != 0
    }

    /// Returns `true` if this renderer advertises video capability.
    pub const fn can_video(&self) -> bool {
        (self.capability_flags & VLC_RENDERER_CAN_VIDEO) != 0
    }

    /// Returns attached metadata.
    pub fn meta(&self) -> &VlcMeta {
        &self.meta
    }
}

impl PartialEq for VlcRendererItem {
    fn eq(&self, other: &Self) -> bool {
        self.renderer_item_id == other.renderer_item_id
    }
}

/// Log severity level matching VLC `msg_Dbg` / `msg_Err` diagnostics in `VLCRendererDiscovery.m`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DiscoveryLogLevel {
    Debug,
    Error,
}

/// Recorded diagnostic log entry emitted by `VlcRendererDiscovery`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DiscoveryLogEntry {
    pub level: DiscoveryLogLevel,
    pub message: String,
}

/// Notification posted when a renderer item is added or removed.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RendererNotification {
    pub name: &'static str,
    pub item: VlcRendererItem,
}

/// Raw callback event queued from the underlying `vlc_renderer_discovery_t` owner.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DiscoveryRawEvent {
    ItemAdded(VlcRendererItem),
    ItemRemoved(VlcRendererItem),
}

/// Owner callback handle mirroring `struct vlc_renderer_discovery_owner`.
#[derive(Clone, Debug)]
pub struct RendererDiscoveryOwner {
    queue: Arc<Mutex<VecDeque<DiscoveryRawEvent>>>,
}

impl RendererDiscoveryOwner {
    fn new(queue: Arc<Mutex<VecDeque<DiscoveryRawEvent>>>) -> Self {
        Self { queue }
    }

    /// Queues an item-added event for main-queue dispatch.
    pub fn emit_item_added(&self, item: VlcRendererItem) {
        let mut guard = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        guard.push_back(DiscoveryRawEvent::ItemAdded(item));
    }

    /// Queues an item-removed event for main-queue dispatch.
    pub fn emit_item_removed(&self, item: VlcRendererItem) {
        let mut guard = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        guard.push_back(DiscoveryRawEvent::ItemRemoved(item));
    }
}

/// Event callback mirroring static `renderer_event_item_added` in `VLCRendererDiscovery.m`.
pub fn renderer_event_item_added(owner: &RendererDiscoveryOwner, item: VlcRendererItem) {
    owner.emit_item_added(item);
}

/// Event callback mirroring static `renderer_event_item_removed` in `VLCRendererDiscovery.m`.
pub fn renderer_event_item_removed(owner: &RendererDiscoveryOwner, item: VlcRendererItem) {
    owner.emit_item_removed(item);
}

/// Delegate trait mirroring `@protocol VLCRendererDiscoveryDelegate`.
pub trait VlcRendererDiscoveryDelegate {
    /// Invoked when a `VlcRendererItem` is added by the discovery service.
    fn added_renderer_item(&mut self, item: &VlcRendererItem, sender_name: &str);

    /// Invoked when a `VlcRendererItem` is removed by the discovery service.
    fn removed_renderer_item(&mut self, item: &VlcRendererItem, sender_name: &str);
}

/// Backend trait abstracting `vlc_rd_new` and `vlc_rd_release`.
pub trait RendererDiscoveryBackend {
    /// Starts the underlying renderer discovery module for `name` with `owner` callbacks.
    fn start(&mut self, name: &str, owner: RendererDiscoveryOwner) -> VlcResult<()>;

    /// Releases the underlying renderer discovery module.
    fn stop(&mut self);
}

/// Default no-op in-process backend used when no external discovery module is attached.
#[derive(Debug, Default)]
pub struct DefaultRendererDiscoveryBackend {
    active_owner: Option<RendererDiscoveryOwner>,
}

impl DefaultRendererDiscoveryBackend {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the active owner handle while discovery is running.
    pub fn owner(&self) -> Option<&RendererDiscoveryOwner> {
        self.active_owner.as_ref()
    }
}

impl RendererDiscoveryBackend for DefaultRendererDiscoveryBackend {
    fn start(&mut self, _name: &str, owner: RendererDiscoveryOwner) -> VlcResult<()> {
        self.active_owner = Some(owner);
        Ok(())
    }

    fn stop(&mut self) {
        self.active_owner = None;
    }
}

/// Safe pure-Rust wrapper for `vlc_renderer_discovery_t` mirroring `VLCRendererDiscovery`.
pub struct VlcRendererDiscovery {
    name: String,
    long_name: Option<String>,
    renderer_items: Vec<VlcRendererItem>,
    is_running: bool,
    backend: Box<dyn RendererDiscoveryBackend>,
    delegate: Option<Box<dyn VlcRendererDiscoveryDelegate>>,
    pending_events: Arc<Mutex<VecDeque<DiscoveryRawEvent>>>,
    notifications: Vec<RendererNotification>,
    logs: Vec<DiscoveryLogEntry>,
}

impl VlcRendererDiscovery {
    /// Initializes a `VlcRendererDiscovery` instance using the default backend.
    ///
    /// Mirrors `- (instancetype)initWithName:(const char*)name andLongname:(const char*)longname`.
    pub fn new(name: Option<&str>, long_name: Option<&str>) -> VlcResult<Self> {
        Self::with_backend(name, long_name, Box::new(DefaultRendererDiscoveryBackend::new()))
    }

    /// Initializes a `VlcRendererDiscovery` instance with a custom `RendererDiscoveryBackend`.
    pub fn with_backend(
        name: Option<&str>,
        long_name: Option<&str>,
        backend: Box<dyn RendererDiscoveryBackend>,
    ) -> VlcResult<Self> {
        let Some(name_str) = name else {
            return Err(VlcError::InvalidArg("name must not be nil".to_string()));
        };
        if name_str.is_empty() {
            return Err(VlcError::InvalidArg("name must not be empty".to_string()));
        }

        Ok(Self {
            name: name_str.to_string(),
            long_name: long_name.map(str::to_string),
            renderer_items: Vec::new(),
            is_running: false,
            backend,
            delegate: None,
            pending_events: Arc::new(Mutex::new(VecDeque::new())),
            notifications: Vec::new(),
            logs: Vec::new(),
        })
    }

    /// Returns the name of the renderer discovery module.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the optional long name of the renderer discovery module.
    pub fn long_name(&self) -> Option<&str> {
        self.long_name.as_deref()
    }

    /// Returns the currently discovered renderer items.
    pub fn renderer_items(&self) -> &[VlcRendererItem] {
        &self.renderer_items
    }

    /// Indicates whether renderer discovery has been started.
    pub const fn discovery_started(&self) -> bool {
        self.is_running
    }

    /// Sets or clears the delegate notified on item additions and removals.
    pub fn set_delegate(&mut self, delegate: Option<Box<dyn VlcRendererDiscoveryDelegate>>) {
        self.delegate = delegate;
    }

    /// Starts the renderer discovery service, mirroring `- (bool)startDiscovery`.
    pub fn start_discovery(&mut self) -> bool {
        if self.is_running {
            return true;
        }

        self.logs.push(DiscoveryLogEntry {
            level: DiscoveryLogLevel::Debug,
            message: format!("Starting renderer discovery service {}", self.name),
        });

        let owner = RendererDiscoveryOwner::new(Arc::clone(&self.pending_events));
        match self.backend.start(&self.name, owner) {
            Ok(()) => {
                self.is_running = true;
                true
            }
            Err(err) => {
                self.is_running = false;
                self.logs.push(DiscoveryLogEntry {
                    level: DiscoveryLogLevel::Error,
                    message: format!(
                        "Could not create '{}' renderer discovery service ({err})",
                        self.name
                    ),
                });
                false
            }
        }
    }

    /// Stops the renderer discovery service, mirroring `- (void)stopDiscovery`.
    ///
    /// Stopping an already stopped renderer discovery has no effect.
    pub fn stop_discovery(&mut self) {
        if self.is_running {
            self.backend.stop();
            self.is_running = false;
        }
    }

    /// Returns an owner handle that dispatches events into this discovery instance's main queue.
    pub fn event_owner(&self) -> RendererDiscoveryOwner {
        RendererDiscoveryOwner::new(Arc::clone(&self.pending_events))
    }

    /// Drains and processes all events queued via `renderer_event_item_added` /
    /// `renderer_event_item_removed`, mirroring main-queue dispatch in `VLCRendererDiscovery.m`.
    pub fn dispatch_pending_events(&mut self) -> usize {
        let events: Vec<DiscoveryRawEvent> = {
            let mut guard = self
                .pending_events
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            guard.drain(..).collect()
        };

        let count = events.len();
        for event in events {
            match event {
                DiscoveryRawEvent::ItemAdded(item) => self.handle_item_added(item),
                DiscoveryRawEvent::ItemRemoved(item) => self.handle_item_removed(&item),
            }
        }
        count
    }

    /// Handles an added renderer item on the main queue, updating `renderer_items`,
    /// notifying the delegate, and posting `VLC_RENDERER_ADDED_NOTIFICATION`.
    pub fn handle_item_added(&mut self, item: VlcRendererItem) {
        self.renderer_items.push(item.clone());
        if let Some(delegate) = self.delegate.as_mut() {
            delegate.added_renderer_item(&item, &self.name);
        }
        self.notifications.push(RendererNotification {
            name: VLC_RENDERER_ADDED_NOTIFICATION,
            item,
        });
    }

    /// Handles a removed renderer item on the main queue, matching by underlying
    /// `renderer_item_id`, notifying the delegate, removing the item, and posting
    /// `VLC_RENDERER_REMOVED_NOTIFICATION`.
    pub fn handle_item_removed(&mut self, removed_item: &VlcRendererItem) {
        let found_index = self
            .renderer_items
            .iter()
            .position(|item| item.renderer_item_id() == removed_item.renderer_item_id());

        if let Some(idx) = found_index {
            if let Some(delegate) = self.delegate.as_mut() {
                delegate.removed_renderer_item(&self.renderer_items[idx], &self.name);
            }
            let result_item = self.renderer_items.remove(idx);
            self.notifications.push(RendererNotification {
                name: VLC_RENDERER_REMOVED_NOTIFICATION,
                item: result_item,
            });
        } else {
            self.logs.push(DiscoveryLogEntry {
                level: DiscoveryLogLevel::Error,
                message: "VLCRendererDiscovery could not find item to remove!".to_string(),
            });
        }
    }

    /// Drains and returns posted notifications since the last drain.
    pub fn drain_notifications(&mut self) -> Vec<RendererNotification> {
        std::mem::take(&mut self.notifications)
    }

    /// Returns all recorded notifications without draining them.
    pub fn notifications(&self) -> &[RendererNotification] {
        &self.notifications
    }

    /// Returns all recorded diagnostic log entries.
    pub fn logs(&self) -> &[DiscoveryLogEntry] {
        &self.logs
    }
}

impl Drop for VlcRendererDiscovery {
    fn drop(&mut self) {
        self.stop_discovery();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct MockBackend {
        should_fail: bool,
        start_calls: Rc<RefCell<usize>>,
        stop_calls: Rc<RefCell<usize>>,
        last_owner: Option<RendererDiscoveryOwner>,
    }

    impl MockBackend {
        fn new(should_fail: bool) -> (Self, Rc<RefCell<usize>>, Rc<RefCell<usize>>) {
            let start_calls = Rc::new(RefCell::new(0));
            let stop_calls = Rc::new(RefCell::new(0));
            (
                Self {
                    should_fail,
                    start_calls: Rc::clone(&start_calls),
                    stop_calls: Rc::clone(&stop_calls),
                    last_owner: None,
                },
                start_calls,
                stop_calls,
            )
        }
    }

    impl RendererDiscoveryBackend for MockBackend {
        fn start(&mut self, name: &str, owner: RendererDiscoveryOwner) -> VlcResult<()> {
            *self.start_calls.borrow_mut() += 1;
            if self.should_fail {
                return Err(VlcError::Generic(format!("failed to load {name}")));
            }
            self.last_owner = Some(owner);
            Ok(())
        }

        fn stop(&mut self) {
            *self.stop_calls.borrow_mut() += 1;
            self.last_owner = None;
        }
    }

    struct RecordingDelegate {
        events: Rc<RefCell<Vec<(String, u64, String)>>>,
    }

    impl VlcRendererDiscoveryDelegate for RecordingDelegate {
        fn added_renderer_item(&mut self, item: &VlcRendererItem, sender_name: &str) {
            self.events.borrow_mut().push((
                "added".to_string(),
                item.renderer_item_id(),
                sender_name.to_string(),
            ));
        }

        fn removed_renderer_item(&mut self, item: &VlcRendererItem, sender_name: &str) {
            self.events.borrow_mut().push((
                "removed".to_string(),
                item.renderer_item_id(),
                sender_name.to_string(),
            ));
        }
    }

    #[test]
    fn init_validates_name_and_preserves_long_name() {
        assert!(matches!(
            VlcRendererDiscovery::new(None, Some("Long")),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcRendererDiscovery::new(Some(""), Some("Long")),
            Err(VlcError::InvalidArg(_))
        ));

        let rd = VlcRendererDiscovery::new(Some("microdns_renderer"), Some("mDNS Renderer Discovery"))
            .expect("valid discovery name should succeed");
        assert_eq!(rd.name(), "microdns_renderer");
        assert_eq!(rd.long_name(), Some("mDNS Renderer Discovery"));
        assert!(!rd.discovery_started());
        assert!(rd.renderer_items().is_empty());
    }

    #[test]
    fn start_and_stop_lifecycle_is_idempotent_and_handles_failure() {
        let (backend, starts, stops) = MockBackend::new(false);
        let mut rd = VlcRendererDiscovery::with_backend(Some("upnp"), None, Box::new(backend))
            .expect("init succeeds");

        assert!(rd.start_discovery());
        assert!(rd.discovery_started());
        assert_eq!(*starts.borrow(), 1);

        // Calling start_discovery while already running must be a no-op returning true.
        assert!(rd.start_discovery());
        assert_eq!(*starts.borrow(), 1);

        rd.stop_discovery();
        assert!(!rd.discovery_started());
        assert_eq!(*stops.borrow(), 1);

        // Stopping an already stopped discovery has no effect.
        rd.stop_discovery();
        assert_eq!(*stops.borrow(), 1);

        // Failing backend returns false and records an error log.
        let (fail_backend, fail_starts, _) = MockBackend::new(true);
        let mut fail_rd =
            VlcRendererDiscovery::with_backend(Some("broken"), None, Box::new(fail_backend))
                .expect("init succeeds");
        assert!(!fail_rd.start_discovery());
        assert!(!fail_rd.discovery_started());
        assert_eq!(*fail_starts.borrow(), 1);
        assert!(fail_rd.logs().iter().any(|l| {
            l.level == DiscoveryLogLevel::Error
                && l.message
                    .contains("Could not create 'broken' renderer discovery service")
        }));
    }

    #[test]
    fn added_and_removed_events_update_items_delegate_and_notifications() {
        let mut rd = VlcRendererDiscovery::new(Some("chromecast"), Some("Chromecast"))
            .expect("init succeeds");
        let events = Rc::new(RefCell::new(Vec::new()));
        rd.set_delegate(Some(Box::new(RecordingDelegate {
            events: Rc::clone(&events),
        })));
        assert!(rd.start_discovery());

        let owner = rd.event_owner();
        let item1 = VlcRendererItem::new(
            101,
            "Living Room TV",
            "chromecast://192.168.1.50:8009",
            "chromecast",
            None,
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO,
        )
        .expect("valid item");
        assert!(item1.can_audio());
        assert!(item1.can_video());
        assert_eq!(item1.user_readable_type(), "Chromecast");

        let item2 = VlcRendererItem::new(
            202,
            "Kitchen Speaker",
            "dlna://192.168.1.51",
            "stream_out_dlna",
            None,
            VLC_RENDERER_CAN_AUDIO,
        )
        .expect("valid item");
        assert_eq!(item2.user_readable_type(), "DLNA");

        renderer_event_item_added(&owner, item1.clone());
        renderer_event_item_added(&owner, item2.clone());
        assert_eq!(rd.dispatch_pending_events(), 2);
        assert_eq!(rd.renderer_items().len(), 2);

        // Remove using a separate wrapper sharing the same renderer_item_id.
        let removed_wrapper = VlcRendererItem::new(
            101,
            "Living Room TV",
            "chromecast://192.168.1.50:8009",
            "chromecast",
            None,
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO,
        )
        .expect("valid item");
        renderer_event_item_removed(&owner, removed_wrapper);
        assert_eq!(rd.dispatch_pending_events(), 1);

        assert_eq!(rd.renderer_items(), &[item2]);
        assert_eq!(
            *events.borrow(),
            vec![
                ("added".to_string(), 101, "chromecast".to_string()),
                ("added".to_string(), 202, "chromecast".to_string()),
                ("removed".to_string(), 101, "chromecast".to_string()),
            ]
        );

        let notes = rd.drain_notifications();
        assert_eq!(notes.len(), 3);
        assert_eq!(notes[0].name, VLC_RENDERER_ADDED_NOTIFICATION);
        assert_eq!(notes[1].name, VLC_RENDERER_ADDED_NOTIFICATION);
        assert_eq!(notes[2].name, VLC_RENDERER_REMOVED_NOTIFICATION);
        assert_eq!(notes[2].item.renderer_item_id(), 101);
    }

    #[test]
    fn removing_missing_item_logs_error_without_notification() {
        let mut rd = VlcRendererDiscovery::new(Some("sap"), None).expect("init succeeds");
        let missing = VlcRendererItem::new(
            999,
            "Ghost Renderer",
            "chromecast://10.0.0.9",
            "chromecast",
            None,
            VLC_RENDERER_CAN_AUDIO,
        )
        .expect("valid item");

        rd.handle_item_removed(&missing);
        assert!(rd.notifications().is_empty());
        assert!(rd.logs().iter().any(|l| {
            l.level == DiscoveryLogLevel::Error
                && l.message == "VLCRendererDiscovery could not find item to remove!"
        }));
    }
}
