//! Pure-Rust port of `videolan/vlc` `include/vlc_services_discovery.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc_services_discovery.h`
//! - Copyright (C) 1999-2004 VLC authors and VideoLAN
//! - Author: Pierre d'Herbemont <pdherbemont # videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Provides structures, categories, control commands, capability flags, owner
//! callbacks, probe helpers, and lifecycle functions for VLC Services Discovery (SD)
//! modules.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Capability string used by `VLC_SD_PROBE_SUBMODULE`.
pub const VLC_SD_PROBE_CAPABILITY: &str = "services probe";

/// Priority score used by `VLC_SD_PROBE_SUBMODULE`.
pub const VLC_SD_PROBE_SCORE: i32 = 100;

/// C-compatible category constant: Devices, like portable music players (`SD_CAT_DEVICES`).
pub const SD_CAT_DEVICES: i32 = 1;
/// C-compatible category constant: LAN/WAN services, like UPnP or SAP (`SD_CAT_LAN`).
pub const SD_CAT_LAN: i32 = 2;
/// C-compatible category constant: Internet or website channel services (`SD_CAT_INTERNET`).
pub const SD_CAT_INTERNET: i32 = 3;
/// C-compatible category constant: Computer services, like discs or apps (`SD_CAT_MYCOMPUTER`).
pub const SD_CAT_MYCOMPUTER: i32 = 4;

/// C-compatible control command constant: Search query (`SD_CMD_SEARCH`).
pub const SD_CMD_SEARCH: i32 = 1;
/// C-compatible control command constant: Retrieve descriptor (`SD_CMD_DESCRIPTOR`).
pub const SD_CMD_DESCRIPTOR: i32 = 2;

/// C-compatible capability flag: Search is supported (`SD_CAP_SEARCH`).
pub const SD_CAP_SEARCH: u32 = 1;

static NEXT_SD_OBJECT_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_SD_ITEM_ID: AtomicU64 = AtomicU64::new(1);

/// Service discovery categories (`enum services_discovery_category_e`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum ServicesDiscoveryCategory {
    /// Devices, like portable music players (`SD_CAT_DEVICES`).
    Devices = SD_CAT_DEVICES,
    /// LAN/WAN services, like UPnP or SAP (`SD_CAT_LAN`).
    Lan = SD_CAT_LAN,
    /// Internet or website channels services (`SD_CAT_INTERNET`).
    Internet = SD_CAT_INTERNET,
    /// Computer services, like discs or apps (`SD_CAT_MYCOMPUTER`).
    MyComputer = SD_CAT_MYCOMPUTER,
}

impl ServicesDiscoveryCategory {
    /// Converts a raw C `int` category value to [`ServicesDiscoveryCategory`].
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            SD_CAT_DEVICES => Some(Self::Devices),
            SD_CAT_LAN => Some(Self::Lan),
            SD_CAT_INTERNET => Some(Self::Internet),
            SD_CAT_MYCOMPUTER => Some(Self::MyComputer),
            _ => None,
        }
    }

    /// Returns the numeric C constant for this category.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns a human-readable label for the category.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Devices => "Devices",
            Self::Lan => "Local Network",
            Self::Internet => "Internet",
            Self::MyComputer => "My Computer",
        }
    }
}

impl TryFrom<i32> for ServicesDiscoveryCategory {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_i32(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown services discovery category: {value}"))
        })
    }
}

impl fmt::Display for ServicesDiscoveryCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Service discovery control command IDs (`enum services_discovery_command_e`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum ServicesDiscoveryCommandId {
    /// Search in the services discovery module (`SD_CMD_SEARCH`).
    Search = SD_CMD_SEARCH,
    /// Retrieve [`ServicesDiscoveryDescriptor`] (`SD_CMD_DESCRIPTOR`).
    Descriptor = SD_CMD_DESCRIPTOR,
}

impl ServicesDiscoveryCommandId {
    /// Converts a raw C `int` command code to [`ServicesDiscoveryCommandId`].
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            SD_CMD_SEARCH => Some(Self::Search),
            SD_CMD_DESCRIPTOR => Some(Self::Descriptor),
            _ => None,
        }
    }

    /// Returns the numeric C constant for this command.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for ServicesDiscoveryCommandId {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_i32(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown services discovery command: {value}"))
        })
    }
}

/// Service discovery capabilities bitmask (`enum services_discovery_capability_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ServicesDiscoveryCapabilities(pub u32);

impl ServicesDiscoveryCapabilities {
    /// No capabilities advertised.
    pub const NONE: Self = Self(0);
    /// One can search in the service discovery (`SD_CAP_SEARCH`).
    pub const SEARCH: Self = Self(SD_CAP_SEARCH);

    /// Creates capabilities from raw bitmask flags.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the raw bitmask value.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if all bits in `other` are set.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Sets all bits in `other`.
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Returns `true` when `SD_CAP_SEARCH` is supported.
    pub const fn supports_search(self) -> bool {
        self.contains(Self::SEARCH)
    }
}

/// Service discovery descriptor (`services_discovery_descriptor_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ServicesDiscoveryDescriptor {
    /// Short human-readable description (`psz_short_desc`).
    pub short_desc: Option<String>,
    /// URL to the icon that represents this service (`psz_icon_url`).
    pub icon_url: Option<String>,
    /// URL for the service (`psz_url`).
    pub url: Option<String>,
    /// Advertised capability flags (`i_capabilities`).
    pub capabilities: ServicesDiscoveryCapabilities,
}

impl ServicesDiscoveryDescriptor {
    /// Creates an empty descriptor.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `short_desc`.
    pub fn with_short_desc(mut self, desc: impl Into<String>) -> Self {
        self.short_desc = Some(desc.into());
        self
    }

    /// Sets `icon_url`.
    pub fn with_icon_url(mut self, icon_url: impl Into<String>) -> Self {
        self.icon_url = Some(icon_url.into());
        self
    }

    /// Sets `url`.
    pub fn with_url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// Sets `capabilities`.
    pub const fn with_capabilities(mut self, capabilities: ServicesDiscoveryCapabilities) -> Self {
        self.capabilities = capabilities;
        self
    }

    /// Returns `true` if the descriptor advertises [`ServicesDiscoveryCapabilities::SEARCH`].
    pub const fn supports_search(&self) -> bool {
        self.capabilities.supports_search()
    }
}

/// Typed control command passed to [`vlc_sd_control`] / [`ServicesDiscovery::control`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ServicesDiscoveryCommand {
    /// `SD_CMD_SEARCH`: perform a search query in the SD module.
    Search { query: String },
    /// `SD_CMD_DESCRIPTOR`: fetch the [`ServicesDiscoveryDescriptor`].
    Descriptor,
}

impl ServicesDiscoveryCommand {
    /// Returns the corresponding [`ServicesDiscoveryCommandId`].
    pub const fn command_id(&self) -> ServicesDiscoveryCommandId {
        match self {
            Self::Search { .. } => ServicesDiscoveryCommandId::Search,
            Self::Descriptor => ServicesDiscoveryCommandId::Descriptor,
        }
    }
}

/// Result returned by a services discovery control handler.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ServicesDiscoveryControlResponse {
    /// Command completed with no payload (e.g. `SD_CMD_SEARCH`).
    Ack,
    /// Descriptor returned by `SD_CMD_DESCRIPTOR`.
    Descriptor(ServicesDiscoveryDescriptor),
}

/// Control interface mirroring `services_discovery_t::pf_control` and module teardown.
pub trait ServicesDiscoveryControl: Send + Sync {
    /// Handles a control command (`SD_CMD_SEARCH`, `SD_CMD_DESCRIPTOR`).
    fn control(
        &mut self,
        sd_name: &str,
        cmd: ServicesDiscoveryCommand,
    ) -> VlcResult<ServicesDiscoveryControlResponse>;

    /// Invoked when the services discovery instance is destroyed (`vlc_sd_Destroy`).
    fn close(&mut self, _sd_name: &str) {}
}

/// Unique identifier for a discovered input item (`input_item_t`).
pub type SdInputItemId = u64;

/// Discovered item classification matching VLC `input_item_type_e`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SdItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Self-contained representation of a VLC `input_item_t` exposed by service discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdInputItem {
    /// Unique item identity used to enforce single-report and removal tracking.
    pub id: SdInputItemId,
    /// Media resource locator / URI.
    pub uri: String,
    /// Human-readable item title / name.
    pub name: String,
    /// Optional media duration (`VLC_TICK_INVALID` when unknown).
    pub duration: VlcTick,
    /// Associated metadata fields (`vlc_meta_t`).
    pub meta: VlcMeta,
    /// Item classification.
    pub item_type: SdItemType,
}

impl SdInputItem {
    /// Allocates a new input item with a fresh unique [`SdInputItemId`].
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: NEXT_SD_ITEM_ID.fetch_add(1, Ordering::Relaxed),
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            item_type: SdItemType::Unknown,
        }
    }

    /// Creates an input item with an explicit [`SdInputItemId`].
    pub fn with_id(id: SdInputItemId, uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id,
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            item_type: SdItemType::Unknown,
        }
    }

    /// Sets the item's duration.
    pub const fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Sets the item's metadata map.
    pub fn with_meta(mut self, meta: VlcMeta) -> Self {
        self.meta = meta;
        self
    }

    /// Sets the item's type.
    pub const fn with_item_type(mut self, item_type: SdItemType) -> Self {
        self.item_type = item_type;
        self
    }
}

/// Callback interface mirroring `struct services_discovery_callbacks`.
pub trait ServicesDiscoveryCallbacks: Send + Sync {
    /// Invoked when a service discovery module discovers a new item (`item_added`).
    fn item_added(
        &self,
        sd_name: &str,
        parent: Option<&Arc<SdInputItem>>,
        item: &Arc<SdInputItem>,
    );

    /// Invoked when a previously discovered service is no longer available (`item_removed`).
    fn item_removed(&self, sd_name: &str, item: &Arc<SdInputItem>);
}

/// Closure-backed implementation of [`ServicesDiscoveryCallbacks`].
#[derive(Clone)]
pub struct ClosureSdCallbacks {
    on_added: Arc<dyn Fn(&str, Option<&Arc<SdInputItem>>, &Arc<SdInputItem>) + Send + Sync>,
    on_removed: Arc<dyn Fn(&str, &Arc<SdInputItem>) + Send + Sync>,
}

impl ClosureSdCallbacks {
    /// Builds callbacks from `item_added` and `item_removed` closures.
    pub fn new<FA, FR>(on_added: FA, on_removed: FR) -> Self
    where
        FA: Fn(&str, Option<&Arc<SdInputItem>>, &Arc<SdInputItem>) + Send + Sync + 'static,
        FR: Fn(&str, &Arc<SdInputItem>) + Send + Sync + 'static,
    {
        Self {
            on_added: Arc::new(on_added),
            on_removed: Arc::new(on_removed),
        }
    }
}

impl ServicesDiscoveryCallbacks for ClosureSdCallbacks {
    fn item_added(
        &self,
        sd_name: &str,
        parent: Option<&Arc<SdInputItem>>,
        item: &Arc<SdInputItem>,
    ) {
        (self.on_added)(sd_name, parent, item);
    }

    fn item_removed(&self, sd_name: &str, item: &Arc<SdInputItem>) {
        (self.on_removed)(sd_name, item);
    }
}

impl fmt::Debug for ClosureSdCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClosureSdCallbacks").finish_non_exhaustive()
    }
}

/// Recorded service discovery event emitted to [`RecordingSdCallbacks`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SdEvent {
    ItemAdded {
        sd_name: String,
        parent_id: Option<SdInputItemId>,
        item: Arc<SdInputItem>,
    },
    ItemRemoved {
        sd_name: String,
        item: Arc<SdInputItem>,
    },
}

/// Thread-safe callback sink that records `item_added` and `item_removed` events.
#[derive(Debug, Default)]
pub struct RecordingSdCallbacks {
    events: Mutex<Vec<SdEvent>>,
}

impl RecordingSdCallbacks {
    /// Creates an empty event recorder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a snapshot of all recorded events.
    pub fn events(&self) -> Vec<SdEvent> {
        match self.events.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    /// Clears recorded events.
    pub fn clear(&self) {
        match self.events.lock() {
            Ok(mut guard) => guard.clear(),
            Err(poisoned) => poisoned.into_inner().clear(),
        }
    }
}

impl ServicesDiscoveryCallbacks for RecordingSdCallbacks {
    fn item_added(
        &self,
        sd_name: &str,
        parent: Option<&Arc<SdInputItem>>,
        item: &Arc<SdInputItem>,
    ) {
        let ev = SdEvent::ItemAdded {
            sd_name: sd_name.to_string(),
            parent_id: parent.map(|p| p.id),
            item: Arc::clone(item),
        };
        match self.events.lock() {
            Ok(mut guard) => guard.push(ev),
            Err(poisoned) => poisoned.into_inner().push(ev),
        }
    }

    fn item_removed(&self, sd_name: &str, item: &Arc<SdInputItem>) {
        let ev = SdEvent::ItemRemoved {
            sd_name: sd_name.to_string(),
            item: Arc::clone(item),
        };
        match self.events.lock() {
            Ok(mut guard) => guard.push(ev),
            Err(poisoned) => poisoned.into_inner().push(ev),
        }
    }
}

/// Owner descriptor mirroring `struct services_discovery_owner_t`.
#[derive(Clone)]
pub struct ServicesDiscoveryOwner {
    /// Owner callback table (`cbs`).
    pub callbacks: Arc<dyn ServicesDiscoveryCallbacks>,
    /// Optional human-readable owner context tag (mirrors `sys` identification).
    pub sys_tag: Option<String>,
}

impl ServicesDiscoveryOwner {
    /// Creates an owner with the given callbacks.
    pub fn new(callbacks: Arc<dyn ServicesDiscoveryCallbacks>) -> Self {
        Self {
            callbacks,
            sys_tag: None,
        }
    }

    /// Attaches an optional diagnostic tag representing the owner context.
    pub fn with_sys_tag(mut self, tag: impl Into<String>) -> Self {
        self.sys_tag = Some(tag.into());
        self
    }
}

impl fmt::Debug for ServicesDiscoveryOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServicesDiscoveryOwner")
            .field("sys_tag", &self.sys_tag)
            .finish_non_exhaustive()
    }
}

/// Single configuration option parsed from a VLC module chain (`config_chain_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdConfigOption {
    pub key: String,
    pub value: Option<String>,
}

/// Parsed module name and configuration options from a `vlc_sd_Create` chain string.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SdConfigChain {
    /// Main module name (`psz_name`).
    pub name: String,
    /// Parsed `key[=value]` options (`p_cfg`).
    pub options: Vec<SdConfigOption>,
}

impl SdConfigChain {
    /// Parses a VLC module chain such as `"upnp"` or `"sap{strict,addr=\"224.2.127.254\"}"`.
    pub fn parse(chain: &str) -> VlcResult<Self> {
        let trimmed = chain.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg(
                "services discovery chain must not be empty".to_string(),
            ));
        }

        let Some(brace_pos) = trimmed.find('{') else {
            if trimmed.contains('}') {
                return Err(VlcError::InvalidArg(format!(
                    "unexpected '}}' in services discovery chain: {trimmed}"
                )));
            }
            return Ok(Self {
                name: trimmed.to_string(),
                options: Vec::new(),
            });
        };

        let name = trimmed[..brace_pos].trim();
        if name.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "missing module name before '{{' in chain: {trimmed}"
            )));
        }

        let rest = &trimmed[brace_pos + 1..];
        let mut options = Vec::new();
        let mut current = String::new();
        let mut quote: Option<char> = None;
        let mut escaped = false;
        let mut closed_at: Option<usize> = None;

        for (idx, ch) in rest.char_indices() {
            if escaped {
                current.push(ch);
                escaped = false;
                continue;
            }
            if let Some(q) = quote {
                if ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                } else {
                    current.push(ch);
                }
                continue;
            }
            match ch {
                '\'' | '"' => quote = Some(ch),
                ',' => {
                    push_chain_option(&mut options, &current)?;
                    current.clear();
                }
                '}' => {
                    closed_at = Some(idx);
                    break;
                }
                _ => current.push(ch),
            }
        }

        if quote.is_some() || escaped {
            return Err(VlcError::InvalidArg(format!(
                "unterminated quoted value in services discovery chain: {trimmed}"
            )));
        }

        let Some(end_idx) = closed_at else {
            return Err(VlcError::InvalidArg(format!(
                "unclosed '{{' in services discovery chain: {trimmed}"
            )));
        };

        let trailing = rest[end_idx + 1..].trim();
        if !trailing.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "unexpected trailing tokens after '}}' in chain: {trimmed}"
            )));
        }

        if !current.trim().is_empty() {
            push_chain_option(&mut options, &current)?;
        }

        Ok(Self {
            name: name.to_string(),
            options,
        })
    }

    /// Returns the string value of the last option matching `key`, if any.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.options
            .iter()
            .rev()
            .find(|opt| opt.key == key)
            .and_then(|opt| opt.value.as_deref())
    }

    /// Returns `true` if `key` is present in the chain options.
    pub fn has_flag(&self, key: &str) -> bool {
        self.options.iter().any(|opt| opt.key == key)
    }
}

fn push_chain_option(options: &mut Vec<SdConfigOption>, raw: &str) -> VlcResult<()> {
    let token = raw.trim();
    if token.is_empty() {
        return Err(VlcError::InvalidArg(
            "empty option in services discovery config chain".to_string(),
        ));
    }
    if let Some((k, v)) = token.split_once('=') {
        let key = k.trim();
        if key.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "missing option key before '=' in '{token}'"
            )));
        }
        options.push(SdConfigOption {
            key: key.to_string(),
            value: Some(v.trim().to_string()),
        });
    } else {
        options.push(SdConfigOption {
            key: token.to_string(),
            value: None,
        });
    }
    Ok(())
}

/// Main service discovery structure (`struct services_discovery_t`).
pub struct ServicesDiscovery {
    /// Unique object ID mirroring `struct vlc_object_t`.
    pub object_id: u64,
    /// Loaded module identifier (`p_module`).
    pub module_name: Option<String>,
    /// Main name of the SD (`psz_name`).
    pub name: String,
    /// Parsed configuration for the SD (`p_cfg`).
    pub config: SdConfigChain,
    /// Human-readable name (`description`).
    pub description: String,
    /// Owner callbacks (`owner`).
    pub owner: ServicesDiscoveryOwner,
    control_handler: Option<Box<dyn ServicesDiscoveryControl>>,
    /// Active reported items mapped to their optional parent ID to enforce single-report rules.
    active_items: HashMap<SdInputItemId, Option<SdInputItemId>>,
    is_open: bool,
}

impl ServicesDiscovery {
    /// Constructs a new [`ServicesDiscovery`] instance.
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        config: SdConfigChain,
        owner: ServicesDiscoveryOwner,
    ) -> Self {
        Self {
            object_id: NEXT_SD_OBJECT_ID.fetch_add(1, Ordering::Relaxed),
            module_name: None,
            name: name.into(),
            config,
            description: description.into(),
            owner,
            control_handler: None,
            active_items: HashMap::new(),
            is_open: true,
        }
    }

    /// Sets the loaded module name (`p_module`).
    pub fn with_module_name(mut self, module_name: impl Into<String>) -> Self {
        self.module_name = Some(module_name.into());
        self
    }

    /// Attaches the control/close handler (`pf_control` + close hook).
    pub fn set_control_handler(&mut self, handler: Box<dyn ServicesDiscoveryControl>) {
        self.control_handler = Some(handler);
    }

    /// Returns `true` while this instance has not been destroyed.
    pub const fn is_open(&self) -> bool {
        self.is_open
    }

    /// Issues a control command (`vlc_sd_control`).
    ///
    /// Returns [`VlcError::Generic`] when no control handler is registered,
    /// matching C's `VLC_EGENERIC` return value.
    pub fn control(
        &mut self,
        cmd: ServicesDiscoveryCommand,
    ) -> VlcResult<ServicesDiscoveryControlResponse> {
        if !self.is_open {
            return Err(VlcError::NoObj);
        }
        let Some(handler) = self.control_handler.as_mut() else {
            return Err(VlcError::Generic(
                "services discovery has no pf_control handler".to_string(),
            ));
        };
        handler.control(&self.name, cmd)
    }

    /// Convenience wrapper for [`Self::add_sub_item`] with no parent (`services_discovery_AddItem`).
    pub fn add_item(&mut self, item: Arc<SdInputItem>) -> VlcResult<()> {
        self.add_sub_item(None, item)
    }

    /// Reports a newly discovered service item (`services_discovery_AddSubItem`).
    ///
    /// Enforces VLC's documented contract that each input item is reported at most
    /// once (even under a different parent) and that any specified parent is active.
    pub fn add_sub_item(
        &mut self,
        parent: Option<&Arc<SdInputItem>>,
        item: Arc<SdInputItem>,
    ) -> VlcResult<()> {
        if !self.is_open {
            return Err(VlcError::NoObj);
        }
        if self.active_items.contains_key(&item.id) {
            return Err(VlcError::InvalidArg(format!(
                "input item {} ({}) was already reported by SD '{}'",
                item.id, item.name, self.name
            )));
        }
        let parent_id = if let Some(parent_item) = parent {
            if parent_item.id == item.id {
                return Err(VlcError::InvalidArg(format!(
                    "input item {} cannot be its own parent",
                    item.id
                )));
            }
            if !self.active_items.contains_key(&parent_item.id) {
                return Err(VlcError::NotFound(format!(
                    "parent input item {} is not active in SD '{}'",
                    parent_item.id, self.name
                )));
            }
            Some(parent_item.id)
        } else {
            None
        };

        self.active_items.insert(item.id, parent_id);
        self.owner.callbacks.item_added(&self.name, parent, &item);
        Ok(())
    }

    /// Reports that a previously added service is no longer available (`services_discovery_RemoveItem`).
    pub fn remove_item(&mut self, item: &Arc<SdInputItem>) -> VlcResult<()> {
        if !self.is_open {
            return Err(VlcError::NoObj);
        }
        if self.active_items.remove(&item.id).is_none() {
            return Err(VlcError::NotFound(format!(
                "input item {} ({}) is not active in SD '{}'",
                item.id, item.name, self.name
            )));
        }
        self.owner.callbacks.item_removed(&self.name, item);
        Ok(())
    }

    /// Returns the number of currently active reported items.
    pub fn active_item_count(&self) -> usize {
        self.active_items.len()
    }

    /// Returns `true` if `item_id` is currently active in this SD instance.
    pub fn contains_item(&self, item_id: SdInputItemId) -> bool {
        self.active_items.contains_key(&item_id)
    }

    /// Returns the parent ID of an active item, if it was added as a sub-item.
    pub fn parent_of(&self, item_id: SdInputItemId) -> Option<SdInputItemId> {
        self.active_items.get(&item_id).copied().flatten()
    }

    /// Closes and destroys this instance (`vlc_sd_Destroy`).
    pub fn destroy(mut self) {
        if self.is_open {
            self.is_open = false;
            if let Some(mut handler) = self.control_handler.take() {
                handler.close(&self.name);
            }
            self.active_items.clear();
        }
    }
}

impl fmt::Debug for ServicesDiscovery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServicesDiscovery")
            .field("object_id", &self.object_id)
            .field("module_name", &self.module_name)
            .field("name", &self.name)
            .field("description", &self.description)
            .field("active_item_count", &self.active_items.len())
            .field("is_open", &self.is_open)
            .finish_non_exhaustive()
    }
}

/// Free-function wrapper mirroring `vlc_sd_control`.
pub fn vlc_sd_control(
    sd: &mut ServicesDiscovery,
    cmd: ServicesDiscoveryCommand,
) -> VlcResult<ServicesDiscoveryControlResponse> {
    sd.control(cmd)
}

/// Free-function wrapper mirroring `services_discovery_AddItem`.
pub fn services_discovery_add_item(
    sd: &mut ServicesDiscovery,
    item: Arc<SdInputItem>,
) -> VlcResult<()> {
    sd.add_item(item)
}

/// Free-function wrapper mirroring `services_discovery_AddSubItem`.
pub fn services_discovery_add_sub_item(
    sd: &mut ServicesDiscovery,
    parent: Option<&Arc<SdInputItem>>,
    item: Arc<SdInputItem>,
) -> VlcResult<()> {
    sd.add_sub_item(parent, item)
}

/// Free-function wrapper mirroring `services_discovery_RemoveItem`.
pub fn services_discovery_remove_item(
    sd: &mut ServicesDiscovery,
    item: &Arc<SdInputItem>,
) -> VlcResult<()> {
    sd.remove_item(item)
}

/// Free-function wrapper mirroring `vlc_sd_Destroy`.
pub fn vlc_sd_destroy(sd: ServicesDiscovery) {
    sd.destroy();
}

/// Entry recorded by `vlc_sd_probe_Add`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ServicesDiscoveryProbeEntry {
    pub name: String,
    pub longname: String,
    pub category: ServicesDiscoveryCategory,
}

/// Probe collector mirroring `vlc_probe_t` for services discovery modules.
#[derive(Debug, Clone, Default)]
pub struct ServicesDiscoveryProbe {
    entries: Vec<ServicesDiscoveryProbeEntry>,
    seen_names: HashSet<String>,
}

impl ServicesDiscoveryProbe {
    /// Creates an empty SD probe list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a probed SD module (`vlc_sd_probe_Add`).
    pub fn add(
        &mut self,
        name: &str,
        longname: &str,
        category: ServicesDiscoveryCategory,
    ) -> VlcResult<()> {
        let trimmed_name = name.trim();
        let trimmed_long = longname.trim();
        if trimmed_name.is_empty() || trimmed_long.is_empty() {
            return Err(VlcError::InvalidArg(
                "services discovery probe name and longname must be non-empty".to_string(),
            ));
        }
        if !self.seen_names.insert(trimmed_name.to_string()) {
            return Err(VlcError::InvalidArg(format!(
                "duplicate services discovery probe name: {trimmed_name}"
            )));
        }
        self.entries.push(ServicesDiscoveryProbeEntry {
            name: trimmed_name.to_string(),
            longname: trimmed_long.to_string(),
            category,
        });
        Ok(())
    }

    /// Returns all probed entries in registration order.
    pub fn entries(&self) -> &[ServicesDiscoveryProbeEntry] {
        &self.entries
    }

    /// Returns the number of probed entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no entries have been probed.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Registers a service discovery module in `probe` (`vlc_sd_probe_Add`).
pub fn vlc_sd_probe_add(
    probe: &mut ServicesDiscoveryProbe,
    name: &str,
    longname: &str,
    category: i32,
) -> VlcResult<()> {
    let cat = ServicesDiscoveryCategory::try_from(category)?;
    probe.add(name, longname, cat)
}

/// Helper mirroring `VLC_SD_PROBE_HELPER` open callback.
pub fn vlc_sd_probe_open(
    probe: &mut ServicesDiscoveryProbe,
    name: &str,
    longname: &str,
    category: ServicesDiscoveryCategory,
) -> VlcResult<()> {
    probe.add(name, longname, category)
}

/// Parallel name, longname, and category vectors returned by [`vlc_sd_get_names`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ServicesDiscoveryNames {
    pub names: Vec<String>,
    pub longnames: Vec<String>,
    pub categories: Vec<ServicesDiscoveryCategory>,
}

/// Returns module names, longnames, and categories (`vlc_sd_GetNames`).
pub fn vlc_sd_get_names(probe: &ServicesDiscoveryProbe) -> ServicesDiscoveryNames {
    let mut out = ServicesDiscoveryNames::default();
    for entry in probe.entries() {
        out.names.push(entry.name.clone());
        out.longnames.push(entry.longname.clone());
        out.categories.push(entry.category);
    }
    out
}

/// Factory function signature for instantiating an SD module (`vlc_sd_Create`).
pub type SdModuleFactory = Arc<
    dyn Fn(&SdConfigChain, ServicesDiscoveryOwner) -> VlcResult<ServicesDiscovery> + Send + Sync,
>;

/// Registry pairing probed SD metadata with module factories for [`vlc_sd_create`].
#[derive(Default)]
pub struct ServicesDiscoveryRegistry {
    probe: ServicesDiscoveryProbe,
    factories: HashMap<String, SdModuleFactory>,
}

impl ServicesDiscoveryRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an SD module's probe metadata and constructor factory.
    pub fn register(
        &mut self,
        name: &str,
        longname: &str,
        category: ServicesDiscoveryCategory,
        factory: SdModuleFactory,
    ) -> VlcResult<()> {
        self.probe.add(name, longname, category)?;
        self.factories.insert(name.trim().to_string(), factory);
        Ok(())
    }

    /// Returns the underlying probe table.
    pub const fn probe(&self) -> &ServicesDiscoveryProbe {
        &self.probe
    }

    /// Lists available SD module names, longnames, and categories (`vlc_sd_GetNames`).
    pub fn get_names(&self) -> ServicesDiscoveryNames {
        vlc_sd_get_names(&self.probe)
    }

    /// Parses `chain` and instantiates the matching SD module (`vlc_sd_Create`).
    pub fn create(
        &self,
        chain: &str,
        owner: ServicesDiscoveryOwner,
    ) -> VlcResult<ServicesDiscovery> {
        let cfg = SdConfigChain::parse(chain)?;
        let factory = self.factories.get(&cfg.name).ok_or_else(|| {
            VlcError::NotFound(format!("services discovery module '{}' not found", cfg.name))
        })?;
        factory(&cfg, owner)
    }
}

impl fmt::Debug for ServicesDiscoveryRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServicesDiscoveryRegistry")
            .field("probe", &self.probe)
            .field("factory_count", &self.factories.len())
            .finish()
    }
}

/// Creates a services discoverer (`vlc_sd_Create`).
pub fn vlc_sd_create(
    registry: &ServicesDiscoveryRegistry,
    chain: &str,
    owner: ServicesDiscoveryOwner,
) -> VlcResult<ServicesDiscovery> {
    registry.create(chain, owner)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockSdControl {
        last_query: Arc<Mutex<Option<String>>>,
        closed: Arc<Mutex<bool>>,
    }

    impl ServicesDiscoveryControl for MockSdControl {
        fn control(
            &mut self,
            _sd_name: &str,
            cmd: ServicesDiscoveryCommand,
        ) -> VlcResult<ServicesDiscoveryControlResponse> {
            match cmd {
                ServicesDiscoveryCommand::Search { query } => {
                    if let Ok(mut guard) = self.last_query.lock() {
                        *guard = Some(query);
                    }
                    Ok(ServicesDiscoveryControlResponse::Ack)
                }
                ServicesDiscoveryCommand::Descriptor => {
                    let desc = ServicesDiscoveryDescriptor::new()
                        .with_short_desc("UPnP/DLNA Media Servers")
                        .with_icon_url("https://example.invalid/upnp.png")
                        .with_url("upnp://")
                        .with_capabilities(ServicesDiscoveryCapabilities::SEARCH);
                    Ok(ServicesDiscoveryControlResponse::Descriptor(desc))
                }
            }
        }

        fn close(&mut self, _sd_name: &str) {
            if let Ok(mut guard) = self.closed.lock() {
                *guard = true;
            }
        }
    }

    #[test]
    fn categories_commands_and_capabilities_roundtrip() {
        assert_eq!(
            ServicesDiscoveryCategory::try_from(SD_CAT_DEVICES),
            Ok(ServicesDiscoveryCategory::Devices)
        );
        assert_eq!(
            ServicesDiscoveryCategory::try_from(SD_CAT_LAN),
            Ok(ServicesDiscoveryCategory::Lan)
        );
        assert_eq!(
            ServicesDiscoveryCategory::try_from(SD_CAT_INTERNET),
            Ok(ServicesDiscoveryCategory::Internet)
        );
        assert_eq!(
            ServicesDiscoveryCategory::try_from(SD_CAT_MYCOMPUTER),
            Ok(ServicesDiscoveryCategory::MyComputer)
        );
        assert!(ServicesDiscoveryCategory::try_from(99).is_err());

        assert_eq!(
            ServicesDiscoveryCommandId::try_from(SD_CMD_SEARCH),
            Ok(ServicesDiscoveryCommandId::Search)
        );
        assert_eq!(
            ServicesDiscoveryCommandId::try_from(SD_CMD_DESCRIPTOR),
            Ok(ServicesDiscoveryCommandId::Descriptor)
        );
        assert!(ServicesDiscoveryCommandId::try_from(0).is_err());

        let mut caps = ServicesDiscoveryCapabilities::NONE;
        assert!(!caps.supports_search());
        caps.insert(ServicesDiscoveryCapabilities::SEARCH);
        assert!(caps.supports_search());
        assert_eq!(caps.bits(), SD_CAP_SEARCH);
    }

    #[test]
    fn config_chain_parsing_handles_options_and_errors() {
        let simple = SdConfigChain::parse("upnp").expect("simple chain");
        assert_eq!(simple.name, "upnp");
        assert!(simple.options.is_empty());

        let complex =
            SdConfigChain::parse("sap{strict, addr=\"224.2.127.254\", port=9875}").expect("complex");
        assert_eq!(complex.name, "sap");
        assert!(complex.has_flag("strict"));
        assert_eq!(complex.get("addr"), Some("224.2.127.254"));
        assert_eq!(complex.get("port"), Some("9875"));

        assert!(SdConfigChain::parse("   ").is_err());
        assert!(SdConfigChain::parse("sap{unclosed").is_err());
        assert!(SdConfigChain::parse("sap{a=\"unterminated}").is_err());
        assert!(SdConfigChain::parse("sap{a=1}trailing").is_err());
    }

    #[test]
    fn item_lifecycle_enforces_single_report_and_parent_tracking() {
        let recorder = Arc::new(RecordingSdCallbacks::new());
        let owner = ServicesDiscoveryOwner::new(recorder.clone()).with_sys_tag("playlist");
        let cfg = SdConfigChain::parse("upnp").unwrap();
        let mut sd = ServicesDiscovery::new("upnp", "Universal Plug'n'Play", cfg, owner);

        let root = Arc::new(
            SdInputItem::new("upnp://nas", "Living Room NAS")
                .with_item_type(SdItemType::Node)
                .with_duration(vlc_tick_from_sec(120)),
        );
        let child = Arc::new(
            SdInputItem::new("http://nas/movie.mkv", "Movie")
                .with_item_type(SdItemType::File),
        );
        let orphan_parent = Arc::new(SdInputItem::new("upnp://missing", "Missing"));

        services_discovery_add_item(&mut sd, Arc::clone(&root)).unwrap();
        // Duplicate add must fail per VLC contract.
        assert!(services_discovery_add_item(&mut sd, Arc::clone(&root)).is_err());
        // Adding under an unregistered parent must fail.
        assert!(
            services_discovery_add_sub_item(&mut sd, Some(&orphan_parent), Arc::clone(&child))
                .is_err()
        );

        services_discovery_add_sub_item(&mut sd, Some(&root), Arc::clone(&child)).unwrap();
        assert_eq!(sd.active_item_count(), 2);
        assert_eq!(sd.parent_of(child.id), Some(root.id));

        services_discovery_remove_item(&mut sd, &child).unwrap();
        assert!(services_discovery_remove_item(&mut sd, &child).is_err());
        assert_eq!(sd.active_item_count(), 1);

        let events = recorder.events();
        assert_eq!(events.len(), 3);
        assert!(matches!(
            &events[0],
            SdEvent::ItemAdded { sd_name, parent_id: None, item } if sd_name == "upnp" && item.id == root.id
        ));
        assert!(matches!(
            &events[1],
            SdEvent::ItemAdded { sd_name, parent_id: Some(pid), item } if sd_name == "upnp" && *pid == root.id && item.id == child.id
        ));
        assert!(matches!(
            &events[2],
            SdEvent::ItemRemoved { sd_name, item } if sd_name == "upnp" && item.id == child.id
        ));
    }

    #[test]
    fn registry_probe_create_control_and_destroy_flow() {
        let mut probe = ServicesDiscoveryProbe::new();
        vlc_sd_probe_add(&mut probe, "sap", "Network streams (SAP)", SD_CAT_LAN).unwrap();
        vlc_sd_probe_open(
            &mut probe,
            "podcast",
            "Podcasts",
            ServicesDiscoveryCategory::Internet,
        )
        .unwrap();
        assert!(vlc_sd_probe_add(&mut probe, "sap", "Duplicate", SD_CAT_LAN).is_err());
        assert!(vlc_sd_probe_add(&mut probe, "bad", "Invalid", 42).is_err());

        let probed = vlc_sd_get_names(&probe);
        assert_eq!(probed.names, vec!["sap", "podcast"]);
        assert_eq!(
            probed.categories,
            vec![
                ServicesDiscoveryCategory::Lan,
                ServicesDiscoveryCategory::Internet
            ]
        );

        let closed_flag = Arc::new(Mutex::new(false));
        let closed_clone = Arc::clone(&closed_flag);
        let query_slot = Arc::new(Mutex::new(None));
        let query_clone = Arc::clone(&query_slot);

        let mut registry = ServicesDiscoveryRegistry::new();
        registry
            .register(
                "upnp",
                "Universal Plug'n'Play",
                ServicesDiscoveryCategory::Lan,
                Arc::new(move |cfg, owner| {
                    let mut sd = ServicesDiscovery::new(
                        cfg.name.clone(),
                        "Universal Plug'n'Play",
                        cfg.clone(),
                        owner,
                    )
                    .with_module_name("upnp");
                    sd.set_control_handler(Box::new(MockSdControl {
                        last_query: Arc::clone(&query_clone),
                        closed: Arc::clone(&closed_clone),
                    }));
                    Ok(sd)
                }),
            )
            .unwrap();

        let recorder = Arc::new(RecordingSdCallbacks::new());
        let owner = ServicesDiscoveryOwner::new(recorder);
        let mut sd = vlc_sd_create(&registry, "upnp{adapter=eth0}", owner).unwrap();
        assert_eq!(sd.config.get("adapter"), Some("eth0"));

        let resp = vlc_sd_control(&mut sd, ServicesDiscoveryCommand::Descriptor).unwrap();
        match resp {
            ServicesDiscoveryControlResponse::Descriptor(desc) => {
                assert!(desc.supports_search());
                assert_eq!(desc.short_desc.as_deref(), Some("UPnP/DLNA Media Servers"));
            }
            ServicesDiscoveryControlResponse::Ack => panic!("expected descriptor response"),
        }

        let search_resp = vlc_sd_control(
            &mut sd,
            ServicesDiscoveryCommand::Search {
                query: "jazz".to_string(),
            },
        )
        .unwrap();
        assert_eq!(search_resp, ServicesDiscoveryControlResponse::Ack);
        assert_eq!(query_slot.lock().unwrap().as_deref(), Some("jazz"));

        vlc_sd_destroy(sd);
        assert!(*closed_flag.lock().unwrap());
    }

    #[test]
    fn control_without_handler_returns_generic_error() {
        let recorder = Arc::new(RecordingSdCallbacks::new());
        let owner = ServicesDiscoveryOwner::new(recorder);
        let cfg = SdConfigChain::parse("disc").unwrap();
        let mut sd = ServicesDiscovery::new("disc", "Discs", cfg, owner);

        let err = vlc_sd_control(&mut sd, ServicesDiscoveryCommand::Descriptor).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
