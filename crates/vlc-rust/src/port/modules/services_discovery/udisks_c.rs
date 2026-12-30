//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/udisks.c`
//! (file system / local drives services discovery via UDisks2 over D-Bus).
//!
//! Upstream provenance:
//! - Source: `modules/services_discovery/udisks.c`
//! - Copyright (C) 2022 VLC authors, VideoLAN and VideoLabs
//! - Author: Juliane de Sartiges <jill@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::{BTreeMap, HashMap};

use crate::prelude::*;

/// UDisks2 D-Bus service / interface name (`DBUS_INTERFACE_UDISKS2`).
pub const DBUS_INTERFACE_UDISKS2: &str = "org.freedesktop.UDisks2";
/// UDisks2 Block interface (`DBUS_INTERFACE_UDISKS2_BLOCKS`).
pub const DBUS_INTERFACE_UDISKS2_BLOCKS: &str = "org.freedesktop.UDisks2.Block";
/// UDisks2 Drive interface (`DBUS_INTERFACE_UDISKS2_DRIVE`).
pub const DBUS_INTERFACE_UDISKS2_DRIVE: &str = "org.freedesktop.UDisks2.Drive";
/// UDisks2 Filesystem interface (`DBUS_INTERFACE_UDISKS2_FILESYSTEM`).
pub const DBUS_INTERFACE_UDISKS2_FILESYSTEM: &str = "org.freedesktop.UDisks2.Filesystem";
/// UDisks2 Manager interface (`DBUS_INTERFACE_UDISKS2_MANAGER`).
pub const DBUS_INTERFACE_UDISKS2_MANAGER: &str = "org.freedesktop.UDisks2.Manager";
/// UDisks2 Partition interface (`DBUS_INTERFACE_UDISKS2_PARTITION`).
pub const DBUS_INTERFACE_UDISKS2_PARTITION: &str = "org.freedesktop.UDisks2.Partition";
/// UDisks2 Loop interface (`DBUS_INTERFACE_UDISKS2_LOOP`).
pub const DBUS_INTERFACE_UDISKS2_LOOP: &str = "org.freedesktop.UDisks2.Loop";

/// UDisks2 root object path (`DBUS_PATH_UDISKS2`).
pub const DBUS_PATH_UDISKS2: &str = "/org/freedesktop/UDisks2";
/// UDisks2 drives path (`DBUS_PATH_UDISKS2_DRIVES`).
pub const DBUS_PATH_UDISKS2_DRIVES: &str = "/org/freedesktop/UDisks2/drives";
/// UDisks2 block devices path (`DBUS_PATH_UDISKS2_BLOCK_DEV`).
pub const DBUS_PATH_UDISKS2_BLOCK_DEV: &str = "/org/freedesktop/UDisks2/block_devices";
/// UDisks2 manager object path (`DBUS_PATH_UDISKS2_MANAGER`).
pub const DBUS_PATH_UDISKS2_MANAGER: &str = "/org/freedesktop/UDisks2/Manager";

/// Standard D-Bus Properties interface.
pub const DBUS_INTERFACE_PROPERTIES: &str = "org.freedesktop.DBus.Properties";
/// Standard D-Bus ObjectManager interface.
pub const DBUS_INTERFACE_OBJECT_MANAGER: &str = "org.freedesktop.DBus.ObjectManager";

/// Binary size unit prefixes (`binary_prefixes`).
pub const BINARY_PREFIXES: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];

/// VLC module descriptor metadata for the `udisks` services discovery module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UDisksModuleDescriptor {
    pub name: &'static str,
    pub probe_name: &'static str,
    pub shortname: &'static str,
    pub description: &'static str,
    pub runtime_description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub category: &'static str,
    pub shortcut: &'static str,
}

/// Static module descriptor matching `vlc_module_begin()` and `VLC_SD_PROBE_HELPER`.
pub const UDISKS_MODULE_DESCRIPTOR: UDisksModuleDescriptor = UDisksModuleDescriptor {
    name: "udisks",
    probe_name: "UDisks2",
    shortname: "UDisks",
    description: "Local Drives (UDisks)",
    runtime_description: "Local drives discovery",
    capability: "services_discovery",
    score: 0,
    category: "devices",
    shortcut: "udisks",
};

/// Input item classification (`ITEM_LOCAL` directory).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputItemKind {
    Directory,
}

/// Representation of a VLC `input_item_t` representing a discovered drive mount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub kind: InputItemKind,
    pub local: bool,
    pub meta: VlcMeta,
}

/// Log entry emitted by `msg_Dbg` / `msg_Err` inside `udisks.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoveryLogLevel {
    Debug,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryLog {
    pub level: DiscoveryLogLevel,
    pub message: String,
}

/// Services discovery container (`services_discovery_t`).
#[derive(Debug, Default)]
pub struct ServicesDiscovery {
    pub description: String,
    items: BTreeMap<u64, InputItem>,
    next_item_id: u64,
    logs: Vec<DiscoveryLog>,
}

impl ServicesDiscovery {
    pub fn new() -> Self {
        Self {
            description: String::new(),
            items: BTreeMap::new(),
            next_item_id: 1,
            logs: Vec::new(),
        }
    }

    pub fn add_item(&mut self, mut item: InputItem) -> u64 {
        if item.id == 0 {
            item.id = self.next_item_id;
            self.next_item_id += 1;
        } else if item.id >= self.next_item_id {
            self.next_item_id = item.id + 1;
        }
        let id = item.id;
        self.items.insert(id, item);
        id
    }

    pub fn remove_item(&mut self, item_id: u64) -> Option<InputItem> {
        self.items.remove(&item_id)
    }

    pub fn items(&self) -> impl Iterator<Item = &InputItem> {
        self.items.values()
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn logs(&self) -> &[DiscoveryLog] {
        &self.logs
    }

    fn log_dbg(&mut self, message: impl Into<String>) {
        self.logs.push(DiscoveryLog {
            level: DiscoveryLogLevel::Debug,
            message: message.into(),
        });
    }

    fn log_err(&mut self, message: impl Into<String>) {
        self.logs.push(DiscoveryLog {
            level: DiscoveryLogLevel::Error,
            message: message.into(),
        });
    }
}

/// Scales a byte count `i` down by powers of 1024 and returns the index into
/// [`BINARY_PREFIXES`]. Mirrors `human(uint64_t *i)` in `udisks.c`.
pub fn human_size(i: &mut u64) -> usize {
    if *i == 0 {
        return 0;
    }

    let bit_width = 64 - i.leading_zeros();
    let mut exp = ((bit_width - 1) / 10) as usize;
    if exp >= BINARY_PREFIXES.len() {
        exp = BINARY_PREFIXES.len() - 1;
    }

    *i >>= 10 * exp;
    exp
}

/// Selects the display label for a drive. Mirrors `print_label()` in `udisks.c`.
pub fn print_label(drive_label: Option<&str>, removable: bool) -> &str {
    match drive_label {
        Some(label) if !label.is_empty() => label,
        _ if removable => "Removable Drive",
        _ => "Internal Drive",
    }
}

/// Converts a local filesystem path into a `file://` URI, mirroring
/// `vlc_path2uri(path, "file")`.
pub fn path_to_file_uri(path: &str) -> VlcResult<String> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("empty mount path".to_string()));
    }

    let mut out = String::from("file://");
    if !path.starts_with('/') {
        out.push('/');
    }

    for &b in path.as_bytes() {
        let keep = b.is_ascii_alphanumeric()
            || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~' | b':');
        if keep {
            out.push(b as char);
        } else {
            out.push('%');
            let hi = (b >> 4) & 0x0f;
            let lo = b & 0x0f;
            out.push(char::from_digit(hi as u32, 16).unwrap_or('0').to_ascii_uppercase());
            out.push(char::from_digit(lo as u32, 16).unwrap_or('0').to_ascii_uppercase());
        }
    }

    Ok(out)
}

/// Decodes a UDisks2 `aay` mount point byte entry (typically NUL-terminated)
/// into a UTF-8 path slice without the trailing NUL terminator.
pub fn decode_mount_point_bytes(raw: &[u8]) -> Option<String> {
    let trimmed = match raw.iter().position(|&b| b == 0) {
        Some(pos) => &raw[..pos],
        None => raw,
    };
    if trimmed.is_empty() {
        return None;
    }
    Some(String::from_utf8_lossy(trimmed).into_owned())
}

/// Constructs a directory `InputItem` for a mounted block device.
/// Mirrors `input_item_NewDrive()` in `udisks.c`.
pub fn input_item_new_drive(
    drive_label: Option<&str>,
    path: &str,
    mut size: u64,
    removable: bool,
) -> VlcResult<InputItem> {
    let uri = path_to_file_uri(path)?;
    let prefix_idx = human_size(&mut size);
    let label = format!(
        "{} ({} {})",
        print_label(drive_label, removable),
        size,
        BINARY_PREFIXES[prefix_idx]
    );

    let mut meta = VlcMeta::new();
    meta.set("title", label.as_str());
    meta.set("url", uri.as_str());

    Ok(InputItem {
        id: 0,
        uri,
        name: label,
        kind: InputItemKind::Directory,
        local: true,
        meta,
    })
}

/// Parameters associated with a `PropertiesChanged` signal slot
/// (`struct fs_properties_changed_param`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FsPropertiesChangedParam {
    pub object_path: String,
}

/// Tracked UDisks2 block device entry (`struct device_info`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub slot_id: Option<u64>,
    pub item_id: Option<u64>,
    pub label: Option<String>,
    pub size: u64,
    pub removable: bool,
    pub param: FsPropertiesChangedParam,
}

/// D-Bus property value subset used by UDisks2 block/drive/filesystem queries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UDisksPropertyValue {
    Bool(bool),
    Uint64(u64),
    String(String),
    ObjectPath(String),
    ByteStringArray(Vec<Vec<u8>>),
}

/// Error returned by D-Bus queries (`sd_bus_error`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UDisksBusError {
    /// Property or interface not present on the object (`-EINVAL` in `sd_bus`).
    NotPresent(String),
    /// Remote D-Bus error with name and message.
    DBus { name: String, message: String },
}

impl UDisksBusError {
    pub fn into_vlc_error(self) -> VlcError {
        match self {
            Self::NotPresent(m) => VlcError::InvalidArg(m),
            Self::DBus { name, message } => VlcError::Io(format!("{name}: {message}")),
        }
    }
}

/// Signal events delivered on the UDisks2 system D-Bus connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UDisksSignal {
    InterfacesAdded {
        object_path: String,
    },
    InterfacesRemoved {
        object_path: String,
    },
    PropertiesChanged {
        object_path: String,
        interface_name: String,
        changed_properties: Vec<(String, UDisksPropertyValue)>,
    },
}

/// Signal subscription slot identifier (`sd_bus_slot`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignalMatch {
    ObjectManager {
        object_path: String,
        member: String,
    },
    PropertiesChanged {
        object_path: String,
    },
}

/// Trait abstracting the UDisks2 D-Bus system bus (`sd_bus`) so discovery
/// logic executes purely in safe Rust and can be driven by any D-Bus backend
/// or deterministic test fixture.
pub trait UDisksBus {
    /// Calls `org.freedesktop.UDisks2.Manager.GetBlockDevices`.
    fn get_block_devices(&mut self) -> Result<Vec<String>, UDisksBusError>;

    /// Reads a property (`sd_bus_get_property*`) from a UDisks2 object.
    fn get_property(
        &mut self,
        object_path: &str,
        interface: &str,
        property: &str,
    ) -> Result<UDisksPropertyValue, UDisksBusError>;

    /// Registers a signal match (`sd_bus_match_signal`) and returns a slot id.
    fn match_signal(&mut self, rule: SignalMatch) -> Result<u64, UDisksBusError>;

    /// Releases a signal match slot (`sd_bus_slot_unref`).
    fn unref_slot(&mut self, slot_id: u64);

    /// Polls the next queued D-Bus signal if one is available (`sd_bus_process`).
    fn next_signal(&mut self) -> Result<Option<UDisksSignal>, UDisksBusError>;

    /// Flushes and closes the D-Bus connection (`sd_bus_flush` + `sd_bus_close`).
    fn close(&mut self);
}

/// In-memory D-Bus object description for deterministic simulation/testing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UDisksObjectState {
    pub is_loop_autoclear: Option<bool>,
    pub has_filesystem: bool,
    pub mount_points: Vec<Vec<u8>>,
    pub size: u64,
    pub drive_path: String,
    pub id_label: String,
    pub removable: Option<bool>,
}

/// Pure-Rust in-memory UDisks2 D-Bus simulation backend implementing [`UDisksBus`].
#[derive(Debug, Default)]
pub struct MemoryUDisksBus {
    pub objects: BTreeMap<String, UDisksObjectState>,
    pub signals: std::collections::VecDeque<UDisksSignal>,
    pub active_slots: HashMap<u64, SignalMatch>,
    next_slot_id: u64,
    pub closed: bool,
}

impl MemoryUDisksBus {
    pub fn new() -> Self {
        Self {
            objects: BTreeMap::new(),
            signals: std::collections::VecDeque::new(),
            active_slots: HashMap::new(),
            next_slot_id: 1,
            closed: false,
        }
    }

    pub fn insert_object(&mut self, path: impl Into<String>, state: UDisksObjectState) {
        self.objects.insert(path.into(), state);
    }

    pub fn push_signal(&mut self, signal: UDisksSignal) {
        self.signals.push_back(signal);
    }
}

impl UDisksBus for MemoryUDisksBus {
    fn get_block_devices(&mut self) -> Result<Vec<String>, UDisksBusError> {
        Ok(self
            .objects
            .keys()
            .filter(|p| p.starts_with(DBUS_PATH_UDISKS2_BLOCK_DEV))
            .cloned()
            .collect())
    }

    fn get_property(
        &mut self,
        object_path: &str,
        interface: &str,
        property: &str,
    ) -> Result<UDisksPropertyValue, UDisksBusError> {
        let obj = self.objects.get(object_path).ok_or_else(|| UDisksBusError::DBus {
            name: "org.freedesktop.DBus.Error.UnknownObject".to_string(),
            message: format!("Unknown object {object_path}"),
        })?;

        match (interface, property) {
            (DBUS_INTERFACE_UDISKS2_LOOP, "Autoclear") => match obj.is_loop_autoclear {
                Some(b) => Ok(UDisksPropertyValue::Bool(b)),
                None => Err(UDisksBusError::NotPresent("not a loop device".to_string())),
            },
            (DBUS_INTERFACE_UDISKS2_FILESYSTEM, "MountPoints") => {
                if obj.has_filesystem {
                    Ok(UDisksPropertyValue::ByteStringArray(obj.mount_points.clone()))
                } else {
                    Err(UDisksBusError::NotPresent(
                        "object does not implement Filesystem".to_string(),
                    ))
                }
            }
            (DBUS_INTERFACE_UDISKS2_BLOCKS, "Size") => Ok(UDisksPropertyValue::Uint64(obj.size)),
            (DBUS_INTERFACE_UDISKS2_BLOCKS, "Drive") => {
                Ok(UDisksPropertyValue::ObjectPath(obj.drive_path.clone()))
            }
            (DBUS_INTERFACE_UDISKS2_BLOCKS, "IdLabel") => {
                Ok(UDisksPropertyValue::String(obj.id_label.clone()))
            }
            (DBUS_INTERFACE_UDISKS2_DRIVE, "Removable") => match obj.removable {
                Some(b) => Ok(UDisksPropertyValue::Bool(b)),
                None => Err(UDisksBusError::NotPresent("not a drive".to_string())),
            },
            _ => Err(UDisksBusError::DBus {
                name: "org.freedesktop.DBus.Error.UnknownProperty".to_string(),
                message: format!("Unknown property {interface}.{property}"),
            }),
        }
    }

    fn match_signal(&mut self, rule: SignalMatch) -> Result<u64, UDisksBusError> {
        let id = self.next_slot_id;
        self.next_slot_id += 1;
        self.active_slots.insert(id, rule);
        Ok(id)
    }

    fn unref_slot(&mut self, slot_id: u64) {
        self.active_slots.remove(&slot_id);
    }

    fn next_signal(&mut self) -> Result<Option<UDisksSignal>, UDisksBusError> {
        Ok(self.signals.pop_front())
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

/// Core UDisks2 services discovery state machine (`struct discovery_sys`).
pub struct UDisksDiscovery<B: UDisksBus> {
    pub bus: B,
    pub interface_added_slot: Option<u64>,
    pub interface_removed_slot: Option<u64>,
    pub entries: HashMap<String, DeviceInfo>,
}

impl<B: UDisksBus> UDisksDiscovery<B> {
    /// Opens the UDisks2 services discovery module (`Open()` in `udisks.c`):
    /// enumerates initial block devices via `GetBlockDevices`, registers
    /// `InterfacesAdded` / `InterfacesRemoved` signal listeners, and populates
    /// `sd`.
    pub fn open(mut bus: B, sd: &mut ServicesDiscovery) -> VlcResult<Self> {
        sd.description = UDISKS_MODULE_DESCRIPTOR.runtime_description.to_string();

        let block_paths = match bus.get_block_devices() {
            Ok(paths) => paths,
            Err(err) => {
                if let UDisksBusError::DBus { ref name, ref message } = err {
                    sd.log_err(format!("{name}: {message}"));
                }
                bus.close();
                return Err(err.into_vlc_error());
            }
        };

        let mut discovery = Self {
            bus,
            interface_added_slot: None,
            interface_removed_slot: None,
            entries: HashMap::new(),
        };

        for block_path in block_paths {
            match discovery.get_info_from_block_device(sd, &block_path) {
                Ok(Some(info)) => {
                    discovery.entries.insert(block_path, info);
                }
                Ok(None) => {}
                Err(e) => {
                    discovery.cleanup_all(sd);
                    return Err(e);
                }
            }
        }

        let added_slot = discovery
            .bus
            .match_signal(SignalMatch::ObjectManager {
                object_path: DBUS_PATH_UDISKS2.to_string(),
                member: "InterfacesAdded".to_string(),
            })
            .map_err(|e| {
                discovery.cleanup_all(sd);
                e.into_vlc_error()
            })?;
        discovery.interface_added_slot = Some(added_slot);

        let removed_slot = match discovery.bus.match_signal(SignalMatch::ObjectManager {
            object_path: DBUS_PATH_UDISKS2.to_string(),
            member: "InterfacesRemoved".to_string(),
        }) {
            Ok(slot) => slot,
            Err(e) => {
                discovery.cleanup_all(sd);
                return Err(e.into_vlc_error());
            }
        };
        discovery.interface_removed_slot = Some(removed_slot);

        Ok(discovery)
    }

    /// Processes all currently queued D-Bus signals (`Run()` event step).
    /// Returns the number of handled signals.
    pub fn poll_events(&mut self, sd: &mut ServicesDiscovery) -> VlcResult<usize> {
        let mut processed = 0usize;
        while let Some(signal) = self.bus.next_signal().map_err(|e| {
            let err = e.into_vlc_error();
            sd.log_err(format!("Couldn't process new d-bus event: {err}"));
            err
        })? {
            self.handle_signal(sd, signal)?;
            processed += 1;
        }
        Ok(processed)
    }

    /// Dispatches a single D-Bus signal to the corresponding handler.
    pub fn handle_signal(
        &mut self,
        sd: &mut ServicesDiscovery,
        signal: UDisksSignal,
    ) -> VlcResult<bool> {
        match signal {
            UDisksSignal::InterfacesAdded { object_path } => {
                self.interfaces_added_cb(sd, &object_path)
            }
            UDisksSignal::InterfacesRemoved { object_path } => {
                self.interfaces_removed_cb(sd, &object_path)
            }
            UDisksSignal::PropertiesChanged {
                object_path,
                interface_name,
                changed_properties,
            } => self.fs_properties_changed(sd, &object_path, &interface_name, &changed_properties),
        }
    }

    /// Queries block/filesystem/drive metadata for `block_path` and registers
    /// a `PropertiesChanged` slot. Mirrors `get_info_from_block_device()`.
    fn get_info_from_block_device(
        &mut self,
        sd: &mut ServicesDiscovery,
        block_path: &str,
    ) -> VlcResult<Option<DeviceInfo>> {
        // Ignore loop devices.
        match self
            .bus
            .get_property(block_path, DBUS_INTERFACE_UDISKS2_LOOP, "Autoclear")
        {
            Ok(_) => {
                sd.log_dbg(format!("Ignoring loop device: {block_path}"));
                return Ok(None);
            }
            Err(UDisksBusError::NotPresent(_)) => {}
            Err(err) => {
                if let UDisksBusError::DBus { ref name, ref message } = err {
                    sd.log_err(format!("{name}: {message}"));
                }
                return Err(err.into_vlc_error());
            }
        }

        // Check whether the block device exposes Filesystem.MountPoints.
        let mount_path: Option<String> = match self.bus.get_property(
            block_path,
            DBUS_INTERFACE_UDISKS2_FILESYSTEM,
            "MountPoints",
        ) {
            Ok(UDisksPropertyValue::ByteStringArray(mounts)) => {
                mounts.first().and_then(|bytes| decode_mount_point_bytes(bytes))
            }
            Ok(_) => None,
            Err(UDisksBusError::NotPresent(_)) => {
                sd.log_dbg(format!(
                    "{block_path} block device does not contain any file system"
                ));
                return Ok(None);
            }
            Err(err) => {
                if let UDisksBusError::DBus { ref name, ref message } = err {
                    sd.log_err(format!("{name}: {message}"));
                }
                return Err(err.into_vlc_error());
            }
        };

        let slot_id = self
            .bus
            .match_signal(SignalMatch::PropertiesChanged {
                object_path: block_path.to_string(),
            })
            .map_err(|e| e.into_vlc_error())?;

        let cleanup_slot = |bus: &mut B, slot: u64| {
            bus.unref_slot(slot);
        };

        let size = match self
            .bus
            .get_property(block_path, DBUS_INTERFACE_UDISKS2_BLOCKS, "Size")
        {
            Ok(UDisksPropertyValue::Uint64(s)) => s,
            Ok(_) => {
                cleanup_slot(&mut self.bus, slot_id);
                return Err(VlcError::BadVar);
            }
            Err(err) => {
                if let UDisksBusError::DBus { ref name, ref message } = err {
                    sd.log_err(format!("{name}: {message}"));
                }
                cleanup_slot(&mut self.bus, slot_id);
                return Err(err.into_vlc_error());
            }
        };

        let drive_path = match self
            .bus
            .get_property(block_path, DBUS_INTERFACE_UDISKS2_BLOCKS, "Drive")
        {
            Ok(UDisksPropertyValue::ObjectPath(p)) => p,
            Ok(_) => {
                cleanup_slot(&mut self.bus, slot_id);
                return Err(VlcError::BadVar);
            }
            Err(err) => {
                if let UDisksBusError::DBus { ref name, ref message } = err {
                    sd.log_err(format!("{name}: {message}"));
                }
                cleanup_slot(&mut self.bus, slot_id);
                return Err(err.into_vlc_error());
            }
        };

        let mut removable = false;
        if drive_path != "/" {
            match self
                .bus
                .get_property(&drive_path, DBUS_INTERFACE_UDISKS2_DRIVE, "Removable")
            {
                Ok(UDisksPropertyValue::Bool(b)) => removable = b,
                Ok(_) => {
                    cleanup_slot(&mut self.bus, slot_id);
                    return Err(VlcError::BadVar);
                }
                Err(err) => {
                    if let UDisksBusError::DBus { ref name, ref message } = err {
                        sd.log_err(format!("{name}: {message}"));
                    }
                    cleanup_slot(&mut self.bus, slot_id);
                    return Err(err.into_vlc_error());
                }
            }
        }

        let label = match self
            .bus
            .get_property(block_path, DBUS_INTERFACE_UDISKS2_BLOCKS, "IdLabel")
        {
            Ok(UDisksPropertyValue::String(s)) => Some(s),
            Ok(_) => {
                cleanup_slot(&mut self.bus, slot_id);
                return Err(VlcError::BadVar);
            }
            Err(err) => {
                if let UDisksBusError::DBus { ref name, ref message } = err {
                    sd.log_err(format!("{name}: {message}"));
                }
                cleanup_slot(&mut self.bus, slot_id);
                return Err(err.into_vlc_error());
            }
        };

        let item_id = if let Some(ref mp) = mount_path {
            let item = match input_item_new_drive(label.as_deref(), mp, size, removable) {
                Ok(it) => it,
                Err(e) => {
                    cleanup_slot(&mut self.bus, slot_id);
                    return Err(e);
                }
            };
            Some(sd.add_item(item))
        } else {
            None
        };

        Ok(Some(DeviceInfo {
            slot_id: Some(slot_id),
            item_id,
            label,
            size,
            removable,
            param: FsPropertiesChangedParam {
                object_path: block_path.to_string(),
            },
        }))
    }

    /// Handles `org.freedesktop.DBus.Properties.PropertiesChanged` for
    /// `org.freedesktop.UDisks2.Filesystem`. Mirrors `fs_properties_changed()`.
    fn fs_properties_changed(
        &mut self,
        sd: &mut ServicesDiscovery,
        object_path: &str,
        interface_name: &str,
        changed_properties: &[(String, UDisksPropertyValue)],
    ) -> VlcResult<bool> {
        if interface_name != DBUS_INTERFACE_UDISKS2_FILESYSTEM {
            return Ok(false);
        }

        let Some((_, prop_val)) = changed_properties
            .iter()
            .find(|(name, _)| name == "MountPoints")
        else {
            return Ok(false);
        };

        let mount_path = match prop_val {
            UDisksPropertyValue::ByteStringArray(mounts) => {
                mounts.first().and_then(|bytes| decode_mount_point_bytes(bytes))
            }
            _ => return Err(VlcError::BadVar),
        };

        let info = self
            .entries
            .get_mut(object_path)
            .ok_or_else(|| VlcError::NotFound(format!("unknown block device: {object_path}")))?;

        if let Some(mp) = mount_path {
            if let Some(prev_id) = info.item_id.take() {
                sd.remove_item(prev_id);
            }
            let item = input_item_new_drive(info.label.as_deref(), &mp, info.size, info.removable)?;
            info.item_id = Some(sd.add_item(item));
        } else if let Some(prev_id) = info.item_id.take() {
            sd.remove_item(prev_id);
        }

        Ok(true)
    }

    /// Handles `InterfacesAdded` signal. Mirrors `interfaces_added_cb()`.
    fn interfaces_added_cb(
        &mut self,
        sd: &mut ServicesDiscovery,
        object_path: &str,
    ) -> VlcResult<bool> {
        if !object_path.starts_with(DBUS_PATH_UDISKS2_BLOCK_DEV) {
            return Ok(false);
        }
        let Some(info) = self.get_info_from_block_device(sd, object_path)? else {
            return Ok(false);
        };
        if let Some(prev) = self.entries.insert(object_path.to_string(), info) {
            self.release_device_info(sd, prev);
        }
        Ok(true)
    }

    /// Handles `InterfacesRemoved` signal. Mirrors `interfaces_removed_cb()`.
    fn interfaces_removed_cb(
        &mut self,
        sd: &mut ServicesDiscovery,
        object_path: &str,
    ) -> VlcResult<bool> {
        if !object_path.starts_with(DBUS_PATH_UDISKS2_BLOCK_DEV) {
            return Ok(false);
        }
        let Some(info) = self.entries.remove(object_path) else {
            return Ok(false);
        };
        self.release_device_info(sd, info);
        Ok(true)
    }

    /// Releases a `DeviceInfo` entry, unsubscribing its slot and removing its
    /// item from `ServicesDiscovery`. Mirrors `release_device_info()`.
    fn release_device_info(&mut self, sd: &mut ServicesDiscovery, info: DeviceInfo) {
        if let Some(slot_id) = info.slot_id {
            self.bus.unref_slot(slot_id);
        }
        if let Some(item_id) = info.item_id {
            sd.remove_item(item_id);
        }
    }

    fn cleanup_all(&mut self, sd: &mut ServicesDiscovery) {
        if let Some(slot) = self.interface_removed_slot.take() {
            self.bus.unref_slot(slot);
        }
        if let Some(slot) = self.interface_added_slot.take() {
            self.bus.unref_slot(slot);
        }
        let drained: Vec<DeviceInfo> = self.entries.drain().map(|(_, v)| v).collect();
        for info in drained {
            self.release_device_info(sd, info);
        }
        self.bus.close();
    }

    /// Closes the UDisks2 discovery instance and releases all slots and items.
    /// Mirrors `Close()` in `udisks.c`.
    pub fn close(mut self, sd: &mut ServicesDiscovery) {
        self.cleanup_all(sd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_human_size_and_labels() {
        let mut s0 = 0u64;
        assert_eq!(human_size(&mut s0), 0);
        assert_eq!(s0, 0);

        let mut s_kib = 2048u64;
        assert_eq!(BINARY_PREFIXES[human_size(&mut s_kib)], "KiB");
        assert_eq!(s_kib, 2);

        let mut s_gib = 16u64 * 1024 * 1024 * 1024;
        assert_eq!(BINARY_PREFIXES[human_size(&mut s_gib)], "GiB");
        assert_eq!(s_gib, 16);

        let mut s_pib = 4u64 << 50;
        assert_eq!(BINARY_PREFIXES[human_size(&mut s_pib)], "TiB");
        assert_eq!(s_pib, 4096);

        assert_eq!(print_label(Some("USB_DISK"), true), "USB_DISK");
        assert_eq!(print_label(Some(""), true), "Removable Drive");
        assert_eq!(print_label(None, false), "Internal Drive");
    }

    #[test]
    fn test_input_item_new_drive_uri_and_formatting() {
        let item = input_item_new_drive(
            Some("Backup Drive"),
            "/media/user/My Disk",
            32 * 1024 * 1024 * 1024,
            true,
        )
        .expect("valid drive item");
        assert_eq!(item.uri, "file:///media/user/My%20Disk");
        assert_eq!(item.name, "Backup Drive (32 GiB)");
        assert!(item.local);

        let anon = input_item_new_drive(None, "/mnt/data", 512 * 1024 * 1024, false)
            .expect("valid unnamed internal drive");
        assert_eq!(anon.name, "Internal Drive (512 MiB)");
    }

    #[test]
    fn test_open_filters_loop_and_non_fs_and_tracks_hotplug_mount() {
        let mut bus = MemoryUDisksBus::new();

        // Loop device: must be ignored.
        bus.insert_object(
            format!("{DBUS_PATH_UDISKS2_BLOCK_DEV}/loop0"),
            UDisksObjectState {
                is_loop_autoclear: Some(true),
                has_filesystem: true,
                mount_points: vec![b"/snap/core\0".to_vec()],
                size: 100 * 1024 * 1024,
                drive_path: "/".to_string(),
                id_label: "loop".to_string(),
                removable: None,
            },
        );

        // Raw partition with no filesystem: must be ignored.
        bus.insert_object(
            format!("{DBUS_PATH_UDISKS2_BLOCK_DEV}/sda"),
            UDisksObjectState {
                is_loop_autoclear: None,
                has_filesystem: false,
                mount_points: vec![],
                size: 500 * 1024 * 1024 * 1024,
                drive_path: format!("{DBUS_PATH_UDISKS2_DRIVES}/disk0"),
                id_label: String::new(),
                removable: None,
            },
        );

        // Mounted removable drive partition.
        let drive_path = format!("{DBUS_PATH_UDISKS2_DRIVES}/usb0");
        bus.insert_object(
            drive_path.clone(),
            UDisksObjectState {
                removable: Some(true),
                ..Default::default()
            },
        );
        let sdb1_path = format!("{DBUS_PATH_UDISKS2_BLOCK_DEV}/sdb1");
        bus.insert_object(
            sdb1_path.clone(),
            UDisksObjectState {
                is_loop_autoclear: None,
                has_filesystem: true,
                mount_points: vec![b"/media/usb\0".to_vec()],
                size: 8 * 1024 * 1024 * 1024,
                drive_path,
                id_label: String::new(),
                removable: None,
            },
        );

        let mut sd = ServicesDiscovery::new();
        let mut discovery = UDisksDiscovery::open(bus, &mut sd).expect("open succeeds");

        assert_eq!(sd.description, "Local drives discovery");
        assert_eq!(discovery.entries.len(), 1);
        assert_eq!(sd.item_count(), 1);
        let first = sd.items().next().expect("one mounted item");
        assert_eq!(first.name, "Removable Drive (8 GiB)");
        assert_eq!(first.uri, "file:///media/usb");

        // Unmount via PropertiesChanged -> removes item from ServicesDiscovery but keeps entry.
        discovery.bus.push_signal(UDisksSignal::PropertiesChanged {
            object_path: sdb1_path.clone(),
            interface_name: DBUS_INTERFACE_UDISKS2_FILESYSTEM.to_string(),
            changed_properties: vec![(
                "MountPoints".to_string(),
                UDisksPropertyValue::ByteStringArray(vec![]),
            )],
        });
        assert_eq!(discovery.poll_events(&mut sd).unwrap(), 1);
        assert_eq!(sd.item_count(), 0);
        assert_eq!(discovery.entries.len(), 1);

        // Re-mount via PropertiesChanged -> re-adds item.
        discovery.bus.push_signal(UDisksSignal::PropertiesChanged {
            object_path: sdb1_path.clone(),
            interface_name: DBUS_INTERFACE_UDISKS2_FILESYSTEM.to_string(),
            changed_properties: vec![(
                "MountPoints".to_string(),
                UDisksPropertyValue::ByteStringArray(vec![b"/media/usb2\0".to_vec()]),
            )],
        });
        assert_eq!(discovery.poll_events(&mut sd).unwrap(), 1);
        assert_eq!(sd.item_count(), 1);
        assert_eq!(sd.items().next().unwrap().uri, "file:///media/usb2");

        // Hot-unplug via InterfacesRemoved -> removes entry, slot, and item.
        discovery.bus.push_signal(UDisksSignal::InterfacesRemoved {
            object_path: sdb1_path,
        });
        assert_eq!(discovery.poll_events(&mut sd).unwrap(), 1);
        assert_eq!(sd.item_count(), 0);
        assert!(discovery.entries.is_empty());

        discovery.close(&mut sd);
    }

    #[test]
    fn test_interfaces_added_ignores_non_block_paths() {
        let mut bus = MemoryUDisksBus::new();
        let drive_path = format!("{DBUS_PATH_UDISKS2_DRIVES}/nvme0");
        bus.insert_object(
            drive_path.clone(),
            UDisksObjectState {
                removable: Some(false),
                ..Default::default()
            },
        );
        let nvme_part = format!("{DBUS_PATH_UDISKS2_BLOCK_DEV}/nvme0n1p1");
        bus.insert_object(
            nvme_part.clone(),
            UDisksObjectState {
                has_filesystem: true,
                mount_points: vec![b"/mnt/fast\0".to_vec()],
                size: 2 * 1024 * 1024 * 1024 * 1024,
                drive_path: drive_path.clone(),
                id_label: "NVME_DATA".to_string(),
                ..Default::default()
            },
        );

        let mut sd = ServicesDiscovery::new();
        let mut discovery = UDisksDiscovery::open(MemoryUDisksBus::new(), &mut sd).unwrap();

        // Populate objects on live bus after open and emit signals.
        discovery.bus.objects = bus.objects;
        discovery.bus.push_signal(UDisksSignal::InterfacesAdded {
            object_path: drive_path,
        });
        discovery.bus.push_signal(UDisksSignal::InterfacesAdded {
            object_path: nvme_part,
        });

        assert_eq!(discovery.poll_events(&mut sd).unwrap(), 2);
        assert_eq!(discovery.entries.len(), 1);
        assert_eq!(sd.item_count(), 1);
        assert_eq!(sd.items().next().unwrap().name, "NVME_DATA (2 TiB)");

        discovery.close(&mut sd);
    }
}
