//! Pure-Rust port of `videolan/vlc` `src/input/services_discovery.c`.
//!
//! Upstream file: `src/input/services_discovery.c` (~138 LOC)
//! Upstream header: `include/vlc_services_discovery.h`
//! Copyright (C) 1999-2004 VLC authors and VideoLAN
//! Upstream authors: Clément Stenac <zorglub@videolan.org>
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Manages playlist `services_discovery` module probing, name enumeration,
//! lifecycle (`vlc_sd_Create` / `vlc_sd_Destroy`), control dispatch, and
//! item addition/removal notifications in safe pure Rust.

use std::fmt;

use crate::prelude::*;

/// Probe continuation status matching `VLC_PROBE_CONTINUE` / `VLC_PROBE_STOP`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ProbeStatus {
    /// Continue probing additional modules (`VLC_PROBE_CONTINUE`).
    Continue,
    /// Stop probing immediately (`VLC_PROBE_STOP`).
    Stop,
}

/// Service discovery categories (`enum services_discovery_category_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum ServiceDiscoveryCategory {
    /// Devices, like portable music players (`SD_CAT_DEVICES`).
    Devices = 1,
    /// LAN/WAN services, like UPnP or SAP (`SD_CAT_LAN`).
    Lan = 2,
    /// Internet or website channels services (`SD_CAT_INTERNET`).
    Internet = 3,
    /// Local computer services, like Discs or Apps (`SD_CAT_MYCOMPUTER`).
    MyComputer = 4,
}

impl ServiceDiscoveryCategory {
    /// Converts a raw C `int` category value into `ServiceDiscoveryCategory`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            1 => Some(Self::Devices),
            2 => Some(Self::Lan),
            3 => Some(Self::Internet),
            4 => Some(Self::MyComputer),
            _ => None,
        }
    }

    /// Returns the raw C `int` constant for this category.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Service discovery control commands (`enum services_discovery_command_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum ServiceDiscoveryCommand {
    /// Query / search within the service discovery (`SD_CMD_SEARCH`).
    Search = 1,
    /// Retrieve service discovery descriptor (`SD_CMD_DESCRIPTOR`).
    Descriptor = 2,
}

/// Capability flag: search is supported (`SD_CAP_SEARCH`).
pub const SD_CAP_SEARCH: u32 = 1;

/// Service discovery descriptor (`services_discovery_descriptor_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ServicesDiscoveryDescriptor {
    /// Short human-readable description (`psz_short_desc`).
    pub short_desc: String,
    /// Optional URL to the icon representing the service (`psz_icon_url`).
    pub icon_url: Option<String>,
    /// Optional URL for the service (`psz_url`).
    pub url: Option<String>,
    /// Bitmask of `SD_CAP_*` capabilities (`i_capabilities`).
    pub capabilities: u32,
}

/// Result returned from `ServicesDiscovery::control` (`vlc_sd_control`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ServiceDiscoveryControlResult {
    /// Acknowledgement with no payload (e.g., `SD_CMD_SEARCH`).
    Ack,
    /// Descriptor payload returned for `SD_CMD_DESCRIPTOR`.
    Descriptor(ServicesDiscoveryDescriptor),
}

/// Single probed service discovery entry (`vlc_sd_probe_t` in `services_discovery.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcSdProbeEntry {
    /// Short module name (`name`).
    pub name: String,
    /// Human-readable long name (`longname`).
    pub longname: String,
    /// Category identifier (`category`, typically `ServiceDiscoveryCategory`).
    pub category: i32,
}

/// Probe collector matching `vlc_probe_t` for `"services probe"`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcSdProbe {
    entries: Vec<VlcSdProbeEntry>,
}

impl VlcSdProbe {
    /// Creates an empty services discovery probe collector.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Returns all collected probe entries.
    pub fn entries(&self) -> &[VlcSdProbeEntry] {
        &self.entries
    }

    /// Consumes the collector and returns the collected entries.
    pub fn into_entries(self) -> Vec<VlcSdProbeEntry> {
        self.entries
    }

    /// Returns the number of collected probe entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no entries have been probed.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Registers a services discovery module into a `VlcSdProbe` (`vlc_sd_probe_Add`).
///
/// Mirrors `vlc_sd_probe_Add(vlc_probe_t *probe, const char *name, const char *longname, int category)`.
pub fn vlc_sd_probe_add(
    probe: &mut VlcSdProbe,
    name: &str,
    longname: &str,
    category: i32,
) -> VlcResult<ProbeStatus> {
    if name.is_empty() {
        return Err(VlcError::InvalidArg("service discovery name must not be empty".to_string()));
    }
    probe.entries.push(VlcSdProbeEntry {
        name: name.to_string(),
        longname: longname.to_string(),
        category,
    });
    Ok(ProbeStatus::Continue)
}

/// Enumerated services discovery module names (`vlc_sd_GetNames` output).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcSdNames {
    /// Short module names (`char **`).
    pub names: Vec<String>,
    /// Long human-readable names (`*pppsz_longnames`).
    pub longnames: Vec<String>,
    /// Category codes (`*pp_categories`).
    pub categories: Vec<i32>,
}

/// Extracts parallel name, longname, and category vectors from probe entries (`vlc_sd_GetNames`).
///
/// Returns `None` when `entries` is empty, matching the C contract where
/// `count == 0` returns `NULL`.
pub fn vlc_sd_get_names(entries: &[VlcSdProbeEntry]) -> Option<VlcSdNames> {
    if entries.is_empty() {
        return None;
    }

    let mut names = Vec::with_capacity(entries.len());
    let mut longnames = Vec::with_capacity(entries.len());
    let mut categories = Vec::with_capacity(entries.len());

    for entry in entries {
        names.push(entry.name.clone());
        longnames.push(entry.longname.clone());
        categories.push(entry.category);
    }

    Some(VlcSdNames {
        names,
        longnames,
        categories,
    })
}

/// Configuration chain key-value entry (`config_chain_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ConfigChainOption {
    /// Option key (`psz_name`).
    pub name: String,
    /// Optional option value (`psz_value`).
    pub value: Option<String>,
}

/// Parses a VLC module config chain (e.g. `"upnp{satip=Auto,port=8080}"`) into `(module_name, options)`.
///
/// Mirrors `config_ChainCreate(&sd->psz_name, &sd->p_cfg, cfg)`.
pub fn parse_config_chain(cfg: &str) -> (String, Vec<ConfigChainOption>) {
    let trimmed = cfg.trim();
    if trimmed.is_empty() {
        return (String::new(), Vec::new());
    }

    let Some(open_idx) = trimmed.find('{') else {
        return (trimmed.to_string(), Vec::new());
    };

    let name = trimmed[..open_idx].trim().to_string();
    let rest = &trimmed[open_idx + 1..];
    let inner = match rest.rfind('}') {
        Some(close_idx) => &rest[..close_idx],
        None => rest,
    };

    let mut options = Vec::new();
    for raw_part in split_chain_items(inner) {
        let part = raw_part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((k, v)) = part.split_once('=') {
            let key = k.trim().to_string();
            let val = unquote(v.trim());
            options.push(ConfigChainOption {
                name: key,
                value: Some(val),
            });
        } else {
            options.push(ConfigChainOption {
                name: part.to_string(),
                value: None,
            });
        }
    }

    (name, options)
}

fn split_chain_items(input: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut in_quotes = false;
    let mut quote_char = '\0';
    let mut escaped = false;

    for (idx, ch) in input.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_quotes {
            if ch == '\\' {
                escaped = true;
            } else if ch == quote_char {
                in_quotes = false;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                in_quotes = true;
                quote_char = ch;
            }
            ',' | ':' => {
                parts.push(&input[start..idx]);
                start = idx + ch.len_utf8();
            }
            _ => {}
        }
    }
    if start <= input.len() {
        parts.push(&input[start..]);
    }
    parts
}

fn unquote(s: &str) -> String {
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

/// Lightweight input item representation reported by a services discovery module (`input_item_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ServiceInputItem {
    /// Unique identifier or node key.
    pub id: u64,
    /// Item URI (`psz_uri`).
    pub uri: String,
    /// Display name (`psz_name`).
    pub name: String,
    /// Associated metadata (`VlcMeta`).
    pub meta: VlcMeta,
}

impl ServiceInputItem {
    /// Creates a new `ServiceInputItem`.
    pub fn new(id: u64, uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id,
            uri: uri.into(),
            name: name.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Owner callbacks for services discovery events (`struct services_discovery_callbacks`).
pub trait ServicesDiscoveryCallbacks: Send {
    /// Called when an item is discovered (`item_added`).
    fn item_added(
        &mut self,
        sd_name: &str,
        parent: Option<&ServiceInputItem>,
        item: &ServiceInputItem,
    );

    /// Called when a previously discovered item is removed (`item_removed`).
    fn item_removed(&mut self, sd_name: &str, item: &ServiceInputItem);
}

/// Recorded owner event for inspection and testing.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ServicesDiscoveryEvent {
    ItemAdded {
        sd_name: String,
        parent: Option<ServiceInputItem>,
        item: ServiceInputItem,
    },
    ItemRemoved {
        sd_name: String,
        item: ServiceInputItem,
    },
}

/// Default event-recording implementation of `ServicesDiscoveryCallbacks`.
#[derive(Debug, Clone, Default)]
pub struct RecordingServicesDiscoveryCallbacks {
    pub events: Vec<ServicesDiscoveryEvent>,
}

impl RecordingServicesDiscoveryCallbacks {
    /// Creates a new recording callback sink.
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }
}

impl ServicesDiscoveryCallbacks for RecordingServicesDiscoveryCallbacks {
    fn item_added(
        &mut self,
        sd_name: &str,
        parent: Option<&ServiceInputItem>,
        item: &ServiceInputItem,
    ) {
        self.events.push(ServicesDiscoveryEvent::ItemAdded {
            sd_name: sd_name.to_string(),
            parent: parent.cloned(),
            item: item.clone(),
        });
    }

    fn item_removed(&mut self, sd_name: &str, item: &ServiceInputItem) {
        self.events.push(ServicesDiscoveryEvent::ItemRemoved {
            sd_name: sd_name.to_string(),
            item: item.clone(),
        });
    }
}

/// Owner handle attached to a `ServicesDiscovery` instance (`struct services_discovery_owner_t`).
pub struct ServicesDiscoveryOwner {
    cbs: Box<dyn ServicesDiscoveryCallbacks>,
}

impl ServicesDiscoveryOwner {
    /// Wraps a `ServicesDiscoveryCallbacks` implementation.
    pub fn new(cbs: impl ServicesDiscoveryCallbacks + 'static) -> Self {
        Self { cbs: Box::new(cbs) }
    }

    /// Creates a recording owner useful for inspecting emitted events.
    pub fn recording() -> Self {
        Self::new(RecordingServicesDiscoveryCallbacks::new())
    }
}

impl fmt::Debug for ServicesDiscoveryOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServicesDiscoveryOwner").finish_non_exhaustive()
    }
}

/// Trait implemented by concrete `"services_discovery"` backend modules (`module_t`).
pub trait ServicesDiscoveryModule: Send {
    /// Canonical module name (e.g., `"sap"`, `"upnp"`, `"podcast"`).
    fn module_name(&self) -> &str;

    /// Initializes the module with parsed `ConfigChainOption` parameters.
    ///
    /// Returns an optional human-readable `description` string.
    fn open(&mut self, name: &str, cfg: &[ConfigChainOption]) -> VlcResult<Option<String>>;

    /// Dispatches a `ServiceDiscoveryCommand` (`pf_control`).
    fn control(
        &mut self,
        cmd: ServiceDiscoveryCommand,
        arg: Option<&str>,
    ) -> VlcResult<ServiceDiscoveryControlResult> {
        let _ = (cmd, arg);
        Err(VlcError::Unsupported(
            "services discovery control not implemented".to_string(),
        ))
    }

    /// Tears down the module (`module_unneed`).
    fn close(&mut self) {}
}

type ProbeFn = Box<dyn Fn(&mut VlcSdProbe) -> VlcResult<ProbeStatus> + Send + Sync>;
type ModuleFactoryFn = Box<dyn Fn() -> Box<dyn ServicesDiscoveryModule> + Send + Sync>;

struct RegisteredModule {
    name: String,
    factory: ModuleFactoryFn,
}

/// Registry of `"services probe"` callbacks and `"services_discovery"` module factories.
#[derive(Default)]
pub struct ServicesDiscoveryRegistry {
    probes: Vec<ProbeFn>,
    modules: Vec<RegisteredModule>,
}

impl ServicesDiscoveryRegistry {
    /// Creates an empty services discovery registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a `"services probe"` callback.
    pub fn register_probe<F>(&mut self, probe: F)
    where
        F: Fn(&mut VlcSdProbe) -> VlcResult<ProbeStatus> + Send + Sync + 'static,
    {
        self.probes.push(Box::new(probe));
    }

    /// Registers a `"services_discovery"` module factory by name.
    pub fn register_module<F>(&mut self, name: impl Into<String>, factory: F)
    where
        F: Fn() -> Box<dyn ServicesDiscoveryModule> + Send + Sync + 'static,
    {
        self.modules.push(RegisteredModule {
            name: name.into(),
            factory: Box::new(factory),
        });
    }

    /// Executes all registered `"services probe"` callbacks (`vlc_probe(obj, "services probe", &count)`).
    pub fn run_probes(&self) -> VlcResult<Vec<VlcSdProbeEntry>> {
        let mut probe = VlcSdProbe::new();
        for cb in &self.probes {
            match cb(&mut probe)? {
                ProbeStatus::Continue => {}
                ProbeStatus::Stop => break,
            }
        }
        Ok(probe.into_entries())
    }

    /// Enumerates all available services discovery names via probing (`vlc_sd_GetNames`).
    pub fn get_names(&self) -> VlcResult<Option<VlcSdNames>> {
        let entries = self.run_probes()?;
        Ok(vlc_sd_get_names(&entries))
    }

    /// Looks up a registered `"services_discovery"` module by name (`module_need`).
    fn instantiate_module(&self, name: &str) -> Option<Box<dyn ServicesDiscoveryModule>> {
        self.modules
            .iter()
            .find(|m| m.name == name)
            .map(|m| (m.factory)())
    }
}

/// Active services discovery instance (`struct services_discovery_t`).
pub struct ServicesDiscovery {
    /// Main name of the services discovery (`psz_name`).
    pub name: String,
    /// Parsed configuration chain (`p_cfg`).
    pub cfg: Vec<ConfigChainOption>,
    /// Human-readable description (`description`).
    pub description: Option<String>,
    /// Loaded module (`p_module`).
    module: Option<Box<dyn ServicesDiscoveryModule>>,
    /// Owner callbacks (`owner`).
    pub owner: ServicesDiscoveryOwner,
    /// Tracks whether `close` has already been invoked.
    closed: bool,
}

impl ServicesDiscovery {
    /// Creates and opens a services discovery instance (`vlc_sd_Create`).
    ///
    /// Parses `cfg` into `name` + `cfg` options, instantiates and opens the matching
    /// `"services_discovery"` module from `registry`, and cleans up if opening fails.
    pub fn create(
        cfg: &str,
        owner: ServicesDiscoveryOwner,
        registry: &ServicesDiscoveryRegistry,
    ) -> VlcResult<Self> {
        let (name, parsed_cfg) = parse_config_chain(cfg);
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "services discovery name must not be empty".to_string(),
            ));
        }

        let mut sd = Self {
            name: name.clone(),
            cfg: parsed_cfg,
            description: None,
            module: None,
            owner,
            closed: false,
        };

        let Some(mut module) = registry.instantiate_module(&name) else {
            return Err(VlcError::NotFound(format!(
                "no suitable services discovery module: {name}"
            )));
        };

        match module.open(&sd.name, &sd.cfg) {
            Ok(desc) => {
                sd.description = desc;
                sd.module = Some(module);
                Ok(sd)
            }
            Err(err) => {
                // Mirror vlc_sd_Destroy cleanup on open failure.
                sd.cleanup();
                Err(err)
            }
        }
    }

    /// Destroys the services discovery instance (`vlc_sd_Destroy`).
    pub fn destroy(mut self) {
        self.cleanup();
    }

    fn cleanup(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if let Some(mut module) = self.module.take() {
            module.close();
        }
        self.cfg.clear();
        self.description = None;
    }

    /// Returns `true` if a module is currently loaded.
    pub fn is_loaded(&self) -> bool {
        self.module.is_some()
    }

    /// Issues a control command to the loaded module (`vlc_sd_control`).
    pub fn control(
        &mut self,
        cmd: ServiceDiscoveryCommand,
        arg: Option<&str>,
    ) -> VlcResult<ServiceDiscoveryControlResult> {
        let Some(module) = self.module.as_mut() else {
            return Err(VlcError::Generic(
                "no services discovery module loaded".to_string(),
            ));
        };
        module.control(cmd, arg)
    }

    /// Emits a top-level item addition to the owner (`services_discovery_AddItem`).
    pub fn add_item(&mut self, item: &ServiceInputItem) {
        self.owner.cbs.item_added(&self.name, None, item);
    }

    /// Emits a sub-item addition to the owner (`services_discovery_AddSubItem`).
    pub fn add_sub_item(&mut self, parent: Option<&ServiceInputItem>, item: &ServiceInputItem) {
        self.owner.cbs.item_added(&self.name, parent, item);
    }

    /// Emits an item removal to the owner (`services_discovery_RemoveItem`).
    pub fn remove_item(&mut self, item: &ServiceInputItem) {
        self.owner.cbs.item_removed(&self.name, item);
    }
}

impl Drop for ServicesDiscovery {
    fn drop(&mut self) {
        self.cleanup();
    }
}

/// Top-level C-API equivalent helper for `vlc_sd_Create`.
pub fn vlc_sd_create(
    cfg: &str,
    owner: ServicesDiscoveryOwner,
    registry: &ServicesDiscoveryRegistry,
) -> VlcResult<ServicesDiscovery> {
    ServicesDiscovery::create(cfg, owner, registry)
}

/// Top-level C-API equivalent helper for `vlc_sd_Destroy`.
pub fn vlc_sd_destroy(sd: ServicesDiscovery) {
    sd.destroy();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    };

    struct SharedRecorder(Arc<Mutex<Vec<ServicesDiscoveryEvent>>>);

    impl ServicesDiscoveryCallbacks for SharedRecorder {
        fn item_added(
            &mut self,
            sd_name: &str,
            parent: Option<&ServiceInputItem>,
            item: &ServiceInputItem,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(ServicesDiscoveryEvent::ItemAdded {
                    sd_name: sd_name.to_string(),
                    parent: parent.cloned(),
                    item: item.clone(),
                });
        }

        fn item_removed(&mut self, sd_name: &str, item: &ServiceInputItem) {
            self.0
                .lock()
                .unwrap()
                .push(ServicesDiscoveryEvent::ItemRemoved {
                    sd_name: sd_name.to_string(),
                    item: item.clone(),
                });
        }
    }

    struct MockSdModule {
        closed: Arc<AtomicBool>,
        fail_open: bool,
    }

    impl ServicesDiscoveryModule for MockSdModule {
        fn module_name(&self) -> &str {
            "mock_sd"
        }

        fn open(&mut self, name: &str, cfg: &[ConfigChainOption]) -> VlcResult<Option<String>> {
            if self.fail_open {
                return Err(VlcError::Generic("open failed".to_string()));
            }
            Ok(Some(format!("{name} ({} opts)", cfg.len())))
        }

        fn control(
            &mut self,
            cmd: ServiceDiscoveryCommand,
            arg: Option<&str>,
        ) -> VlcResult<ServiceDiscoveryControlResult> {
            match cmd {
                ServiceDiscoveryCommand::Search => {
                    if arg.unwrap_or("").is_empty() {
                        Err(VlcError::InvalidArg("empty query".to_string()))
                    } else {
                        Ok(ServiceDiscoveryControlResult::Ack)
                    }
                }
                ServiceDiscoveryCommand::Descriptor => {
                    Ok(ServiceDiscoveryControlResult::Descriptor(
                        ServicesDiscoveryDescriptor {
                            short_desc: "Mock SD".to_string(),
                            icon_url: None,
                            url: Some("vlc://mock".to_string()),
                            capabilities: SD_CAP_SEARCH,
                        },
                    ))
                }
            }
        }

        fn close(&mut self) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn test_probe_add_and_get_names() {
        let mut registry = ServicesDiscoveryRegistry::new();
        assert_eq!(registry.get_names().unwrap(), None);

        registry.register_probe(|probe| {
            assert_eq!(
                vlc_sd_probe_add(
                    probe,
                    "upnp",
                    "Universal Plug'n'Play",
                    ServiceDiscoveryCategory::Lan.as_i32()
                )?,
                ProbeStatus::Continue
            );
            vlc_sd_probe_add(
                probe,
                "podcast",
                "Podcasts",
                ServiceDiscoveryCategory::Internet.as_i32(),
            )
        });

        let names = registry.get_names().unwrap().expect("expected probed names");
        assert_eq!(names.names, vec!["upnp", "podcast"]);
        assert_eq!(names.longnames, vec!["Universal Plug'n'Play", "Podcasts"]);
        assert_eq!(
            names.categories,
            vec![
                ServiceDiscoveryCategory::Lan.as_i32(),
                ServiceDiscoveryCategory::Internet.as_i32(),
            ]
        );
        assert_eq!(
            ServiceDiscoveryCategory::from_i32(names.categories[0]),
            Some(ServiceDiscoveryCategory::Lan)
        );
    }

    #[test]
    fn test_parse_config_chain() {
        let (name, opts) = parse_config_chain(r#"upnp{satip-channelist="Auto,EU",port=8080,flag}"#);
        assert_eq!(name, "upnp");
        assert_eq!(
            opts,
            vec![
                ConfigChainOption {
                    name: "satip-channelist".to_string(),
                    value: Some("Auto,EU".to_string()),
                },
                ConfigChainOption {
                    name: "port".to_string(),
                    value: Some("8080".to_string()),
                },
                ConfigChainOption {
                    name: "flag".to_string(),
                    value: None,
                },
            ]
        );

        let (plain, plain_opts) = parse_config_chain("sap");
        assert_eq!(plain, "sap");
        assert!(plain_opts.is_empty());
    }

    #[test]
    fn test_create_control_callbacks_and_destroy() {
        let closed_flag = Arc::new(AtomicBool::new(false));
        let closed_clone = Arc::clone(&closed_flag);

        let mut registry = ServicesDiscoveryRegistry::new();
        registry.register_module("mock_sd", move || {
            Box::new(MockSdModule {
                closed: Arc::clone(&closed_clone),
                fail_open: false,
            })
        });

        let events = Arc::new(Mutex::new(Vec::new()));
        let owner = ServicesDiscoveryOwner::new(SharedRecorder(Arc::clone(&events)));
        let mut sd = vlc_sd_create("mock_sd{scope=local}", owner, &registry)
            .expect("services discovery should open");
        assert_eq!(sd.name, "mock_sd");
        assert_eq!(sd.description.as_deref(), Some("mock_sd (1 opts)"));
        assert!(sd.is_loaded());

        let desc = sd
            .control(ServiceDiscoveryCommand::Descriptor, None)
            .expect("descriptor control");
        assert_eq!(
            desc,
            ServiceDiscoveryControlResult::Descriptor(ServicesDiscoveryDescriptor {
                short_desc: "Mock SD".to_string(),
                icon_url: None,
                url: Some("vlc://mock".to_string()),
                capabilities: SD_CAP_SEARCH,
            })
        );
        assert_eq!(
            sd.control(ServiceDiscoveryCommand::Search, Some("jazz")),
            Ok(ServiceDiscoveryControlResult::Ack)
        );

        let parent = ServiceInputItem::new(1, "mock://folder", "Folder");
        let child = ServiceInputItem::new(2, "mock://track", "Track 1");
        sd.add_item(&parent);
        sd.add_sub_item(Some(&parent), &child);
        sd.remove_item(&child);

        let recorded = events.lock().unwrap().clone();
        assert_eq!(
            recorded,
            vec![
                ServicesDiscoveryEvent::ItemAdded {
                    sd_name: "mock_sd".to_string(),
                    parent: None,
                    item: parent.clone(),
                },
                ServicesDiscoveryEvent::ItemAdded {
                    sd_name: "mock_sd".to_string(),
                    parent: Some(parent),
                    item: child.clone(),
                },
                ServicesDiscoveryEvent::ItemRemoved {
                    sd_name: "mock_sd".to_string(),
                    item: child,
                },
            ]
        );

        vlc_sd_destroy(sd);
        assert!(closed_flag.load(Ordering::SeqCst));
    }

    #[test]
    fn test_create_missing_module_or_open_failure() {
        let registry = ServicesDiscoveryRegistry::new();
        let err = vlc_sd_create("nonexistent", ServicesDiscoveryOwner::recording(), &registry)
            .err()
            .expect("missing module should error");
        assert!(matches!(err, VlcError::NotFound(_)));

        let closed_flag = Arc::new(AtomicBool::new(false));
        let closed_clone = Arc::clone(&closed_flag);
        let mut failing_registry = ServicesDiscoveryRegistry::new();
        failing_registry.register_module("broken", move || {
            Box::new(MockSdModule {
                closed: Arc::clone(&closed_clone),
                fail_open: true,
            })
        });
        let err2 = vlc_sd_create(
            "broken",
            ServicesDiscoveryOwner::recording(),
            &failing_registry,
        )
        .err()
        .expect("open failure should return Err");
        assert!(matches!(err2, VlcError::Generic(_)));
    }
}
