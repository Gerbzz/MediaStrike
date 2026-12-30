//! Pure-Rust port of `videolan/vlc` `modules/access/dsm/sd.c`.
//!
//! Upstream file: `modules/access/dsm/sd.c` ("List host supporting NETBIOS on the local network").
//! Copyright © 2014 Authors and the VideoLAN team (Julien 'Lta' BALLET).
//! Licensed under LGPL-2.1-or-later (compatible with GPL-2.0-or-later).

use std::sync::Arc;

use crate::prelude::*;

/// Broadcast discovery timeout in seconds (`BROADCAST_TIMEOUT` in `sd.c`).
pub const BROADCAST_TIMEOUT: u64 = 6;

/// Minimum required `libdsm` ABI version (`BDSM_VERSION_CURRENT >= 2` in `sd.c`).
pub const BDSM_MIN_VERSION_CURRENT: u32 = 2;

/// Human-readable services discovery module description (`_("Windows networks")`).
pub const SD_DESCRIPTION: &str = "Windows networks";

/// NetBIOS File Server service suffix (`NETBIOS_FILESERVER` = `0x20`).
pub const NETBIOS_FILESERVER: u8 = 0x20;

/// NetBIOS Workstation service suffix (`0x00`).
pub const NETBIOS_WORKSTATION: u8 = 0x00;

/// Returns [`BROADCAST_TIMEOUT`] converted to a [`VlcTick`].
pub const fn broadcast_timeout_tick() -> VlcTick {
    vlc_tick_from_sec(BROADCAST_TIMEOUT as i64)
}

/// Item category corresponding to VLC's `input_item_type_e`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Net,
    Playlist,
    Node,
}

/// Pure-Rust representation of VLC's `input_item_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub mrl: String,
    pub name: String,
    pub item_type: InputItemType,
    pub is_directory: bool,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Mirrors `input_item_NewDirectory(psz_mrl, name, item_type)`.
    pub fn new_directory(
        mrl: impl Into<String>,
        name: impl Into<String>,
        item_type: InputItemType,
    ) -> Arc<Self> {
        let name = name.into();
        let mut meta = VlcMeta::new();
        meta.set("title", name.clone());
        Arc::new(Self {
            mrl: mrl.into(),
            name,
            item_type,
            is_directory: true,
            meta,
        })
    }
}

/// Pure-Rust representation of `netbios_ns_entry`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetbiosNsEntry {
    pub id: u64,
    pub name: String,
    pub entry_type: u8,
}

impl NetbiosNsEntry {
    /// Creates a new NetBIOS name service discovery entry.
    pub fn new(id: u64, name: impl Into<String>, entry_type: u8) -> Self {
        Self {
            id,
            name: name.into(),
            entry_type,
        }
    }

    /// Mirrors `netbios_ns_entry_type(p_entry)`.
    pub const fn entry_type(&self) -> u8 {
        self.entry_type
    }

    /// Mirrors `netbios_ns_entry_name(p_entry)`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Unique entry identifier corresponding to pointer identity in C.
    pub const fn id(&self) -> u64 {
        self.id
    }
}

/// Binding between a `netbios_ns_entry` and its emitted `input_item_t` (`struct entry_item`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryItem {
    pub entry: NetbiosNsEntry,
    pub item: Arc<InputItem>,
}

/// Lifecycle state of a [`NetbiosNs`] discovery context.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum NetbiosNsState {
    #[default]
    Created,
    Discovering {
        timeout_secs: u64,
    },
    Stopped,
}

/// Pure-Rust representation of `netbios_ns`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NetbiosNs {
    state: NetbiosNsState,
}

impl NetbiosNs {
    /// Mirrors `netbios_ns_new()`.
    pub fn new() -> Self {
        Self {
            state: NetbiosNsState::Created,
        }
    }

    /// Mirrors `netbios_ns_discover_start(p_ns, timeout, &callbacks)`.
    pub fn discover_start(&mut self, timeout_secs: u64) -> VlcResult<()> {
        if timeout_secs == 0 {
            return Err(VlcError::InvalidArg(
                "broadcast timeout must be greater than zero".to_string(),
            ));
        }
        self.state = NetbiosNsState::Discovering { timeout_secs };
        Ok(())
    }

    /// Mirrors `netbios_ns_discover_stop(p_ns)`.
    pub fn discover_stop(&mut self) {
        self.state = NetbiosNsState::Stopped;
    }

    /// Returns the current [`NetbiosNsState`].
    pub const fn state(&self) -> NetbiosNsState {
        self.state
    }

    /// Returns `true` if discovery is currently active.
    pub const fn is_discovering(&self) -> bool {
        matches!(self.state, NetbiosNsState::Discovering { .. })
    }
}

/// Driver abstraction for `netbios_ns` lifecycle operations (`new`, `start`, `stop`).
pub trait NetbiosNsBackend {
    /// Allocates a new `netbios_ns` handle (`None` mirrors `netbios_ns_new() == NULL`).
    fn create_ns(&mut self) -> Option<NetbiosNs>;

    /// Starts NetBIOS discovery with the given broadcast timeout in seconds.
    fn start_discover(&mut self, ns: &mut NetbiosNs, timeout_secs: u64) -> VlcResult<()>;

    /// Stops NetBIOS discovery prior to destroying the `netbios_ns` handle.
    fn stop_discover(&mut self, ns: &mut NetbiosNs);
}

/// Default in-memory [`NetbiosNsBackend`] implementation.
#[derive(Debug, Default, Copy, Clone)]
pub struct DefaultNetbiosNsBackend;

impl NetbiosNsBackend for DefaultNetbiosNsBackend {
    fn create_ns(&mut self) -> Option<NetbiosNs> {
        Some(NetbiosNs::new())
    }

    fn start_discover(&mut self, ns: &mut NetbiosNs, timeout_secs: u64) -> VlcResult<()> {
        ns.discover_start(timeout_secs)
    }

    fn stop_discover(&mut self, ns: &mut NetbiosNs) {
        ns.discover_stop();
    }
}

/// Private state for the DSM services discovery module (`services_discovery_sys_t`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ServicesDiscoverySys {
    pub ns: Option<NetbiosNs>,
    pub entry_item_list: Vec<EntryItem>,
}

/// Pure-Rust representation of `services_discovery_t` for `modules/access/dsm/sd.c`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ServicesDiscovery {
    pub description: String,
    pub items: Vec<Arc<InputItem>>,
    pub sys: Option<ServicesDiscoverySys>,
    pub debug_logs: Vec<String>,
}

impl ServicesDiscovery {
    /// Mirrors `services_discovery_AddItem(p_sd, p_item)`.
    pub fn add_item(&mut self, item: Arc<InputItem>) {
        self.items.push(item);
    }

    /// Mirrors `services_discovery_RemoveItem(p_sd, p_item)`.
    pub fn remove_item(&mut self, item: &Arc<InputItem>) -> bool {
        if let Some(pos) = self.items.iter().position(|existing| Arc::ptr_eq(existing, item)) {
            self.items.remove(pos);
            true
        } else {
            false
        }
    }

    /// Returns currently published discovery items.
    pub fn items(&self) -> &[Arc<InputItem>] {
        &self.items
    }

    /// Returns `true` when the module holds an initialized `ServicesDiscoverySys`.
    pub const fn is_open(&self) -> bool {
        self.sys.is_some()
    }
}

/// Appends an entry/item pair to `entry_item_list` and publishes it (`entry_item_append`).
pub fn entry_item_append(
    sd: &mut ServicesDiscovery,
    entry: NetbiosNsEntry,
    item: Arc<InputItem>,
) {
    let Some(sys) = sd.sys.as_mut() else {
        return;
    };
    sys.entry_item_list.push(EntryItem {
        entry,
        item: Arc::clone(&item),
    });
    sd.add_item(item);
}

/// Removes the entry matching `entry.id()` from `entry_item_list` and unpublishes it (`entry_item_remove`).
pub fn entry_item_remove(sd: &mut ServicesDiscovery, entry: &NetbiosNsEntry) -> bool {
    let Some(sys) = sd.sys.as_mut() else {
        return false;
    };

    if let Some(idx) = sys
        .entry_item_list
        .iter()
        .position(|entry_item| entry_item.entry.id() == entry.id())
    {
        let entry_item = sys.entry_item_list.remove(idx);
        sd.remove_item(&entry_item.item);
        true
    } else {
        false
    }
}

/// Callback invoked when a NetBIOS host is discovered (`netbios_ns_discover_on_entry_added`).
pub fn netbios_ns_discover_on_entry_added(sd: &mut ServicesDiscovery, entry: NetbiosNsEntry) {
    if entry.entry_type() == NETBIOS_FILESERVER {
        let name = entry.name().to_owned();
        let mrl = format!("smb://{name}");
        let item = InputItem::new_directory(&mrl, name, InputItemType::Net);
        sd.debug_logs.push(format!("Adding item {mrl}"));
        entry_item_append(sd, entry, item);
    }
}

/// Callback invoked when a NetBIOS host disappears (`netbios_ns_discover_on_entry_removed`).
pub fn netbios_ns_discover_on_entry_removed(sd: &mut ServicesDiscovery, entry: &NetbiosNsEntry) {
    let _ = entry_item_remove(sd, entry);
}

/// Opens the DSM NetBIOS services discovery module (`bdsm_SdOpen`).
pub fn bdsm_sd_open() -> VlcResult<ServicesDiscovery> {
    let mut backend = DefaultNetbiosNsBackend;
    bdsm_sd_open_with_backend(&mut backend)
}

/// Opens the DSM NetBIOS services discovery module using a caller-supplied [`NetbiosNsBackend`].
pub fn bdsm_sd_open_with_backend<B: NetbiosNsBackend>(
    backend: &mut B,
) -> VlcResult<ServicesDiscovery> {
    let mut sd = ServicesDiscovery {
        description: SD_DESCRIPTION.to_string(),
        items: Vec::new(),
        sys: Some(ServicesDiscoverySys::default()),
        debug_logs: Vec::new(),
    };

    let Some(mut ns) = backend.create_ns() else {
        bdsm_sd_close_with_backend(&mut sd, backend);
        return Err(VlcError::Generic("netbios_ns_new failed".to_string()));
    };

    let start_res = backend.start_discover(&mut ns, BROADCAST_TIMEOUT);
    if let Some(sys) = sd.sys.as_mut() {
        sys.ns = Some(ns);
    }

    if start_res.is_err() {
        bdsm_sd_close_with_backend(&mut sd, backend);
        return Err(VlcError::Generic(
            "netbios_ns_discover_start failed".to_string(),
        ));
    }

    Ok(sd)
}

/// Closes the DSM NetBIOS services discovery module (`bdsm_SdClose`).
pub fn bdsm_sd_close(sd: &mut ServicesDiscovery) {
    let mut backend = DefaultNetbiosNsBackend;
    bdsm_sd_close_with_backend(sd, &mut backend);
}

/// Closes the DSM NetBIOS services discovery module using a caller-supplied [`NetbiosNsBackend`].
pub fn bdsm_sd_close_with_backend<B: NetbiosNsBackend>(
    sd: &mut ServicesDiscovery,
    backend: &mut B,
) {
    let Some(mut sys) = sd.sys.take() else {
        return;
    };

    if let Some(mut ns) = sys.ns.take() {
        backend.stop_discover(&mut ns);
    }

    sys.entry_item_list.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FailingBackend {
        fail_create: bool,
        fail_start: bool,
        stop_calls: usize,
    }

    impl NetbiosNsBackend for FailingBackend {
        fn create_ns(&mut self) -> Option<NetbiosNs> {
            if self.fail_create {
                None
            } else {
                Some(NetbiosNs::new())
            }
        }

        fn start_discover(&mut self, ns: &mut NetbiosNs, timeout_secs: u64) -> VlcResult<()> {
            if self.fail_start {
                Err(VlcError::Generic("forced start failure".to_string()))
            } else {
                ns.discover_start(timeout_secs)
            }
        }

        fn stop_discover(&mut self, ns: &mut NetbiosNs) {
            self.stop_calls += 1;
            ns.discover_stop();
        }
    }

    #[test]
    fn test_constants_and_open_close() {
        assert_eq!(BROADCAST_TIMEOUT, 6);
        assert_eq!(BDSM_MIN_VERSION_CURRENT, 2);
        assert_eq!(broadcast_timeout_tick(), 6 * CLOCK_FREQ);

        let mut sd = bdsm_sd_open().expect("bdsm_sd_open should succeed");
        assert_eq!(sd.description, "Windows networks");
        assert!(sd.is_open());
        let ns = sd.sys.as_ref().and_then(|s| s.ns.as_ref()).expect("ns");
        assert!(ns.is_discovering());
        assert_eq!(
            ns.state(),
            NetbiosNsState::Discovering {
                timeout_secs: BROADCAST_TIMEOUT
            }
        );

        bdsm_sd_close(&mut sd);
        assert!(!sd.is_open());
        // Calling close twice must be safe and idempotent.
        bdsm_sd_close(&mut sd);
        assert!(!sd.is_open());
    }

    #[test]
    fn test_entry_added_filters_non_fileserver_and_formats_smb_mrl() {
        let mut sd = bdsm_sd_open().expect("open");

        let workstation = NetbiosNsEntry::new(1, "WORKSTATION", NETBIOS_WORKSTATION);
        netbios_ns_discover_on_entry_added(&mut sd, workstation);
        assert!(sd.items().is_empty());
        assert!(sd.debug_logs.is_empty());

        let fileserver = NetbiosNsEntry::new(2, "NAS-BOX", NETBIOS_FILESERVER);
        netbios_ns_discover_on_entry_added(&mut sd, fileserver);

        assert_eq!(sd.items().len(), 1);
        let item = &sd.items()[0];
        assert_eq!(item.mrl, "smb://NAS-BOX");
        assert_eq!(item.name, "NAS-BOX");
        assert_eq!(item.item_type, InputItemType::Net);
        assert!(item.is_directory);
        assert_eq!(sd.debug_logs, vec!["Adding item smb://NAS-BOX".to_string()]);
        assert_eq!(sd.sys.as_ref().unwrap().entry_item_list.len(), 1);

        bdsm_sd_close(&mut sd);
    }

    #[test]
    fn test_entry_removed_matches_identity_and_preserves_remaining() {
        let mut sd = bdsm_sd_open().expect("open");

        let e1 = NetbiosNsEntry::new(10, "FILESRV-A", NETBIOS_FILESERVER);
        let e2 = NetbiosNsEntry::new(20, "FILESRV-B", NETBIOS_FILESERVER);
        netbios_ns_discover_on_entry_added(&mut sd, e1.clone());
        netbios_ns_discover_on_entry_added(&mut sd, e2.clone());
        assert_eq!(sd.items().len(), 2);

        // Removing an unknown entry does nothing.
        let unknown = NetbiosNsEntry::new(99, "FILESRV-A", NETBIOS_FILESERVER);
        netbios_ns_discover_on_entry_removed(&mut sd, &unknown);
        assert_eq!(sd.items().len(), 2);

        // Removing e1 removes only FILESRV-A and keeps FILESRV-B.
        netbios_ns_discover_on_entry_removed(&mut sd, &e1);
        assert_eq!(sd.items().len(), 1);
        assert_eq!(sd.items()[0].mrl, "smb://FILESRV-B");
        assert_eq!(sd.sys.as_ref().unwrap().entry_item_list.len(), 1);

        bdsm_sd_close(&mut sd);
    }

    #[test]
    fn test_open_error_cleanup_paths() {
        let mut create_fail_backend = FailingBackend {
            fail_create: true,
            ..Default::default()
        };
        let err = bdsm_sd_open_with_backend(&mut create_fail_backend).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(create_fail_backend.stop_calls, 0);

        let mut start_fail_backend = FailingBackend {
            fail_start: true,
            ..Default::default()
        };
        let err = bdsm_sd_open_with_backend(&mut start_fail_backend).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(start_fail_backend.stop_calls, 1);
    }
}
