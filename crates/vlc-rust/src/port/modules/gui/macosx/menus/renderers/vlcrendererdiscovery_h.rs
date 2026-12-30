//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/menus/renderers/VLCRendererDiscovery.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/menus/renderers/VLCRendererDiscovery.h`
//! - Copyright (C) 2016 VLC authors and VideoLAN (Marvin Scholz)
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   distributed within the `vlc-rust` crate under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! `VlcRendererDiscovery` wraps libvlc's `vlc_renderer_discovery_t` lifecycle,
//! maintaining the list of discovered `VlcRendererItem` entries, dispatching
//! delegate callbacks, and recording add/remove notifications.

use std::fmt;

use crate::prelude::*;

/// Notification name posted when a renderer item is added
/// (`VLCRendererAddedNotification`).
pub const VLC_RENDERER_ADDED_NOTIFICATION: &str = "VLCRendererAddedNotification";

/// Notification name posted when a renderer item is removed
/// (`VLCRendererRemovedNotification`).
pub const VLC_RENDERER_REMOVED_NOTIFICATION: &str = "VLCRendererRemovedNotification";

/// Upstream Objective-C constant alias for [`VLC_RENDERER_ADDED_NOTIFICATION`].
#[allow(non_upper_case_globals)]
pub const VLCRendererAddedNotification: &str = VLC_RENDERER_ADDED_NOTIFICATION;

/// Upstream Objective-C constant alias for [`VLC_RENDERER_REMOVED_NOTIFICATION`].
#[allow(non_upper_case_globals)]
pub const VLCRendererRemovedNotification: &str = VLC_RENDERER_REMOVED_NOTIFICATION;

/// Capability flag indicating the renderer accepts audio streams
/// (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: u32 = 0x0001;

/// Capability flag indicating the renderer accepts video streams
/// (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: u32 = 0x0002;

/// Pure-Rust representation of `VLCRendererItem` / `vlc_renderer_item_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcRendererItem {
    /// Human-readable display name of the renderer item.
    pub name: String,
    /// Stable unique identifier (for matching add/remove events).
    pub identifier: String,
    /// Technical renderer type (e.g. `"chromecast"`, `"upnp"`).
    pub renderer_type: String,
    /// Localized/user-readable renderer type description.
    pub user_readable_type: String,
    /// Optional icon URI associated with the renderer item.
    pub icon_uri: Option<String>,
    /// Bitmask of `VLC_RENDERER_CAN_*` capability flags.
    pub capability_flags: u32,
}

impl VlcRendererItem {
    /// Creates a new renderer item with validated non-empty name and identifier.
    pub fn new(
        name: impl Into<String>,
        identifier: impl Into<String>,
        renderer_type: impl Into<String>,
        capability_flags: u32,
    ) -> VlcResult<Self> {
        let name = name.into();
        let identifier = identifier.into();
        let renderer_type = renderer_type.into();
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer item name must not be empty".to_string(),
            ));
        }
        if identifier.is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer item identifier must not be empty".to_string(),
            ));
        }
        let user_readable_type = renderer_type.clone();
        Ok(Self {
            name,
            identifier,
            renderer_type,
            user_readable_type,
            icon_uri: None,
            capability_flags,
        })
    }

    /// Builder helper to set the user-readable type label.
    pub fn with_user_readable_type(mut self, label: impl Into<String>) -> Self {
        self.user_readable_type = label.into();
        self
    }

    /// Builder helper to set the icon URI.
    pub fn with_icon_uri(mut self, uri: impl Into<String>) -> Self {
        self.icon_uri = Some(uri.into());
        self
    }

    /// Returns `true` if `VLC_RENDERER_CAN_AUDIO` is set.
    pub const fn can_audio(&self) -> bool {
        (self.capability_flags & VLC_RENDERER_CAN_AUDIO) != 0
    }

    /// Returns `true` if `VLC_RENDERER_CAN_VIDEO` is set.
    pub const fn can_video(&self) -> bool {
        (self.capability_flags & VLC_RENDERER_CAN_VIDEO) != 0
    }
}

/// Notification payload corresponding to macOS `NSNotification` posts
/// (`VLCRendererAddedNotification` / `VLCRendererRemovedNotification`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcRendererNotification {
    /// Notification name (`VLC_RENDERER_ADDED_NOTIFICATION` or `VLC_RENDERER_REMOVED_NOTIFICATION`).
    pub name: &'static str,
    /// Renderer item associated with the notification.
    pub item: VlcRendererItem,
}

/// Delegate trait corresponding to `@protocol VLCRendererDiscoveryDelegate`.
pub trait VlcRendererDiscoveryDelegate {
    /// Invoked when a [`VlcRendererItem`] was added (`addedRendererItem:from:`).
    fn added_renderer_item(&mut self, item: &VlcRendererItem, sender: &VlcRendererDiscovery);

    /// Invoked when a [`VlcRendererItem`] was removed (`removedRendererItem:from:`).
    fn removed_renderer_item(&mut self, item: &VlcRendererItem, sender: &VlcRendererDiscovery);
}

/// Backend service hook modeling `vlc_rd_new` / `vlc_rd_release`.
pub trait VlcRendererDiscoveryBackend {
    /// Starts the underlying `vlc_renderer_discovery_t` service for `name`.
    fn start(&mut self, name: &str) -> VlcResult<()>;

    /// Releases the underlying `vlc_renderer_discovery_t` service.
    fn stop(&mut self);
}

/// Default in-process backend that succeeds for any valid module name.
#[derive(Debug, Default)]
struct DefaultDiscoveryBackend {
    active: bool,
}

impl VlcRendererDiscoveryBackend for DefaultDiscoveryBackend {
    fn start(&mut self, name: &str) -> VlcResult<()> {
        if name.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer discovery module name must not be blank".to_string(),
            ));
        }
        self.active = true;
        Ok(())
    }

    fn stop(&mut self) {
        self.active = false;
    }
}

/// Wrapper class for libvlc's `vlc_renderer_discovery_t` (`VLCRendererDiscovery`).
pub struct VlcRendererDiscovery {
    name: String,
    long_name: Option<String>,
    renderer_items: Vec<VlcRendererItem>,
    discovery_started: bool,
    delegate: Option<Box<dyn VlcRendererDiscoveryDelegate>>,
    backend: Box<dyn VlcRendererDiscoveryBackend>,
    notifications: Vec<VlcRendererNotification>,
}

impl fmt::Debug for VlcRendererDiscovery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcRendererDiscovery")
            .field("name", &self.name)
            .field("long_name", &self.long_name)
            .field("renderer_items", &self.renderer_items)
            .field("discovery_started", &self.discovery_started)
            .field("has_delegate", &self.delegate.is_some())
            .field("notifications", &self.notifications.len())
            .finish()
    }
}

impl VlcRendererDiscovery {
    /// Initializes a new discovery wrapper with a renderer module name and optional
    /// long name retrieved from `vlc_rd_get_names` (`initWithName:andLongname:`).
    pub fn new(name: &str, long_name: Option<&str>) -> VlcResult<Self> {
        Self::with_backend(name, long_name, Box::new(DefaultDiscoveryBackend::default()))
    }

    /// Initializes a discovery wrapper with an explicit backend implementation.
    pub fn with_backend(
        name: &str,
        long_name: Option<&str>,
        backend: Box<dyn VlcRendererDiscoveryBackend>,
    ) -> VlcResult<Self> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer discovery name must not be empty".to_string(),
            ));
        }
        Ok(Self {
            name: name.to_string(),
            long_name: long_name.map(str::to_string),
            renderer_items: Vec::new(),
            discovery_started: false,
            delegate: None,
            backend,
            notifications: Vec::new(),
        })
    }

    /// Sets or replaces the discovery delegate (`@property (weak) delegate`).
    pub fn set_delegate(&mut self, delegate: Box<dyn VlcRendererDiscoveryDelegate>) {
        self.delegate = Some(delegate);
    }

    /// Clears the active discovery delegate.
    pub fn clear_delegate(&mut self) {
        self.delegate = None;
    }

    /// Returns `true` if a delegate is currently attached.
    pub fn has_delegate(&self) -> bool {
        self.delegate.is_some()
    }

    /// The name of the renderer discovery module (`@property (readonly) name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The long name of the renderer discovery module (`@property (readonly) longName`).
    pub fn long_name(&self) -> Option<&str> {
        self.long_name.as_deref()
    }

    /// Slice of `VlcRendererItem` values discovered so far (`@property (readonly) rendererItems`).
    pub fn renderer_items(&self) -> &[VlcRendererItem] {
        &self.renderer_items
    }

    /// Indicates if discovery has been started (`@property (readonly) discoveryStarted`).
    pub fn discovery_started(&self) -> bool {
        self.discovery_started
    }

    /// Starts the renderer discovery (`startDiscovery`).
    ///
    /// Returns `true` if discovery was started (or was already running), `false` otherwise.
    pub fn start_discovery(&mut self) -> bool {
        self.try_start_discovery().is_ok()
    }

    /// Fallible Rust counterpart of [`Self::start_discovery`].
    pub fn try_start_discovery(&mut self) -> VlcResult<()> {
        if self.discovery_started {
            return Ok(());
        }
        match self.backend.start(&self.name) {
            Ok(()) => {
                self.discovery_started = true;
                Ok(())
            }
            Err(err) => {
                self.discovery_started = false;
                Err(err)
            }
        }
    }

    /// Stops the renderer discovery (`stopDiscovery`).
    ///
    /// Stopping an already stopped renderer discovery has no effect.
    pub fn stop_discovery(&mut self) {
        if self.discovery_started {
            self.backend.stop();
            self.discovery_started = false;
        }
    }

    /// Handles a `vlc_renderer_discovery` item-added event (`handleItemAdded:`).
    ///
    /// Appends the item, invokes `delegate.added_renderer_item`, and records
    /// `VLC_RENDERER_ADDED_NOTIFICATION`.
    pub fn handle_item_added(&mut self, item: VlcRendererItem) -> VlcResult<()> {
        if !self.discovery_started {
            return Err(VlcError::Generic(
                "cannot add renderer item while discovery is stopped".to_string(),
            ));
        }
        if self
            .renderer_items
            .iter()
            .any(|existing| existing.identifier == item.identifier)
        {
            return Err(VlcError::InvalidArg(format!(
                "duplicate renderer item identifier: {}",
                item.identifier
            )));
        }

        self.renderer_items.push(item.clone());
        if let Some(mut delegate) = self.delegate.take() {
            delegate.added_renderer_item(&item, self);
            if self.delegate.is_none() {
                self.delegate = Some(delegate);
            }
        }
        self.notifications.push(VlcRendererNotification {
            name: VLC_RENDERER_ADDED_NOTIFICATION,
            item,
        });
        Ok(())
    }

    /// Handles a `vlc_renderer_discovery` item-removed event (`handleItemRemoved:`).
    ///
    /// Invokes `delegate.removed_renderer_item` before removing the item, and records
    /// `VLC_RENDERER_REMOVED_NOTIFICATION`. Returns `VlcError::NotFound` if absent.
    pub fn handle_item_removed(&mut self, identifier: &str) -> VlcResult<VlcRendererItem> {
        let Some(pos) = self
            .renderer_items
            .iter()
            .position(|existing| existing.identifier == identifier)
        else {
            return Err(VlcError::NotFound(format!(
                "VLCRendererDiscovery could not find item '{identifier}' to remove"
            )));
        };

        let item = self.renderer_items[pos].clone();
        if let Some(mut delegate) = self.delegate.take() {
            delegate.removed_renderer_item(&item, self);
            if self.delegate.is_none() {
                self.delegate = Some(delegate);
            }
        }
        let removed = self.renderer_items.remove(pos);
        self.notifications.push(VlcRendererNotification {
            name: VLC_RENDERER_REMOVED_NOTIFICATION,
            item: removed.clone(),
        });
        Ok(removed)
    }

    /// Drains pending notifications recorded since the last drain.
    pub fn drain_notifications(&mut self) -> Vec<VlcRendererNotification> {
        std::mem::take(&mut self.notifications)
    }
}

impl Drop for VlcRendererDiscovery {
    fn drop(&mut self) {
        self.stop_discovery();
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    struct RecordingDelegate {
        events: Rc<RefCell<Vec<(String, String, usize)>>>,
    }

    impl VlcRendererDiscoveryDelegate for RecordingDelegate {
        fn added_renderer_item(&mut self, item: &VlcRendererItem, sender: &VlcRendererDiscovery) {
            self.events.borrow_mut().push((
                format!("added:{}", item.identifier),
                sender.name().to_string(),
                sender.renderer_items().len(),
            ));
        }

        fn removed_renderer_item(&mut self, item: &VlcRendererItem, sender: &VlcRendererDiscovery) {
            self.events.borrow_mut().push((
                format!("removed:{}", item.identifier),
                sender.name().to_string(),
                sender.renderer_items().len(),
            ));
        }
    }

    struct FailingBackend;

    impl VlcRendererDiscoveryBackend for FailingBackend {
        fn start(&mut self, name: &str) -> VlcResult<()> {
            Err(VlcError::NotFound(format!("missing rd module {name}")))
        }

        fn stop(&mut self) {}
    }

    #[test]
    fn init_and_notification_constants_match_upstream() {
        assert_eq!(VLC_RENDERER_ADDED_NOTIFICATION, "VLCRendererAddedNotification");
        assert_eq!(VLC_RENDERER_REMOVED_NOTIFICATION, "VLCRendererRemovedNotification");
        assert_eq!(VLCRendererAddedNotification, VLC_RENDERER_ADDED_NOTIFICATION);
        assert_eq!(VLCRendererRemovedNotification, VLC_RENDERER_REMOVED_NOTIFICATION);

        assert!(matches!(VlcRendererDiscovery::new("", None), Err(VlcError::InvalidArg(_))));

        let rd = VlcRendererDiscovery::new("mdns_renderer", Some("mDNS Renderer Discovery"))
            .expect("valid discovery");
        assert_eq!(rd.name(), "mdns_renderer");
        assert_eq!(rd.long_name(), Some("mDNS Renderer Discovery"));
        assert!(!rd.discovery_started());
        assert!(rd.renderer_items().is_empty());
    }

    #[test]
    fn start_stop_idempotency_and_failure_handling() {
        let mut rd = VlcRendererDiscovery::new("chromecast", None).unwrap();
        assert!(rd.start_discovery());
        assert!(rd.discovery_started());
        // Starting again is a no-op returning true.
        assert!(rd.start_discovery());
        assert!(rd.discovery_started());

        rd.stop_discovery();
        assert!(!rd.discovery_started());
        // Stopping when already stopped has no effect.
        rd.stop_discovery();
        assert!(!rd.discovery_started());

        let mut failing =
            VlcRendererDiscovery::with_backend("broken", None, Box::new(FailingBackend)).unwrap();
        assert!(!failing.start_discovery());
        assert!(!failing.discovery_started());
    }

    #[test]
    fn delegate_callbacks_item_lifecycle_and_notifications() {
        let events = Rc::new(RefCell::new(Vec::new()));
        let mut rd = VlcRendererDiscovery::new("upnp_rd", Some("UPnP")).unwrap();
        rd.set_delegate(Box::new(RecordingDelegate {
            events: Rc::clone(&events),
        }));

        let item = VlcRendererItem::new(
            "Living Room TV",
            "upnp://living-room-tv",
            "upnp",
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO,
        )
        .unwrap()
        .with_icon_uri("http://127.0.0.1/icon.png");
        assert!(item.can_audio());
        assert!(item.can_video());

        // Adding while stopped fails.
        assert!(rd.handle_item_added(item.clone()).is_err());

        assert!(rd.start_discovery());
        rd.handle_item_added(item.clone()).unwrap();
        assert_eq!(rd.renderer_items().len(), 1);

        // Duplicate identifier is rejected.
        assert!(matches!(rd.handle_item_added(item), Err(VlcError::InvalidArg(_))));

        // Removing missing item returns NotFound.
        assert!(matches!(
            rd.handle_item_removed("upnp://nonexistent"),
            Err(VlcError::NotFound(_))
        ));

        let removed = rd.handle_item_removed("upnp://living-room-tv").unwrap();
        assert_eq!(removed.name, "Living Room TV");
        assert!(rd.renderer_items().is_empty());

        // Verify delegate saw item present on both add and remove (matching VLCRendererDiscovery.m).
        let recorded = events.borrow();
        assert_eq!(
            *recorded,
            vec![
                ("added:upnp://living-room-tv".to_string(), "upnp_rd".to_string(), 1),
                ("removed:upnp://living-room-tv".to_string(), "upnp_rd".to_string(), 1),
            ]
        );

        let notifications = rd.drain_notifications();
        assert_eq!(notifications.len(), 2);
        assert_eq!(notifications[0].name, VLC_RENDERER_ADDED_NOTIFICATION);
        assert_eq!(notifications[1].name, VLC_RENDERER_REMOVED_NOTIFICATION);
        assert!(rd.drain_notifications().is_empty());
    }
}
