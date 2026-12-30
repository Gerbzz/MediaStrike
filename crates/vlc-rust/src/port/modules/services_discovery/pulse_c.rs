//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/pulse.c`.
//!
//! Lists PulseAudio audio-capture sources and groups them under card nodes for
//! VLC services discovery.
//!
//! Upstream copyright and license provenance:
//! - File: `modules/services_discovery/pulse.c`
//! - Copyright (C) 2011 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use crate::prelude::*;

/// Module capability string (`set_capability("services_discovery", 0)`).
pub const MODULE_CAPABILITY: &str = "services_discovery";
/// Module capability priority score.
pub const MODULE_SCORE: i32 = 0;
/// Module short name (`N_("Audio capture")`).
pub const MODULE_SHORTNAME: &str = "Audio capture";
/// Module description (`N_("Audio capture (PulseAudio)")`).
pub const MODULE_DESCRIPTION: &str = "Audio capture (PulseAudio)";
/// Services discovery probe name (`VLC_SD_PROBE_HELPER`).
pub const SD_PROBE_NAME: &str = "pulse";
/// Services discovery probe long name.
pub const SD_PROBE_LONGNAME: &str = "Audio capture";
/// Playlist services discovery subcategory (`SUBCAT_PLAYLIST_SD`).
pub const SUBCAT_PLAYLIST_SD: i32 = 304;
/// Module shortcuts (`add_shortcut("pulse", "pa", "pulseaudio", "audio")`).
pub const MODULE_SHORTCUTS: &[&str] = &["pulse", "pa", "pulseaudio", "audio"];

/// PulseAudio proplist key for the hardware product name.
pub const PA_PROP_DEVICE_PRODUCT_NAME: &str = "device.product.name";
/// Fallback card name when `device.product.name` is absent (`N_("Generic")`).
pub const GENERIC_CARD_NAME: &str = "Generic";
/// Dummy URI used for parent card directory nodes (`"vlc://nop"`).
pub const NOP_CARD_URI: &str = "vlc://nop";
/// MRL scheme prefix for PulseAudio sources (`"pulse://"`).
pub const PULSE_MRL_PREFIX: &str = "pulse://";

/// Indefinite item duration (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;
/// Item option flag indicating a local item (`ITEM_LOCAL`).
pub const ITEM_LOCAL: u32 = 0x0001;

/// PulseAudio subscription mask for source events (`PA_SUBSCRIPTION_MASK_SOURCE`).
pub const PA_SUBSCRIPTION_MASK_SOURCE: u32 = 0x0002;
/// PulseAudio subscription event facility mask (`PA_SUBSCRIPTION_EVENT_FACILITY_MASK`).
pub const PA_SUBSCRIPTION_EVENT_FACILITY_MASK: u32 = 0x000F;
/// PulseAudio subscription facility for sources (`PA_SUBSCRIPTION_EVENT_SOURCE`).
pub const PA_SUBSCRIPTION_EVENT_SOURCE: u32 = 0x0001;
/// PulseAudio subscription event type mask (`PA_SUBSCRIPTION_EVENT_TYPE_MASK`).
pub const PA_SUBSCRIPTION_EVENT_TYPE_MASK: u32 = 0x0030;
/// PulseAudio subscription event: new object (`PA_SUBSCRIPTION_EVENT_NEW`).
pub const PA_SUBSCRIPTION_EVENT_NEW: u32 = 0x0000;
/// PulseAudio subscription event: changed object (`PA_SUBSCRIPTION_EVENT_CHANGE`).
pub const PA_SUBSCRIPTION_EVENT_CHANGE: u32 = 0x0010;
/// PulseAudio subscription event: removed object (`PA_SUBSCRIPTION_EVENT_REMOVE`).
pub const PA_SUBSCRIPTION_EVENT_REMOVE: u32 = 0x0020;

/// Services discovery probe category (`services_discovery_category_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SdCategory {
    Devices,
    Lan,
    Podcasts,
    LocalDirs,
}

/// Static descriptor matching `VLC_SD_PROBE_HELPER` and `vlc_module_begin()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PulseSdDescriptor {
    pub probe_name: &'static str,
    pub probe_longname: &'static str,
    pub category: SdCategory,
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: i32,
    pub capability: &'static str,
    pub score: i32,
    pub shortcuts: &'static [&'static str],
}

/// Descriptor instance for the PulseAudio services discovery module.
pub const PULSE_SD_DESCRIPTOR: PulseSdDescriptor = PulseSdDescriptor {
    probe_name: SD_PROBE_NAME,
    probe_longname: SD_PROBE_LONGNAME,
    category: SdCategory::Devices,
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    subcategory: SUBCAT_PLAYLIST_SD,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
    shortcuts: MODULE_SHORTCUTS,
};

/// Input item type (`input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemType {
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Unique handle identifying an `InputItem` owned by a `ServicesDiscovery` list.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct InputItemId(pub u64);

/// Minimal representation of VLC's `input_item_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub id: InputItemId,
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
    pub options: u32,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Mirrors `input_item_NewExt`.
    pub fn new_ext(
        id: InputItemId,
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        item_type: InputItemType,
        options: u32,
    ) -> Self {
        Self {
            id,
            uri: uri.into(),
            name: name.into(),
            duration,
            item_type,
            options,
            meta: VlcMeta::new(),
        }
    }

    /// Mirrors `input_item_NewCard`.
    pub fn new_card(id: InputItemId, uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self::new_ext(
            id,
            uri,
            name,
            INPUT_DURATION_INDEFINITE,
            InputItemType::Card,
            ITEM_LOCAL,
        )
    }

    /// Mirrors `input_item_SetURI`.
    pub fn set_uri(&mut self, uri: impl Into<String>) {
        self.uri = uri.into();
    }

    /// Mirrors `input_item_SetName`.
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }
}

/// PulseAudio source metadata (`pa_source_info`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PaSourceInfo {
    pub index: u32,
    pub name: String,
    pub description: String,
    pub proplist: HashMap<String, String>,
}

impl PaSourceInfo {
    /// Creates a new `PaSourceInfo` with an empty property list.
    pub fn new(index: u32, name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            index,
            name: name.into(),
            description: description.into(),
            proplist: HashMap::new(),
        }
    }

    /// Sets a property in `proplist`.
    pub fn with_prop(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.proplist.insert(key.into(), value.into());
        self
    }

    /// Mirrors `pa_proplist_gets(info->proplist, key)`.
    pub fn proplist_gets(&self, key: &str) -> Option<&str> {
        self.proplist.get(key).map(|v| v.as_str())
    }

    /// Builds the VLC MRL `"pulse://<name>"`.
    pub fn mrl(&self) -> String {
        format!("{PULSE_MRL_PREFIX}{}", self.name)
    }
}

/// Decoded PulseAudio source subscription event type (`pa_subscription_event_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PaSourceEventKind {
    New,
    Change,
    Remove,
}

impl PaSourceEventKind {
    /// Decodes a raw `pa_subscription_event_type_t`, verifying the `SOURCE` facility.
    pub fn from_raw(event_type: u32) -> VlcResult<Self> {
        if (event_type & PA_SUBSCRIPTION_EVENT_FACILITY_MASK) != PA_SUBSCRIPTION_EVENT_SOURCE {
            return Err(VlcError::InvalidArg(format!(
                "unexpected PulseAudio subscription facility: 0x{event_type:08x}"
            )));
        }
        match event_type & PA_SUBSCRIPTION_EVENT_TYPE_MASK {
            PA_SUBSCRIPTION_EVENT_NEW => Ok(Self::New),
            PA_SUBSCRIPTION_EVENT_CHANGE => Ok(Self::Change),
            PA_SUBSCRIPTION_EVENT_REMOVE => Ok(Self::Remove),
            other => Err(VlcError::InvalidArg(format!(
                "unknown PulseAudio subscription event type: 0x{other:08x}"
            ))),
        }
    }
}

/// Compares two source indices (`cmpsrc` in `pulse.c`).
pub fn cmp_src(a: u32, b: u32) -> Ordering {
    a.cmp(&b)
}

/// Compares two card names lexicographically (`cmpcard` in `pulse.c`).
pub fn cmp_card(a: &str, b: &str) -> Ordering {
    a.cmp(b)
}

/// Recorded services discovery item mutations for inspection and integration.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SdEvent {
    ItemAdded {
        item_id: InputItemId,
        parent_id: Option<InputItemId>,
        uri: String,
        name: String,
    },
    ItemUpdated {
        item_id: InputItemId,
        uri: String,
        name: String,
    },
    ItemRemoved {
        item_id: InputItemId,
    },
}

/// Pure-Rust representation of `services_discovery_t` item tree and metadata.
#[derive(Debug, Default)]
pub struct ServicesDiscovery {
    pub description: Option<String>,
    next_id: u64,
    items: BTreeMap<InputItemId, InputItem>,
    parents: BTreeMap<InputItemId, Option<InputItemId>>,
    children: BTreeMap<InputItemId, Vec<InputItemId>>,
    events: Vec<SdEvent>,
}

impl ServicesDiscovery {
    /// Creates an empty `ServicesDiscovery` container.
    pub fn new() -> Self {
        Self {
            description: None,
            next_id: 1,
            items: BTreeMap::new(),
            parents: BTreeMap::new(),
            children: BTreeMap::new(),
            events: Vec::new(),
        }
    }

    fn alloc_id(&mut self) -> InputItemId {
        let id = InputItemId(self.next_id);
        self.next_id += 1;
        id
    }

    /// Mirrors `services_discovery_AddItem`.
    pub fn add_item(&mut self, item: InputItem) -> InputItemId {
        let id = item.id;
        let uri = item.uri.clone();
        let name = item.name.clone();
        self.items.insert(id, item);
        self.parents.insert(id, None);
        self.events.push(SdEvent::ItemAdded {
            item_id: id,
            parent_id: None,
            uri,
            name,
        });
        id
    }

    /// Mirrors `services_discovery_AddSubItem`.
    pub fn add_sub_item(&mut self, parent_id: InputItemId, item: InputItem) -> VlcResult<InputItemId> {
        if !self.items.contains_key(&parent_id) {
            return Err(VlcError::NoObj);
        }
        let id = item.id;
        let uri = item.uri.clone();
        let name = item.name.clone();
        self.items.insert(id, item);
        self.parents.insert(id, Some(parent_id));
        self.children.entry(parent_id).or_default().push(id);
        self.events.push(SdEvent::ItemAdded {
            item_id: id,
            parent_id: Some(parent_id),
            uri,
            name,
        });
        Ok(id)
    }

    /// Updates an existing item's URI and name (`input_item_SetURI` / `input_item_SetName`).
    pub fn update_item(
        &mut self,
        item_id: InputItemId,
        uri: impl Into<String>,
        name: impl Into<String>,
    ) -> VlcResult<()> {
        let item = self.items.get_mut(&item_id).ok_or(VlcError::NoObj)?;
        let uri_s = uri.into();
        let name_s = name.into();
        item.set_uri(uri_s.clone());
        item.set_name(name_s.clone());
        self.events.push(SdEvent::ItemUpdated {
            item_id,
            uri: uri_s,
            name: name_s,
        });
        Ok(())
    }

    /// Mirrors `services_discovery_RemoveItem`.
    pub fn remove_item(&mut self, item_id: InputItemId) -> Option<InputItem> {
        let removed = self.items.remove(&item_id)?;
        if let Some(Some(parent)) = self.parents.remove(&item_id) {
            if let Some(siblings) = self.children.get_mut(&parent) {
                siblings.retain(|&child| child != item_id);
            }
        }
        self.children.remove(&item_id);
        self.events.push(SdEvent::ItemRemoved { item_id });
        Some(removed)
    }

    /// Returns a reference to an item by ID.
    pub fn item(&self, item_id: InputItemId) -> Option<&InputItem> {
        self.items.get(&item_id)
    }

    /// Returns all currently registered items.
    pub fn items(&self) -> &BTreeMap<InputItemId, InputItem> {
        &self.items
    }

    /// Returns child item IDs attached to `parent_id`.
    pub fn children_of(&self, parent_id: InputItemId) -> &[InputItemId] {
        self.children
            .get(&parent_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Returns the parent ID for `item_id`, if any.
    pub fn parent_of(&self, item_id: InputItemId) -> Option<InputItemId> {
        self.parents.get(&item_id).copied().flatten()
    }

    /// Returns recorded lifecycle events.
    pub fn events(&self) -> &[SdEvent] {
        &self.events
    }
}

/// Abstract PulseAudio connection/mainloop backend (`vlcpulse` + `libpulse`).
pub trait PulseAudioBackend {
    /// Connects to PulseAudio (`vlc_pa_connect`).
    fn connect(&mut self) -> VlcResult<()>;
    /// Disconnects from PulseAudio (`vlc_pa_disconnect`).
    fn disconnect(&mut self);
    /// Acquires the threaded mainloop lock (`pa_threaded_mainloop_lock`).
    fn mainloop_lock(&mut self);
    /// Releases the threaded mainloop lock (`pa_threaded_mainloop_unlock`).
    fn mainloop_unlock(&mut self);
    /// Subscribes to source events (`pa_context_subscribe`).
    fn subscribe(&mut self, mask: u32) -> VlcResult<()>;
    /// Queries all currently available sources (`pa_context_get_source_info_list`).
    fn get_source_info_list(&mut self) -> VlcResult<Vec<PaSourceInfo>>;
    /// Queries a single source by index (`pa_context_get_source_info_by_index`).
    fn get_source_info_by_index(&mut self, index: u32) -> VlcResult<Option<PaSourceInfo>>;
}

/// Deterministic in-memory `PulseAudioBackend` for headless operation and testing.
#[derive(Debug, Default)]
pub struct InMemoryPulseBackend {
    pub connected: bool,
    pub locked: bool,
    pub fail_connect: bool,
    pub subscribe_mask: Option<u32>,
    pub sources: BTreeMap<u32, PaSourceInfo>,
    pub lock_count: u32,
    pub unlock_count: u32,
}

impl InMemoryPulseBackend {
    /// Creates a new disconnected in-memory PulseAudio backend.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or updates a source in the simulated PulseAudio server.
    pub fn upsert_source(&mut self, source: PaSourceInfo) {
        self.sources.insert(source.index, source);
    }

    /// Removes a source from the simulated PulseAudio server.
    pub fn remove_source(&mut self, index: u32) -> Option<PaSourceInfo> {
        self.sources.remove(&index)
    }
}

impl PulseAudioBackend for InMemoryPulseBackend {
    fn connect(&mut self) -> VlcResult<()> {
        if self.fail_connect {
            return Err(VlcError::Generic("failed to connect to PulseAudio".into()));
        }
        self.connected = true;
        Ok(())
    }

    fn disconnect(&mut self) {
        self.connected = false;
        self.subscribe_mask = None;
    }

    fn mainloop_lock(&mut self) {
        self.locked = true;
        self.lock_count += 1;
    }

    fn mainloop_unlock(&mut self) {
        self.locked = false;
        self.unlock_count += 1;
    }

    fn subscribe(&mut self, mask: u32) -> VlcResult<()> {
        if !self.connected {
            return Err(VlcError::Generic("PulseAudio context not connected".into()));
        }
        self.subscribe_mask = Some(mask);
        Ok(())
    }

    fn get_source_info_list(&mut self) -> VlcResult<Vec<PaSourceInfo>> {
        if !self.connected {
            return Err(VlcError::Generic("PulseAudio context not connected".into()));
        }
        Ok(self.sources.values().cloned().collect())
    }

    fn get_source_info_by_index(&mut self, index: u32) -> VlcResult<Option<PaSourceInfo>> {
        if !self.connected {
            return Err(VlcError::Generic("PulseAudio context not connected".into()));
        }
        Ok(self.sources.get(&index).cloned())
    }
}

/// Ported `struct device` entry stored in `services_discovery_sys_t::root`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PulseDevice {
    pub index: u32,
    pub item_id: InputItemId,
}

/// Ported `struct card` entry stored in `services_discovery_sys_t::root_card`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PulseCard {
    pub name: String,
    pub item_id: InputItemId,
}

/// Ported `services_discovery_sys_t` state for PulseAudio services discovery.
#[derive(Debug, Default)]
pub struct PulseServicesDiscoverySys {
    /// Binary-search tree of active sources ordered by `index` (`root`).
    pub root: BTreeMap<u32, PulseDevice>,
    /// Binary-search tree of active cards ordered by `name` (`root_card`).
    pub root_card: BTreeMap<String, PulseCard>,
    /// Last debug log messages emitted during discovery (e.g. `adding <name> (<desc>)`).
    pub debug_logs: Vec<String>,
}

impl PulseServicesDiscoverySys {
    /// Creates an empty discovery state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `AddCard`: finds or creates the parent card node for `info`.
    pub fn add_card(
        &mut self,
        sd: &mut ServicesDiscovery,
        info: &PaSourceInfo,
    ) -> InputItemId {
        let card_name = info
            .proplist_gets(PA_PROP_DEVICE_PRODUCT_NAME)
            .unwrap_or(GENERIC_CARD_NAME);

        if let Some(existing) = self.root_card.get(card_name) {
            return existing.item_id;
        }

        let item_id = sd.alloc_id();
        let item = InputItem::new_ext(
            item_id,
            NOP_CARD_URI,
            card_name,
            INPUT_DURATION_INDEFINITE,
            InputItemType::Node,
            ITEM_LOCAL,
        );
        sd.add_item(item);
        self.root_card.insert(
            card_name.to_string(),
            PulseCard {
                name: card_name.to_string(),
                item_id,
            },
        );
        item_id
    }

    /// Mirrors `AddSource`: inserts a new source under its card, or updates an existing one.
    pub fn add_source(
        &mut self,
        sd: &mut ServicesDiscovery,
        info: &PaSourceInfo,
    ) -> VlcResult<()> {
        self.debug_logs
            .push(format!("adding {} ({})", info.name, info.description));

        let mrl = info.mrl();
        if let Some(existing) = self.root.get(&info.index) {
            sd.update_item(existing.item_id, mrl, &info.description)?;
            return Ok(());
        }

        let card_id = self.add_card(sd, info);
        let item_id = sd.alloc_id();
        let item = InputItem::new_card(item_id, mrl, &info.description);
        sd.add_sub_item(card_id, item)?;
        self.root.insert(
            info.index,
            PulseDevice {
                index: info.index,
                item_id,
            },
        );
        Ok(())
    }

    /// Mirrors `SourceCallback`: ignores end-of-list (`eol`) markers and adds valid sources.
    pub fn source_callback(
        &mut self,
        sd: &mut ServicesDiscovery,
        info: Option<&PaSourceInfo>,
        eol: bool,
    ) -> VlcResult<()> {
        if eol {
            return Ok(());
        }
        if let Some(src) = info {
            self.add_source(sd, src)?;
        }
        Ok(())
    }

    /// Mirrors `RemoveSource`: removes a source by index if present (`DestroySource`).
    pub fn remove_source(&mut self, sd: &mut ServicesDiscovery, idx: u32) -> bool {
        if let Some(dev) = self.root.remove(&idx) {
            sd.remove_item(dev.item_id);
            true
        } else {
            false
        }
    }

    /// Mirrors `ContextCallback`: dispatches `NEW`, `CHANGE`, and `REMOVE` source events.
    pub fn context_callback<B: PulseAudioBackend>(
        &mut self,
        sd: &mut ServicesDiscovery,
        backend: &mut B,
        event_type: u32,
        idx: u32,
    ) -> VlcResult<()> {
        match PaSourceEventKind::from_raw(event_type)? {
            PaSourceEventKind::New | PaSourceEventKind::Change => {
                if let Some(info) = backend.get_source_info_by_index(idx)? {
                    self.source_callback(sd, Some(&info), false)?;
                }
            }
            PaSourceEventKind::Remove => {
                self.remove_source(sd, idx);
            }
        }
        Ok(())
    }

    /// Destroys all sources (`DestroySource`) and cards (`DestroyCard`).
    pub fn destroy_all(&mut self, sd: &mut ServicesDiscovery) {
        let device_ids: Vec<InputItemId> = self.root.values().map(|d| d.item_id).collect();
        self.root.clear();
        for id in device_ids {
            sd.remove_item(id);
        }

        let card_ids: Vec<InputItemId> = self.root_card.values().map(|c| c.item_id).collect();
        self.root_card.clear();
        for id in card_ids {
            sd.remove_item(id);
        }
    }
}

/// Complete PulseAudio services discovery module controller (`Open` / callbacks / `Close`).
#[derive(Debug)]
pub struct PulseServicesDiscovery<B: PulseAudioBackend> {
    pub sd: ServicesDiscovery,
    pub sys: PulseServicesDiscoverySys,
    pub backend: B,
    opened: bool,
}

impl<B: PulseAudioBackend> PulseServicesDiscovery<B> {
    /// Opens the module (`Open` in `pulse.c`), connecting to PulseAudio,
    /// subscribing to `PA_SUBSCRIPTION_MASK_SOURCE`, and enumerating initial sources.
    pub fn open(mut backend: B) -> VlcResult<Self> {
        backend.connect()?;

        let mut sd = ServicesDiscovery::new();
        sd.description = Some(MODULE_SHORTNAME.to_string());
        let mut sys = PulseServicesDiscoverySys::new();

        backend.mainloop_lock();
        let init_res = (|| -> VlcResult<()> {
            backend.subscribe(PA_SUBSCRIPTION_MASK_SOURCE)?;
            let sources = backend.get_source_info_list()?;
            for src in &sources {
                sys.source_callback(&mut sd, Some(src), false)?;
            }
            sys.source_callback(&mut sd, None, true)?;
            Ok(())
        })();
        backend.mainloop_unlock();

        if let Err(err) = init_res {
            backend.disconnect();
            sys.destroy_all(&mut sd);
            return Err(err);
        }

        Ok(Self {
            sd,
            sys,
            backend,
            opened: true,
        })
    }

    /// Processes a PulseAudio subscription event (`ContextCallback`).
    pub fn handle_event(&mut self, event_type: u32, idx: u32) -> VlcResult<()> {
        if !self.opened {
            return Err(VlcError::Generic("PulseAudio discovery is closed".into()));
        }
        self.sys
            .context_callback(&mut self.sd, &mut self.backend, event_type, idx)
    }

    /// Closes the module (`Close` in `pulse.c`), disconnecting and freeing all items.
    pub fn close(&mut self) {
        if !self.opened {
            return;
        }
        self.backend.disconnect();
        self.sys.destroy_all(&mut self.sd);
        self.opened = false;
    }

    /// Returns whether the discovery session is currently open.
    pub fn is_open(&self) -> bool {
        self.opened
    }
}

impl<B: PulseAudioBackend> Drop for PulseServicesDiscovery<B> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_enumerates_sources_under_cards_and_generic_fallback() {
        let mut backend = InMemoryPulseBackend::new();
        backend.upsert_source(
            PaSourceInfo::new(1, "alsa_input.pci-0000_00_1f.3.analog-stereo", "Built-in Mic")
                .with_prop(PA_PROP_DEVICE_PRODUCT_NAME, "HDA Intel PCH"),
        );
        backend.upsert_source(
            PaSourceInfo::new(2, "alsa_input.pci-0000_00_1f.3.iec958-stereo", "Digital In")
                .with_prop(PA_PROP_DEVICE_PRODUCT_NAME, "HDA Intel PCH"),
        );
        backend.upsert_source(PaSourceInfo::new(
            3,
            "virtual_source.monitor",
            "Monitor of Null Sink",
        ));

        let mut discovery = PulseServicesDiscovery::open(backend).expect("open should succeed");
        assert_eq!(discovery.sd.description.as_deref(), Some("Audio capture"));
        assert_eq!(
            discovery.backend.subscribe_mask,
            Some(PA_SUBSCRIPTION_MASK_SOURCE)
        );
        assert_eq!(discovery.backend.lock_count, 1);
        assert_eq!(discovery.backend.unlock_count, 1);
        assert_eq!(discovery.sys.root.len(), 3);
        assert_eq!(discovery.sys.root_card.len(), 2);

        let intel_card = &discovery.sys.root_card["HDA Intel PCH"];
        assert_eq!(discovery.sd.children_of(intel_card.item_id).len(), 2);
        let generic_card = &discovery.sys.root_card[GENERIC_CARD_NAME];
        assert_eq!(discovery.sd.children_of(generic_card.item_id).len(), 1);

        let dev1 = &discovery.sys.root[&1];
        let item1 = discovery.sd.item(dev1.item_id).unwrap();
        assert_eq!(
            item1.uri,
            "pulse://alsa_input.pci-0000_00_1f.3.analog-stereo"
        );
        assert_eq!(item1.name, "Built-in Mic");
        assert_eq!(item1.item_type, InputItemType::Card);
        assert_eq!(item1.duration, INPUT_DURATION_INDEFINITE);

        discovery.close();
        assert!(!discovery.backend.connected);
        assert!(discovery.sys.root.is_empty());
        assert!(discovery.sys.root_card.is_empty());
        assert!(discovery.sd.items().is_empty());
    }

    #[test]
    fn context_callback_handles_new_change_and_remove_events() {
        let backend = InMemoryPulseBackend::new();
        let mut discovery = PulseServicesDiscovery::open(backend).expect("open should succeed");

        discovery.backend.upsert_source(
            PaSourceInfo::new(10, "usb_mic_1", "USB Condenser Mic")
                .with_prop(PA_PROP_DEVICE_PRODUCT_NAME, "Blue Yeti"),
        );
        discovery
            .handle_event(
                PA_SUBSCRIPTION_EVENT_SOURCE | PA_SUBSCRIPTION_EVENT_NEW,
                10,
            )
            .expect("NEW event should succeed");

        assert_eq!(discovery.sys.root.len(), 1);
        let item_id = discovery.sys.root[&10].item_id;
        assert_eq!(discovery.sd.item(item_id).unwrap().name, "USB Condenser Mic");

        discovery.backend.upsert_source(
            PaSourceInfo::new(10, "usb_mic_1_renamed", "USB Condenser Mic Pro")
                .with_prop(PA_PROP_DEVICE_PRODUCT_NAME, "Blue Yeti"),
        );
        discovery
            .handle_event(
                PA_SUBSCRIPTION_EVENT_SOURCE | PA_SUBSCRIPTION_EVENT_CHANGE,
                10,
            )
            .expect("CHANGE event should succeed");

        assert_eq!(discovery.sys.root.len(), 1);
        let updated = discovery.sd.item(item_id).unwrap();
        assert_eq!(updated.uri, "pulse://usb_mic_1_renamed");
        assert_eq!(updated.name, "USB Condenser Mic Pro");

        discovery
            .handle_event(
                PA_SUBSCRIPTION_EVENT_SOURCE | PA_SUBSCRIPTION_EVENT_REMOVE,
                10,
            )
            .expect("REMOVE event should succeed");

        assert!(discovery.sys.root.is_empty());
        assert!(discovery.sd.item(item_id).is_none());
        // Card remains registered until Close(), matching pulse.c behavior.
        assert_eq!(discovery.sys.root_card.len(), 1);
    }

    #[test]
    fn connect_failure_and_invalid_facility_are_rejected() {
        let mut failing_backend = InMemoryPulseBackend::new();
        failing_backend.fail_connect = true;
        assert!(PulseServicesDiscovery::open(failing_backend).is_err());

        let err = PaSourceEventKind::from_raw(0x0000 | PA_SUBSCRIPTION_EVENT_NEW).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(cmp_src(1, 2), Ordering::Less);
        assert_eq!(cmp_card("Alpha", "Beta"), Ordering::Less);
        assert_eq!(PULSE_SD_DESCRIPTOR.probe_name, "pulse");
        assert_eq!(PULSE_SD_DESCRIPTOR.shortcuts, MODULE_SHORTCUTS);
    }
}
