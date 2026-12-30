//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/pipewire.c`.
//!
//! Upstream provenance:
//! - File: `modules/services_discovery/pipewire.c` ("List of PipeWire sources for VLC media player")
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Ayush Dey, Thomas Guillem
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module discovers PipeWire capture sources by listening to PipeWire
//! registry `global` and `global_remove` events, filtering for `Node`
//! interfaces whose `media.class` contains `"Source"`, grouping them under
//! per-node-name card nodes (`"vlc://nop"`), and emitting `"pipewire://<name>"`
//! input items.

use std::collections::BTreeMap;

use crate::prelude::*;

/// PipeWire registry interface identifier for nodes (`PW_TYPE_INTERFACE_Node`).
pub const PW_TYPE_INTERFACE_NODE: &str = "PipeWire:Interface:Node";

/// PipeWire property key for media class (`PW_KEY_MEDIA_CLASS`).
pub const PW_KEY_MEDIA_CLASS: &str = "media.class";

/// PipeWire property key for object serial (`PW_KEY_OBJECT_SERIAL`).
pub const PW_KEY_OBJECT_SERIAL: &str = "object.serial";

/// PipeWire property key for node name (`PW_KEY_NODE_NAME`).
pub const PW_KEY_NODE_NAME: &str = "node.name";

/// PipeWire property key for node human-readable description (`PW_KEY_NODE_DESCRIPTION`).
pub const PW_KEY_NODE_DESCRIPTION: &str = "node.description";

/// Version of `pw_registry_events` expected by this module (`PW_VERSION_REGISTRY_EVENTS`).
pub const PW_VERSION_REGISTRY_EVENTS: u32 = 0;

/// Duration sentinel for live/indefinite capture items (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Fallback card name when `PW_KEY_NODE_NAME` is absent.
pub const GENERIC_CARD_NAME: &str = "Generic";

/// Fallback item description when `PW_KEY_NODE_DESCRIPTION` is absent.
pub const UNKNOWN_NODE_DESCRIPTION: &str = "???";

/// Services discovery module short name.
pub const SD_SHORTNAME: &str = "Audio and Video capture";

/// Services discovery module long description.
pub const SD_DESCRIPTION: &str = "Audio and Video capture (PipeWire)";

/// Services discovery capability string.
pub const SD_CAPABILITY: &str = "services_discovery";

/// Services discovery shortcuts (`add_shortcut("pipewire", "pw")`).
pub const SD_SHORTCUTS: &[&str] = &["pipewire", "pw"];

/// Services discovery category (`enum services_discovery_category_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SdCategory {
    Devices,
    Lan,
    Podcasts,
    LocalDirs,
}

/// Probe descriptor matching `VLC_SD_PROBE_HELPER("pipewire", ...)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SdProbeDescriptor {
    pub name: &'static str,
    pub longname: &'static str,
    pub category: SdCategory,
}

/// Static probe descriptor for the PipeWire services discovery submodule.
pub const PIPEWIRE_PROBE_DESCRIPTOR: SdProbeDescriptor = SdProbeDescriptor {
    name: "pipewire",
    longname: SD_SHORTNAME,
    category: SdCategory::Devices,
};

/// VLC input item type (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemType {
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Network,
    Playlist,
    Node,
}

/// Pure-Rust representation of VLC `input_item_t` fields used by services discovery.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
    pub local: bool,
}

impl InputItem {
    /// Creates an item equivalent to `input_item_NewExt(..., ITEM_LOCAL)`.
    pub fn new_ext(
        id: u64,
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        item_type: InputItemType,
        local: bool,
    ) -> Self {
        Self {
            id,
            uri: uri.into(),
            name: name.into(),
            duration,
            item_type,
            local,
        }
    }

    /// Creates a capture-card item equivalent to `input_item_NewCard(uri, name)`.
    pub fn new_card(id: u64, uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self::new_ext(
            id,
            uri,
            name,
            INPUT_DURATION_INDEFINITE,
            InputItemType::Card,
            true,
        )
    }
}

/// Pure-Rust equivalent of `struct spa_dict` for PipeWire object properties.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SpaDict {
    entries: BTreeMap<String, String>,
}

impl SpaDict {
    /// Creates an empty property dictionary.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a property dictionary from `(key, value)` pairs.
    pub fn from_pairs<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut entries = BTreeMap::new();
        for (k, v) in pairs {
            entries.insert(k.to_string(), v.to_string());
        }
        Self { entries }
    }

    /// Inserts or replaces a property entry.
    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.entries.insert(key.into(), value.into());
    }

    /// Looks up a property value by key (`spa_dict_lookup`).
    pub fn lookup(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    /// Returns the number of entries in the dictionary.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the dictionary contains no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Parses an unsigned 64-bit integer using `spa_atou64(str, &val, base)` semantics.
///
/// When `base == 0`, `"0x"`/`"0X"` selects hexadecimal, leading `"0"` selects
/// octal, and any other digit selects base 10. Leading ASCII whitespace is
/// trimmed, and trailing garbage or negative signs are rejected.
pub fn spa_atou64(input: Option<&str>, base: u32) -> Option<u64> {
    let raw = input?.trim_start();
    if raw.is_empty() || raw.starts_with('-') {
        return None;
    }

    let unsigned = raw.strip_prefix('+').unwrap_or(raw);
    if unsigned.is_empty() {
        return None;
    }

    let (radix, digits) = match base {
        0 => {
            if let Some(hex) = unsigned.strip_prefix("0x").or_else(|| unsigned.strip_prefix("0X")) {
                (16, hex)
            } else if unsigned.starts_with('0') && unsigned.len() > 1 {
                (8, &unsigned[1..])
            } else {
                (10, unsigned)
            }
        }
        16 => {
            let hex = unsigned
                .strip_prefix("0x")
                .or_else(|| unsigned.strip_prefix("0X"))
                .unwrap_or(unsigned);
            (16, hex)
        }
        2..=36 => (base, unsigned),
        _ => return None,
    };

    if digits.is_empty() {
        return None;
    }

    u64::from_str_radix(digits, radix).ok()
}

/// Returns `true` when `media_class` identifies a PipeWire source node.
pub fn is_source_media_class(media_class: &str) -> bool {
    media_class.contains("Source")
}

/// Formats the VLC MRL for a PipeWire node name (`"pipewire://<name>"`).
pub fn format_pipewire_mrl(node_name: &str) -> String {
    format!("pipewire://{node_name}")
}

/// Tracked PipeWire source node (`struct vlc_pw_node`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PwNode {
    pub id: u32,
    pub serial: u64,
    pub item_id: u64,
}

/// Tracked PipeWire card group node (`struct card`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PwCard {
    pub name: String,
    pub item_id: u64,
}

/// Registry event delivered by a PipeWire connection (`struct pw_registry_events`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RegistryEvent {
    Global {
        id: u32,
        perms: u32,
        iface_name: String,
        version: u32,
        props: Option<SpaDict>,
    },
    GlobalRemove {
        id: u32,
    },
}

/// Sink receiving VLC services-discovery item lifecycle notifications.
pub trait ServicesDiscoverySink {
    /// Called for `services_discovery_AddItem` (`parent_id == None`) and
    /// `services_discovery_AddSubItem` (`parent_id == Some(card_id)`).
    fn add_item(&mut self, item: &InputItem, parent_id: Option<u64>);

    /// Called when an existing `vlc_pw_node` is updated with a new URI/name.
    fn update_item(&mut self, item: &InputItem);

    /// Called for `services_discovery_RemoveItem`.
    fn remove_item(&mut self, item_id: u64);

    /// Called for `vlc_pw_debug`.
    fn debug_log(&mut self, _message: &str) {}
}

/// In-memory `ServicesDiscoverySink` tracking live items, parent links, and logs.
#[derive(Debug, Default, Clone)]
pub struct ServicesDiscoveryState {
    pub items: BTreeMap<u64, InputItem>,
    pub parents: BTreeMap<u64, Option<u64>>,
    pub logs: Vec<String>,
}

impl ServicesDiscoveryState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all child items attached under `parent_id`.
    pub fn children_of(&self, parent_id: u64) -> Vec<&InputItem> {
        self.parents
            .iter()
            .filter_map(|(&child_id, &parent)| {
                if parent == Some(parent_id) {
                    self.items.get(&child_id)
                } else {
                    None
                }
            })
            .collect()
    }
}

impl ServicesDiscoverySink for ServicesDiscoveryState {
    fn add_item(&mut self, item: &InputItem, parent_id: Option<u64>) {
        self.items.insert(item.id, item.clone());
        self.parents.insert(item.id, parent_id);
    }

    fn update_item(&mut self, item: &InputItem) {
        self.items.insert(item.id, item.clone());
    }

    fn remove_item(&mut self, item_id: u64) {
        self.items.remove(&item_id);
        self.parents.remove(&item_id);
    }

    fn debug_log(&mut self, message: &str) {
        self.logs.push(message.to_string());
    }
}

/// Abstraction over `vlc_pw_connect` / `vlc_pw_lock` / `vlc_pw_roundtrip_unlocked` /
/// `vlc_pw_unlock` / `vlc_pw_disconnect` from `audio_output/vlc_pipewire.h`.
pub trait PipewireBackend {
    /// Connects to PipeWire for the given client purpose (e.g. `"services discovery"`).
    fn connect(&mut self, client_name: &str) -> VlcResult<()>;

    /// Acquires the PipeWire main-loop lock (`vlc_pw_lock`).
    fn lock(&mut self);

    /// Subscribes to registry events and performs an initial roundtrip to
    /// enumerate existing objects (`vlc_pw_registry_listen` + `vlc_pw_roundtrip_unlocked`).
    fn registry_listen_and_roundtrip(&mut self) -> Vec<RegistryEvent>;

    /// Releases the PipeWire main-loop lock (`vlc_pw_unlock`).
    fn unlock(&mut self);

    /// Disconnects and releases the PipeWire context (`vlc_pw_disconnect`).
    fn disconnect(&mut self);
}

/// In-memory PipeWire backend serving pre-configured initial registry events.
#[derive(Debug, Default, Clone)]
pub struct StaticPipewireBackend {
    pub initial_events: Vec<RegistryEvent>,
    pub allow_connect: bool,
    pub connected: bool,
    pub locked: bool,
    pub client_name: Option<String>,
    pub listening: bool,
}

impl StaticPipewireBackend {
    /// Creates a connectable backend preloaded with initial registry events.
    pub fn with_events(initial_events: Vec<RegistryEvent>) -> Self {
        Self {
            initial_events,
            allow_connect: true,
            connected: false,
            locked: false,
            client_name: None,
            listening: false,
        }
    }

    /// Creates a backend whose `connect` fails (simulating missing PipeWire daemon).
    pub fn unavailable() -> Self {
        Self {
            allow_connect: false,
            ..Self::default()
        }
    }
}

impl PipewireBackend for StaticPipewireBackend {
    fn connect(&mut self, client_name: &str) -> VlcResult<()> {
        if !self.allow_connect {
            return Err(VlcError::Generic(
                "failed to connect to PipeWire daemon".to_string(),
            ));
        }
        self.connected = true;
        self.client_name = Some(client_name.to_string());
        Ok(())
    }

    fn lock(&mut self) {
        self.locked = true;
    }

    fn registry_listen_and_roundtrip(&mut self) -> Vec<RegistryEvent> {
        self.listening = true;
        self.initial_events.clone()
    }

    fn unlock(&mut self) {
        self.locked = false;
    }

    fn disconnect(&mut self) {
        self.listening = false;
        self.connected = false;
        self.locked = false;
    }
}

/// PipeWire services discovery module state (`struct services_discovery_sys_t`).
#[derive(Debug)]
pub struct PipewireServicesDiscovery<S: ServicesDiscoverySink> {
    pub description: &'static str,
    pub registry_events_version: u32,
    sink: S,
    nodes: BTreeMap<u32, PwNode>,
    root_card: BTreeMap<String, PwCard>,
    items: BTreeMap<u64, InputItem>,
    next_item_id: u64,
}

impl<S: ServicesDiscoverySink> PipewireServicesDiscovery<S> {
    /// Creates an empty, unattached discovery state (useful for direct registry feeding).
    pub fn new(sink: S) -> Self {
        Self {
            description: SD_SHORTNAME,
            registry_events_version: PW_VERSION_REGISTRY_EVENTS,
            sink,
            nodes: BTreeMap::new(),
            root_card: BTreeMap::new(),
            items: BTreeMap::new(),
            next_item_id: 1,
        }
    }

    /// Opens the PipeWire services discovery module (`Open` in `pipewire.c`).
    ///
    /// Connects to PipeWire as `"services discovery"`, locks the context,
    /// registers registry listeners, performs the initial roundtrip to
    /// enumerate existing sources, and unlocks.
    pub fn open<B: PipewireBackend>(backend: &mut B, sink: S) -> VlcResult<Self> {
        backend.connect("services discovery")?;

        let mut sd = Self::new(sink);
        backend.lock();
        let events = backend.registry_listen_and_roundtrip();
        for event in events {
            sd.handle_event(&event);
        }
        backend.unlock();
        Ok(sd)
    }

    /// Closes the PipeWire services discovery module (`Close` in `pipewire.c`).
    ///
    /// Disconnects the PipeWire context and destroys all tracked source nodes
    /// and card nodes, removing their items from the sink. Returns the sink.
    pub fn close<B: PipewireBackend>(mut self, backend: &mut B) -> S {
        backend.disconnect();
        self.destroy_all();
        self.sink
    }

    /// Destroys all tracked source nodes and cards (`tdestroy` in `Close`).
    pub fn destroy_all(&mut self) {
        let node_ids: Vec<u32> = self.nodes.keys().copied().collect();
        for id in node_ids {
            if let Some(node) = self.nodes.remove(&id) {
                self.destroy_source(node);
            }
        }

        let card_names: Vec<String> = self.root_card.keys().cloned().collect();
        for name in card_names {
            if let Some(card) = self.root_card.remove(&name) {
                self.destroy_card(card);
            }
        }
    }

    /// Dispatches a `RegistryEvent`.
    pub fn handle_event(&mut self, event: &RegistryEvent) {
        match event {
            RegistryEvent::Global {
                id,
                perms,
                iface_name,
                version,
                props,
            } => self.registry_global(*id, *perms, iface_name, *version, props.as_ref()),
            RegistryEvent::GlobalRemove { id } => self.registry_global_remove(*id),
        }
    }

    /// Global callback (`registry_global` in `pipewire.c`).
    pub fn registry_global(
        &mut self,
        id: u32,
        perms: u32,
        name: &str,
        version: u32,
        props: Option<&SpaDict>,
    ) {
        if name == PW_TYPE_INTERFACE_NODE {
            self.registry_node(id, perms, version, props);
        }
    }

    /// Global removal callback (`registry_global_remove` in `pipewire.c`).
    pub fn registry_global_remove(&mut self, id: u32) {
        if let Some(node) = self.nodes.remove(&id) {
            self.destroy_source(node);
        }
    }

    /// Handles a PipeWire `Node` global (`registry_node` in `pipewire.c`).
    pub fn registry_node(
        &mut self,
        id: u32,
        _perms: u32,
        _version: u32,
        props: Option<&SpaDict>,
    ) {
        let Some(props) = props else {
            return;
        };

        let Some(media_class) = props.lookup(PW_KEY_MEDIA_CLASS) else {
            return;
        };
        if !is_source_media_class(media_class) {
            return;
        }

        let Some(serial) = spa_atou64(props.lookup(PW_KEY_OBJECT_SERIAL), 0) else {
            return;
        };

        let Some(name) = props.lookup(PW_KEY_NODE_NAME) else {
            return;
        };

        let mrl = format_pipewire_mrl(name);
        let desc = props
            .lookup(PW_KEY_NODE_DESCRIPTION)
            .unwrap_or(UNKNOWN_NODE_DESCRIPTION);

        self.sink.debug_log(&format!("adding {name} ({desc})"));

        if let Some(existing) = self.nodes.get(&id) {
            let item_id = existing.item_id;
            if let Some(item) = self.items.get_mut(&item_id) {
                item.uri = mrl;
                item.name = desc.to_string();
                let updated = item.clone();
                self.sink.update_item(&updated);
            }
            return;
        }

        let item_id = self.alloc_item_id();
        let item = InputItem::new_card(item_id, mrl, desc);
        self.items.insert(item_id, item.clone());

        let card_item_id = self.add_card(props);
        self.sink.add_item(&item, Some(card_item_id));

        self.nodes.insert(
            id,
            PwNode {
                id,
                serial,
                item_id,
            },
        );
    }

    /// Looks up or creates the parent card node for `props` (`AddCard` in `pipewire.c`).
    pub fn add_card(&mut self, props: &SpaDict) -> u64 {
        let card_name = props
            .lookup(PW_KEY_NODE_NAME)
            .unwrap_or(GENERIC_CARD_NAME)
            .to_string();

        if let Some(existing) = self.root_card.get(&card_name) {
            return existing.item_id;
        }

        let item_id = self.alloc_item_id();
        let card_item = InputItem::new_ext(
            item_id,
            "vlc://nop",
            card_name.as_str(),
            INPUT_DURATION_INDEFINITE,
            InputItemType::Node,
            true,
        );
        self.items.insert(item_id, card_item.clone());
        self.sink.add_item(&card_item, None);

        self.root_card.insert(
            card_name.clone(),
            PwCard {
                name: card_name,
                item_id,
            },
        );

        item_id
    }

    /// Returns a reference to the underlying sink.
    pub fn sink(&self) -> &S {
        &self.sink
    }

    /// Returns the number of active source nodes.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Returns the number of active card nodes.
    pub fn card_count(&self) -> usize {
        self.root_card.len()
    }

    /// Looks up a tracked PipeWire node by global ID.
    pub fn node(&self, id: u32) -> Option<&PwNode> {
        self.nodes.get(&id)
    }

    /// Looks up a tracked PipeWire card by node name.
    pub fn card(&self, name: &str) -> Option<&PwCard> {
        self.root_card.get(name)
    }

    /// Looks up a tracked `InputItem` by its local item ID.
    pub fn item(&self, item_id: u64) -> Option<&InputItem> {
        self.items.get(&item_id)
    }

    fn alloc_item_id(&mut self) -> u64 {
        let id = self.next_item_id;
        self.next_item_id += 1;
        id
    }

    fn destroy_source(&mut self, node: PwNode) {
        self.sink.remove_item(node.item_id);
        self.items.remove(&node.item_id);
    }

    fn destroy_card(&mut self, card: PwCard) {
        self.sink.remove_item(card.item_id);
        self.items.remove(&card.item_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_node_props(
        media_class: Option<&str>,
        serial: Option<&str>,
        name: Option<&str>,
        desc: Option<&str>,
    ) -> SpaDict {
        let mut props = SpaDict::new();
        if let Some(v) = media_class {
            props.insert(PW_KEY_MEDIA_CLASS, v);
        }
        if let Some(v) = serial {
            props.insert(PW_KEY_OBJECT_SERIAL, v);
        }
        if let Some(v) = name {
            props.insert(PW_KEY_NODE_NAME, v);
        }
        if let Some(v) = desc {
            props.insert(PW_KEY_NODE_DESCRIPTION, v);
        }
        props
    }

    #[test]
    fn spa_atou64_parses_auto_radix_and_rejects_invalid() {
        assert_eq!(spa_atou64(Some("42"), 0), Some(42));
        assert_eq!(spa_atou64(Some("  0x2a"), 0), Some(42));
        assert_eq!(spa_atou64(Some("052"), 0), Some(42));
        assert_eq!(spa_atou64(Some("0"), 0), Some(0));
        assert_eq!(spa_atou64(None, 0), None);
        assert_eq!(spa_atou64(Some(""), 0), None);
        assert_eq!(spa_atou64(Some("-1"), 0), None);
        assert_eq!(spa_atou64(Some("12abc"), 0), None);
    }

    #[test]
    fn registry_filters_non_sources_and_adds_source_under_card() {
        let sink_props = make_node_props(
            Some("Audio/Sink"),
            Some("10"),
            Some("alsa_output.pci"),
            Some("Built-in Speakers"),
        );
        let source_props = make_node_props(
            Some("Audio/Source"),
            Some("0x15"),
            Some("alsa_input.usb"),
            None,
        );
        let non_node_props = make_node_props(
            Some("Video/Source"),
            Some("99"),
            Some("v4l2.cam"),
            Some("Webcam"),
        );

        let mut backend = StaticPipewireBackend::with_events(vec![
            RegistryEvent::Global {
                id: 1,
                perms: 0,
                iface_name: PW_TYPE_INTERFACE_NODE.to_string(),
                version: 3,
                props: Some(sink_props),
            },
            RegistryEvent::Global {
                id: 2,
                perms: 0,
                iface_name: "PipeWire:Interface:Client".to_string(),
                version: 3,
                props: Some(non_node_props),
            },
            RegistryEvent::Global {
                id: 3,
                perms: 0,
                iface_name: PW_TYPE_INTERFACE_NODE.to_string(),
                version: 3,
                props: Some(source_props),
            },
        ]);

        let sd = PipewireServicesDiscovery::open(&mut backend, ServicesDiscoveryState::new())
            .expect("open should succeed");
        assert!(backend.connected);
        assert!(backend.listening);
        assert!(!backend.locked);
        assert_eq!(sd.node_count(), 1);
        assert_eq!(sd.card_count(), 1);

        let node = sd.node(3).expect("node 3 present");
        assert_eq!(node.serial, 0x15);
        let item = sd.item(node.item_id).expect("node item present");
        assert_eq!(item.uri, "pipewire://alsa_input.usb");
        assert_eq!(item.name, UNKNOWN_NODE_DESCRIPTION);
        assert_eq!(item.item_type, InputItemType::Card);

        let card = sd.card("alsa_input.usb").expect("card present");
        let card_item = sd.item(card.item_id).expect("card item present");
        assert_eq!(card_item.uri, "vlc://nop");
        assert_eq!(card_item.item_type, InputItemType::Node);
        assert_eq!(sd.sink().children_of(card.item_id).len(), 1);

        let state = sd.close(&mut backend);
        assert!(!backend.connected);
        assert!(state.items.is_empty());
    }

    #[test]
    fn duplicate_node_id_updates_existing_item_and_remove_cleans_up() {
        let mut sd = PipewireServicesDiscovery::new(ServicesDiscoveryState::new());
        let initial = make_node_props(
            Some("Video/Source"),
            Some("7"),
            Some("v4l2_input.cam0"),
            Some("USB Camera"),
        );
        sd.registry_global(10, 0, PW_TYPE_INTERFACE_NODE, 3, Some(&initial));
        assert_eq!(sd.node_count(), 1);
        assert_eq!(sd.card_count(), 1);

        let updated = make_node_props(
            Some("Video/Source"),
            Some("7"),
            Some("v4l2_input.cam0_hd"),
            Some("USB Camera HD"),
        );
        sd.registry_global(10, 0, PW_TYPE_INTERFACE_NODE, 3, Some(&updated));
        assert_eq!(sd.node_count(), 1);
        assert_eq!(sd.card_count(), 1);

        let item_id = sd.node(10).unwrap().item_id;
        let item = sd.sink().items.get(&item_id).unwrap();
        assert_eq!(item.uri, "pipewire://v4l2_input.cam0_hd");
        assert_eq!(item.name, "USB Camera HD");

        sd.registry_global_remove(10);
        assert_eq!(sd.node_count(), 0);
        assert!(!sd.sink().items.contains_key(&item_id));
        assert_eq!(sd.card_count(), 1);
    }

    #[test]
    fn open_fails_when_pipewire_unavailable_and_add_card_falls_back_to_generic() {
        let mut unavailable = StaticPipewireBackend::unavailable();
        let err = PipewireServicesDiscovery::open(&mut unavailable, ServicesDiscoveryState::new())
            .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let mut sd = PipewireServicesDiscovery::new(ServicesDiscoveryState::new());
        let card_id = sd.add_card(&SpaDict::new());
        assert_eq!(sd.card(GENERIC_CARD_NAME).unwrap().item_id, card_id);
        assert_eq!(sd.add_card(&SpaDict::new()), card_id);
        assert_eq!(sd.card_count(), 1);
    }
}
